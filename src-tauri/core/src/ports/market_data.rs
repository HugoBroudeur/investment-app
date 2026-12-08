//! The market data port: what the app needs from a data provider, in domain terms. Each
//! provider (Alpha Vantage, FMP…) is an adapter in the infrastructure crate; nothing outside it
//! knows a provider's URLs, JSON or symbol spelling.

use chrono::NaiveDate;
use rust_decimal::Decimal;
use thiserror::Error;

use crate::value_objects::{ApiCost, Currency, InstrumentKind, ProviderId};

/// An instrument as listed on the London Stock Exchange, as a provider knows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listing {
    /// The LSE ticker (EPIC) it was found for, e.g. `VUSA`.
    pub ticker: String,
    /// The provider's symbol for it, e.g. `VUSA.LON` (Alpha Vantage) or `VUSA.L` (FMP).
    pub symbol: String,
    /// Full name, e.g. `Vanguard S&P 500 UCITS ETF`.
    pub name: String,
    pub kind: Option<InstrumentKind>,
    /// The provider's own word for the kind (`ETF`, `Equity`…), for showing.
    pub provider_type: String,
    pub region: String,
    pub currency: Option<Currency>,
}

/// The latest price of a symbol, in the listing's currency (pence for most LSE lines).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Quote {
    pub symbol: String,
    pub price: Decimal,
    /// The trading day the price is from.
    pub as_of: NaiveDate,
    pub previous_close: Option<Decimal>,
}

/// How far apart the bars of a price history are. Daily: the short chart ranges (a week to six
/// months; providers give a year or less on free plans); weekly: dips (52-week high, recent
/// moves) and tracker performance; monthly: backtests.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Interval {
    Daily,
    Weekly,
    Monthly,
}

impl Interval {
    pub const ALL: [Interval; 3] = [Interval::Daily, Interval::Weekly, Interval::Monthly];

    pub fn id(self) -> &'static str {
        match self {
            Interval::Daily => "daily",
            Interval::Weekly => "weekly",
            Interval::Monthly => "monthly",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|i| i.id() == id)
    }

    /// Bars a year.
    pub fn per_year(self) -> f64 {
        match self {
            Interval::Daily => 252.0,
            Interval::Weekly => 52.0,
            Interval::Monthly => 12.0,
        }
    }
}

/// One bar of a price history, in the listing's currency.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bar {
    /// The last trading day of the period.
    pub date: NaiveDate,
    pub close: Decimal,
    /// Close adjusted for dividends and splits: the one for returns.
    pub adjusted_close: Decimal,
}

/// The kinds of request, to price them before they are sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarketRequest {
    FindLseListing,
    LatestQuote,
    /// The cheapest request that proves the key works.
    TestKey,
    History(Interval),
}

impl MarketRequest {
    /// The providers to ask for this request, best first; the next one is asked when one is out
    /// of calls, refuses, or has nothing. Chosen to spend the small free budgets where each
    /// provider is best (free plans, checked Nov 2026):
    /// - lookups: FMP first (250 calls a day, its search finds LSE listings), keeping Alpha
    ///   Vantage's 25 for histories;
    /// - latest prices: EODHD first (20 a day, its last close), for the same reason;
    /// - weekly / monthly histories: Alpha Vantage first, the only one with the whole history;
    /// - daily closes: EODHD first (a year, dividends included; Alpha Vantage gives 100 days).
    pub fn provider_order(self) -> [ProviderId; 3] {
        use ProviderId::*;
        match self {
            MarketRequest::FindLseListing => [Fmp, AlphaVantage, Eodhd],
            MarketRequest::LatestQuote | MarketRequest::History(Interval::Daily) => [Eodhd, AlphaVantage, Fmp],
            MarketRequest::History(_) | MarketRequest::TestKey => [AlphaVantage, Eodhd, Fmp],
        }
    }
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ProviderError {
    #[error("no API key: add one in Settings")]
    NoApiKey,
    /// The provider refused for its daily limits (it says when in the message).
    #[error("{0}")]
    RateLimited(String),
    /// Requests too close together (a burst limit): wait a little and send it again.
    #[error("{0}")]
    Busy(String),
    #[error("the provider refused the request: {0}")]
    Refused(String),
    #[error("request failed: {0}")]
    Request(String),
    #[error("unexpected response: {0}")]
    BadResponse(String),
}

impl ProviderError {
    /// Errors after which the next requests would fail the same way.
    pub fn stops_a_run(&self) -> bool {
        matches!(self, ProviderError::NoApiKey | ProviderError::RateLimited(_) | ProviderError::Refused(_))
    }
}

pub trait MarketDataProvider: Send + Sync {
    fn id(&self) -> ProviderId;
    /// What a request costs on this provider, known before sending it.
    fn cost(&self, request: MarketRequest) -> ApiCost;
    /// The LSE listing for a ticker (EPIC), or None when the provider doesn't know it.
    fn find_lse_listing(&self, ticker: &str) -> Result<Option<Listing>, ProviderError>;
    /// The latest price of a provider symbol (from a `Listing`), or None when it has none.
    fn latest_quote(&self, symbol: &str) -> Result<Option<Quote>, ProviderError>;
    /// Sends the cheapest request that needs the key; says what came back.
    fn test_key(&self) -> Result<String, ProviderError>;
    /// The provider's symbol for an LSE ticker, by its naming rule (no call): `VUSA.LON` on
    /// Alpha Vantage, `VUSA.L` on FMP.
    fn lse_symbol(&self, ticker: &str) -> String;
    /// The whole price history of a symbol, oldest bar first; empty when the provider has none.
    fn history(&self, symbol: &str, interval: Interval) -> Result<Vec<Bar>, ProviderError>;
    /// Whether a key is set up (saved or in the environment): providers without one are left
    /// out of the fallbacks. No call.
    fn has_key(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_request_asks_every_provider_once_best_first() {
        for r in [MarketRequest::FindLseListing, MarketRequest::LatestQuote, MarketRequest::TestKey, MarketRequest::History(Interval::Daily), MarketRequest::History(Interval::Weekly)] {
            let mut o = r.provider_order().to_vec();
            o.sort();
            assert_eq!(o, ProviderId::ALL.to_vec(), "{r:?}");
        }
        assert_eq!(MarketRequest::History(Interval::Monthly).provider_order()[0], ProviderId::AlphaVantage);
        assert_eq!(MarketRequest::LatestQuote.provider_order()[0], ProviderId::Eodhd);
        assert_eq!(MarketRequest::FindLseListing.provider_order()[0], ProviderId::Fmp);
    }
}
