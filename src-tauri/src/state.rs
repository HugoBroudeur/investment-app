//! Composition root: the only place that knows which adapter implements which port.

use std::sync::Arc;

use invest_application::commands::{ClearApiKey, DeleteHolding, ImportHoldings, SaveHolding, SetApiKey, UpdateSettings};
use invest_application::market_data::{ApiQueue, GetApiBudget, GetApiStatus, IdentifyTickers, TestApiKey, FetchHistory, ProviderRegistry, RefreshPrices};
use invest_application::queries::{GetPortfolio, GetSettings};
use invest_application::backtests::Backtests;
use invest_application::notifications::{DipSource, Notifications};
use invest_application::opportunities::Opportunities;
use invest_application::trackers::Trackers;
use invest_application::strategies::Strategies;
use invest_core::ports::{ApiLog, HistoryCache, BudgetLedger, Clock, DownloadsFolder, MarketDataProvider, PortError, QuoteCache, PortfolioRepository, SecretStore, SettingsRepository, TickerInfoRepository};
use invest_core::value_objects::ProviderId;
use invest_infrastructure::clock::SystemClock;
use invest_infrastructure::downloads::LocalDownloadsFolder;
use invest_infrastructure::email::SmtpNotifier;
use invest_infrastructure::logging::FileApiLog;
use invest_infrastructure::paths::data_dir;
use invest_infrastructure::persistence::{Database, SqliteBudgetLedger, SqliteAlertRepository, SqliteHistoryCache, SqliteWatchlistRepository, SqlitePortfolioRepository, SqliteStrategyRepository, SqliteTrackerCatalog, SqliteQuoteCache, SqliteTickerInfoRepository};
use invest_infrastructure::providers::{AlphaVantage, Eodhd, Fmp};
use invest_infrastructure::secrets::KeyringSecretStore;
use invest_infrastructure::settings::JsonSettingsRepository;

use crate::apilog::EmittingApiLog;

pub struct AppState {
    pub get_portfolio: GetPortfolio,
    pub save_holding: SaveHolding,
    pub delete_holding: DeleteHolding,
    pub import_holdings: ImportHoldings,
    pub get_settings: GetSettings,
    pub update_settings: UpdateSettings,
    pub set_api_key: SetApiKey,
    pub clear_api_key: ClearApiKey,
    pub identify_tickers: IdentifyTickers,
    pub refresh_prices: RefreshPrices,
    pub get_api_budget: GetApiBudget,
    pub get_api_status: GetApiStatus,
    pub test_api_key: TestApiKey,
    pub fetch_history: Arc<FetchHistory>,
    pub strategies: Arc<Strategies>,
    pub backtests: Backtests,
    pub notifications: Notifications,
    pub opportunities: Arc<Opportunities>,
    pub trackers: Trackers,
    /// Told the app handle at startup, to send each new entry to the window.
    pub api_log: Arc<EmittingApiLog>,
    /// For the downloads watch (`watcher.rs`).
    pub downloads: Arc<dyn DownloadsFolder>,
    pub clock: Arc<dyn Clock>,
}

