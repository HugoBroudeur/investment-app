//! EODHD (https://eodhd.com): the free provider with London prices besides Alpha Vantage, asked
//! first for latest prices and daily closes (`MarketRequest::provider_order`).
//!
//! - `https://eodhd.com/api/<endpoint>/<symbol>?api_token=<key>&fmt=json`.
//! - LSE symbols end in `.LSE` (`VUSA.LSE`); prices are in the line's quote currency, like
//!   Alpha Vantage's (checked 2026-11-30: VUSA 106.7, a pound line).
//! - The free plan: 20 calls a day, end-of-day prices of a year back. So the history asked for is
//!   the last year, daily (one call; weekly and monthly bars are the last trading day of each
//!   week / month, like FMP's): the long histories come from Alpha Vantage, and `splice` joins
//!   them.
//! - The latest price is the last daily close (`eod` of the last ten days, one call): the live
//!   quote endpoint isn't on the free plan.
//! - Errors are HTTP statuses with a short text body: 401 bad key, 402 the day's calls are used,
//!   403 not on the plan, 404 unknown symbol, 429 too fast.
//! - The key is read from the `SecretStore` for each request and cut out of every message.
//!
//! The fixtures in `fixtures/eodhd/` were recorded with EODHD's public demo key (US symbols only).

use std::sync::Arc;
use std::time::Duration;

use chrono::{NaiveDate, Utc};
use invest_core::ports::{Bar, Interval, Listing, MarketDataProvider, MarketRequest, ProviderError, Quote, SecretStore};
use invest_core::value_objects::{ApiCost, Currency, InstrumentKind, ProviderId};
use rust_decimal::Decimal;
use rust_decimal::prelude::FromPrimitive;
use serde_json::Value;

use super::bars::{by_period, last_quote};

const BASE: &str = "https://eodhd.com/api";

pub struct Eodhd {
    secrets: Arc<dyn SecretStore>,
    agent: ureq::Agent,
}

impl Eodhd {
    pub fn new(secrets: Arc<dyn SecretStore>) -> Self {
        let agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(20))).http_status_as_error(false).build().into();
        Self { secrets, agent }
    }

    fn key(&self) -> Result<String, ProviderError> {
        match self.secrets.get(ProviderId::Eodhd.api_key_secret()) {
            Ok(Some(s)) => Ok(s.value),
            Ok(None) => Err(ProviderError::NoApiKey),
            Err(e) => Err(ProviderError::Request(e.to_string())),
        }
    }

    /// `None`: 404, the symbol is unknown.
    fn get(&self, path: &str, params: &[(&str, &str)]) -> Result<Option<Value>, ProviderError> {
        let key = self.key()?;
        let redact = |s: String| s.replace(&key, "<key>");
        let mut req = self.agent.get(format!("{BASE}/{path}"));
        for (k, v) in params {
            req = req.query(*k, *v);
        }
        let mut resp = req.query("api_token", &key).query("fmt", "json").call().map_err(|e| ProviderError::Request(redact(e.to_string())))?;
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

    /// Daily bars from `from` on, oldest first.
    fn days(&self, symbol: &str, from: NaiveDate) -> Result<Vec<Bar>, ProviderError> {
        if !valid_symbol(symbol) {
            return Err(ProviderError::Request(format!("\"{symbol}\" is not a symbol")));
        }
        match self.get(&format!("eod/{symbol}"), &[("period", "d"), ("from", &from.to_string())])? {
            Some(v) => read_days(v),
            None => Ok(Vec::new()),
        }
    }
}

/// The JSON of a response, `None` for an unknown symbol, or the error its status says.
fn parse_body(status: u16, body: &str) -> Result<Option<Value>, ProviderError> {
    let text = body.trim().chars().take(160).collect::<String>();
    match status {
        200..=299 => serde_json::from_str(body).map(Some).map_err(|_| ProviderError::BadResponse(format!("not JSON: {}", body.chars().take(120).collect::<String>()))),
        401 => Err(ProviderError::Refused(format!("EODHD: the API key was refused ({text}): check it in Settings"))),
        402 => Err(ProviderError::RateLimited(format!("EODHD: today's calls are used ({text}); they reset at midnight UTC"))),
        403 => Err(ProviderError::Refused(format!("EODHD: not on this plan ({text})"))),
        404 => Ok(None),
        429 => Err(ProviderError::Busy(format!("EODHD: too many requests at once ({text})"))),
        _ => Err(ProviderError::Request(format!("EODHD: HTTP {status}: {text}"))),
    }
}

