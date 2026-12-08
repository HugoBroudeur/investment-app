//! Alpha Vantage (https://www.alphavantage.co), the default provider.
//!
//! - One endpoint: `https://www.alphavantage.co/query?function=<F>&…&apikey=<key>`.
//! - LSE symbols end in `.LON` (`VUSA.LON`).
//! - Errors and limits come back as **HTTP 200** with a `Note`, `Information` or `Error Message`
//!   field instead of data: they are turned into `ProviderError`s, never read as "no data".
//! - The API key is read from the `SecretStore` for each request and never appears in errors or
//!   logs (it is cut out of any message that could contain the URL).

use std::sync::Arc;
use std::time::Duration;

use chrono::NaiveDate;
use invest_core::ports::{Bar, Interval, Listing, MarketDataProvider, MarketRequest, ProviderError, Quote, SecretStore};
use rust_decimal::Decimal;
use invest_core::value_objects::{ApiCost, Currency, InstrumentKind, ProviderId};
use serde::Deserialize;
use serde_json::Value;

const BASE: &str = "https://www.alphavantage.co/query";

pub struct AlphaVantage {
    secrets: Arc<dyn SecretStore>,
    agent: ureq::Agent,
}

impl AlphaVantage {
    pub fn new(secrets: Arc<dyn SecretStore>) -> Self {
        let agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(20))).build().into();
        Self { secrets, agent }
    }

    fn key(&self) -> Result<String, ProviderError> {
        match self.secrets.get(ProviderId::AlphaVantage.api_key_secret()) {
            Ok(Some(s)) => Ok(s.value),
            Ok(None) => Err(ProviderError::NoApiKey),
            Err(e) => Err(ProviderError::Request(e.to_string())),
        }
    }

    fn query(&self, params: &[(&str, &str)]) -> Result<Value, ProviderError> {
        let key = self.key()?;
        let redact = |s: String| s.replace(&key, "<key>");
        let mut req = self.agent.get(BASE);
        for (k, v) in params {
            req = req.query(*k, *v);
        }
        let mut resp = req.query("apikey", &key).call().map_err(|e| ProviderError::Request(redact(e.to_string())))?;
        let body = resp.body_mut().read_to_string().map_err(|e| ProviderError::Request(redact(e.to_string())))?;
        parse_body(&body).map_err(|e| match e {
            ProviderError::Request(m) => ProviderError::Request(redact(m)),
            ProviderError::Refused(m) => ProviderError::Refused(redact(m)),
            ProviderError::RateLimited(m) => ProviderError::RateLimited(redact(m)),
            ProviderError::Busy(m) => ProviderError::Busy(redact(m)),
            ProviderError::BadResponse(m) => ProviderError::BadResponse(redact(m)),
            e => e,
        })
    }
}

/// The JSON of a response, or the error Alpha Vantage put in it.
fn parse_body(body: &str) -> Result<Value, ProviderError> {
    let v: Value = serde_json::from_str(body).map_err(|_| ProviderError::BadResponse(format!("not JSON: {}", body.chars().take(120).collect::<String>())))?;
    for field in ["Error Message", "Note", "Information"] {
        if let Some(msg) = v.get(field).and_then(Value::as_str) {
            let lower = msg.to_lowercase();
            // "…spreading out your free API requests more sparingly (1 request per second)…" also
            // mentions the daily limit: the burst limit is checked first, it only needs a pause
            return Err(if lower.contains("per second") || lower.contains("sparingly") || lower.contains("burst") {
                ProviderError::Busy(format!("Alpha Vantage: {msg}"))
            } else if lower.contains("rate limit") || lower.contains("per day") || lower.contains("per minute") || lower.contains("frequency") {
                ProviderError::RateLimited(format!("Alpha Vantage: {msg}"))
            } else if lower.contains("api key") || lower.contains("apikey") || lower.contains("premium") {
                ProviderError::Refused(format!("Alpha Vantage: {msg}"))
            } else {
                ProviderError::Request(format!("Alpha Vantage: {msg}"))
            });
        }
    }
    Ok(v)
}

