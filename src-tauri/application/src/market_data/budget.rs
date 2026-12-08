use std::sync::Arc;
use std::time::{Duration, SystemTime};

use chrono::{DateTime, Utc};
use invest_core::ports::{BudgetLedger, Clock, SettingsRepository};
use invest_core::services::budget::{Feature, Usage, left_today, reserve};
use invest_core::value_objects::{ProviderId, ProviderLimits};
use serde::Serialize;

use super::registry::ProviderRegistry;
use crate::AppError;

/// Start of the provider's day: midnight UTC.
pub fn day_start(now: SystemTime) -> SystemTime {
    let d: DateTime<Utc> = now.into();
    d.date_naive().and_hms_opt(0, 0, 0).map(|t| t.and_utc().into()).unwrap_or(now)
}

/// What a provider's budget has spent.
pub fn usage(ledger: &dyn BudgetLedger, provider: ProviderId, now: SystemTime) -> Result<Usage, AppError> {
    let today = ledger.calls_since(provider, day_start(now))?;
    let minute_ago = now - Duration::from_secs(60);
    Ok(Usage { today: today.len() as u32, last_minute: today.into_iter().filter(|t| *t > minute_ago).collect() })
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ApiBudgetDto {
    pub provider: String,
    pub provider_name: String,
    pub calls_per_day: u32,
    pub calls_per_minute: Option<u32>,
    pub used_today: u32,
    /// Left for price refreshes (the whole day).
    pub left_today: u32,
    /// Left for lookups (the day minus the reserve for prices).
    pub left_for_lookups: u32,
    pub reserved_for_prices: u32,
}

/// The budget of all the providers with a key together, for the top bar (provider `all`,
/// named after them: "Alpha Vantage + EODHD"). None has a key: provider `none`, all zeros.
pub struct GetApiBudget {
    settings: Arc<dyn SettingsRepository>,
    ledger: Arc<dyn BudgetLedger>,
    providers: ProviderRegistry,
    clock: Arc<dyn Clock>,
}

impl GetApiBudget {
    pub fn new(settings: Arc<dyn SettingsRepository>, ledger: Arc<dyn BudgetLedger>, providers: ProviderRegistry, clock: Arc<dyn Clock>) -> Self {
        Self { settings, ledger, providers, clock }
    }

    pub fn execute(&self) -> Result<ApiBudgetDto, AppError> {
        let s = self.settings.load()?;
        let now = self.clock.now();
        let mut total = ApiBudgetDto { provider: "none".into(), provider_name: "no API key".into(), calls_per_day: 0, calls_per_minute: None, used_today: 0, left_today: 0, left_for_lookups: 0, reserved_for_prices: 0 };
        let mut names = Vec::new();
        for p in self.providers.all().filter(|p| p.has_key()).map(|p| p.id()) {
            let d = budget_dto(p, s.limits_for(p), &usage(self.ledger.as_ref(), p, now)?);
            names.push(p.name());
            total.calls_per_day += d.calls_per_day;
            total.used_today += d.used_today;
            total.left_today += d.left_today;
            total.left_for_lookups += d.left_for_lookups;
            total.reserved_for_prices += d.reserved_for_prices;
        }
        if !names.is_empty() {
            total.provider = "all".into();
            total.provider_name = names.join(" + ");
        }
        Ok(total)
    }
}

pub(super) fn budget_dto(p: ProviderId, limits: ProviderLimits, u: &Usage) -> ApiBudgetDto {
    ApiBudgetDto {
        provider: p.id().into(),
        provider_name: p.name().into(),
        calls_per_day: limits.calls_per_day,
        calls_per_minute: limits.calls_per_minute,
        used_today: u.today,
        left_today: left_today(limits, u, Feature::Prices),
        left_for_lookups: left_today(limits, u, Feature::Identify),
        reserved_for_prices: reserve(limits, Feature::Identify),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_start_at_midnight_utc() {
        let t = SystemTime::UNIX_EPOCH + Duration::from_secs(86_400 * 3 + 3_600 * 5);
        assert_eq!(day_start(t), SystemTime::UNIX_EPOCH + Duration::from_secs(86_400 * 3));
    }
}
