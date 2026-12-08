//! The request queue: every call to a provider goes through here, one at a time per provider.
//!
//! - Calls wait their turn on the provider's lane (a lock), so two features (lookups now, price
//!   refreshes later) can never send at the same moment.
//! - Before sending, the budget decides (core `services::budget`): per day, per minute, and the
//!   provider's minimum gap between calls (Alpha Vantage: 1 request per second, spaced 1.5 s).
//! - A call is recorded in the ledger before it is sent (refused calls count on the provider's
//!   side too).
//! - If the provider still answers "too fast" (`ProviderError::Busy`), the lane backs off
//!   (2 s, 4 s, 8 s… up to a minute) and the caller is told to send the same request again.
//! - Every call, error, back-off, long wait, refusal and cache hit is written to the API log, and
//!   counted since the app started (`session`).
//!
//! The queue never sleeps itself: it says how long to wait, and the caller (a background loop
//! that can be stopped) waits.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use invest_core::ports::{ApiLog, ApiLogEntry, ApiLogKind, BudgetLedger, Clock, ProviderError};
use invest_core::services::budget::{Decision, Feature, decide};
use invest_core::value_objects::{ApiCost, ProviderId, ProviderLimits};

use super::budget::usage;
use crate::AppError;

const MAX_BACKOFF: Duration = Duration::from_secs(60);
/// Waits shorter than this (the gap between two calls) aren't worth a log line.
const LOGGED_WAIT: Duration = Duration::from_secs(3);

/// What happened to a request.
#[derive(Debug, PartialEq)]
pub enum Queued<T> {
    /// Sent; the provider's answer.
    Sent(Result<T, ProviderError>),
    /// Not sent: its turn comes after this long. Send it again then.
    Wait(Duration),
    /// Not sent: the day's budget is used.
    Refused(String),
}

#[derive(Default)]
struct Lane {
    /// After a "too fast" answer: nothing is sent before this.
    blocked_until: Option<SystemTime>,
    backoff: Duration,
}

/// What a provider's lane is doing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LaneState {
    /// A request is being sent now.
    pub in_flight: bool,
    /// Backing off after a "too fast" answer: nothing goes before this.
    pub blocked_until: Option<SystemTime>,
    pub backoff: Duration,
}

/// Counts since the app started, per provider.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SessionStats {
    /// Requests sent (whatever the answer).
    pub calls: u32,
    /// Of those, the ones that failed.
    pub errors: u32,
    /// "Too fast" answers (sent again after a back-off).
    pub busy: u32,
    /// Not sent: over the day's budget.
    pub refused: u32,
    /// Answered from the cache instead of a call.
    pub cache_hits: u32,
}

pub struct ApiQueue {
    ledger: Arc<dyn BudgetLedger>,
    clock: Arc<dyn Clock>,
    log: Arc<dyn ApiLog>,
    lanes: Mutex<HashMap<ProviderId, Arc<Mutex<Lane>>>>,
    stats: Mutex<HashMap<ProviderId, SessionStats>>,
}

fn secs(d: Duration) -> String {
    let s = d.as_secs_f64();
    if s < 10.0 { format!("{s:.1} s") } else { format!("{} s", d.as_secs()) }
}

impl ApiQueue {
    pub fn new(ledger: Arc<dyn BudgetLedger>, clock: Arc<dyn Clock>, log: Arc<dyn ApiLog>) -> Self {
        Self { ledger, clock, log, lanes: Mutex::new(HashMap::new()), stats: Mutex::new(HashMap::new()) }
    }

    fn lane(&self, p: ProviderId) -> Arc<Mutex<Lane>> {
        self.lanes.lock().unwrap_or_else(|e| e.into_inner()).entry(p).or_default().clone()
    }

    fn count(&self, p: ProviderId, f: impl FnOnce(&mut SessionStats)) {
        f(self.stats.lock().unwrap_or_else(|e| e.into_inner()).entry(p).or_default());
    }

