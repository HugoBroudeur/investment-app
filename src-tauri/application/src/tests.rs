//! Use cases against in-memory fakes of the ports.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use chrono::NaiveDate;
use invest_core::entities::{AppSettings, Holding, HoldingId, PriceSource};
use invest_core::ports::{
    ApiLog, ApiLogEntry, ApiLogKind, Bar, BudgetLedger, CachedHistory, HistoryCache, Interval, CachedQuote, Clock, Listing, MarketDataProvider, MarketRequest, PortError, PortfolioRepository, ProviderError, Quote, QuoteCache, Secret, SecretSource, SecretStore,
    SettingsRepository, TickerCacheSummary, TickerInfo, TickerInfoRepository,
};
use invest_core::value_objects::{ApiCost, AssetClass, Currency, InstrumentKind, ProviderId};
use std::time::SystemTime;

use crate::market_data::{FetchHistory, HistoryStep, ApiQueue, GetApiBudget, GetApiStatus, KeyTestStep, TestApiKey, IdentifyStep, IdentifyTickers, ProviderRegistry, RefreshPrices, RefreshStep};

use crate::commands::{ImportHoldings, SaveHolding, SetApiKey, UpdateSettings};
use crate::dto::{HoldingInput, ImportInput, PortfolioSort, PortfolioSortKey, ProviderLimitsInput, SettingsInput};
use crate::queries::{GetPortfolio, GetSettings};

#[derive(Default)]
struct MemRepo(Mutex<(i64, Vec<Holding>)>);

impl PortfolioRepository for MemRepo {
    fn list(&self) -> Result<Vec<Holding>, PortError> {
        Ok(self.0.lock().unwrap().1.clone())
    }
    fn get(&self, id: HoldingId) -> Result<Option<Holding>, PortError> {
        Ok(self.0.lock().unwrap().1.iter().find(|h| h.id == Some(id)).cloned())
    }
    fn save(&self, h: &Holding) -> Result<HoldingId, PortError> {
        let mut g = self.0.lock().unwrap();
        let id = match h.id {
            Some(id) => id,
            None => {
                g.0 += 1;
                HoldingId(g.0)
            }
        };
        g.1.retain(|x| x.id != Some(id));
        g.1.push(Holding { id: Some(id), ..h.clone() });
        Ok(id)
    }
    fn delete(&self, id: HoldingId) -> Result<(), PortError> {
        self.0.lock().unwrap().1.retain(|x| x.id != Some(id));
        Ok(())
    }
    fn replace_all(&self, hs: &[Holding]) -> Result<(), PortError> {
        self.0.lock().unwrap().1.clear();
        for h in hs {
            self.save(h)?;
        }
        Ok(())
    }
}

struct FixedClock;
impl Clock for FixedClock {
    fn today(&self) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 11, 29).unwrap()
    }
    fn now(&self) -> std::time::SystemTime {
        std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_795_000_000)
    }
}

#[derive(Default)]
struct MemSettings(Mutex<AppSettings>);
impl SettingsRepository for MemSettings {
    fn load(&self) -> Result<AppSettings, PortError> {
        Ok(self.0.lock().unwrap().clone())
    }
    fn save(&self, s: &AppSettings) -> Result<(), PortError> {
        *self.0.lock().unwrap() = s.clone();
        Ok(())
    }
}

#[derive(Default)]
struct MemSecrets(Mutex<HashMap<String, String>>);
impl SecretStore for MemSecrets {
    fn get(&self, name: &str) -> Result<Option<Secret>, PortError> {
        Ok(self.0.lock().unwrap().get(name).map(|v| Secret { value: v.clone(), source: SecretSource::Keychain }))
    }
    fn set(&self, name: &str, value: &str) -> Result<(), PortError> {
        self.0.lock().unwrap().insert(name.into(), value.into());
        Ok(())
    }
    fn delete(&self, name: &str) -> Result<(), PortError> {
        self.0.lock().unwrap().remove(name);
        Ok(())
    }
}

fn input(name: &str, units: &str, price: Option<&str>, cur: &str, cost: Option<&str>) -> HoldingInput {
    HoldingInput {
        name: name.into(),
        kind: "fund".into(),
        asset_class: "uk_equity".into(),
        units: units.into(),
        price: price.map(Into::into),
        price_currency: cur.into(),
        book_cost: cost.map(Into::into),
        ..Default::default()
    }
}

#[test]
fn save_then_view_sorted_portfolio() {
    let repo: Arc<dyn PortfolioRepository> = Arc::new(MemRepo::default());
    let save = SaveHolding::new(repo.clone(), Arc::new(FixedClock));
    save.execute(input("Big", "100", Some("300"), "GBX", Some("250"))).unwrap();
    save.execute(input("Small", "10", Some("1.5"), "GBP", None)).unwrap();
    save.execute(input("No price", "10", None, "GBP", None)).unwrap();
    assert!(save.execute(input("", "1", None, "GBP", None)).is_err());
    assert!(save.execute(input("Bad", "x", None, "GBP", None)).is_err());

    let p = GetPortfolio::new(repo.clone()).execute(PortfolioSort { key: PortfolioSortKey::Value, desc: true }).unwrap();
    let names: Vec<_> = p.rows.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, ["Big", "Small", "No price"]);
    assert_eq!(p.total_value, "315.00");
    assert_eq!(p.rows[0].gain.as_deref(), Some("50.00"));
    assert_eq!(p.rows[0].price_date.as_deref(), Some("2026-11-29"));
    assert_eq!(p.rows[2].unvalued_reason.as_deref(), Some("no price"));
    assert_eq!(p.unvalued, 1);

    // ascending: the unvalued one still last
    let p = GetPortfolio::new(repo).execute(PortfolioSort { key: PortfolioSortKey::Value, desc: false }).unwrap();
    assert_eq!(p.rows.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["Small", "Big", "No price"]);
}

#[test]
fn import_preview_then_apply() {
    let repo: Arc<dyn PortfolioRepository> = Arc::new(MemRepo::default());
    SaveHolding::new(repo.clone(), Arc::new(FixedClock)).execute(input("Old Fund", "5", Some("1"), "GBP", None)).unwrap();
    let imp = ImportHoldings::new(repo.clone(), Arc::new(MemInfo::default()), Arc::new(FixedClock));
    let text = "Fund,Units,Price\nFund A,10,2\nBroken,abc,1\n".to_string();
    let pv = imp.preview(ImportInput { text: text.clone(), mapping: None, remove_missing: false }).unwrap();
    assert_eq!((pv.added, pv.updated), (1, 0));
    assert_eq!(pv.missing, ["Old Fund"]);
    assert_eq!(pv.rows[1].action, "skip");

    let r = imp.apply(ImportInput { text: text.clone(), mapping: None, remove_missing: false }).unwrap();
    assert_eq!((r.added, r.kept), (1, 1));
    assert_eq!(repo.list().unwrap().len(), 2);
    let r = imp.apply(ImportInput { text, mapping: None, remove_missing: true }).unwrap();
    assert_eq!((r.updated, r.removed), (1, 1));
    assert_eq!(repo.list().unwrap().len(), 1);
}