#[derive(Deserialize)]
struct SearchMatch {
    #[serde(rename = "1. symbol")]
    symbol: String,
    #[serde(rename = "2. name")]
    name: String,
    #[serde(rename = "3. type")]
    kind: String,
    #[serde(rename = "4. region")]
    region: String,
    #[serde(rename = "8. currency")]
    currency: String,
}

/// The LSE listing of `ticker` among SYMBOL_SEARCH's matches: exactly `<TICKER>.LON`.
fn pick_lse_listing(ticker: &str, v: Value) -> Result<Option<Listing>, ProviderError> {
    let matches: Vec<SearchMatch> = serde_json::from_value(v.get("bestMatches").cloned().unwrap_or(Value::Array(vec![])))
        .map_err(|e| ProviderError::BadResponse(format!("SYMBOL_SEARCH: {e}")))?;
    let want = format!("{}.LON", ticker.to_uppercase());
    Ok(matches.into_iter().find(|m| m.symbol.eq_ignore_ascii_case(&want)).map(|m| Listing {
        ticker: ticker.to_uppercase(),
        kind: match m.kind.to_lowercase().as_str() {
            "etf" => Some(InstrumentKind::Etf),
            "equity" => Some(InstrumentKind::Stock),
            "mutual fund" => Some(InstrumentKind::Fund),
            _ => None,
        },
        symbol: m.symbol,
        name: m.name,
        provider_type: m.kind,
        region: m.region,
        currency: Currency::from_code(&m.currency),
    }))
}

#[derive(Deserialize)]
struct GlobalQuote {
    #[serde(rename = "01. symbol")]
    symbol: String,
    #[serde(rename = "05. price")]
    price: String,
    #[serde(rename = "07. latest trading day")]
    day: String,
    #[serde(rename = "08. previous close")]
    previous_close: Option<String>,
}

/// GLOBAL_QUOTE's answer. An unknown symbol comes back as an empty `"Global Quote": {}`.
fn read_quote(v: Value) -> Result<Option<Quote>, ProviderError> {
    let Some(q) = v.get("Global Quote") else { return Err(ProviderError::BadResponse("GLOBAL_QUOTE: no \"Global Quote\"".into())) };
    if q.as_object().is_some_and(|o| o.is_empty()) {
        return Ok(None);
    }
    let q: GlobalQuote = serde_json::from_value(q.clone()).map_err(|e| ProviderError::BadResponse(format!("GLOBAL_QUOTE: {e}")))?;
    let bad = |what: &str, s: &str| ProviderError::BadResponse(format!("GLOBAL_QUOTE: {what} \"{s}\""));
    let price: Decimal = q.price.trim().parse().map_err(|_| bad("price", &q.price))?;
    if price <= Decimal::ZERO {
        return Err(bad("price", &q.price));
    }
    Ok(Some(Quote {
        symbol: q.symbol,
        price,
        as_of: NaiveDate::parse_from_str(q.day.trim(), "%Y-%m-%d").map_err(|_| bad("date", &q.day))?,
        previous_close: q.previous_close.and_then(|s| s.trim().parse().ok()),
    }))
}

/// TIME_SERIES_WEEKLY_ADJUSTED / MONTHLY_ADJUSTED: free on the free plan, with the whole history.
/// Daily: TIME_SERIES_DAILY, the last 100 trading days (`compact`; adjusted daily and the full
/// daily history are premium), unadjusted: `adjusted_close` is the close. An unknown symbol is an
/// "Error Message" (→ `Request`).
fn read_history(v: Value, interval: Interval) -> Result<Vec<Bar>, ProviderError> {
    let key = match interval {
        Interval::Daily => "Time Series (Daily)",
        Interval::Weekly => "Weekly Adjusted Time Series",
        Interval::Monthly => "Monthly Adjusted Time Series",
    };
    let Some(series) = v.get(key).and_then(Value::as_object) else { return Err(ProviderError::BadResponse(format!("no \"{key}\""))) };
    let num = |b: &Value, f: &str| b.get(f).and_then(Value::as_str).and_then(|s| s.trim().parse::<Decimal>().ok());
    let mut bars: Vec<Bar> = series
        .iter()
        .filter_map(|(day, b)| {
            let close = num(b, "4. close")?;
            let adjusted_close = if interval == Interval::Daily { close } else { num(b, "5. adjusted close")? };
            Some(Bar { date: NaiveDate::parse_from_str(day, "%Y-%m-%d").ok()?, close, adjusted_close })
        })
        .collect();
    if bars.is_empty() && !series.is_empty() {
        return Err(ProviderError::BadResponse(format!("{key}: no bar could be read")));
    }
    bars.sort_by_key(|b| b.date);
    Ok(bars)
}