    fn write(&self, provider: ProviderId, kind: ApiLogKind, feature: Feature, message: String) {
        self.log.write(ApiLogEntry { at: self.clock.now(), provider, kind, feature: feature.id().into(), message });
    }

    /// Sends `call` when the budget allows, or says how long to wait. `what` names the request
    /// for the log (`lookup VUSA`), `summary` says what came back (`VUSA.LON`, `not listed`).
    #[allow(clippy::too_many_arguments)]
    pub fn send<T>(
        &self,
        provider: ProviderId,
        limits: ProviderLimits,
        feature: Feature,
        cost: ApiCost,
        what: &str,
        call: impl FnOnce() -> Result<T, ProviderError>,
        summary: impl FnOnce(&T) -> String,
    ) -> Result<Queued<T>, AppError> {
        let lane = self.lane(provider);
        // one call at a time per provider: the lock is held until the answer is in
        let mut lane = lane.lock().unwrap_or_else(|e| e.into_inner());
        let now = self.clock.now();
        if let Some(wait) = lane.blocked_until.and_then(|t| t.duration_since(now).ok()).filter(|d| !d.is_zero()) {
            return Ok(Queued::Wait(wait));
        }
        let u = usage(self.ledger.as_ref(), provider, now)?;
        match decide(limits, provider.min_gap(), &u, cost, feature, now) {
            Decision::Go => {}
            Decision::Wait(d) => {
                if d >= LOGGED_WAIT {
                    self.write(provider, ApiLogKind::Wait, feature, format!("{what}: per-minute limit ({} a minute), waiting {}", limits.calls_per_minute.unwrap_or(0), secs(d)));
                }
                return Ok(Queued::Wait(d));
            }
            Decision::Refused(reason) => {
                self.count(provider, |s| s.refused += 1);
                self.write(provider, ApiLogKind::Refused, feature, format!("{what}: {reason}"));
                return Ok(Queued::Refused(reason));
            }
        }
        self.ledger.record(provider, feature.id(), now)?;
        let started = Instant::now();
        let answer = call();
        let took = started.elapsed().as_millis();
        self.count(provider, |s| s.calls += 1);
        match answer {
            Err(ProviderError::Busy(m)) => {
                lane.backoff = (lane.backoff * 2).clamp(Duration::from_secs(2), MAX_BACKOFF);
                lane.blocked_until = Some(self.clock.now() + lane.backoff);
                self.count(provider, |s| s.busy += 1);
                self.write(provider, ApiLogKind::Busy, feature, format!("{what}: too fast ({m}); sent again in {}", secs(lane.backoff)));
                Ok(Queued::Wait(lane.backoff))
            }
            answer => {
                lane.backoff = Duration::ZERO;
                lane.blocked_until = None;
                match &answer {
                    Ok(v) => self.write(provider, ApiLogKind::Call, feature, format!("{what}: {} ({took} ms)", summary(v))),
                    Err(e) => {
                        self.count(provider, |s| s.errors += 1);
                        self.write(provider, ApiLogKind::Error, feature, format!("{what}: {e} ({took} ms)"));
                    }
                }
                Ok(Queued::Sent(answer))
            }
        }
    }

    /// Why the day's budget wouldn't let this request go, if it wouldn't (nothing logged): for
    /// the fallbacks, which skip a provider that is out of calls without a "refused" per item.
    pub fn out_of_budget(&self, provider: ProviderId, limits: ProviderLimits, feature: Feature, cost: ApiCost) -> Result<Option<String>, AppError> {
        let now = self.clock.now();
        let u = usage(self.ledger.as_ref(), provider, now)?;
        Ok(match decide(limits, Duration::ZERO, &u, cost, feature, now) {
            Decision::Refused(reason) => Some(reason),
            _ => None,
        })
    }

    /// `n` requests answered from the cache instead of a call: logged and counted.
    pub fn cache_hits(&self, provider: ProviderId, feature: Feature, n: u32, what: &str) {
        if n == 0 {
            return;
        }
        self.count(provider, |s| s.cache_hits += n);
        self.write(provider, ApiLogKind::Cache, feature, what.into());
    }