#[test]
fn settings_and_keys() {
    let settings: Arc<dyn SettingsRepository> = Arc::new(MemSettings::default());
    let secrets: Arc<dyn SecretStore> = Arc::new(MemSecrets::default());
    let get = GetSettings::new(settings.clone(), secrets.clone(), "/data".into(), vec![ProviderId::AlphaVantage]);
    let s = get.execute().unwrap();
    assert_eq!(s.providers[0].key, "none");
    assert_eq!(s.providers[0].first_for, ["weekly and monthly histories"]);
    assert_eq!(s.providers[1].first_for, ["latest prices", "daily closes"], "EODHD");
    assert_eq!(s.providers[0].calls_per_day, 25);
    assert!(s.providers[0].implemented && !s.providers[1].implemented);

    SetApiKey::new(secrets.clone()).execute("alpha_vantage", "  ABC123 ").unwrap();
    assert!(SetApiKey::new(secrets.clone()).execute("alpha_vantage", "has space").is_err());
    assert_eq!(secrets.get("alpha_vantage_api_key").unwrap().unwrap().value, "ABC123");

    UpdateSettings::new(settings.clone())
        .execute(SettingsInput {
            limits: vec![ProviderLimitsInput { provider: "alpha_vantage".into(), calls_per_day: 75, calls_per_minute: Some(0) }],
        })
        .unwrap();
    let s = get.execute().unwrap();
    assert_eq!(s.providers[0].key, "keychain");
    assert_eq!((s.providers[0].calls_per_day, s.providers[0].calls_per_minute), (75, None));
}

#[derive(Default)]
struct MemInfo(Mutex<Vec<TickerInfo>>);
impl TickerInfoRepository for MemInfo {
    fn get(&self, p: ProviderId, t: &str) -> Result<Option<TickerInfo>, PortError> {
        Ok(self.0.lock().unwrap().iter().find(|i| i.provider == p && i.ticker == t).cloned())
    }
    fn find_listing(&self, t: &str) -> Result<Option<Listing>, PortError> {
        Ok(self.0.lock().unwrap().iter().find(|i| i.ticker == t).and_then(|i| i.listing.clone()))
    }
    fn save(&self, i: &TickerInfo) -> Result<(), PortError> {
        let mut g = self.0.lock().unwrap();
        g.retain(|x| !(x.provider == i.provider && x.ticker == i.ticker));
        g.push(i.clone());
        Ok(())
    }
    fn summary(&self, p: ProviderId) -> Result<TickerCacheSummary, PortError> {
        let g = self.0.lock().unwrap();
        let of = |found: bool| g.iter().filter(|i| i.provider == p && i.listing.is_some() == found).count() as u32;
        Ok(TickerCacheSummary { found: of(true), not_listed: of(false) })
    }
}

#[derive(Default)]
struct MemLedger(Mutex<Vec<(ProviderId, String, SystemTime)>>);
impl BudgetLedger for MemLedger {
    fn record(&self, p: ProviderId, feature: &str, at: SystemTime) -> Result<(), PortError> {
        self.0.lock().unwrap().push((p, feature.into(), at));
        Ok(())
    }
    fn calls_since(&self, p: ProviderId, since: SystemTime) -> Result<Vec<SystemTime>, PortError> {
        Ok(self.0.lock().unwrap().iter().filter(|(q, _, t)| *q == p && *t >= since).map(|(_, _, t)| *t).collect())
    }
    fn calls_per_feature_since(&self, p: ProviderId, since: SystemTime) -> Result<Vec<(String, u32)>, PortError> {
        let mut out: Vec<(String, u32)> = Vec::new();
        for (_, f, _) in self.0.lock().unwrap().iter().filter(|(q, _, t)| *q == p && *t >= since) {
            match out.iter_mut().find(|(g, _)| g == f) {
                Some((_, n)) => *n += 1,
                None => out.push((f.clone(), 1)),
            }
        }
        Ok(out)
    }
}

#[derive(Default)]
struct MemLog(Mutex<Vec<ApiLogEntry>>);
impl ApiLog for MemLog {
    fn write(&self, e: ApiLogEntry) {
        self.0.lock().unwrap().push(e);
    }
    fn recent(&self) -> Vec<ApiLogEntry> {
        self.0.lock().unwrap().clone()
    }
    fn location(&self) -> String {
        "/data/logs/api.log".into()
    }
}

/// A clock tests move by hand.
struct TestClock(Mutex<SystemTime>);
impl Clock for TestClock {
    fn today(&self) -> NaiveDate {
        FixedClock.today()
    }
    fn now(&self) -> SystemTime {
        *self.0.lock().unwrap()
    }
}
impl TestClock {
    fn advance(&self, secs: u64) {
        *self.0.lock().unwrap() += std::time::Duration::from_secs(secs);
    }
}

/// Knows VUSA, not XEUM; FAIL fails; LIMIT answers like the daily limit; BUSY answers "too
/// fast" the first time.
#[derive(Default)]
struct FakeProvider(Mutex<Vec<String>>);
impl MarketDataProvider for FakeProvider {
    fn id(&self) -> ProviderId {
        ProviderId::AlphaVantage
    }
    fn cost(&self, _: MarketRequest) -> ApiCost {
        ApiCost::ONE_CALL
    }
    fn find_lse_listing(&self, t: &str) -> Result<Option<Listing>, ProviderError> {
        self.0.lock().unwrap().push(t.to_string());
        match t {
            "VUSA" => Ok(Some(Listing {
                ticker: "VUSA".into(),
                symbol: "VUSA.LON".into(),
                name: "Vanguard S&P 500 UCITS ETF".into(),
                kind: Some(InstrumentKind::Etf),
                provider_type: "ETF".into(),
                region: "United Kingdom".into(),
                currency: None,
            })),
            "FAIL" => Err(ProviderError::BadResponse("garbled".into())),
            "LIMIT" => Err(ProviderError::RateLimited("25 requests per day".into())),
            "BUSY" if self.0.lock().unwrap().iter().filter(|x| *x == "BUSY").count() == 1 => Err(ProviderError::Busy("1 request per second".into())),
            _ => Ok(None),
        }
    }
    /// VUSA.LON: 9100 (pence); OLD.LON: no quote.
    fn latest_quote(&self, symbol: &str) -> Result<Option<Quote>, ProviderError> {
        self.0.lock().unwrap().push(format!("quote {symbol}"));
        Ok((symbol == "VUSA.LON").then(|| Quote { symbol: symbol.into(), price: rust_decimal::dec!(9100), as_of: NaiveDate::from_ymd_opt(2026, 11, 27).unwrap(), previous_close: Some(rust_decimal::dec!(9000)) }))
    }
    fn test_key(&self) -> Result<String, ProviderError> {
        self.0.lock().unwrap().push("test".into());
        Ok("IBM at 248".into())
    }
    fn lse_symbol(&self, t: &str) -> String {
        format!("{t}.LON")
    }
    /// VUSA.LON: 13 monthly bars from 100 up 1 a month; others: none.
    fn history(&self, symbol: &str, _: Interval) -> Result<Vec<Bar>, ProviderError> {
        self.0.lock().unwrap().push(format!("history {symbol}"));
        if symbol != "VUSA.LON" {
            return Ok(vec![]);
        }
        Ok((0..13).map(|m| {
            let p = rust_decimal::Decimal::from(100 + m);
            Bar { date: NaiveDate::from_ymd_opt(2025 + (m as i32 + 10) / 12, ((m + 10) % 12 + 1) as u32, 28).unwrap(), close: p, adjusted_close: p }
        }).rev().collect())
    }
}

#[derive(Default)]
struct MemHistory(Mutex<Vec<CachedHistory>>);
impl HistoryCache for MemHistory {
    fn get(&self, p: ProviderId, s: &str, i: Interval) -> Result<Option<CachedHistory>, PortError> {
        Ok(self.0.lock().unwrap().iter().find(|h| h.provider == p && h.symbol == s && h.interval == i).cloned())
    }
    fn save(&self, h: &CachedHistory) -> Result<(), PortError> {
        let mut g = self.0.lock().unwrap();
        g.retain(|x| !(x.provider == h.provider && x.symbol == h.symbol && x.interval == h.interval));
        g.push(h.clone());
        Ok(())
    }
    fn fetched_times(&self, p: ProviderId) -> Result<Vec<(Interval, SystemTime)>, PortError> {
        Ok(self.0.lock().unwrap().iter().filter(|h| h.provider == p).map(|h| (h.interval, h.fetched_at)).collect())
    }
}