impl AppState {
    pub fn build() -> Result<Self, PortError> {
        let dir = data_dir();
        let db = Database::open(&dir.join("investment.db"))?;
        let portfolio: Arc<dyn PortfolioRepository> = Arc::new(SqlitePortfolioRepository::new(db.clone()));
        let ticker_info: Arc<dyn TickerInfoRepository> = Arc::new(SqliteTickerInfoRepository::new(db.clone()));
        let quotes: Arc<dyn QuoteCache> = Arc::new(SqliteQuoteCache::new(db.clone()));
        let history: Arc<dyn HistoryCache> = Arc::new(SqliteHistoryCache::new(db.clone()));
        let strategy_repo = Arc::new(SqliteStrategyRepository::new(db.clone()));
        let alerts_db = db.clone();
        let watch_db = db.clone();
        let tracker_db = db.clone();
        let ledger: Arc<dyn BudgetLedger> = Arc::new(SqliteBudgetLedger::new(db));
        let settings: Arc<dyn SettingsRepository> = Arc::new(JsonSettingsRepository::new(dir.join("settings.json")));
        let secrets: Arc<dyn SecretStore> = Arc::new(KeyringSecretStore);
        let clock: Arc<dyn Clock> = Arc::new(SystemClock);
        // the providers with an adapter
        let alpha_vantage: Arc<dyn MarketDataProvider> = Arc::new(AlphaVantage::new(secrets.clone()));
        let eodhd: Arc<dyn MarketDataProvider> = Arc::new(Eodhd::new(secrets.clone()));
        let fmp: Arc<dyn MarketDataProvider> = Arc::new(Fmp::new(secrets.clone()));
        // every one with a key is used, in `MarketRequest::provider_order` for each request
        let providers = ProviderRegistry::new(vec![alpha_vantage, eodhd, fmp]);
        let api_log = Arc::new(EmittingApiLog::new(Arc::new(FileApiLog::new(dir.join("logs").join("api.log")))));
        // every provider call goes through this one queue (spacing, per-minute and daily budget, log)
        let queue = Arc::new(ApiQueue::new(ledger.clone(), clock.clone(), api_log.clone() as Arc<dyn ApiLog>));

        let strategies = Arc::new(Strategies::new(strategy_repo, settings.clone(), portfolio.clone()));
        let fetch_history = Arc::new(FetchHistory::new(history.clone(), settings.clone(), ledger.clone(), providers.clone(), queue.clone(), clock.clone()));
        let watchlist = Arc::new(SqliteWatchlistRepository::new(watch_db));
        let opportunities = Arc::new(Opportunities::new(watchlist.clone(), fetch_history.clone(), portfolio.clone()));
        let trackers = Trackers::new(Arc::new(SqliteTrackerCatalog::new(tracker_db)), fetch_history.clone(), portfolio.clone(), watchlist);
        Ok(Self {
            get_portfolio: GetPortfolio::new(portfolio.clone()).with_coverage(ticker_info.clone(), settings.clone()),
            save_holding: SaveHolding::new(portfolio.clone(), clock.clone()),
            delete_holding: DeleteHolding::new(portfolio.clone()),
            import_holdings: ImportHoldings::new(portfolio.clone(), ticker_info.clone(), clock.clone()),
            get_settings: GetSettings::new(settings.clone(), secrets.clone(), dir.display().to_string(), ProviderId::ALL.to_vec()),
            update_settings: UpdateSettings::new(settings.clone()),
            identify_tickers: IdentifyTickers::new(portfolio.clone(), ticker_info.clone(), settings.clone(), ledger.clone(), providers.clone(), queue.clone(), clock.clone()),
            refresh_prices: RefreshPrices::new(portfolio.clone(), ticker_info.clone(), quotes.clone(), settings.clone(), ledger.clone(), providers.clone(), queue.clone(), clock.clone()),
            get_api_budget: GetApiBudget::new(settings.clone(), ledger.clone(), providers.clone(), clock.clone()),
            test_api_key: TestApiKey::new(settings.clone(), providers.clone(), queue.clone()),
            notifications: Notifications::new(settings.clone(), secrets.clone(), Arc::new(SqliteAlertRepository::new(alerts_db)), Arc::new(SmtpNotifier), portfolio.clone(), strategies.clone(), Some(opportunities.clone() as Arc<dyn DipSource>), clock.clone()),
            opportunities,
            trackers,
            strategies: strategies.clone(),
            backtests: Backtests::new(strategies, fetch_history.clone(), portfolio.clone()),
            fetch_history,
            get_api_status: GetApiStatus::new(settings, ledger, ticker_info, quotes, history, providers, queue, clock.clone()),
            api_log,
            set_api_key: SetApiKey::new(secrets.clone()),
            clear_api_key: ClearApiKey::new(secrets),
            downloads: Arc::new(LocalDownloadsFolder::user()),
            clock,
        })
    }
}