    pub fn session(&self, provider: ProviderId) -> SessionStats {
        self.stats.lock().unwrap_or_else(|e| e.into_inner()).get(&provider).copied().unwrap_or_default()
    }

    pub fn lane_state(&self, provider: ProviderId) -> LaneState {
        let lane = self.lane(provider);
        let now = self.clock.now();
        match lane.try_lock() {
            Ok(l) => LaneState { in_flight: false, blocked_until: l.blocked_until.filter(|t| *t > now), backoff: l.backoff },
            Err(std::sync::TryLockError::Poisoned(e)) => {
                let l = e.into_inner();
                LaneState { in_flight: false, blocked_until: l.blocked_until.filter(|t| *t > now), backoff: l.backoff }
            }
            Err(std::sync::TryLockError::WouldBlock) => LaneState { in_flight: true, ..LaneState::default() },
        }
    }

    pub fn log(&self) -> &dyn ApiLog {
        self.log.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;
    use invest_core::ports::PortError;

    struct Clk(Mutex<SystemTime>);
    impl Clock for Clk {
        fn today(&self) -> NaiveDate {
            NaiveDate::from_ymd_opt(2026, 11, 29).unwrap()
        }
        fn now(&self) -> SystemTime {
            *self.0.lock().unwrap()
        }
    }
    impl Clk {
        fn advance(&self, d: Duration) {
            *self.0.lock().unwrap() += d;
        }
    }

    #[derive(Default)]
    struct Ledger(Mutex<Vec<(ProviderId, SystemTime)>>);
    impl BudgetLedger for Ledger {
        fn record(&self, p: ProviderId, _: &str, at: SystemTime) -> Result<(), PortError> {
            self.0.lock().unwrap().push((p, at));
            Ok(())
        }
        fn calls_since(&self, p: ProviderId, since: SystemTime) -> Result<Vec<SystemTime>, PortError> {
            Ok(self.0.lock().unwrap().iter().filter(|(q, t)| *q == p && *t >= since).map(|(_, t)| *t).collect())
        }
        fn calls_per_feature_since(&self, _: ProviderId, _: SystemTime) -> Result<Vec<(String, u32)>, PortError> {
            Ok(vec![])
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
            "memory".into()
        }
    }

    const AV: ProviderLimits = ProviderLimits { calls_per_day: 25, calls_per_minute: Some(5) };

    fn setup() -> (ApiQueue, Arc<Clk>) {
        let (q, clock, _) = setup_with_log();
        (q, clock)
    }

    fn setup_with_log() -> (ApiQueue, Arc<Clk>, Arc<MemLog>) {
        let clock = Arc::new(Clk(Mutex::new(SystemTime::UNIX_EPOCH + Duration::from_secs(1_795_000_000))));
        let log = Arc::new(MemLog::default());
        (ApiQueue::new(Arc::new(Ledger::default()), clock.clone(), log.clone()), clock, log)
    }

    fn send(q: &ApiQueue, answer: Result<u32, ProviderError>) -> Queued<u32> {
        q.send(ProviderId::AlphaVantage, AV, Feature::Identify, ApiCost::ONE_CALL, "lookup X", || answer, |n| format!("got {n}")).unwrap()
    }

    #[test]
    fn calls_are_spaced_out() {
        let (q, clock) = setup();
        assert_eq!(send(&q, Ok(1)), Queued::Sent(Ok(1)));
        assert_eq!(send(&q, Ok(2)), Queued::Wait(Duration::from_millis(1500)));
        clock.advance(Duration::from_millis(1500));
        assert_eq!(send(&q, Ok(2)), Queued::Sent(Ok(2)));
    }

    #[test]
    fn too_fast_answers_back_off_and_retry() {
        let (q, clock) = setup();
        let busy = || Err(ProviderError::Busy("1 request per second".into()));
        assert_eq!(send(&q, busy()), Queued::Wait(Duration::from_secs(2)));
        clock.advance(Duration::from_secs(1));
        assert_eq!(send(&q, Ok(1)), Queued::Wait(Duration::from_secs(1)), "still backing off");
        clock.advance(Duration::from_secs(1));
        assert_eq!(send(&q, busy()), Queued::Wait(Duration::from_secs(4)), "doubles");
        clock.advance(Duration::from_secs(4));
        assert_eq!(send(&q, Ok(7)), Queued::Sent(Ok(7)));
        clock.advance(Duration::from_secs(2));
        assert_eq!(send(&q, busy()), Queued::Wait(Duration::from_secs(2)), "reset after a success");
    }

    #[test]
    fn daily_budget_refuses() {
        let (q, clock) = setup();
        for _ in 0..20 {
            assert!(matches!(send(&q, Ok(0)), Queued::Sent(_)));
            clock.advance(Duration::from_secs(13)); // 5 a minute
        }
        assert!(matches!(send(&q, Ok(0)), Queued::Refused(r) if r.contains("20 of 25")));
    }

    #[test]
    fn everything_is_logged_and_counted() {
        let (q, clock, log) = setup_with_log();
        send(&q, Ok(1));
        assert_eq!(send(&q, Ok(2)), Queued::Wait(Duration::from_millis(1500)), "a short gap: not logged");
        clock.advance(Duration::from_secs(2));
        send(&q, Err(ProviderError::Busy("1 request per second".into())));
        clock.advance(Duration::from_secs(2));
        send(&q, Err(ProviderError::BadResponse("garbled".into())));
        q.cache_hits(ProviderId::AlphaVantage, Feature::Prices, 3, "3 quotes still fresh");
        q.cache_hits(ProviderId::AlphaVantage, Feature::Prices, 0, "none: not logged");
        let kinds: Vec<_> = log.recent().iter().map(|e| e.kind).collect();
        assert_eq!(kinds, [ApiLogKind::Call, ApiLogKind::Busy, ApiLogKind::Error, ApiLogKind::Cache]);
        let first = &log.recent()[0];
        assert!(first.message.starts_with("lookup X: got 1 ("), "{}", first.message);
        assert_eq!(first.feature, "identify");
        assert!(log.recent()[1].message.contains("sent again in 2.0 s"));
        assert_eq!(q.session(ProviderId::AlphaVantage), SessionStats { calls: 3, errors: 1, busy: 1, refused: 0, cache_hits: 3 });
        assert_eq!(q.session(ProviderId::Fmp), SessionStats::default());
        assert!(!q.lane_state(ProviderId::AlphaVantage).in_flight);
    }

    #[test]
    fn long_waits_and_refusals_are_logged() {
        let (q, clock, log) = setup_with_log();
        for _ in 0..5 {
            send(&q, Ok(0));
            clock.advance(Duration::from_secs(2));
        }
        assert!(matches!(send(&q, Ok(0)), Queued::Wait(d) if d > LOGGED_WAIT));
        let last = log.recent().last().cloned().unwrap();
        assert_eq!(last.kind, ApiLogKind::Wait);
        assert!(last.message.contains("per-minute limit (5 a minute)"), "{}", last.message);

        let tight = ProviderLimits { calls_per_day: 1, calls_per_minute: None };
        let r = q.send(ProviderId::Fmp, tight, Feature::Prices, ApiCost::ONE_CALL, "quote A", || Ok(0), |_| String::new()).unwrap();
        assert!(matches!(r, Queued::Sent(_)));
        clock.advance(Duration::from_secs(2));
        let r = q.send(ProviderId::Fmp, tight, Feature::Prices, ApiCost::ONE_CALL, "quote B", || Ok(0), |_| String::new()).unwrap();
        assert!(matches!(r, Queued::Refused(_)));
        assert_eq!(log.recent().last().unwrap().kind, ApiLogKind::Refused);
        assert_eq!(q.session(ProviderId::Fmp).refused, 1);
    }
}