#[derive(Default)]
struct MemQuotes(Mutex<HashMap<String, CachedQuote>>);
impl QuoteCache for MemQuotes {
    fn get(&self, _: ProviderId, symbol: &str) -> Result<Option<CachedQuote>, PortError> {
        Ok(self.0.lock().unwrap().get(symbol).cloned())
    }
    fn save(&self, q: &CachedQuote) -> Result<(), PortError> {
        self.0.lock().unwrap().insert(q.quote.symbol.clone(), q.clone());
        Ok(())
    }
    fn fetched_times(&self, _: ProviderId) -> Result<Vec<SystemTime>, PortError> {
        Ok(self.0.lock().unwrap().values().map(|q| q.fetched_at).collect())
    }
}

struct Market {
    repo: Arc<dyn PortfolioRepository>,
    info: Arc<MemInfo>,
    ledger: Arc<MemLedger>,
    provider: Arc<FakeProvider>,
    identify: IdentifyTickers,
    refresh: RefreshPrices,
    budget: GetApiBudget,
    status: GetApiStatus,
    history: Arc<FetchHistory>,
    log: Arc<MemLog>,
    clock: Arc<TestClock>,
}

fn market(tickers: &[&str]) -> Market {
    market_with(tickers, vec![])
}

/// With more providers after the fake Alpha Vantage, in fallback order.
fn market_with(tickers: &[&str], more: Vec<Arc<dyn MarketDataProvider>>) -> Market {
    let repo: Arc<dyn PortfolioRepository> = Arc::new(MemRepo::default());
    let save = SaveHolding::new(repo.clone(), Arc::new(FixedClock));
    for t in tickers {
        save.execute(HoldingInput { name: t.to_string(), ticker: Some(t.to_string()), kind: "other".into(), asset_class: "unclassified".into(), units: "1".into(), price_currency: "GBP".into(), ..Default::default() }).unwrap();
    }
    let info = Arc::new(MemInfo::default());
    let ledger = Arc::new(MemLedger::default());
    let provider = Arc::new(FakeProvider::default());
    let settings: Arc<dyn SettingsRepository> = Arc::new(MemSettings::default());
    let clock = Arc::new(TestClock(Mutex::new(FixedClock.now())));
    let log = Arc::new(MemLog::default());
    let queue = Arc::new(ApiQueue::new(ledger.clone(), clock.clone(), log.clone()));
    let quotes = Arc::new(MemQuotes::default());
    let mut all: Vec<Arc<dyn MarketDataProvider>> = vec![provider.clone()];
    all.extend(more);
    let registry = ProviderRegistry::new(all);
    let identify = IdentifyTickers::new(repo.clone(), info.clone(), settings.clone(), ledger.clone(), registry.clone(), queue.clone(), clock.clone());
    let refresh = RefreshPrices::new(repo.clone(), info.clone(), quotes.clone(), settings.clone(), ledger.clone(), registry.clone(), queue.clone(), clock.clone());
    let budget = GetApiBudget::new(settings.clone(), ledger.clone(), registry.clone(), clock.clone());
    let histories: Arc<dyn HistoryCache> = Arc::new(MemHistory::default());
    let status = GetApiStatus::new(settings.clone(), ledger.clone(), info.clone(), quotes, histories.clone(), ProviderRegistry::new(vec![provider.clone()]), queue.clone(), clock.clone());
    let history = Arc::new(FetchHistory::new(histories, settings, ledger.clone(), registry, queue, clock.clone()));
    Market { repo, info, ledger, provider, identify, refresh, budget, status, history, log, clock }
}

#[test]
fn identify_names_holdings_once_and_counts_the_calls() {
    let m = market(&["VUSA", "XEUM"]);
    let plan = m.identify.plan().unwrap();
    assert_eq!((plan.to_look_up.clone(), plan.calls_needed, plan.calls_left_today), (vec!["VUSA".to_string(), "XEUM".to_string()], 2, 20));

    assert!(matches!(m.identify.step(&[]).unwrap(), IdentifyStep::Looked { ref ticker, holdings_updated: 1, .. } if ticker == "VUSA"));
    // straight after: the queue spaces the calls (Alpha Vantage: 1 a second)
    assert_eq!(m.identify.step(&[]).unwrap(), IdentifyStep::Wait { millis: 1500 });
    m.clock.advance(2);
    assert!(matches!(m.identify.step(&[]).unwrap(), IdentifyStep::Looked { ref ticker, name: None, .. } if ticker == "XEUM"));
    assert_eq!(m.identify.step(&[]).unwrap(), IdentifyStep::Done);
    assert_eq!(m.provider.0.lock().unwrap().len(), 2, "cached: each ticker asked once");

    let h = m.repo.list().unwrap().into_iter().find(|h| h.instrument.ticker.as_deref() == Some("VUSA")).unwrap();
    assert_eq!((h.instrument.name.as_str(), h.instrument.kind, h.instrument.asset_class), ("Vanguard S&P 500 UCITS ETF", InstrumentKind::Etf, AssetClass::UsEquity));
    let b = m.budget.execute().unwrap();
    assert_eq!((b.used_today, b.left_today, b.left_for_lookups), (2, 23, 18));
    assert_eq!(m.identify.plan().unwrap().known, 2);
}

#[test]
fn identify_respects_the_per_minute_and_daily_budget() {
    let m = market(&["A", "B", "C", "D", "E", "F"]);
    for _ in 0..5 {
        assert!(matches!(m.identify.step(&[]).unwrap(), IdentifyStep::Looked { .. }));
        m.clock.advance(2);
    }
    // the 6th call within a minute waits for the first to be a minute old
    assert_eq!(m.identify.step(&[]).unwrap(), IdentifyStep::Wait { millis: 50_000 });
    m.clock.advance(60);
    // a day nearly used up: lookups stop, keeping 5 for prices
    for _ in 0..15 {
        m.ledger.record(ProviderId::AlphaVantage, "prices", m.clock.now() - std::time::Duration::from_secs(3600)).unwrap();
    }
    assert!(matches!(m.identify.step(&[]).unwrap(), IdentifyStep::Stopped { ref reason } if reason.contains("20 of 25")));
}

#[test]
fn identify_failures_skip_or_stop() {
    let m = market(&["FAIL", "LIMIT", "VUSA"]);
    assert!(matches!(m.identify.step(&[]).unwrap(), IdentifyStep::Failed { ref ticker, .. } if ticker == "FAIL"));
    m.clock.advance(2);
    assert!(matches!(m.identify.step(&["FAIL".into()]).unwrap(), IdentifyStep::Stopped { ref reason } if reason.contains("per day")));
    assert_eq!(m.ledger.0.lock().unwrap().len(), 2, "failed calls still count");
    assert!(m.info.get(ProviderId::AlphaVantage, "FAIL").unwrap().is_none(), "a failure isn't cached");
}

#[test]
fn a_too_fast_answer_is_retried_not_fatal() {
    let m = market(&["BUSY"]);
    assert_eq!(m.identify.step(&[]).unwrap(), IdentifyStep::Wait { millis: 2000 });
    assert!(m.info.get(ProviderId::AlphaVantage, "BUSY").unwrap().is_none());
    m.clock.advance(2);
    assert!(matches!(m.identify.step(&[]).unwrap(), IdentifyStep::Looked { ref ticker, .. } if ticker == "BUSY"));
}

#[test]
fn import_names_new_holdings_from_earlier_lookups() {
    let m = market(&["VUSA"]);
    m.identify.step(&[]).unwrap();
    let repo: Arc<dyn PortfolioRepository> = Arc::new(MemRepo::default());
    let imp = ImportHoldings::new(repo.clone(), m.info.clone(), Arc::new(FixedClock));
    let text = "Company,Holding,Avg Cost,Book Cost,Latest Price,Valuation,+ / -,+ / -\nVUSA,10,100p,£10.00,*120p,£12.00,£2.00,20%\n";
    imp.apply(ImportInput { text: text.into(), mapping: None, remove_missing: false }).unwrap();
    assert_eq!(repo.list().unwrap()[0].instrument.name, "Vanguard S&P 500 UCITS ETF");
}

