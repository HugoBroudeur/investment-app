//! Fetching price histories (weekly / monthly bars) for the tickers a feature needs: the
//! backtests (monthly) and the opportunity scan (weekly). One call per ticker and interval,
//! through the API queue and budget; cached, and fetched again only once stale
//! (`core::services::history::fresh_for`).
//!
//! A feature asks for tickers (`want`), says what it would cost (`plan`), and the presentation
//! layer runs `step()` in a loop like the other jobs. Readers (`bars`) only read the cache.
//!
//! Histories come from the best provider for the interval (`MarketRequest::provider_order`) or, when it is out of calls or has none, the next one
//! with a key (`fallback`); each is cached under its provider. A reader gets them spliced into
//! one (`core::services::history::splice`): the longest, continued with the newest bars.

use std::sync::{Arc, Mutex};

use invest_core::ports::{Bar, BudgetLedger, CachedHistory, Clock, HistoryCache, Interval, MarketRequest, SettingsRepository};
use invest_core::services::budget::Feature;
use invest_core::services::history::{clean, is_fresh, splice};
use serde::Serialize;

use super::fallback::{self, Request, Tried, ViaDto};
use super::queue::ApiQueue;
use super::registry::ProviderRegistry;
use super::run::{Control, RunStep};
use crate::AppError;

