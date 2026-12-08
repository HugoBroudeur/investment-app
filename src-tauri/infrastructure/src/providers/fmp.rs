//! Financial Modeling Prep (https://financialmodelingprep.com), the second provider.
//!
//! - `https://financialmodelingprep.com/stable/<endpoint>?…&apikey=<key>`, JSON arrays.
//! - LSE symbols end in `.L` (`VUSA.L`); prices of most LSE lines are in pence (`GBp`).
//! - Errors come back with an HTTP status (401 bad key, 402 not on the plan, 429 limit) and an
//!   `{"Error Message": …}` body; some come as HTTP 200 with that body: both are read.
//! - History is daily (`historical-price-eod/dividend-adjusted`, one call); weekly and monthly
//!   bars are its last trading day of each week / month. That endpoint gives adjusted prices
//!   only, so `close` is the adjusted close too. The free plan covers mostly US symbols and a
//!   limited span: UK lines may be refused (→ `Refused`, said in the UI).
//! - The key is read from the `SecretStore` for each request and cut out of every message.
//!
//! The fixtures in `fixtures/fmp/` are hand-written from FMP's documented shapes: no key was
//! available to record real ones.

use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, Datelike, NaiveDate};
use invest_core::ports::{Bar, Interval, Listing, MarketDataProvider, MarketRequest, ProviderError, Quote, SecretStore};
use invest_core::value_objects::{ApiCost, Currency, InstrumentKind, ProviderId};
use rust_decimal::Decimal;
use rust_decimal::prelude::FromPrimitive;
use serde_json::Value;

const BASE: &str = "https://financialmodelingprep.com/stable";

/// What FMP's 402 means for this app: its free plan finds London listings but has no prices
/// for them (checked 2026-11-29).
const FREE_PLAN: &str = "FMP: London prices need a paid FMP plan (the free plan only has US prices). Use Alpha Vantage in Settings.";

pub struct Fmp {
    secrets: Arc<dyn SecretStore>,
    agent: ureq::Agent,
}

impl Fmp {
    pub fn new(secrets: Arc<dyn SecretStore>) -> Self {
        let agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(20))).http_status_as_error(false).build().into();
        Self { secrets, agent }
    }

    fn key(&self) -> Result<String, ProviderError> {
        match self.secrets.get(ProviderId::Fmp.api_key_secret()) {
            Ok(Some(s)) => Ok(s.value),
            Ok(None) => Err(ProviderError::NoApiKey),
            Err(e) => Err(ProviderError::Request(e.to_string())),
        }
    }

    fn get(&self, endpoint: &str, params: &[(&str, &str)]) -> Result<Value, ProviderError> {
        let key = self.key()?;
        let redact = |s: String| s.replace(&key, "<key>");
        let mut req = self.agent.get(format!("{BASE}/{endpoint}"));
        for (k, v) in params {
            req = req.query(*k, *v);
        }
        let mut resp = req.query("apikey", &key).call().map_err(|e| ProviderError::Request(redact(e.to_string())))?;
        let status = resp.status().as_u16();
        let body = resp.body_mut().read_to_string().map_err(|e| ProviderError::Request(redact(e.to_string())))?;
        parse_body(status, &body).map_err(|e| match e {
            ProviderError::Request(m) => ProviderError::Request(redact(m)),
            ProviderError::Refused(m) => ProviderError::Refused(redact(m)),
            ProviderError::RateLimited(m) => ProviderError::RateLimited(redact(m)),
            ProviderError::Busy(m) => ProviderError::Busy(redact(m)),
            ProviderError::BadResponse(m) => ProviderError::BadResponse(redact(m)),
            e => e,
        })
    }
}

/// The JSON of a response, or the error FMP put in it (or in its status).
fn parse_body(status: u16, body: &str) -> Result<Value, ProviderError> {
    let v: Option<Value> = serde_json::from_str(body).ok();
    let msg = v
        .as_ref()
        .and_then(|v| v.get("Error Message").or_else(|| v.get("message")).and_then(Value::as_str).map(str::to_string))
        .or_else(|| (!(200..300).contains(&status)).then(|| body.chars().take(160).collect::<String>()));
    if let Some(msg) = msg {
        let lower = msg.to_lowercase();
        if status == 402 && (lower.contains("premium") || lower.contains("subscription")) {
            return Err(ProviderError::Refused(FREE_PLAN.into()));
        }
        let m = format!("FMP: {msg}");
        return Err(match status {
            429 => ProviderError::RateLimited(m),
            401 | 402 | 403 => ProviderError::Refused(m),
            _ if lower.contains("limit reach") => ProviderError::RateLimited(m),
            _ if lower.contains("api key") || lower.contains("subscription") || lower.contains("premium") || lower.contains("restricted") => ProviderError::Refused(m),
            _ => ProviderError::Request(m),
        });
    }
    v.ok_or_else(|| ProviderError::BadResponse(format!("not JSON: {}", body.chars().take(120).collect::<String>())))
}