#[test]
fn refresh_prices_the_looked_up_holdings_and_caches_quotes() {
    let m = market(&["VUSA", "XEUM", "OLD"]);
    m.info.save(&TickerInfo { provider: ProviderId::AlphaVantage, ticker: "OLD".into(), fetched_on: FixedClock.today(), listing: Some(Listing {
        ticker: "OLD".into(), symbol: "OLD.LON".into(), name: "Old Fund".into(), kind: None, provider_type: "ETF".into(), region: "United Kingdom".into(), currency: Some(Currency::Gbx),
    }) }).unwrap();
    // VUSA not looked up yet: nothing to refresh for it
    let plan = m.refresh.plan().unwrap();
    assert_eq!((plan.to_refresh.clone(), plan.not_looked_up.clone()), (vec!["OLD".to_string()], vec!["VUSA".to_string(), "XEUM".to_string()]));
    assert_eq!(plan.calls_left_today, 25, "prices may use the whole day");

    // after the lookup (XEUM isn't listed: not covered)
    while !matches!(m.identify.step(&[]).unwrap(), IdentifyStep::Done) { m.clock.advance(2); }
    m.clock.advance(2);
    let plan = m.refresh.plan().unwrap();
    assert_eq!((plan.to_refresh.clone(), plan.not_covered.clone(), plan.calls_needed), (vec!["OLD".to_string(), "VUSA".to_string()], vec!["XEUM".to_string()], 2));

    assert!(matches!(m.refresh.step(&[]).unwrap(), RefreshStep::Failed { ref ticker, .. } if ticker == "OLD"));
    m.clock.advance(2);
    match m.refresh.step(&["OLD".into()]).unwrap() {
        RefreshStep::Priced { ticker, price, currency, change_pct, holdings_updated, .. } => {
            assert_eq!((ticker.as_str(), price.as_deref(), currency.as_deref(), change_pct.as_deref(), holdings_updated), ("VUSA", Some("9100"), Some("GBX"), Some("1.11"), 1));
        }
        s => panic!("{s:?}"),
    }
    let vusa = m.repo.list().unwrap().into_iter().find(|h| h.instrument.ticker.as_deref() == Some("VUSA")).unwrap();
    let q = vusa.price.unwrap();
    assert_eq!((q.price.in_gbp().unwrap().amount(), q.source), (rust_decimal::dec!(91), PriceSource::Provider(ProviderId::AlphaVantage)));
    m.clock.advance(2);
    assert_eq!(m.refresh.step(&["OLD".into()]).unwrap(), RefreshStep::Done);
    // cached: a new run straight after only has OLD to ask again
    let plan = m.refresh.plan().unwrap();
    assert_eq!((plan.to_refresh.clone(), plan.fresh), (vec!["OLD".to_string()], 1));
    assert_eq!(m.provider.0.lock().unwrap().iter().filter(|c| c.starts_with("quote")).count(), 2);
}

#[test]
fn api_status_shows_budget_use_queue_cache_and_log() {
    let m = market(&["VUSA", "XEUM"]);
    m.identify.begin().unwrap();
    while !matches!(m.identify.step(&[]).unwrap(), IdentifyStep::Done) { m.clock.advance(2); }
    m.clock.advance(2);
    m.refresh.begin().unwrap();
    while !matches!(m.refresh.step(&[]).unwrap(), RefreshStep::Done) { m.clock.advance(2); }
    // a second run straight after: VUSA's quote and both lookups come from the cache
    m.identify.begin().unwrap();
    m.refresh.begin().unwrap();

    let st = m.status.execute().unwrap();
    assert_eq!(st.log_path, "/data/logs/api.log");
    let av = &st.providers[0];
    assert!(av.has_key && av.implemented);
    assert!(!st.providers[1].implemented, "FMP has no adapter in this test");
    assert_eq!((av.budget.used_today, av.calls_today.len()), (3, 3));
    let used: Vec<_> = av.features.iter().map(|f| (f.feature.as_str(), f.used_today, f.left_today)).collect();
    assert_eq!(used, [("prices", 1, 22), ("identify", 2, 17)]);
    assert_eq!((av.session.calls, av.session.cache_hits, av.session.hit_rate_pct.as_deref()), (3, 3, Some("50")));
    assert_eq!((av.cache.tickers_found, av.cache.tickers_not_listed, av.cache.quotes, av.cache.quotes_fresh), (1, 1, 1, 1));
    assert_eq!(av.queue.calls_last_minute, 3);
    assert!(av.queue.next_call_at.is_none(), "the last call was 2 s ago: free to go");

    let kinds: Vec<_> = m.log.recent().iter().map(|e| e.kind).collect();
    assert_eq!(kinds, [ApiLogKind::Call, ApiLogKind::Call, ApiLogKind::Call, ApiLogKind::Cache, ApiLogKind::Cache]);
    assert!(st.log[0].message.starts_with("lookup VUSA: VUSA.LON · Vanguard S&P 500 UCITS ETF ("), "{}", st.log[0].message);
    assert!(st.log[1].message.starts_with("lookup XEUM: not listed on the LSE"));
    assert!(st.log[2].message.starts_with("quote VUSA.LON: 9100 on 2026-11-27"));
    assert_eq!(st.log[3].message, "2 tickers already looked up: not asked again");
    assert_eq!(st.log[4].message, "1 quote fetched less than 6 h ago: not asked again");
}

#[test]
fn test_key_is_one_budgeted_logged_call() {
    let m = market(&[]);
    let settings: Arc<dyn SettingsRepository> = Arc::new(MemSettings::default());
    let queue = Arc::new(ApiQueue::new(m.ledger.clone(), m.clock.clone(), m.log.clone()));
    let t = TestApiKey::new(settings, ProviderRegistry::new(vec![m.provider.clone()]), queue);
    match t.step("alpha_vantage").unwrap() {
        KeyTestStep::Done(d) => assert!(d.ok && d.message.contains("IBM at 248"), "{d:?}"),
        s => panic!("{s:?}"),
    }
    assert_eq!(t.step("alpha_vantage").unwrap(), KeyTestStep::Wait(std::time::Duration::from_millis(1500)));
    assert_eq!(m.ledger.0.lock().unwrap()[0].1, "key_test");
    assert_eq!(m.log.recent()[0].feature, "key_test");
    assert!(t.step("fmp").is_err(), "no FMP adapter in this test");
}

#[test]
fn holdings_the_provider_does_not_cover_are_flagged() {
    let m = market(&["VUSA", "XEUM", "NEW"]);
    let settings: Arc<dyn SettingsRepository> = Arc::new(MemSettings::default());
    m.identify.step(&[]).unwrap();
    m.clock.advance(2);
    m.identify.step(&[]).unwrap(); // NEW, then VUSA: XEUM is left not looked up
    let get = GetPortfolio::new(m.repo.clone()).with_coverage(m.info.clone(), settings);
    let p = get.execute(PortfolioSort { key: PortfolioSortKey::Name, desc: false }).unwrap();
    let cov: Vec<_> = p.rows.iter().map(|r| (r.name.as_str(), r.coverage.as_deref())).collect();
    assert_eq!(cov, [("NEW", Some("not_listed")), ("Vanguard S&P 500 UCITS ETF", Some("covered")), ("XEUM", Some("not_looked_up"))]);
    assert!(p.rows[0].coverage_note.as_deref().unwrap().contains("stays the one imported or typed in"));
}

