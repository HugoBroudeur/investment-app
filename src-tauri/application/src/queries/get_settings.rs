use std::sync::Arc;

use invest_core::ports::{Interval, MarketRequest, SecretSource, SecretStore, SettingsRepository};
use invest_core::value_objects::ProviderId;

use crate::AppError;
use crate::dto::{ProviderDto, SettingsDto};

/// The requests shown in Settings, with what each provider is asked first for.
const FIRST_FOR: [(MarketRequest, &str); 4] = [
    (MarketRequest::FindLseListing, "ticker lookups"),
    (MarketRequest::LatestQuote, "latest prices"),
    (MarketRequest::History(Interval::Weekly), "weekly and monthly histories"),
    (MarketRequest::History(Interval::Daily), "daily closes"),
];

pub struct GetSettings {
    settings: Arc<dyn SettingsRepository>,
    secrets: Arc<dyn SecretStore>,
    data_dir: String,
    /// Providers the app can fetch data from (those with an adapter).
    implemented: Vec<ProviderId>,
}

impl GetSettings {
    pub fn new(settings: Arc<dyn SettingsRepository>, secrets: Arc<dyn SecretStore>, data_dir: String, implemented: Vec<ProviderId>) -> Self {
        Self { settings, secrets, data_dir, implemented }
    }

    pub fn execute(&self) -> Result<SettingsDto, AppError> {
        let s = self.settings.load()?;
        let providers = ProviderId::ALL
            .iter()
            .map(|&p| {
                let l = s.limits_for(p);
                let d = p.default_limits();
                // A keychain that can't be read shows as "no key" rather than failing the page.
                let key = match self.secrets.get(p.api_key_secret()) {
                    Ok(Some(sec)) => match sec.source {
                        SecretSource::Keychain => "keychain",
                        SecretSource::Environment => "environment",
                    },
                    _ => "none",
                };
                ProviderDto {
                    id: p.id().into(),
                    name: p.name().into(),
                    key: key.into(),
                    calls_per_day: l.calls_per_day,
                    calls_per_minute: l.calls_per_minute,
                    default_calls_per_day: d.calls_per_day,
                    default_calls_per_minute: d.calls_per_minute,
                    implemented: self.implemented.contains(&p),
                    first_for: FIRST_FOR.iter().filter(|(r, _)| r.provider_order()[0] == p).map(|(_, label)| label.to_string()).collect(),
                }
            })
            .collect();
        Ok(SettingsDto { providers, data_dir: self.data_dir.clone() })
    }
}