fn valid_ticker(t: &str) -> bool {
    (1..=12).contains(&t.len()) && t.chars().all(|c| c.is_ascii_alphanumeric() || c == '.')
}

impl MarketDataProvider for AlphaVantage {
    fn id(&self) -> ProviderId {
        ProviderId::AlphaVantage
    }

    fn cost(&self, request: MarketRequest) -> ApiCost {
        match request {
            MarketRequest::FindLseListing | MarketRequest::LatestQuote | MarketRequest::TestKey | MarketRequest::History(_) => ApiCost::ONE_CALL,
        }
    }

    fn find_lse_listing(&self, ticker: &str) -> Result<Option<Listing>, ProviderError> {
        if !valid_ticker(ticker) {
            return Err(ProviderError::Request(format!("\"{ticker}\" is not a ticker")));
        }
        let v = self.query(&[("function", "SYMBOL_SEARCH"), ("keywords", ticker)])?;
        pick_lse_listing(ticker, v)
    }

    fn latest_quote(&self, symbol: &str) -> Result<Option<Quote>, ProviderError> {
        if !valid_ticker(symbol) {
            return Err(ProviderError::Request(format!("\"{symbol}\" is not a symbol")));
        }
        read_quote(self.query(&[("function", "GLOBAL_QUOTE"), ("symbol", symbol)])?)
    }

    fn lse_symbol(&self, ticker: &str) -> String {
        format!("{}.LON", ticker.trim().to_uppercase())
    }

    fn has_key(&self) -> bool {
        self.key().is_ok()
    }

    fn history(&self, symbol: &str, interval: Interval) -> Result<Vec<Bar>, ProviderError> {
        if !valid_ticker(symbol) {
            return Err(ProviderError::Request(format!("\"{symbol}\" is not a symbol")));
        }
        let function = match interval {
            Interval::Daily => "TIME_SERIES_DAILY",
            Interval::Weekly => "TIME_SERIES_WEEKLY_ADJUSTED",
            Interval::Monthly => "TIME_SERIES_MONTHLY_ADJUSTED",
        };
        read_history(self.query(&[("function", function), ("symbol", symbol)])?, interval)
    }