#[test]
fn histories_are_fetched_once_cleaned_and_cached() {
    let m = market(&[]);
    let tickers = vec!["vusa".to_string(), "NONE".to_string()];
    let plan = m.history.plan(&tickers, Interval::Monthly).unwrap();
    assert_eq!((plan.to_fetch.clone(), plan.calls_needed, plan.calls_left_today), (vec!["NONE".to_string(), "VUSA".to_string()], 2, 20));
    m.history.want(&tickers, Interval::Monthly).unwrap();
    assert!(matches!(m.history.step(&[]).unwrap(), HistoryStep::Failed { ref ticker, .. } if ticker == "NONE monthly"));
    m.clock.advance(2);
    match m.history.step(&["NONE monthly".into()]).unwrap() {
        HistoryStep::Fetched { ticker, bars, from, to, .. } => assert_eq!((ticker.as_str(), bars, from.as_deref(), to.as_deref()), ("VUSA", 13, Some("2025-11-28"), Some("2026-11-28"))),
        s => panic!("{s:?}"),
    }
    assert_eq!(m.history.step(&["NONE monthly".into()]).unwrap(), HistoryStep::Done);
    let bars = m.history.bars("VUSA", Interval::Monthly).unwrap().unwrap();
    assert!(bars.windows(2).all(|w| w[0].date < w[1].date), "oldest first");
    // cached: only NONE (no history) would be asked again
    let plan = m.history.plan(&tickers, Interval::Monthly).unwrap();
    assert_eq!((plan.to_fetch.clone(), plan.fresh), (vec!["NONE".to_string()], 1));
    assert_eq!(m.ledger.0.lock().unwrap().iter().filter(|c| c.1 == "history").count(), 2);
}

#[derive(Default)]
struct MemStrategies(Mutex<(i64, Vec<invest_core::entities::Strategy>)>);
impl invest_core::ports::StrategyRepository for MemStrategies {
    fn list(&self) -> Result<Vec<invest_core::entities::Strategy>, PortError> {
        Ok(self.0.lock().unwrap().1.clone())
    }
    fn save(&self, s: &invest_core::entities::Strategy) -> Result<invest_core::entities::StrategyId, PortError> {
        let mut g = self.0.lock().unwrap();
        let id = match &s.id {
            Some(id) => id.clone(),
            None => {
                g.0 += 1;
                invest_core::entities::StrategyId::own(g.0)
            }
        };
        g.1.retain(|x| x.id.as_ref() != Some(&id));
        g.1.push(invest_core::entities::Strategy { id: Some(id.clone()), ..s.clone() });
        Ok(id)
    }
    fn delete(&self, id: &invest_core::entities::StrategyId) -> Result<(), PortError> {
        self.0.lock().unwrap().1.retain(|x| x.id.as_ref() != Some(id));
        Ok(())
    }
}

#[test]
fn strategies_follow_save_delete_and_drift() {
    use crate::strategies::{Strategies, StrategyInput, TargetInput};
    let repo: Arc<dyn PortfolioRepository> = Arc::new(MemRepo::default());
    let save = SaveHolding::new(repo.clone(), Arc::new(FixedClock));
    for (class, gbp) in [("global_equity", "7000"), ("government_bonds", "3000")] {
        save.execute(HoldingInput { name: class.into(), kind: "fund".into(), asset_class: class.into(), units: gbp.into(), price: Some("1".into()), price_currency: "GBP".into(), ..Default::default() }).unwrap();
    }
    let st = Strategies::new(Arc::new(MemStrategies::default()), Arc::new(MemSettings::default()), repo);
    let all = st.list().unwrap();
    assert_eq!(all.len(), 9);
    assert!(all.iter().find(|s| s.id == "lib:seven_twelve").unwrap().followed, "7Twelve by default");
    assert_eq!(st.drift().unwrap().strategy_name, "7Twelve");

    st.follow("lib:sixty_forty").unwrap();
    let d = st.drift().unwrap();
    assert_eq!((d.strategy_name.as_str(), d.max_drift_pct.as_str(), d.needs_rebalancing), ("Classic 60/40", "10.00", true));
    assert_eq!(d.rows[0].trade, "-1000.00");

    let input = |w: &str| StrategyInput {
        id: None,
        name: "Mine".into(),
        targets: vec![TargetInput { asset_class: "global_equity".into(), weight_pct: w.into() }, TargetInput { asset_class: "government_bonds".into(), weight_pct: "30".into() }],
        band_pct: "5".into(),
        ..Default::default()
    };
    assert!(st.save(input("60")).is_err(), "adds up to 90");
    let mine = st.save(input("70")).unwrap();
    assert!(mine.own && mine.id == "own:1");
    st.follow(&mine.id).unwrap();
    assert!(!st.drift().unwrap().needs_rebalancing, "70/30 is what I hold");
    assert!(st.save(StrategyInput { id: Some("lib:ivy".into()), ..input("70") }).is_err());
    assert!(st.delete("lib:ivy").is_err());
    st.delete(&mine.id).unwrap();
    assert_eq!(st.drift().unwrap().strategy_name, "7Twelve", "back to the default");
}

#[test]
fn backtests_need_history_then_run_over_common_months() {
    use crate::backtests::{BacktestInput, Backtests};
    use crate::strategies::{Strategies, StrategyInput, TargetInput};
    let m = market(&[]);
    let st = Arc::new(Strategies::new(Arc::new(MemStrategies::default()), Arc::new(MemSettings::default()), m.repo.clone()));
    let us = st.save(StrategyInput { name: "All US".into(), targets: vec![TargetInput { asset_class: "us_equity".into(), weight_pct: "100".into() }], band_pct: "5".into(), ..Default::default() }).unwrap();
    let bt = Backtests::new(st, m.history.clone(), m.repo.clone());
    let input = BacktestInput { strategies: vec![us.id.clone(), "lib:sixty_forty".into()], include_portfolio: false, from_year: None };
    assert_eq!(bt.tickers(&input).unwrap(), ["ERNS", "IGLT", "VUSA", "VWRL"]);
    // nothing fetched yet: both skipped, saying what's missing
    let r = bt.run(&input).unwrap();
    assert!(r.series.is_empty());
    assert_eq!(r.skipped[0].reason, "no price history yet for VUSA");
    assert_eq!(bt.plan(&input).unwrap().calls_needed, 4);

    m.history.want(&["VUSA".to_string()], Interval::Monthly).unwrap();
    while !matches!(m.history.step(&[]).unwrap(), HistoryStep::Done) { m.clock.advance(2); }
    let r = bt.run(&input).unwrap();
    assert_eq!((r.months.first().map(String::as_str), r.months.len()), (Some("2025-11"), 13));
    let s = &r.series[0];
    assert_eq!(s.name, "All US");
    assert!((s.values.last().unwrap() - 1.12).abs() < 1e-9, "100 → 112");
    assert!(s.cagr_pct > 11.9 && s.cagr_pct < 12.1, "{}", s.cagr_pct);
    assert_eq!((s.max_drawdown_pct, r.risk_free_pct), (0.0, 0.0));
    assert!(r.skipped[0].reason.contains("VWRL") && r.skipped[0].reason.contains("IGLT"));
}

#[derive(Default)]
struct MemAlerts(Mutex<(i64, Vec<invest_core::entities::AlertRule>, Vec<invest_core::ports::AlertEvent>)>);
impl invest_core::ports::AlertRepository for MemAlerts {
    fn list(&self) -> Result<Vec<invest_core::entities::AlertRule>, PortError> {
        Ok(self.0.lock().unwrap().1.clone())
    }
    fn save(&self, r: &invest_core::entities::AlertRule) -> Result<i64, PortError> {
        let mut g = self.0.lock().unwrap();
        let id = r.id.unwrap_or_else(|| { g.0 += 1; g.0 });
        g.1.retain(|x| x.id != Some(id));
        g.1.push(invest_core::entities::AlertRule { id: Some(id), ..r.clone() });
        Ok(id)
    }
    fn delete(&self, id: i64) -> Result<(), PortError> {
        self.0.lock().unwrap().1.retain(|x| x.id != Some(id));
        Ok(())
    }
    fn mark_sent(&self, ids: &[i64], at: SystemTime) -> Result<(), PortError> {
        for r in self.0.lock().unwrap().1.iter_mut().filter(|r| r.id.is_some_and(|i| ids.contains(&i))) {
            r.last_sent = Some(at);
        }
        Ok(())
    }
    fn record(&self, e: &invest_core::ports::AlertEvent) -> Result<(), PortError> {
        self.0.lock().unwrap().2.insert(0, e.clone());
        Ok(())
    }
    fn recent(&self, n: usize) -> Result<Vec<invest_core::ports::AlertEvent>, PortError> {
        Ok(self.0.lock().unwrap().2.iter().take(n).cloned().collect())
    }
}

