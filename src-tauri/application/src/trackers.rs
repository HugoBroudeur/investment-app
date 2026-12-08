//! Trackers: the catalogue of what can be bought (bundled, no API calls) and my own trackers'
//! histories. Only my trackers' weekly prices are fetched (the history job, one call each);
//! their performance comes from the cache.

use std::sync::Arc;

use invest_core::entities::{Holding, Income, Tracker};
use invest_core::ports::{Interval, PortfolioRepository, TrackerCatalog, WatchlistRepository};
use invest_core::services::performance::{Performance, performance};
use invest_core::services::valuation::value_portfolio;
use invest_core::value_objects::{AssetClass, InstrumentKind};
use rust_decimal::prelude::ToPrimitive;
use serde::{Deserialize, Serialize};

use crate::AppError;
use crate::market_data::{FetchHistory, HistoryPlanDto};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct TrackerDto {
    pub ticker: Option<String>,
    pub name: String,
    pub issuer: String,
    pub index: String,
    pub asset_class: String,
    #[serde(default)]
    pub asset_class_label: String,
    /// etf | fund
    pub kind: String,
    /// acc | dist
    pub income: String,
    pub ocf_pct: Option<f64>,
    #[serde(default)]
    pub custom: bool,
    #[serde(default)]
    pub held: bool,
    #[serde(default)]
    pub watched: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct PerformanceDto {
    pub first_date: String,
    pub last_date: String,
    pub years: f64,
    pub return_1y_pct: Option<f64>,
    pub return_3y_pa_pct: Option<f64>,
    pub return_5y_pa_pct: Option<f64>,
    pub return_10y_pa_pct: Option<f64>,
    pub since_start_pa_pct: Option<f64>,
    pub volatility_pct: Option<f64>,
    pub max_drawdown_pct: f64,
    pub max_drawdown_date: String,
    pub from_high_pct: f64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct MyTrackerDto {
    pub ticker: Option<String>,
    pub name: String,
    pub asset_class_label: String,
    /// From the catalogue, when it's there.
    pub index: Option<String>,
    pub issuer: Option<String>,
    pub ocf_pct: Option<f64>,
    pub income: Option<String>,
    pub units: String,
    /// Today's value in £ (from the portfolio's prices), for the "my units over time" chart.
    pub value_gbp: Option<f64>,
    /// ok | missing (no history fetched yet) | short (under 2 weeks) | no_ticker (a fund)
    pub status: String,
    pub performance: Option<PerformanceDto>,
    /// Weekly adjusted closes (dividends included): ["YYYY-MM-DD", price].
    pub history: Vec<(String, f64)>,
    /// Daily closes, for the short chart ranges (a week to six months): a year or less, and
    /// unadjusted when they come from Alpha Vantage. Empty until fetched.
    pub daily: Vec<(String, f64)>,
}

pub struct Trackers {
    catalog: Arc<dyn TrackerCatalog>,
    history: Arc<FetchHistory>,
    portfolio: Arc<dyn PortfolioRepository>,
    watchlist: Arc<dyn WatchlistRepository>,
}

fn pct(x: f64) -> f64 {
    (x * 1000.0).round() / 10.0
}

fn perf_dto(p: Performance) -> PerformanceDto {
    PerformanceDto {
        first_date: p.first_date.to_string(),
        last_date: p.last_date.to_string(),
        years: (p.years * 10.0).round() / 10.0,
        return_1y_pct: p.return_1y.map(pct),
        return_3y_pa_pct: p.return_3y_pa.map(pct),
        return_5y_pa_pct: p.return_5y_pa.map(pct),
        return_10y_pa_pct: p.return_10y_pa.map(pct),
        since_start_pa_pct: p.since_start_pa.map(pct),
        volatility_pct: p.volatility.map(pct),
        max_drawdown_pct: pct(p.max_drawdown),
        max_drawdown_date: p.max_drawdown_date.to_string(),
        from_high_pct: pct(p.from_high),
    }
}

fn norm(s: &str) -> String {
    s.to_lowercase().chars().filter(|c| c.is_ascii_alphanumeric()).collect()
}

fn ticker_of(h: &Holding) -> Option<String> {
    h.instrument.ticker.as_ref().map(|t| t.trim().to_uppercase()).filter(|t| !t.is_empty())
}

/// The catalogue entry of a holding: by ticker, else (funds) by name.
fn find<'a>(catalog: &'a [Tracker], h: &Holding) -> Option<&'a Tracker> {
    match ticker_of(h) {
        Some(t) => catalog.iter().find(|c| c.ticker.as_deref() == Some(t.as_str())),
        None => catalog.iter().find(|c| c.ticker.is_none() && norm(&c.name) == norm(&h.instrument.name)),
    }
}

/// A tracker: any ETF, a fund in the catalogue or named like an index fund.
fn is_tracker(catalog: &[Tracker], h: &Holding) -> bool {
    let n = h.instrument.name.to_lowercase();
    match h.instrument.kind {
        InstrumentKind::Etf => true,
        InstrumentKind::Fund => find(catalog, h).is_some() || n.contains("index") || n.contains("tracker"),
        _ => find(catalog, h).is_some(),
    }
}

