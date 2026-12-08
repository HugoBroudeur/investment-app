//! Traits the domain needs from the outside world. Implemented in the infrastructure crate,
//! wired in the presentation crate's composition root, faked in tests.

mod api_log;
mod market_data;

pub use api_log::{ApiLog, ApiLogEntry, ApiLogKind};
pub use market_data::{Bar, Interval, Listing, MarketDataProvider, MarketRequest, ProviderError, Quote};

use std::time::SystemTime;

use chrono::NaiveDate;
use thiserror::Error;

use crate::entities::{AlertRule, AppSettings, EmailSettings, Holding, HoldingId, Strategy, StrategyId};
use crate::value_objects::ProviderId;

/// A port failed (disk, database, keychain…). The message is for logs and the UI; it must
/// never contain a secret.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum PortError {
    #[error("storage: {0}")]
    Storage(String),
    #[error("not found: {0}")]
    NotFound(String),
    #[error("secret store: {0}")]
    Secrets(String),
    #[error("email: {0}")]
    Email(String),
}

/// The holdings of the ISA.
pub trait PortfolioRepository: Send + Sync {
    fn list(&self) -> Result<Vec<Holding>, PortError>;
    fn get(&self, id: HoldingId) -> Result<Option<Holding>, PortError>;
    /// Inserts (no id) or updates (id) one holding; returns its id.
    fn save(&self, holding: &Holding) -> Result<HoldingId, PortError>;
    fn delete(&self, id: HoldingId) -> Result<(), PortError>;
    /// Makes the stored holdings exactly `holdings`, in one transaction: those with an id are
    /// updated, those without are added, stored ones not in the list are removed.
    fn replace_all(&self, holdings: &[Holding]) -> Result<(), PortError>;
}

pub trait SettingsRepository: Send + Sync {
    fn load(&self) -> Result<AppSettings, PortError>;
    fn save(&self, settings: &AppSettings) -> Result<(), PortError>;
}

/// Where a secret was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecretSource {
    /// The OS keychain (set from Settings).
    Keychain,
    /// An environment variable (development fallback).
    Environment,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Secret {
    pub value: String,
    pub source: SecretSource,
}

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Secret").field("value", &"<redacted>").field("source", &self.source).finish()
    }
}

/// API keys and passwords. Values never leave the backend.
pub trait SecretStore: Send + Sync {
    fn get(&self, name: &str) -> Result<Option<Secret>, PortError>;
    fn set(&self, name: &str, value: &str) -> Result<(), PortError>;
    fn delete(&self, name: &str) -> Result<(), PortError>;
}

/// A file in the downloads folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadedFile {
    pub path: String,
    pub name: String,
    pub size: u64,
    pub modified: std::time::SystemTime,
}

/// The folder the browser downloads to, where exported statements arrive.
pub trait DownloadsFolder: Send + Sync {
    /// Where it is, for showing.
    fn location(&self) -> String;
    /// The `.csv` files in it (not in sub-folders).
    fn list_csv(&self) -> Result<Vec<DownloadedFile>, PortError>;
    /// A file's text (UTF-8, or Windows-1252 as exports sometimes are).
    fn read_text(&self, path: &str, max_bytes: u64) -> Result<String, PortError>;
}

pub trait Clock: Send + Sync {
    fn today(&self) -> NaiveDate;
    fn now(&self) -> SystemTime;
}

/// What a provider said about a ticker, kept so it is asked only once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TickerInfo {
    pub provider: ProviderId,
    pub ticker: String,
    /// None: the provider doesn't list it on the LSE.
    pub listing: Option<Listing>,
    pub fetched_on: NaiveDate,
}

/// The cache of ticker lookups.
pub trait TickerInfoRepository: Send + Sync {
    fn get(&self, provider: ProviderId, ticker: &str) -> Result<Option<TickerInfo>, PortError>;
    /// A lookup that found the listing, from any provider (for naming imported holdings).
    fn find_listing(&self, ticker: &str) -> Result<Option<Listing>, PortError>;
    fn save(&self, info: &TickerInfo) -> Result<(), PortError>;
    /// What the cache holds for a provider.
    fn summary(&self, provider: ProviderId) -> Result<TickerCacheSummary, PortError>;
}

/// How many tickers a provider was asked about.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TickerCacheSummary {
    pub found: u32,
    /// Asked, and the provider doesn't list it on the LSE.
    pub not_listed: u32,
}

/// A quote as fetched, with when: the price cache.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CachedQuote {
    pub provider: ProviderId,
    pub quote: Quote,
    pub fetched_at: SystemTime,
}

