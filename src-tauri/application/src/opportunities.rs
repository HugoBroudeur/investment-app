//! Opportunity explorer: the watchlist (and optionally my holdings) scanned for dips in stable
//! instruments, from the weekly price histories in the cache. Missing histories are fetched by
//! the history job first (`plan` says what it costs). Also the dip source for the alert rules.

use std::collections::BTreeMap;
use std::sync::Arc;

use invest_core::ports::{Interval, PortfolioRepository, WatchItem, WatchlistRepository};
use invest_core::services::dips::{self, DipAnalysis};
use invest_core::services::watchlist::suggestions;
use rust_decimal::prelude::ToPrimitive;
use serde::Serialize;

use crate::AppError;
use crate::market_data::{FetchHistory, HistoryPlanDto};
use crate::notifications::DipSource;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct WatchItemDto {
    pub ticker: String,
    pub name: String,
    /// On the watchlist (else: one of my holdings).
    pub watched: bool,
    pub held: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct SuggestionDto {
    pub ticker: String,
    pub name: String,
    pub why: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct OpportunityDto {
    pub ticker: String,
    pub name: String,
    pub held: bool,
    pub score: u32,
    pub flagged: bool,
    pub stable: bool,
    pub last: f64,
    pub last_date: String,
    pub high_52w: f64,
    pub drop_from_high_pct: f64,
    pub below_ma_pct: f64,
    pub ma_40w: f64,
    pub volatility_pct: f64,
    pub rarity_pct: f64,
    pub change_4w_pct: f64,
    pub years: f64,
    pub reasons: Vec<String>,
    /// The last 3 years of weekly adjusted closes: ["YYYY-MM-DD", price].
    pub history: Vec<(String, f64)>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ScanDto {
    /// Highest score first.
    pub rows: Vec<OpportunityDto>,
    /// Tickers with no (or too short a) weekly history in the cache.
    pub missing: Vec<String>,
    pub too_short: Vec<String>,
    /// The rules used, in words.
    pub rules: Vec<String>,
}

pub struct Opportunities {
    watchlist: Arc<dyn WatchlistRepository>,
    history: Arc<FetchHistory>,
    portfolio: Arc<dyn PortfolioRepository>,
}

fn r1(x: f64) -> f64 {
    (x * 10.0).round() / 10.0
}

impl Opportunities {
    pub fn new(watchlist: Arc<dyn WatchlistRepository>, history: Arc<FetchHistory>, portfolio: Arc<dyn PortfolioRepository>) -> Self {
        Self { watchlist, history, portfolio }
    }

    /// The watchlist, then my holdings with a ticker that aren't on it (when `with_holdings`).
    pub fn items(&self, with_holdings: bool) -> Result<Vec<WatchItemDto>, AppError> {
        let mut held: BTreeMap<String, String> = BTreeMap::new();
        for h in self.portfolio.list()? {
            if let Some(t) = h.instrument.ticker.as_ref().map(|t| t.trim().to_uppercase()).filter(|t| !t.is_empty()) {
                held.entry(t).or_insert(h.instrument.name.clone());
            }
        }
        let mut out: Vec<WatchItemDto> =
            self.watchlist.list()?.into_iter().map(|w| WatchItemDto { held: held.contains_key(&w.ticker), ticker: w.ticker, name: w.name, watched: true }).collect();
        if with_holdings {
            for (t, n) in held {
                if !out.iter().any(|w| w.ticker == t) {
                    out.push(WatchItemDto { ticker: t, name: n, watched: false, held: true });
                }
            }
        }
        Ok(out)
    }

    pub fn suggestions(&self) -> Result<Vec<SuggestionDto>, AppError> {
        let have: Vec<String> = self.watchlist.list()?.into_iter().map(|w| w.ticker).collect();
        Ok(suggestions().into_iter().filter(|s| !have.iter().any(|t| t == s.ticker)).map(|s| SuggestionDto { ticker: s.ticker.into(), name: s.name.into(), why: s.why.into() }).collect())
    }

    pub fn add(&self, ticker: &str, name: &str) -> Result<(), AppError> {
        let t = ticker.trim().to_uppercase().trim_end_matches(".LON").trim_end_matches(".L").to_string();
        if t.is_empty() || t.len() > 12 || !t.chars().all(|c| c.is_ascii_alphanumeric() || c == '.') {
            return Err(AppError::invalid(format!("\"{ticker}\" doesn't look like an LSE ticker (e.g. ULVR)")));
        }
        let name = if name.trim().is_empty() { t.clone() } else { name.trim().to_string() };
        Ok(self.watchlist.add(&WatchItem { ticker: t, name })?)
    }

    pub fn remove(&self, ticker: &str) -> Result<(), AppError> {
        Ok(self.watchlist.remove(ticker)?)
    }

    pub fn tickers(&self, with_holdings: bool) -> Result<Vec<String>, AppError> {
        Ok(self.items(with_holdings)?.into_iter().map(|i| i.ticker).collect())
    }

    /// What fetching the missing or stale weekly histories costs.
    pub fn plan(&self, with_holdings: bool) -> Result<HistoryPlanDto, AppError> {
        self.history.plan(&self.tickers(with_holdings)?, Interval::Weekly)
    }

    /// Scores everything with a cached weekly history (stale ones too: they're still the data).
    pub fn scan(&self, with_holdings: bool) -> Result<ScanDto, AppError> {
        let (mut rows, mut missing, mut too_short) = (Vec::new(), Vec::new(), Vec::new());
        for i in self.items(with_holdings)? {
            let Some(bars) = self.history.bars(&i.ticker, Interval::Weekly)? else {
                missing.push(i.ticker);
                continue;
            };
            let Some(a) = dips::analyse(&bars) else {
                too_short.push(i.ticker);
                continue;
            };
            let history = bars.iter().rev().take(157).rev().filter_map(|b| Some((b.date.to_string(), (b.adjusted_close.to_f64()? * 10_000.0).round() / 10_000.0))).collect();
            rows.push(row(i, a, history));
        }
        rows.sort_by(|a, b| b.score.cmp(&a.score).then(b.drop_from_high_pct.total_cmp(&a.drop_from_high_pct)));
        Ok(ScanDto {
            rows,
            missing,
            too_short,
            rules: vec![
                format!("Stable: volatility {:.0}% a year or less, {:.0}+ years of history.", dips::MAX_STABLE_VOLATILITY * 100.0, dips::MIN_YEARS),
                format!("Flagged: stable, {:.0}%+ below the 52-week high, deeper than {:.0}% of its past weeks.", dips::MIN_DROP * 100.0, dips::MIN_RARITY * 100.0),
                "Score 0–100: depth of the fall (40), how rare it is (40), how calm it normally is (20).".into(),
            ],
        })
    }
}

fn row(i: WatchItemDto, a: DipAnalysis, history: Vec<(String, f64)>) -> OpportunityDto {
    OpportunityDto {
        ticker: i.ticker,
        name: i.name,
        held: i.held,
        score: a.score,
        flagged: a.flagged,
        stable: a.stable,
        last: a.last,
        last_date: a.last_date.to_string(),
        high_52w: a.high_52w,
        drop_from_high_pct: r1(a.drop_from_high * 100.0),
        below_ma_pct: r1(a.below_ma * 100.0),
        ma_40w: a.ma_40w,
        volatility_pct: r1(a.volatility * 100.0),
        rarity_pct: r1(a.rarity * 100.0),
        change_4w_pct: r1(a.change_4w * 100.0),
        years: r1(a.years),
        reasons: a.reasons,
        history,
    }
}

impl DipSource for Opportunities {
    /// The flagged dips (watchlist and holdings), from the cache: costs no calls.
    fn dips(&self) -> Result<Vec<(String, String, u32, String)>, AppError> {
        Ok(self.scan(true)?.rows.into_iter().filter(|r| r.flagged).map(|r| (r.ticker, r.name, r.score, r.reasons.join("; "))).collect())
    }
}
