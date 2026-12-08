//! The API tab: for each provider, the day's budget and what spent it, the queue, the caches,
//! and the latest lines of the API log.

use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use invest_core::ports::{ApiLogEntry, BudgetLedger, Clock, HistoryCache, QuoteCache, SettingsRepository, TickerInfoRepository};
use invest_core::services::budget::{Feature, left_today};
use invest_core::services::prices::{QUOTE_FRESH_FOR, is_fresh};
use invest_core::value_objects::ProviderId;
use rust_decimal::Decimal;
use serde::Serialize;

use super::budget::{ApiBudgetDto, budget_dto, day_start, usage};
use super::queue::ApiQueue;
use super::registry::ProviderRegistry;
use crate::AppError;

fn ms(t: SystemTime) -> u64 {
    t.duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ApiLogEntryDto {
    /// ms since the epoch.
    pub at: u64,
    pub provider: String,
    /// CALL, ERROR, BUSY, WAIT, REFUSED, CACHE.
    pub kind: String,
    pub feature: String,
    pub message: String,
}

impl From<&ApiLogEntry> for ApiLogEntryDto {
    fn from(e: &ApiLogEntry) -> Self {
        Self { at: ms(e.at), provider: e.provider.id().into(), kind: e.kind.code().into(), feature: e.feature.clone(), message: e.message.clone() }
    }
}

/// One feature's share of today's budget.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct FeatureUseDto {
    pub feature: String,
    pub label: String,
    pub used_today: u32,
    /// What it may still spend today (the day minus its reserve, minus what's used).
    pub left_today: u32,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct QueueStateDto {
    /// A request is being sent now.
    pub in_flight: bool,
    /// Backing off after a "too fast" answer: nothing goes before this (ms since the epoch).
    pub blocked_until: Option<u64>,
    /// When the next call may go, given the gap between calls and the per-minute limit.
    pub next_call_at: Option<u64>,
    pub calls_last_minute: u32,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct SessionDto {
    pub calls: u32,
    pub errors: u32,
    pub busy: u32,
    pub refused: u32,
    pub cache_hits: u32,
    /// Cache hits out of all requests (calls + hits), in %; None before any.
    pub hit_rate_pct: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct CacheDto {
    pub tickers_found: u32,
    pub tickers_not_listed: u32,
    pub quotes: u32,
    /// Quotes recent enough not to be asked again.
    pub quotes_fresh: u32,
    pub quote_fresh_hours: u64,
    /// Price histories kept (weekly and monthly), and how many are recent.
    pub histories: u32,
    pub histories_fresh: u32,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ProviderStatusDto {
    pub provider: String,
    pub provider_name: String,
    /// A key is set up: the provider is used (none is chosen; each is asked in its turn).
    pub has_key: bool,
    /// Has an adapter (can be used).
    pub implemented: bool,
    pub budget: ApiBudgetDto,
    /// Times of today's calls (ms since the epoch), oldest first.
    pub calls_today: Vec<u64>,
    /// Midnight UTC today, when the day's budget started; it resets a day later.
    pub day_start: u64,
    pub features: Vec<FeatureUseDto>,
    pub queue: QueueStateDto,
    pub session: SessionDto,
    pub cache: CacheDto,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ApiStatusDto {
    pub providers: Vec<ProviderStatusDto>,
    /// Latest log entries, oldest first.
    pub log: Vec<ApiLogEntryDto>,
    pub log_path: String,
}

pub struct GetApiStatus {
    settings: Arc<dyn SettingsRepository>,
    ledger: Arc<dyn BudgetLedger>,
    info: Arc<dyn TickerInfoRepository>,
    quotes: Arc<dyn QuoteCache>,
    history: Arc<dyn HistoryCache>,
    providers: ProviderRegistry,
    queue: Arc<ApiQueue>,
    clock: Arc<dyn Clock>,
}

impl GetApiStatus {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        settings: Arc<dyn SettingsRepository>,
        ledger: Arc<dyn BudgetLedger>,
        info: Arc<dyn TickerInfoRepository>,
        quotes: Arc<dyn QuoteCache>,
        history: Arc<dyn HistoryCache>,
        providers: ProviderRegistry,
        queue: Arc<ApiQueue>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self { settings, ledger, info, quotes, history, providers, queue, clock }
    }

    pub fn execute(&self) -> Result<ApiStatusDto, AppError> {
        let s = self.settings.load()?;
        let now = self.clock.now();
        let providers = ProviderId::ALL.into_iter().map(|p| self.provider(p, s.limits_for(p), now)).collect::<Result<_, _>>()?;
        Ok(ApiStatusDto {
            providers,
            log: self.queue.log().recent().iter().map(ApiLogEntryDto::from).collect(),
            log_path: self.queue.log().location(),
        })
    }

    fn provider(&self, p: ProviderId, limits: invest_core::value_objects::ProviderLimits, now: SystemTime) -> Result<ProviderStatusDto, AppError> {
        let start = day_start(now);
        let u = usage(self.ledger.as_ref(), p, now)?;
        let calls_today = self.ledger.calls_since(p, start)?;
        let per_feature = self.ledger.calls_per_feature_since(p, start)?;

        let used = |id: &str| per_feature.iter().filter(|(f, _)| f == id).map(|(_, n)| *n).sum::<u32>();
        // calls under ids no feature has any more count as "other", so the counts add up
        let unknown: u32 = per_feature.iter().filter(|(id, _)| Feature::from_id(id).is_none()).map(|(_, n)| n).sum();
        let features: Vec<FeatureUseDto> = Feature::ALL
            .into_iter()
            .map(|f| (f, used(f.id()) + if f == Feature::Other { unknown } else { 0 }))
            // prices and lookups always; the others once they've been used today
            .filter(|(f, n)| matches!(f, Feature::Prices | Feature::Identify) || *n > 0)
            .map(|(f, n)| FeatureUseDto { feature: f.id().into(), label: f.label().into(), used_today: n, left_today: left_today(limits, &u, f) })
            .collect();

        let lane = self.queue.lane_state(p);
        let gap_free = u.last_call().map(|t| t + p.min_gap());
        let minute_free = limits
            .calls_per_minute
            .filter(|per| u.last_minute.len() as u32 >= *per)
            .and_then(|per| u.last_minute.get(u.last_minute.len() - per as usize).map(|t| *t + Duration::from_secs(60)));
        let next_call_at = [gap_free, minute_free, lane.blocked_until].into_iter().flatten().max().filter(|t| *t > now).map(ms);

        let st = self.queue.session(p);
        let asked = st.calls + st.cache_hits;
        let hit_rate_pct = (asked > 0).then(|| (Decimal::from(st.cache_hits) * Decimal::ONE_HUNDRED / Decimal::from(asked)).round_dp(0).to_string());

        let tickers = self.info.summary(p)?;
        let fetched = self.quotes.fetched_times(p)?;
        let histories = self.history.fetched_times(p)?;
        Ok(ProviderStatusDto {
            provider: p.id().into(),
            provider_name: p.name().into(),
            has_key: self.providers.get(p).is_ok_and(|pr| pr.has_key()),
            implemented: self.providers.has(p),
            budget: budget_dto(p, limits, &u),
            calls_today: calls_today.into_iter().map(ms).collect(),
            day_start: ms(start),
            features,
            queue: QueueStateDto { in_flight: lane.in_flight, blocked_until: lane.blocked_until.map(ms), next_call_at, calls_last_minute: u.last_minute.len() as u32 },
            session: SessionDto { calls: st.calls, errors: st.errors, busy: st.busy, refused: st.refused, cache_hits: st.cache_hits, hit_rate_pct },
            cache: CacheDto {
                tickers_found: tickers.found,
                tickers_not_listed: tickers.not_listed,
                quotes: fetched.len() as u32,
                quotes_fresh: fetched.iter().filter(|t| is_fresh(**t, now)).count() as u32,
                quote_fresh_hours: QUOTE_FRESH_FOR.as_secs() / 3600,
                histories: histories.len() as u32,
                histories_fresh: histories.iter().filter(|(i, t)| invest_core::services::history::is_fresh(*i, *t, now)).count() as u32,
            },
        })
    }
}