fn dec(v: &Value, f: &str) -> Option<Decimal> {
    let x = v.get(f)?;
    x.as_f64().and_then(Decimal::from_f64).or_else(|| x.as_str().and_then(|s| s.trim().parse().ok())).map(|d| d.round_dp(6).normalize())
}

/// `eod`'s rows → daily bars, oldest first.
fn read_days(v: Value) -> Result<Vec<Bar>, ProviderError> {
    let Value::Array(rows) = v else { return Err(ProviderError::BadResponse("eod: not a list".into())) };
    let mut bars: Vec<Bar> = rows
        .iter()
        .filter_map(|r| {
            let close = dec(r, "close")?;
            Some(Bar { date: NaiveDate::parse_from_str(r.get("date")?.as_str()?, "%Y-%m-%d").ok()?, close, adjusted_close: dec(r, "adjusted_close").unwrap_or(close) })
        })
        .collect();
    if bars.is_empty() && !rows.is_empty() {
        return Err(ProviderError::BadResponse("eod: no bar could be read".into()));
    }
    bars.sort_by_key(|b| b.date);
    Ok(bars)
}

fn currency(code: &str) -> Option<Currency> {
    match code {
        "GBp" | "GBX" | "GBx" => Some(Currency::Gbx),
        c => Currency::from_code(c),
    }
}

/// The LSE line of `ticker` among `search`'s matches: code `<TICKER>` on exchange `LSE`.
fn pick_lse_listing(ticker: &str, v: Value) -> Result<Option<Listing>, ProviderError> {
    let Value::Array(matches) = v else { return Err(ProviderError::BadResponse("search: not a list".into())) };
    let want = ticker.to_uppercase();
    let m = matches.into_iter().find(|m| {
        let s = |f: &str| m.get(f).and_then(Value::as_str).unwrap_or_default().to_uppercase();
        s("Code") == want && s("Exchange") == "LSE"
    });
    Ok(m.map(|m| {
        let s = |f: &str| m.get(f).and_then(Value::as_str).unwrap_or_default().to_string();
        let t = s("Type");
        let kind = match t.to_lowercase().as_str() {
            "etf" | "etc" => Some(InstrumentKind::Etf),
            "fund" => Some(InstrumentKind::Fund),
            "common stock" | "preferred stock" => Some(InstrumentKind::Stock),
            _ => None,
        };
        Listing { ticker: want.clone(), symbol: format!("{want}.LSE"), name: s("Name"), kind, provider_type: t, region: s("Country"), currency: currency(&s("Currency")) }
    }))
}

fn valid_symbol(t: &str) -> bool {
    (1..=16).contains(&t.len()) && t.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
}

impl MarketDataProvider for Eodhd {
    fn id(&self) -> ProviderId {
        ProviderId::Eodhd
    }

    fn cost(&self, _: MarketRequest) -> ApiCost {
        ApiCost::ONE_CALL
    }

    fn find_lse_listing(&self, ticker: &str) -> Result<Option<Listing>, ProviderError> {
        if !valid_symbol(ticker) {
            return Err(ProviderError::Request(format!("\"{ticker}\" is not a ticker")));
        }
        match self.get(&format!("search/{ticker}"), &[("exchange", "LSE")])? {
            Some(v) => pick_lse_listing(ticker, v),
            None => Ok(None),
        }
    }

    fn latest_quote(&self, symbol: &str) -> Result<Option<Quote>, ProviderError> {
        let from = Utc::now().date_naive() - chrono::Duration::days(10);
        Ok(last_quote(symbol, &self.days(symbol, from)?))
    }

    fn lse_symbol(&self, ticker: &str) -> String {
        format!("{}.LSE", ticker.trim().to_uppercase())
    }