    /// GLOBAL_QUOTE of IBM: always there, one call. A bad key comes back as an
    /// "Error Message" about the apikey (→ `Refused`).
    fn test_key(&self) -> Result<String, ProviderError> {
        match self.latest_quote("IBM")? {
            Some(q) => Ok(format!("IBM at {} on {}", q.price.normalize(), q.as_of)),
            None => Err(ProviderError::BadResponse("no quote for IBM".into())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> String {
        std::fs::read_to_string(format!("{}/../fixtures/alpha_vantage/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
    }

    #[test]
    fn symbol_search_picks_the_lon_listing() {
        let v = parse_body(&fixture("symbol_search_tesco.json")).unwrap();
        let l = pick_lse_listing("tsco", v).unwrap().unwrap();
        assert_eq!((l.symbol.as_str(), l.name.as_str(), l.kind, l.currency), ("TSCO.LON", "Tesco PLC", Some(InstrumentKind::Stock), Some(Currency::Gbx)));
        // no exact .LON match: not found (rather than a guess)
        let v = parse_body(&fixture("symbol_search_tesco.json")).unwrap();
        assert_eq!(pick_lse_listing("TSC", v).unwrap(), None);
        assert_eq!(pick_lse_listing("X", serde_json::json!({ "bestMatches": [] })).unwrap(), None);
    }

    #[test]
    fn global_quote_reads_price_and_day() {
        let q = read_quote(parse_body(&fixture("global_quote_ibm.json")).unwrap()).unwrap().unwrap();
        assert_eq!((q.symbol.as_str(), q.price, q.as_of.to_string()), ("IBM", rust_decimal::dec!(248.08), "2026-11-27".to_string()));
        assert_eq!(q.previous_close, Some(rust_decimal::dec!(243.47)));
        // an unknown symbol: an empty quote, not an error
        assert_eq!(read_quote(serde_json::json!({ "Global Quote": {} })).unwrap(), None);
        assert!(read_quote(serde_json::json!({ "Global Quote": { "01. symbol": "X", "05. price": "0", "07. latest trading day": "2026-11-27" } })).is_err());
    }

    #[test]
    fn errors_in_http_200_bodies() {
        assert!(matches!(parse_body(&fixture("information_demo_key.json")), Err(ProviderError::Refused(m)) if m.contains("demo")));
        let limit = r#"{"Information": "We have detected your API key as XYZ and our standard API rate limit is 25 requests per day."}"#;
        assert!(matches!(parse_body(limit), Err(ProviderError::RateLimited(_))));
        // the message seen in real use: a burst, not the daily limit
        let burst = r#"{"Information": "Thank you for using Alpha Vantage! Please consider spreading out your free API requests more sparingly (1 request per second). You may subscribe to any of the premium plans at https://www.alphavantage.co/premium/ to lift the free key rate limit (25 requests per day), raise the per-second burst limit, and instantly unlock all premium endpoints"}"#;
        assert!(matches!(parse_body(burst), Err(ProviderError::Busy(_))));
        assert!(matches!(parse_body(r#"{"Error Message": "Invalid API call."}"#), Err(ProviderError::Request(_))));
        // a wrong key
        let bad_key = r#"{"Error Message": "the parameter apikey is invalid or missing. Please claim your free API key on (https://www.alphavantage.co/support/#api-key). It should take less than 20 seconds."}"#;
        assert!(matches!(parse_body(bad_key), Err(ProviderError::Refused(_))));
        assert!(matches!(parse_body("<html>"), Err(ProviderError::BadResponse(_))));
    }

    #[test]
    fn adjusted_histories_oldest_first() {
        let m = read_history(parse_body(&fixture("monthly_adjusted_ibm.json")).unwrap(), Interval::Monthly).unwrap();
        assert_eq!(m.len(), 30);
        assert!(m.windows(2).all(|w| w[0].date < w[1].date));
        let last = m.last().unwrap();
        assert_eq!((last.date.to_string(), last.close), ("2026-11-27".to_string(), rust_decimal::dec!(248.08)));
        assert!(m[0].adjusted_close <= m[0].close, "older bars adjusted for dividends");
        let w = read_history(parse_body(&fixture("weekly_adjusted_ibm.json")).unwrap(), Interval::Weekly).unwrap();
        assert_eq!(w.len(), 30);
        // daily: unadjusted, the close stands for the adjusted close
        let d = read_history(parse_body(&fixture("daily_ibm.json")).unwrap(), Interval::Daily).unwrap();
        assert_eq!((d.len(), d[0].date.to_string(), d[29].close, d[29].adjusted_close), (30, "2026-10-16".into(), rust_decimal::dec!(248.08), rust_decimal::dec!(248.08)));
        assert!(read_history(serde_json::json!({ "Meta Data": {} }), Interval::Weekly).is_err());
    }

    #[test]
    fn tickers_are_checked_before_sending() {
        assert!(valid_ticker("VUSA") && valid_ticker("BT.A"));
        assert!(!valid_ticker("") && !valid_ticker("a&b") && !valid_ticker("VUSA&apikey=x"));
    }
}