fn array(v: Value, what: &str) -> Result<Vec<Value>, ProviderError> {
    match v {
        Value::Array(a) => Ok(a),
        _ => Err(ProviderError::BadResponse(format!("{what}: not a list"))),
    }
}

fn currency(code: &str) -> Option<Currency> {
    match code {
        "GBp" | "GBX" | "GBx" => Some(Currency::Gbx),
        c => Currency::from_code(c),
    }
}

fn dec(v: &Value, f: &str) -> Option<Decimal> {
    let x = v.get(f)?;
    x.as_str().and_then(|s| s.trim().parse().ok()).or_else(|| x.as_f64().and_then(Decimal::from_f64)).map(|d| d.round_dp(6).normalize())
}

/// The LSE line of `ticker` among `search-symbol`'s matches: exactly `<TICKER>.L`.
fn pick_lse_listing(ticker: &str, v: Value) -> Result<Option<Listing>, ProviderError> {
    let want = format!("{}.L", ticker.to_uppercase());
    let m = array(v, "search-symbol")?.into_iter().find(|m| m.get("symbol").and_then(Value::as_str).is_some_and(|s| s.eq_ignore_ascii_case(&want)));
    Ok(m.map(|m| {
        let s = |f: &str| m.get(f).and_then(Value::as_str).unwrap_or_default().to_string();
        let name = s("name");
        let lower = name.to_lowercase();
        // search-symbol has no type: ETFs and funds say so in their names
        let kind = if lower.contains("etf") || lower.contains("ucits") || lower.contains("etc") { Some(InstrumentKind::Etf) } else { None };
        Listing { ticker: ticker.to_uppercase(), symbol: s("symbol"), name, kind, provider_type: s("exchange"), region: s("exchangeFullName"), currency: currency(&s("currency")) }
    }))
}

/// `quote`'s answer: a one-item list; an unknown symbol is an empty list.
fn read_quote(v: Value) -> Result<Option<Quote>, ProviderError> {
    let Some(q) = array(v, "quote")?.into_iter().next() else { return Ok(None) };
    let price = dec(&q, "price").filter(|p| *p > Decimal::ZERO).ok_or_else(|| ProviderError::BadResponse("quote: no price".into()))?;
    let ts = q.get("timestamp").and_then(Value::as_i64).ok_or_else(|| ProviderError::BadResponse("quote: no timestamp".into()))?;
    let as_of = DateTime::from_timestamp(ts, 0).ok_or_else(|| ProviderError::BadResponse(format!("quote: timestamp {ts}")))?.date_naive();
    Ok(Some(Quote { symbol: q.get("symbol").and_then(Value::as_str).unwrap_or_default().to_string(), price, as_of, previous_close: dec(&q, "previousClose") }))
}

/// Daily adjusted closes (any order) → each day, or the last trading day of each week / month,
/// oldest first.
fn read_history(v: Value, interval: Interval) -> Result<Vec<Bar>, ProviderError> {
    let rows = array(v, "historical-price-eod")?;
    let mut days: Vec<(NaiveDate, Decimal)> =
        rows.iter().filter_map(|r| Some((NaiveDate::parse_from_str(r.get("date")?.as_str()?, "%Y-%m-%d").ok()?, dec(r, "adjClose")?))).collect();
    if days.is_empty() && !rows.is_empty() {
        return Err(ProviderError::BadResponse("historical-price-eod: no bar could be read".into()));
    }
    days.sort_by_key(|d| d.0);
    let period = |d: NaiveDate| match interval {
        Interval::Daily => (d.year(), d.ordinal()),
        Interval::Weekly => (d.iso_week().year(), d.iso_week().week()),
        Interval::Monthly => (d.year(), d.month()),
    };
    let mut bars: Vec<Bar> = Vec::new();
    for (date, p) in days {
        let bar = Bar { date, close: p, adjusted_close: p };
        match bars.last_mut() {
            Some(last) if period(last.date) == period(date) => *last = bar,
            _ => bars.push(bar),
        }
    }
    Ok(bars)
}

fn valid_ticker(t: &str) -> bool {
    (1..=12).contains(&t.len()) && t.chars().all(|c| c.is_ascii_alphanumeric() || c == '.')
}

impl MarketDataProvider for Fmp {
    fn id(&self) -> ProviderId {
        ProviderId::Fmp
    }

    fn cost(&self, _: MarketRequest) -> ApiCost {
        ApiCost::ONE_CALL
    }

    fn find_lse_listing(&self, ticker: &str) -> Result<Option<Listing>, ProviderError> {
        if !valid_ticker(ticker) {
            return Err(ProviderError::Request(format!("\"{ticker}\" is not a ticker")));
        }
        pick_lse_listing(ticker, self.get("search-symbol", &[("query", ticker)])?)
    }