/// Keeps what it "sends"; fails when the password is "wrong".
#[derive(Default)]
struct FakeMail(Mutex<Vec<invest_core::ports::Email>>);
impl invest_core::ports::Notifier for FakeMail {
    fn send(&self, s: &invest_core::entities::EmailSettings, password: Option<&str>, e: &invest_core::ports::Email) -> Result<(), PortError> {
        if !s.is_set() || password == Some("wrong") {
            return Err(PortError::Email("535 authentication failed".into()));
        }
        self.0.lock().unwrap().push(e.clone());
        Ok(())
    }
}

#[test]
fn alerts_fire_once_respect_quiet_hours_and_say_why() {
    use crate::notifications::{AlertRuleDto, NotificationSettingsDto, Notifications};
    use crate::strategies::Strategies;
    let repo: Arc<dyn PortfolioRepository> = Arc::new(MemRepo::default());
    SaveHolding::new(repo.clone(), Arc::new(FixedClock))
        .execute(HoldingInput { name: "Vanguard S&P 500".into(), ticker: Some("VUSA".into()), kind: "etf".into(), asset_class: "us_equity".into(), units: "10".into(), price: Some("9100".into()), price_currency: "GBX".into(), ..Default::default() })
        .unwrap();
    let settings: Arc<dyn SettingsRepository> = Arc::new(MemSettings::default());
    let secrets: Arc<dyn SecretStore> = Arc::new(MemSecrets::default());
    let mail = Arc::new(FakeMail::default());
    let strategies = Arc::new(Strategies::new(Arc::new(MemStrategies::default()), settings.clone(), repo.clone()));
    let n = Notifications::new(settings, secrets, Arc::new(MemAlerts::default()), mail.clone(), repo, strategies, None, Arc::new(FixedClock));

    let input = NotificationSettingsDto { smtp_host: "smtp.example.org".into(), smtp_port: 587, security: "starttls".into(), from: "me@example.org".into(), to: "me@example.org".into(), enabled: true, every_minutes: 60, quiet_from_hour: Some(22), quiet_to_hour: Some(7), ..Default::default() };
    assert!(n.update(NotificationSettingsDto { smtp_host: String::new(), ..input.clone() }).is_err(), "can't turn on without a server");
    n.update(input).unwrap();
    n.set_password("secret").unwrap();
    assert!(n.get().unwrap().password_set);
    assert!(n.send_test().unwrap().contains("me@example.org"));

    assert_eq!(n.check(12, false).unwrap().message, "No alert rule is on.");
    n.save_rule(AlertRuleDto { kind: "price_above".into(), ticker: Some("vusa".into()), price_gbp: Some("£90".into()), enabled: true, cooldown_hours: 24, ..Default::default() }).unwrap();
    n.save_rule(AlertRuleDto { kind: "rebalance".into(), enabled: true, cooldown_hours: 24, ..Default::default() }).unwrap();
    assert!(n.save_rule(AlertRuleDto { kind: "price_below".into(), ticker: Some("VUSA".into()), price_gbp: Some("abc".into()), enabled: true, ..Default::default() }).is_err());

    // VUSA at 9100p = £91 ≥ £90, and 100% US equity is far from 7Twelve
    let quiet = n.check(23, false).unwrap();
    assert!(!quiet.sent && quiet.message.contains("quiet hours until 7:00"));
    let c = n.check(12, false).unwrap();
    assert!(c.sent && c.fired == 2, "{c:?}");
    let sent = mail.0.lock().unwrap().last().cloned().unwrap();
    assert!(sent.subject.starts_with("2 alerts: VUSA at £91 (at or above £90)"), "{}", sent.subject);
    assert!(sent.body.contains("US equity: 100.00% now, target 16.68%") && sent.body.contains("never places orders"), "{}", sent.body);
    assert_eq!(n.check(13, false).unwrap().message, "Nothing to tell: no rule fired.", "cooldown");
    assert_eq!(n.recent().unwrap().len(), 1);
    assert!(n.rules().unwrap()[0].last_sent.is_some());
}

#[derive(Default)]
struct MemWatch(Mutex<Vec<invest_core::ports::WatchItem>>);
impl invest_core::ports::WatchlistRepository for MemWatch {
    fn list(&self) -> Result<Vec<invest_core::ports::WatchItem>, PortError> {
        Ok(self.0.lock().unwrap().clone())
    }
    fn add(&self, i: &invest_core::ports::WatchItem) -> Result<(), PortError> {
        let mut g = self.0.lock().unwrap();
        g.retain(|x| x.ticker != i.ticker);
        g.push(i.clone());
        Ok(())
    }
    fn remove(&self, t: &str) -> Result<(), PortError> {
        self.0.lock().unwrap().retain(|x| x.ticker != t);
        Ok(())
    }
}

#[test]
fn opportunities_watchlist_plan_and_scan_from_the_cache() {
    use crate::opportunities::Opportunities;
    let m = market(&["VUSA"]);
    let o = Opportunities::new(Arc::new(MemWatch::default()), m.history.clone(), m.repo.clone());
    o.add("ulvr.lon", "Unilever").unwrap();
    assert!(o.add("not a ticker!", "").is_err());
    let items = o.items(true).unwrap();
    assert_eq!(items.iter().map(|i| (i.ticker.as_str(), i.watched, i.held)).collect::<Vec<_>>(), vec![("ULVR", true, false), ("VUSA", false, true)]);
    assert!(!o.suggestions().unwrap().iter().any(|s| s.ticker == "ULVR"));
    assert_eq!(o.plan(true).unwrap().calls_needed, 2);
    assert_eq!(o.plan(false).unwrap().calls_needed, 1);

    let s = o.scan(true).unwrap();
    assert_eq!((s.missing.len(), s.rows.len()), (2, 0), "nothing fetched yet: costs nothing");
    m.history.want(&o.tickers(true).unwrap(), Interval::Weekly).unwrap();
    let mut skip = vec![];
    loop {
        match m.history.step(&skip).unwrap() {
            HistoryStep::Done | HistoryStep::Stopped { .. } => break,
            HistoryStep::Wait { .. } => m.clock.advance(2),
            HistoryStep::Failed { ticker, .. } => skip.push(ticker),
            HistoryStep::Fetched { .. } => {}
        }
    }
    // the fake has 13 bars of VUSA (two years needed) and none of ULVR
    let s = o.scan(true).unwrap();
    assert_eq!((s.missing, s.too_short), (vec!["ULVR".to_string()], vec!["VUSA".to_string()]));
    assert!(crate::notifications::DipSource::dips(&o).unwrap().is_empty());
}

