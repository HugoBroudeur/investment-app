//! The API budget: may a request be sent now, given the provider's limits and what was already
//! spent?
//!
//! Per day: every feature but price refreshes leaves a reserve, so looking things up never eats
//! the calls needed to keep the portfolio's prices current. Per minute: a request over the limit
//! waits until the oldest call of the last minute is a minute old.

use std::time::{Duration, SystemTime};

use crate::value_objects::{ApiCost, ProviderLimits};

/// What a call is for (its share of the budget).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Feature {
    /// Refreshing the portfolio's prices: may use the whole day's budget.
    Prices,
    /// Looking up tickers' names and kinds.
    Identify,
    /// "Test key" in Settings.
    KeyTest,
    /// Price histories, for backtests and the opportunity scan.
    History,
    Other,
}

impl Feature {
    pub const ALL: [Feature; 5] = [Feature::Prices, Feature::Identify, Feature::History, Feature::KeyTest, Feature::Other];

    pub fn from_id(id: &str) -> Option<Feature> {
        Self::ALL.into_iter().find(|f| f.id() == id)
    }

    pub fn id(self) -> &'static str {
        match self {
            Feature::Prices => "prices",
            Feature::Identify => "identify",
            Feature::KeyTest => "key_test",
            Feature::History => "history",
            Feature::Other => "other",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Feature::Prices => "price refresh",
            Feature::Identify => "ticker lookups",
            Feature::KeyTest => "key tests",
            Feature::History => "price history",
            Feature::Other => "other",
        }
    }
}

/// Calls kept for price refreshes: a fifth of the day, at most 5.
pub fn reserve(limits: ProviderLimits, feature: Feature) -> u32 {
    match feature {
        Feature::Prices => 0,
        _ => (limits.calls_per_day / 5).min(5),
    }
}

/// What has been spent.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Usage {
    /// Calls since the start of the provider's day.
    pub today: u32,
    /// Times of the calls in the last minute, oldest first.
    pub last_minute: Vec<SystemTime>,
}

impl Usage {
    pub fn last_call(&self) -> Option<SystemTime> {
        self.last_minute.last().copied()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    Go,
    /// Over the per-minute limit: try again after this long.
    Wait(Duration),
    /// Over the day's budget for this feature.
    Refused(String),
}

/// Calls this feature may still make today.
pub fn left_today(limits: ProviderLimits, usage: &Usage, feature: Feature) -> u32 {
    limits.calls_per_day.saturating_sub(reserve(limits, feature)).saturating_sub(usage.today)
}

/// `min_gap`: the shortest time between two calls (the provider's burst limit).
pub fn decide(limits: ProviderLimits, min_gap: Duration, usage: &Usage, cost: ApiCost, feature: Feature, now: SystemTime) -> Decision {
    if cost.calls == 0 {
        return Decision::Go;
    }
    if cost.calls > left_today(limits, usage, feature) {
        let kept = reserve(limits, feature);
        return Decision::Refused(format!(
            "today's API budget is used: {} of {} calls{}; it resets at midnight UTC",
            usage.today,
            limits.calls_per_day,
            if kept > 0 { format!(" ({kept} kept for price refreshes)") } else { String::new() }
        ));
    }
    if let Some(next) = usage.last_call().map(|t| t + min_gap).filter(|next| *next > now) {
        return Decision::Wait(next.duration_since(now).unwrap_or_default());
    }
    if let Some(per_minute) = limits.calls_per_minute {
        let in_minute = usage.last_minute.len() as u32;
        if in_minute + cost.calls > per_minute {
            // wait until enough of the last minute's calls are a minute old
            let free_at = usage.last_minute.get((in_minute + cost.calls - per_minute - 1) as usize).copied().unwrap_or(now) + Duration::from_secs(60);
            return Decision::Wait(free_at.duration_since(now).unwrap_or_default().max(Duration::from_secs(1)));
        }
    }
    Decision::Go
}

#[cfg(test)]
mod tests {
    use super::*;

    const AV: ProviderLimits = ProviderLimits { calls_per_day: 25, calls_per_minute: Some(5) };

    fn t(s: u64) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000 + s)
    }

    #[test]
    fn daily_budget_keeps_a_reserve_for_prices() {
        let u = Usage { today: 19, last_minute: vec![] };
        assert_eq!(reserve(AV, Feature::Identify), 5);
        assert_eq!(left_today(AV, &u, Feature::Identify), 1);
        assert_eq!(decide(AV, Duration::ZERO, &u, ApiCost::ONE_CALL, Feature::Identify, t(0)), Decision::Go);
        let u = Usage { today: 20, last_minute: vec![] };
        assert!(matches!(decide(AV, Duration::ZERO, &u, ApiCost::ONE_CALL, Feature::Identify, t(0)), Decision::Refused(r) if r.contains("20 of 25")));
        assert_eq!(decide(AV, Duration::ZERO, &u, ApiCost::ONE_CALL, Feature::Prices, t(0)), Decision::Go);
        let u = Usage { today: 25, last_minute: vec![] };
        assert!(matches!(decide(AV, Duration::ZERO, &u, ApiCost::ONE_CALL, Feature::Prices, t(0)), Decision::Refused(_)));
        assert_eq!(decide(AV, Duration::ZERO, &u, ApiCost::FREE, Feature::Prices, t(0)), Decision::Go);
    }

    #[test]
    fn per_minute_limit_waits_for_the_oldest_call() {
        let u = Usage { today: 5, last_minute: vec![t(0), t(10), t(20), t(30), t(40)] };
        assert_eq!(decide(AV, Duration::ZERO, &u, ApiCost::ONE_CALL, Feature::Identify, t(45)), Decision::Wait(Duration::from_secs(15)));
        let u = Usage { today: 4, last_minute: vec![t(0), t(10), t(20), t(30)] };
        assert_eq!(decide(AV, Duration::ZERO, &u, ApiCost::ONE_CALL, Feature::Identify, t(45)), Decision::Go);
        let no_minute_limit = ProviderLimits { calls_per_minute: None, ..AV };
        let u = Usage { today: 5, last_minute: vec![t(0); 5] };
        assert_eq!(decide(no_minute_limit, Duration::ZERO, &u, ApiCost::ONE_CALL, Feature::Identify, t(1)), Decision::Go);
    }

    #[test]
    fn calls_are_spaced_by_the_burst_limit() {
        let gap = Duration::from_millis(1500);
        let u = Usage { today: 1, last_minute: vec![t(10)] };
        assert_eq!(decide(AV, gap, &u, ApiCost::ONE_CALL, Feature::Identify, t(10)), Decision::Wait(gap));
        assert_eq!(decide(AV, gap, &u, ApiCost::ONE_CALL, Feature::Identify, t(11)), Decision::Wait(Duration::from_millis(500)));
        assert_eq!(decide(AV, gap, &u, ApiCost::ONE_CALL, Feature::Identify, t(12)), Decision::Go);
    }
}