    fn latest_quote(&self, symbol: &str) -> Result<Option<Quote>, ProviderError> {
        if !valid_ticker(symbol) {
            return Err(ProviderError::Request(format!("\"{symbol}\" is not a symbol")));
        }
        read_quote(self.get("quote", &[("symbol", symbol)])?)
    }

    fn lse_symbol(&self, ticker: &str) -> String {
        format!("{}.L", ticker.trim().to_uppercase())
    }

    fn has_key(&self) -> bool {
        self.key().is_ok()
    }

    fn history(&self, symbol: &str, interval: Interval) -> Result<Vec<Bar>, ProviderError> {
        if !valid_ticker(symbol) {
            return Err(ProviderError::Request(format!("\"{symbol}\" is not a symbol")));
        }
        read_history(self.get("historical-price-eod/dividend-adjusted", &[("symbol", symbol), ("from", "1990-01-01")])?, interval)
    }

    /// The quote of AAPL: on every plan, one call.
    fn test_key(&self) -> Result<String, ProviderError> {
        match self.latest_quote("AAPL")? {
            Some(q) => Ok(format!("AAPL at {} on {}", q.price.normalize(), q.as_of)),
            None => Err(ProviderError::BadResponse("no quote for AAPL".into())),
        }
    }
}

#[cfg(test)]
mod tests {
    use rust_decimal::dec;

    use super::*;

    fn fixture(name: &str) -> Value {
        serde_json::from_str(&std::fs::read_to_string(format!("{}/../fixtures/fmp/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()).unwrap()
    }

    #[test]
    fn search_picks_the_l_listing_and_its_currency() {
        let l = pick_lse_listing("vusa", fixture("search_vusa.json")).unwrap().unwrap();
        assert_eq!((l.symbol.as_str(), l.currency, l.kind), ("VUSA.L", Some(Currency::Gbp), Some(InstrumentKind::Etf)));
        assert_eq!(l.region, "London Stock Exchange");
        let u = pick_lse_listing("ULVR", fixture("search_ulvr.json")).unwrap().unwrap();
        assert_eq!((u.symbol.as_str(), u.currency, u.kind), ("ULVR.L", Some(Currency::Gbx), None));
        assert!(pick_lse_listing("XXXX", fixture("search_vusa.json")).unwrap().is_none());
    }

    #[test]
    fn quote_reads_price_and_day() {
        let q = read_quote(fixture("quote_aapl.json")).unwrap().unwrap();
        assert_eq!((q.price, q.as_of, q.previous_close), (dec!(358.54), NaiveDate::from_ymd_opt(2026, 11, 27).unwrap(), Some(dec!(355.58))));
        assert!(read_quote(Value::Array(vec![])).unwrap().is_none());
    }

    #[test]
    fn daily_bars_become_weeks_and_months() {
        // 41 trading days, Thu 1 Oct to Fri 27 Nov 2026, newest first as FMP sends them
        let w = read_history(fixture("adjusted_aapl.json"), Interval::Weekly).unwrap();
        assert!(w.windows(2).all(|p| p[0].date < p[1].date) && w.len() == 9, "{}", w.len());
        assert_eq!((w[0].date, w[0].adjusted_close), (NaiveDate::from_ymd_opt(2026, 10, 2).unwrap(), dec!(333.44)));
        let m = read_history(fixture("adjusted_aapl.json"), Interval::Monthly).unwrap();
        assert_eq!(m.iter().map(|b| (b.date.to_string(), b.adjusted_close)).collect::<Vec<_>>(), vec![("2026-10-30".into(), dec!(344.37)), ("2026-11-27".into(), dec!(358.54))]);
    }

    #[test]
    fn london_prices_on_the_free_plan_say_so() {
        let body = std::fs::read_to_string(format!("{}/../fixtures/fmp/quote_vusa_free_plan_402.txt", env!("CARGO_MANIFEST_DIR"))).unwrap();
        assert!(matches!(parse_body(402, &body), Err(ProviderError::Refused(m)) if m == FREE_PLAN));
    }

    #[test]
    fn errors_by_status_and_body() {
        assert!(matches!(parse_body(401, r#"{"Error Message": "Invalid API KEY."}"#), Err(ProviderError::Refused(_))));
        assert!(matches!(parse_body(402, "Restricted Endpoint"), Err(ProviderError::Refused(_))));
        assert!(matches!(parse_body(429, r#"{"Error Message": "Limit Reach ."}"#), Err(ProviderError::RateLimited(_))));
        assert!(matches!(parse_body(200, r#"{"Error Message": "Limit Reach . Please upgrade your plan"}"#), Err(ProviderError::RateLimited(_))));
        assert!(parse_body(200, "[]").is_ok());
    }
}