    /// The last year (what the free plan has), daily, one call.
    fn history(&self, symbol: &str, interval: Interval) -> Result<Vec<Bar>, ProviderError> {
        let from = Utc::now().date_naive() - chrono::Duration::days(365);
        Ok(by_period(self.days(symbol, from)?, interval))
    }

    fn has_key(&self) -> bool {
        self.key().is_ok()
    }

    /// The last closes of AAPL: on every plan, one call.
    fn test_key(&self) -> Result<String, ProviderError> {
        match self.latest_quote("AAPL.US")? {
            Some(q) => Ok(format!("AAPL at {} on {}", q.price.normalize(), q.as_of)),
            None => Err(ProviderError::BadResponse("no price for AAPL".into())),
        }
    }
}

#[cfg(test)]
mod tests {
    use rust_decimal::dec;

    use super::*;

    fn fixture(name: &str) -> String {
        std::fs::read_to_string(format!("{}/../fixtures/eodhd/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
    }

    fn days() -> Vec<Bar> {
        read_days(parse_body(200, &fixture("eod_daily_aapl.json")).unwrap().unwrap()).unwrap()
    }

    #[test]
    fn daily_closes_and_their_weeks_and_months() {
        // 41 trading days, Thu 1 Oct to Fri 27 Nov 2026
        let d = days();
        assert_eq!(d.len(), 41);
        assert_eq!((d[0].date.to_string(), d[0].close, d[0].adjusted_close), ("2026-10-01".into(), dec!(330.32), dec!(330.0692)));
        assert_eq!(by_period(d.clone(), Interval::Daily), d);
        let w = by_period(d.clone(), Interval::Weekly);
        assert_eq!((w.len(), w[0].date.to_string(), w[8].date.to_string()), (9, "2026-10-02".into(), "2026-11-27".into()));
        let m = by_period(d, Interval::Monthly);
        assert_eq!(m.iter().map(|b| b.date.to_string()).collect::<Vec<_>>(), ["2026-10-30", "2026-11-27"]);
    }

    #[test]
    fn the_latest_price_is_the_last_close() {
        let q = last_quote("AAPL.US", &days()).unwrap();
        assert_eq!((q.price, q.as_of.to_string(), q.previous_close.is_some()), (dec!(358.54), "2026-11-27".into(), true));
        assert!(last_quote("X", &[]).is_none());
    }

    #[test]
    fn errors_by_status() {
        assert!(matches!(parse_body(401, &fixture("eod_bad_key_401.txt")), Err(ProviderError::Refused(m)) if m.contains("key")));
        // the demo key on a London symbol: not on the plan
        assert!(matches!(parse_body(403, &fixture("eod_lse_on_demo_key_403.txt")), Err(ProviderError::Refused(_))));
        assert!(matches!(parse_body(402, "Payment Required"), Err(ProviderError::RateLimited(_))));
        assert!(matches!(parse_body(429, ""), Err(ProviderError::Busy(_))));
        assert_eq!(parse_body(404, "Ticker Not Found."), Ok(None));
        assert!(matches!(parse_body(200, "<html>"), Err(ProviderError::BadResponse(_))));
    }

    #[test]
    fn search_picks_the_lse_line() {
        let v = serde_json::json!([
            { "Code": "VUSA", "Exchange": "AS", "Name": "Vanguard S&P 500 UCITS ETF", "Type": "ETF", "Country": "Netherlands", "Currency": "EUR" },
            { "Code": "VUSA", "Exchange": "LSE", "Name": "Vanguard S&P 500 UCITS ETF", "Type": "ETF", "Country": "UK", "Currency": "GBP" }
        ]);
        let l = pick_lse_listing("vusa", v.clone()).unwrap().unwrap();
        assert_eq!((l.symbol.as_str(), l.kind, l.currency), ("VUSA.LSE", Some(InstrumentKind::Etf), Some(Currency::Gbp)));
        assert!(pick_lse_listing("VUKE", v).unwrap().is_none());
        assert!(!valid_symbol("VUSA.LSE&api_token=x") && valid_symbol("BT-A.LSE"));
    }
}