#[test]
fn quick_email_setup_fills_everything_from_one_address() {
    use crate::notifications::Notifications;
    use crate::strategies::Strategies;
    let repo: Arc<dyn PortfolioRepository> = Arc::new(MemRepo::default());
    let settings: Arc<dyn SettingsRepository> = Arc::new(MemSettings::default());
    let secrets: Arc<dyn SecretStore> = Arc::new(MemSecrets::default());
    let mail = Arc::new(FakeMail::default());
    let strategies = Arc::new(Strategies::new(Arc::new(MemStrategies::default()), settings.clone(), repo.clone()));
    let n = Notifications::new(settings, secrets.clone(), Arc::new(MemAlerts::default()), mail.clone(), repo, strategies, None, Arc::new(FixedClock));

    assert!(n.presets().iter().any(|p| p.id == "gmail" && p.password_page.contains("apppasswords")));
    assert!(n.quick_setup("not an address", "gmail", "x").is_err());
    assert!(n.quick_setup("me@gmail.com", "nope", "x").is_err());
    assert!(n.quick_setup("me@gmail.com", "gmail", "").is_err(), "no password saved yet");

    // a refused login: settings kept, the provider's hint given, nothing sent
    let r = n.quick_setup("me@gmail.com", "gmail", "wrong").unwrap();
    assert!(!r.sent && r.message.contains("app password"), "{}", r.message);
    assert_eq!((r.settings.smtp_host.as_str(), r.settings.smtp_port, r.settings.security.as_str()), ("smtp.gmail.com", 587, "starttls"));

    // Google shows the app password in groups of four: the spaces go
    let r = n.quick_setup(" me@gmail.com ", "gmail", "abcd efgh ijkl mnop").unwrap();
    assert!(r.sent, "{}", r.message);
    assert_eq!(secrets.get(invest_core::entities::SMTP_PASSWORD_SECRET).unwrap().unwrap().value, "abcdefghijklmnop");
    assert_eq!((r.settings.username.as_str(), r.settings.from.as_str(), r.settings.to.as_str()), ("me@gmail.com", "me@gmail.com", "me@gmail.com"));
    assert!(!r.settings.enabled, "the schedule is left alone");
    // again with the saved password
    assert!(n.quick_setup("me@gmail.com", "gmail", "").unwrap().sent);
    assert_eq!(mail.0.lock().unwrap().len(), 2);
}

#[derive(Default)]
struct MemCatalog(Mutex<Vec<invest_core::entities::Tracker>>);
impl invest_core::ports::TrackerCatalog for MemCatalog {
    fn list(&self) -> Result<Vec<invest_core::entities::Tracker>, PortError> {
        Ok(self.0.lock().unwrap().clone())
    }
    fn add(&self, t: &invest_core::entities::Tracker) -> Result<(), PortError> {
        let mut l = self.0.lock().unwrap();
        l.retain(|x| x.ticker != t.ticker || x.name != t.name);
        l.push(t.clone());
        Ok(())
    }
    fn remove(&self, key: &str) -> Result<(), PortError> {
        self.0.lock().unwrap().retain(|x| !(x.custom && x.ticker.as_deref().unwrap_or(&x.name) == key));
        Ok(())
    }
}

#[test]
fn trackers_catalogue_costs_nothing_and_only_my_trackers_get_history() {
    use crate::trackers::{TrackerDto, Trackers};
    use invest_core::entities::{Income, Tracker};
    use invest_core::value_objects::{AssetClass, InstrumentKind};
    let m = market(&["VUSA"]); // a holding of kind "other": a tracker because the catalogue has it
    let save = SaveHolding::new(m.repo.clone(), Arc::new(FixedClock));
    save.execute(HoldingInput { name: "Unilever".into(), ticker: Some("ULVR".into()), kind: "stock".into(), asset_class: "uk_equity".into(), units: "5".into(), price_currency: "GBP".into(), ..Default::default() }).unwrap();
    save.execute(HoldingInput { name: "Vanguard LifeStrategy 60% Equity Fund Acc".into(), kind: "fund".into(), asset_class: "multi_asset".into(), units: "3".into(), price: Some("250".into()), price_currency: "GBP".into(), ..Default::default() }).unwrap();
    let catalog = Arc::new(MemCatalog::default());
    let entry = |ticker: Option<&str>, name: &str, kind| Tracker {
        ticker: ticker.map(str::to_string),
        name: name.into(),
        issuer: "Vanguard".into(),
        index: "an index".into(),
        asset_class: AssetClass::UsEquity,
        kind,
        income: Income::Distributing,
        ocf_pct: Some(0.07),
        custom: false,
    };
    catalog.0.lock().unwrap().extend([entry(Some("VUSA"), "Vanguard S&P 500", InstrumentKind::Etf), entry(Some("VWRL"), "Vanguard FTSE All-World", InstrumentKind::Etf), entry(None, "Vanguard LifeStrategy 60% Equity Fund Acc", InstrumentKind::Fund)]);
    let watch = Arc::new(MemWatch::default());
    let t = Trackers::new(catalog.clone(), m.history.clone(), m.repo.clone(), watch);

    let calls = m.ledger.0.lock().unwrap().len();
    let c = t.catalog().unwrap();
    assert_eq!(c.iter().map(|x| (x.name.as_str(), x.held)).collect::<Vec<_>>(), vec![("Vanguard S&P 500", true), ("Vanguard FTSE All-World", false), ("Vanguard LifeStrategy 60% Equity Fund Acc", true)]);
    assert_eq!(m.ledger.0.lock().unwrap().len(), calls, "the catalogue makes no API call");

    // the stock isn't a tracker; the fund has no ticker, so no market data
    assert_eq!(t.tickers().unwrap(), vec!["VUSA".to_string()]);
    assert_eq!(t.plan(Interval::Weekly).unwrap().calls_needed, 1);
    let mine = t.mine().unwrap();
    assert_eq!(mine.iter().map(|x| (x.name.as_str(), x.status.as_str())).collect::<Vec<_>>(), vec![("Vanguard LifeStrategy 60% Equity Fund Acc", "no_ticker"), ("VUSA", "missing")]);

    m.history.want(&t.tickers().unwrap(), Interval::Weekly).unwrap();
    loop {
        match m.history.step(&[]).unwrap() {
            HistoryStep::Done | HistoryStep::Stopped { .. } | HistoryStep::Failed { .. } => break,
            HistoryStep::Wait { .. } => m.clock.advance(2),
            HistoryStep::Fetched { .. } => {}
        }
    }
    let vusa = t.mine().unwrap().into_iter().find(|x| x.ticker.as_deref() == Some("VUSA")).unwrap();
    assert_eq!(vusa.status, "ok");
    assert_eq!((vusa.index.as_deref(), vusa.ocf_pct), (Some("an index"), Some(0.07)));
    assert!(vusa.performance.is_some() && vusa.history.len() > 10);

    // adding one the catalogue lacks
    assert!(t.add(TrackerDto { ticker: None, name: "x".into(), kind: "etf".into(), asset_class: "us_equity".into(), income: "acc".into(), ..Default::default() }).is_err(), "an ETF needs a ticker");
    t.add(TrackerDto { ticker: Some("xdew.l".into()), name: "Xtrackers S&P 500 Equal Weight".into(), issuer: "Xtrackers".into(), index: "S&P 500 Equal Weight".into(), kind: "etf".into(), asset_class: "us_equity".into(), income: "acc".into(), ocf_pct: Some(0.2), ..Default::default() }).unwrap();
    assert!(t.catalog().unwrap().iter().any(|x| x.ticker.as_deref() == Some("XDEW") && x.custom));
    t.remove("XDEW").unwrap();
    assert_eq!(t.catalog().unwrap().len(), 3);
}