const FEATURE: Feature = Feature::History;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct HistoryPlanDto {
    pub provider: String,
    pub provider_name: String,
    pub supported: bool,
    pub interval: String,
    /// Tickers whose history is missing or stale.
    pub to_fetch: Vec<String>,
    /// Tickers with a recent history.
    pub fresh: usize,
    /// Of `to_fetch`, those with an older history that can be used meanwhile.
    pub stale: usize,
    pub calls_needed: u32,
    /// On all the providers of the chain.
    pub calls_left_today: u32,
    /// The providers asked, in order, with their calls left.
    pub via: Vec<ViaDto>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum HistoryStep {
    Fetched { ticker: String, symbol: String, provider: String, interval: String, bars: usize, from: Option<String>, to: Option<String> },
    Failed { ticker: String, reason: String },
    Wait { millis: u64 },
    Done,
    Stopped { reason: String },
}

impl RunStep for HistoryStep {
    fn control(&self) -> Control {
        match self {
            HistoryStep::Fetched { .. } => Control::Next,
            HistoryStep::Failed { ticker, .. } => Control::Skip(ticker.clone()),
            HistoryStep::Wait { millis } => Control::Wait(std::time::Duration::from_millis(*millis)),
            HistoryStep::Done | HistoryStep::Stopped { .. } => Control::End,
        }
    }
}

pub struct FetchHistory {
    cache: Arc<dyn HistoryCache>,
    settings: Arc<dyn SettingsRepository>,
    ledger: Arc<dyn BudgetLedger>,
    providers: ProviderRegistry,
    queue: Arc<ApiQueue>,
    clock: Arc<dyn Clock>,
    /// What the current run fetches: (ticker, interval).
    wanted: Mutex<Vec<(String, Interval)>>,
}

fn norm(tickers: &[String]) -> Vec<String> {
    let mut t: Vec<String> = tickers.iter().map(|t| t.trim().to_uppercase()).filter(|t| !t.is_empty()).collect();
    t.sort();
    t.dedup();
    t
}

/// A run's item key: the ticker, with the interval when it isn't monthly (for skipping).
fn key(ticker: &str, interval: Interval) -> String {
    format!("{ticker} {}", interval.id())
}

impl FetchHistory {
    pub fn new(
        cache: Arc<dyn HistoryCache>,
        settings: Arc<dyn SettingsRepository>,
        ledger: Arc<dyn BudgetLedger>,
        providers: ProviderRegistry,
        queue: Arc<ApiQueue>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self { cache, settings, ledger, providers, queue, clock, wanted: Mutex::new(Vec::new()) }
    }

    /// The cached history of a ticker (fresh or not), cleaned: every provider's, spliced.
    pub fn bars(&self, ticker: &str, interval: Interval) -> Result<Option<Vec<Bar>>, AppError> {
        let mut all = Vec::new();
        for p in self.providers.all() {
            if let Some(h) = self.cache.get(p.id(), &p.lse_symbol(ticker), interval)? {
                all.push(h.bars);
            }
        }
        Ok(Some(splice(all)).filter(|b| !b.is_empty()))
    }

    /// Whether a provider fetched this history recently.
    fn is_recent(&self, ticker: &str, interval: Interval) -> Result<Option<bool>, AppError> {
        let now = self.clock.now();
        let mut seen = None;
        for p in self.providers.all() {
            if let Some(h) = self.cache.get(p.id(), &p.lse_symbol(ticker), interval)? {
                if is_fresh(interval, h.fetched_at, now) {
                    return Ok(Some(true));
                }
                seen = Some(false);
            }
        }
        Ok(seen)
    }

    /// (missing or stale, of which stale, fresh)
    fn sort_out(&self, tickers: &[String], interval: Interval) -> Result<(Vec<String>, usize, usize), AppError> {
        let (mut due, mut stale, mut fresh) = (Vec::new(), 0, 0);
        for t in tickers {
            match self.is_recent(t, interval)? {
                Some(true) => fresh += 1,
                Some(false) => {
                    stale += 1;
                    due.push(t.clone());
                }
                None => due.push(t.clone()),
            }
        }
        Ok((due, stale, fresh))
    }

    pub fn plan(&self, tickers: &[String], interval: Interval) -> Result<HistoryPlanDto, AppError> {
        let s = self.settings.load()?;
        let p = fallback::lead(&self.providers, MarketRequest::History(interval), self.clock.now());
        let (due, stale, fresh) = self.sort_out(&norm(tickers), interval)?;
        let per_call = self.providers.get(p).map(|pr| pr.cost(MarketRequest::History(interval)).calls).unwrap_or(1);
        let via = fallback::via(&self.providers, self.ledger.as_ref(), &s, FEATURE, MarketRequest::History(interval), self.clock.now())?;
        Ok(HistoryPlanDto {
            provider: p.id().into(),
            provider_name: if via.is_empty() { p.name().into() } else { fallback::names(&via) },
            supported: !self.providers.order(MarketRequest::History(interval)).is_empty(),
            interval: interval.id().into(),
            calls_needed: per_call * due.len() as u32,
            to_fetch: due,
            fresh,
            stale,
            calls_left_today: via.iter().map(|v| v.calls_left).sum(),
            via,
        })
    }

    /// Starts a run for these tickers: logs the fresh ones as cache hits.
    pub fn want(&self, tickers: &[String], interval: Interval) -> Result<(), AppError> {
        let tickers = norm(tickers);
        let (_, _, fresh) = self.sort_out(&tickers, interval)?;
        let p = fallback::lead(&self.providers, MarketRequest::History(interval), self.clock.now());
        self.queue.cache_hits(p, FEATURE, fresh as u32, &format!("{fresh} {} histor{} still recent: not asked again", interval.id(), if fresh == 1 { "y" } else { "ies" }));
        *self.wanted.lock().unwrap_or_else(|e| e.into_inner()) = tickers.into_iter().map(|t| (t, interval)).collect();
        Ok(())
    }

    pub fn step(&self, skip: &[String]) -> Result<HistoryStep, AppError> {
        let s = self.settings.load()?;
        let wanted = self.wanted.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let mut next = None;
        for (t, i) in wanted {
            if !skip.contains(&key(&t, i)) && self.is_recent(&t, i)? != Some(true) {
                next = Some((t, i));
                break;
            }
        }
        let Some((ticker, interval)) = next else {
            self.wanted.lock().unwrap_or_else(|e| e.into_inner()).clear();
            return Ok(HistoryStep::Done);
        };
        let what = |symbol: &str| format!("{} history {symbol}", interval.id());
        let summary = |b: &Vec<Bar>| match (b.first(), b.last()) {
            (Some(f), Some(l)) => format!("{} bars, {} to {}", b.len(), f.date, l.date),
            _ => "no history".into(),
        };
        let failed = |reason: String| Ok(HistoryStep::Failed { ticker: key(&ticker, interval), reason: format!("{ticker}: {reason}") });
        let r = Request { settings: &s, feature: FEATURE, kind: MarketRequest::History(interval), what: &what, ticker: &ticker };
        let (provider, bars) = match fallback::send(&self.providers, &self.queue, self.clock.as_ref(), r, |pr, sym| pr.history(sym, interval).map(clean), summary, Vec::is_empty)? {
            Tried::Got(pr, b) => (pr, b),
            Tried::Wait(d) => return Ok(HistoryStep::Wait { millis: d.as_millis().max(1) as u64 }),
            Tried::Failed(reason) | Tried::Nothing(_, reason) => return failed(reason),
            Tried::Stopped(reason) => return Ok(HistoryStep::Stopped { reason }),
        };
        let p = provider.id();
        let symbol = provider.lse_symbol(&ticker);
        self.cache.save(&CachedHistory { provider: p, symbol: symbol.clone(), interval, bars: bars.clone(), fetched_at: self.clock.now() })?;
        Ok(HistoryStep::Fetched {
            ticker,
            symbol,
            provider: p.id().into(),
            interval: interval.id().into(),
            bars: bars.len(),
            from: bars.first().map(|b| b.date.to_string()),
            to: bars.last().map(|b| b.date.to_string()),
        })
    }
}