impl Trackers {
    pub fn new(catalog: Arc<dyn TrackerCatalog>, history: Arc<FetchHistory>, portfolio: Arc<dyn PortfolioRepository>, watchlist: Arc<dyn WatchlistRepository>) -> Self {
        Self { catalog, history, portfolio, watchlist }
    }

    /// Everything in the catalogue, with whether I hold or watch it. No API calls.
    pub fn catalog(&self) -> Result<Vec<TrackerDto>, AppError> {
        let holdings = self.portfolio.list()?;
        let watched: Vec<String> = self.watchlist.list()?.into_iter().map(|w| w.ticker).collect();
        let catalog = self.catalog.list()?;
        Ok(catalog
            .iter()
            .map(|t| TrackerDto {
                held: holdings.iter().any(|h| find(std::slice::from_ref(t), h).is_some()),
                watched: t.ticker.as_ref().is_some_and(|x| watched.contains(x)),
                ticker: t.ticker.clone(),
                name: t.name.clone(),
                issuer: t.issuer.clone(),
                index: t.index.clone(),
                asset_class: t.asset_class.id().into(),
                asset_class_label: t.asset_class.label().into(),
                kind: t.kind.id().into(),
                income: t.income.id().into(),
                ocf_pct: t.ocf_pct,
                custom: t.custom,
            })
            .collect())
    }

    pub fn add(&self, i: TrackerDto) -> Result<(), AppError> {
        let t = Tracker {
            ticker: i.ticker.map(|t| t.trim().to_uppercase().trim_end_matches(".LON").trim_end_matches(".L").to_string()).filter(|t| !t.is_empty()),
            name: i.name.trim().into(),
            issuer: i.issuer.trim().into(),
            index: i.index.trim().into(),
            asset_class: AssetClass::from_id(&i.asset_class).ok_or_else(|| AppError::invalid(format!("unknown asset class \"{}\"", i.asset_class)))?,
            kind: InstrumentKind::from_id(&i.kind).ok_or_else(|| AppError::invalid(format!("unknown kind \"{}\"", i.kind)))?,
            income: Income::from_id(&i.income).ok_or_else(|| AppError::invalid(format!("income is acc or dist, not \"{}\"", i.income)))?,
            ocf_pct: i.ocf_pct,
            custom: true,
        };
        t.validate().map_err(AppError::invalid)?;
        Ok(self.catalog.add(&t)?)
    }

    pub fn remove(&self, key: &str) -> Result<(), AppError> {
        Ok(self.catalog.remove(key)?)
    }

    fn my_holdings(&self) -> Result<(Vec<Holding>, Vec<Tracker>), AppError> {
        let catalog = self.catalog.list()?;
        let holdings = self.portfolio.list()?.into_iter().filter(|h| is_tracker(&catalog, h)).collect();
        Ok((holdings, catalog))
    }

    /// The tickers of my trackers (funds without one have no market data).
    pub fn tickers(&self) -> Result<Vec<String>, AppError> {
        let mut t: Vec<String> = self.my_holdings()?.0.iter().filter_map(ticker_of).collect();
        t.dedup();
        Ok(t)
    }

    /// What fetching my trackers' missing or stale histories costs: weekly (performance and the
    /// long chart ranges) or daily (the short ones).
    pub fn plan(&self, interval: Interval) -> Result<HistoryPlanDto, AppError> {
        self.history.plan(&self.tickers()?, interval)
    }

    /// My trackers, biggest first, with their history and performance from the cache.
    pub fn mine(&self) -> Result<Vec<MyTrackerDto>, AppError> {
        let (holdings, catalog) = self.my_holdings()?;
        let valuation = value_portfolio(&holdings);
        let mut out = Vec::new();
        for (i, h) in holdings.iter().enumerate() {
            let c = find(&catalog, h);
            let ticker = ticker_of(h);
            let bars = match &ticker {
                Some(t) => self.history.bars(t, Interval::Weekly)?,
                None => None,
            };
            let perf = bars.as_deref().and_then(performance);
            let status = match (&ticker, &bars, &perf) {
                (None, _, _) => "no_ticker",
                (_, None, _) => "missing",
                (_, _, None) => "short",
                _ => "ok",
            };
            let points = |b: Option<Vec<invest_core::ports::Bar>>| b.unwrap_or_default().iter().filter_map(|b| Some((b.date.to_string(), (b.adjusted_close.to_f64()? * 10_000.0).round() / 10_000.0))).collect::<Vec<_>>();
            let daily = match &ticker {
                Some(t) => points(self.history.bars(t, Interval::Daily)?),
                None => Vec::new(),
            };
            let history = points(bars);
            out.push(MyTrackerDto {
                ticker,
                name: h.instrument.name.clone(),
                asset_class_label: h.instrument.asset_class.label().into(),
                index: c.map(|c| c.index.clone()),
                issuer: c.map(|c| c.issuer.clone()),
                ocf_pct: c.and_then(|c| c.ocf_pct),
                income: c.map(|c| c.income.id().to_string()),
                units: h.units.normalize().to_string(),
                value_gbp: valuation.holdings.iter().find(|v| v.index == i).and_then(|v| v.value).and_then(|m| m.amount().to_f64()),
                status: status.into(),
                performance: perf.map(perf_dto),
                history,
                daily,
            });
        }
        out.sort_by(|a, b| b.value_gbp.unwrap_or(0.0).total_cmp(&a.value_gbp.unwrap_or(0.0)));
        Ok(out)
    }
}