/// A second provider (as EODHD): `.LSE` symbols, VUSA at 9150p, a short history of later bars
/// on another adjustment base (half the prices). `refuse`: answers like FMP's free plan.
struct OtherProvider {
    id: ProviderId,
    refuse: bool,
    calls: Mutex<Vec<String>>,
}
impl OtherProvider {
    fn new(id: ProviderId, refuse: bool) -> Arc<Self> {
        Arc::new(Self { id, refuse, calls: Mutex::default() })
    }
}
impl MarketDataProvider for OtherProvider {
    fn id(&self) -> ProviderId {
        self.id
    }
    fn cost(&self, _: MarketRequest) -> ApiCost {
        ApiCost::ONE_CALL
    }
    fn find_lse_listing(&self, _: &str) -> Result<Option<Listing>, ProviderError> {
        Ok(None)
    }
    fn latest_quote(&self, symbol: &str) -> Result<Option<Quote>, ProviderError> {
        self.calls.lock().unwrap().push(format!("quote {symbol}"));
        if self.refuse {
            return Err(ProviderError::Refused("London prices need a paid plan".into()));
        }
        Ok(symbol.starts_with("VUSA.").then(|| Quote { symbol: symbol.into(), price: rust_decimal::dec!(9150), as_of: NaiveDate::from_ymd_opt(2026, 11, 27).unwrap(), previous_close: None }))
    }
    fn test_key(&self) -> Result<String, ProviderError> {
        Ok("ok".into())
    }
    fn lse_symbol(&self, t: &str) -> String {
        format!("{t}.LSE")
    }
    /// VUSA: 3 monthly bars, Oct 2026 to Dec 2026, at half the fake Alpha Vantage's prices.
    fn history(&self, symbol: &str, _: Interval) -> Result<Vec<Bar>, ProviderError> {
        self.calls.lock().unwrap().push(format!("history {symbol}"));
        if self.refuse {
            return Err(ProviderError::Refused("London prices need a paid plan".into()));
        }
        if !symbol.starts_with("VUSA.") {
            return Ok(vec![]);
        }
        Ok([(2026, 10, 55.5), (2026, 11, 56.0), (2026, 12, 57.0)]
            .into_iter()
            .map(|(y, m, p)| {
                let p = rust_decimal::Decimal::try_from(p).unwrap();
                Bar { date: NaiveDate::from_ymd_opt(y, m, 28).unwrap(), close: p, adjusted_close: p }
            })
            .collect())
    }
}

/// Uses up the fake Alpha Vantage's 25 calls of today.
fn spend_alpha_vantage(m: &Market) {
    let now = m.clock.now();
    for _ in 0..25 {
        m.ledger.record(ProviderId::AlphaVantage, "prices", now - std::time::Duration::from_secs(120)).unwrap();
    }
}

#[test]
fn each_request_asks_its_best_provider_first_and_falls_back_when_it_is_out_of_calls() {
    let fmp = OtherProvider::new(ProviderId::Fmp, true);
    let eodhd = OtherProvider::new(ProviderId::Eodhd, false);
    let m = market_with(&["VUSA"], vec![fmp.clone(), eodhd.clone()]);

    // lookups: FMP first; it doesn't list VUSA, so EODHD is asked (not listed either), then Alpha Vantage
    let plan = m.identify.plan().unwrap();
    assert_eq!(plan.provider_name, "Financial Modeling Prep, then Alpha Vantage, then EODHD");
    match m.identify.step(&[]).unwrap() {
        IdentifyStep::Looked { provider, symbol, .. } => assert_eq!((provider.as_str(), symbol.as_deref()), ("alpha_vantage", Some("VUSA.LON"))),
        s => panic!("{s:?}"),
    }
    m.clock.advance(2);

    // prices: EODHD first, keeping Alpha Vantage's few calls for histories
    let plan = m.refresh.plan().unwrap();
    let via: Vec<_> = plan.via.iter().map(|v| (v.provider.as_str(), v.calls_left)).collect();
    assert_eq!(via, [("eodhd", 20), ("alpha_vantage", 24), ("fmp", 249)]);
    assert_eq!((plan.calls_left_today, plan.provider.as_str()), (293, "eodhd"));
    match m.refresh.step(&[]).unwrap() {
        RefreshStep::Priced { provider, symbol, price, .. } => assert_eq!((provider.as_str(), symbol.as_str(), price.as_deref()), ("eodhd", "VUSA.LSE", Some("9150"))),
        s => panic!("{s:?}"),
    }
    let q = m.repo.list().unwrap()[0].price.clone().unwrap();
    assert_eq!(q.source, PriceSource::Provider(ProviderId::Eodhd));
    assert!(m.refresh.plan().unwrap().to_refresh.is_empty(), "fresh on EODHD");

    // the next day's refresh with EODHD out of calls: Alpha Vantage, passed to quietly
    m.clock.advance(7 * 3600);
    let now = m.clock.now();
    for _ in 0..20 {
        m.ledger.record(ProviderId::Eodhd, "prices", now - std::time::Duration::from_secs(120)).unwrap();
    }
    match m.refresh.step(&[]).unwrap() {
        RefreshStep::Priced { provider, .. } => assert_eq!(provider, "alpha_vantage"),
        s => panic!("{s:?}"),
    }
    assert!(fmp.calls.lock().unwrap().is_empty(), "Alpha Vantage answered before FMP");
    assert!(!m.log.recent().iter().any(|e| e.kind == ApiLogKind::Refused));
}

#[test]
fn a_provider_that_refuses_is_left_out_and_the_last_one_says_why() {
    let fmp = OtherProvider::new(ProviderId::Fmp, true);
    let m = market_with(&["VUSA"], vec![fmp.clone()]);
    m.identify.step(&[]).unwrap();
    m.clock.advance(2);
    spend_alpha_vantage(&m);
    match m.refresh.step(&[]).unwrap() {
        RefreshStep::Stopped { reason } => assert!(reason.contains("Alpha Vantage: today's API budget is used") && reason.contains("paid plan"), "{reason}"),
        s => panic!("{s:?}"),
    }
    assert_eq!(fmp.calls.lock().unwrap().len(), 1);
    // FMP is out of the chain for a while: no second call to hear the same
    assert!(m.refresh.plan().unwrap().via.iter().all(|v| v.provider != "fmp"));
    assert!(matches!(m.refresh.step(&[]).unwrap(), RefreshStep::Stopped { .. }));
    assert_eq!(fmp.calls.lock().unwrap().len(), 1);
}

#[test]
fn histories_fall_back_and_are_spliced_with_the_longer_one() {
    let eodhd = OtherProvider::new(ProviderId::Eodhd, false);
    let m = market_with(&[], vec![eodhd.clone()]);
    let tickers = vec!["VUSA".to_string()];
    // the long history from Alpha Vantage: Nov 2025 to Nov 2026, 100 to 112
    m.history.want(&tickers, Interval::Monthly).unwrap();
    assert!(matches!(m.history.step(&[]).unwrap(), HistoryStep::Fetched { ref provider, .. } if provider == "alpha_vantage"));
    // a week later it is due again, and Alpha Vantage is out of calls: EODHD's short one
    m.clock.advance(8 * 86_400);
    spend_alpha_vantage(&m);
    assert_eq!(m.history.plan(&tickers, Interval::Monthly).unwrap().to_fetch, tickers);
    m.history.want(&tickers, Interval::Monthly).unwrap();
    match m.history.step(&[]).unwrap() {
        HistoryStep::Fetched { provider, symbol, bars, .. } => assert_eq!((provider.as_str(), symbol.as_str(), bars), ("eodhd", "VUSA.LSE", 3)),
        s => panic!("{s:?}"),
    }
    // one history: Alpha Vantage's to 28 Nov (112), then December from EODHD scaled ×2 (57 → 114)
    let bars = m.history.bars("VUSA", Interval::Monthly).unwrap().unwrap();
    assert_eq!(bars.len(), 14);
    assert_eq!((bars[0].adjusted_close, bars[12].adjusted_close), (rust_decimal::dec!(100), rust_decimal::dec!(112)));
    assert_eq!((bars[13].date.to_string(), bars[13].adjusted_close.normalize()), ("2026-12-28".to_string(), rust_decimal::dec!(114)));
    assert!(m.history.plan(&tickers, Interval::Monthly).unwrap().to_fetch.is_empty(), "fresh on EODHD");
}