/// The cache of quotes, one per provider symbol (the latest).
pub trait QuoteCache: Send + Sync {
    fn get(&self, provider: ProviderId, symbol: &str) -> Result<Option<CachedQuote>, PortError>;
    fn save(&self, q: &CachedQuote) -> Result<(), PortError>;
    /// When each cached quote of a provider was fetched.
    fn fetched_times(&self, provider: ProviderId) -> Result<Vec<SystemTime>, PortError>;
}

/// Every call made to a provider, for the API budget.
pub trait BudgetLedger: Send + Sync {
    fn record(&self, provider: ProviderId, feature: &str, at: SystemTime) -> Result<(), PortError>;
    /// Times of the calls made since `since`, oldest first.
    fn calls_since(&self, provider: ProviderId, since: SystemTime) -> Result<Vec<SystemTime>, PortError>;
    /// Calls made since `since`, counted per feature (`prices`, `identify`…).
    fn calls_per_feature_since(&self, provider: ProviderId, since: SystemTime) -> Result<Vec<(String, u32)>, PortError>;
}

/// A price history as fetched, with when.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CachedHistory {
    pub provider: ProviderId,
    pub symbol: String,
    pub interval: Interval,
    /// Oldest first.
    pub bars: Vec<Bar>,
    pub fetched_at: SystemTime,
}

/// The cache of price histories. Past bars never change: a history is fetched again only to
/// add the latest bars.
pub trait HistoryCache: Send + Sync {
    fn get(&self, provider: ProviderId, symbol: &str, interval: Interval) -> Result<Option<CachedHistory>, PortError>;
    fn save(&self, h: &CachedHistory) -> Result<(), PortError>;
    /// When each cached history of a provider was fetched, per interval.
    fn fetched_times(&self, provider: ProviderId) -> Result<Vec<(Interval, SystemTime)>, PortError>;
}

/// My own strategies (the library's are in `services::strategy_library`).
pub trait StrategyRepository: Send + Sync {
    fn list(&self) -> Result<Vec<Strategy>, PortError>;
    /// Inserts (no id) or updates (an `own:` id); returns the id.
    fn save(&self, strategy: &Strategy) -> Result<StrategyId, PortError>;
    fn delete(&self, id: &StrategyId) -> Result<(), PortError>;
}

/// An email to send.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Email {
    pub subject: String,
    pub body: String,
}

/// Sends alert emails.
pub trait Notifier: Send + Sync {
    /// `password`: the SMTP password from the secret store (None: no login).
    fn send(&self, settings: &EmailSettings, password: Option<&str>, email: &Email) -> Result<(), PortError>;
}

/// One alert check that found something, and what happened to the email.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlertEvent {
    pub at: SystemTime,
    pub subject: String,
    pub body: String,
    /// None: sent. Some: why not (SMTP error, quiet hours…).
    pub error: Option<String>,
}

/// The alert rules and the alerts sent.
pub trait AlertRepository: Send + Sync {
    fn list(&self) -> Result<Vec<AlertRule>, PortError>;
    fn save(&self, rule: &AlertRule) -> Result<i64, PortError>;
    fn delete(&self, id: i64) -> Result<(), PortError>;
    fn mark_sent(&self, ids: &[i64], at: SystemTime) -> Result<(), PortError>;
    fn record(&self, event: &AlertEvent) -> Result<(), PortError>;
    /// Latest first.
    fn recent(&self, limit: usize) -> Result<Vec<AlertEvent>, PortError>;
}

/// An instrument the opportunity explorer watches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchItem {
    /// LSE ticker (e.g. ULVR).
    pub ticker: String,
    pub name: String,
}

/// The opportunity explorer's watchlist.
pub trait WatchlistRepository: Send + Sync {
    fn list(&self) -> Result<Vec<WatchItem>, PortError>;
    /// Adds or renames.
    fn add(&self, item: &WatchItem) -> Result<(), PortError>;
    fn remove(&self, ticker: &str) -> Result<(), PortError>;
}

/// The trackers that can be bought: bundled with the app, plus the ones I add. No API calls.
pub trait TrackerCatalog: Send + Sync {
    /// Bundled first, then mine; mine replace a bundled one with the same ticker.
    fn list(&self) -> Result<Vec<crate::entities::Tracker>, PortError>;
    /// Adds (or replaces) one of mine, keyed by ticker, else by name.
    fn add(&self, tracker: &crate::entities::Tracker) -> Result<(), PortError>;
    /// Removes one of mine (bundled ones stay).
    fn remove(&self, key: &str) -> Result<(), PortError>;
}
