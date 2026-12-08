use std::collections::BTreeMap;

use super::{AlertSchedule, EmailSettings, StrategyId};
use crate::services::strategy_library::DEFAULT_FOLLOWED;
use crate::value_objects::{ProviderId, ProviderLimits};

/// The app's settings (secrets are not here: they live behind the `SecretStore` port).
#[derive(Debug, Clone, PartialEq)]
pub struct AppSettings {
    /// Limits per provider; a provider missing here uses its defaults.
    pub limits: BTreeMap<ProviderId, ProviderLimits>,
    /// The strategy I follow (drift and alerts are measured against it); None: the default (7Twelve).
    pub followed_strategy: Option<StrategyId>,
    /// Where alert emails go (the password is a secret).
    pub email: EmailSettings,
    pub alerts: AlertSchedule,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self { limits: BTreeMap::new(), followed_strategy: None, email: EmailSettings::default(), alerts: AlertSchedule::default() }
    }
}

impl AppSettings {
    pub fn followed(&self) -> StrategyId {
        self.followed_strategy.clone().unwrap_or_else(|| StrategyId::library(DEFAULT_FOLLOWED))
    }

    pub fn limits_for(&self, p: ProviderId) -> ProviderLimits {
        self.limits.get(&p).copied().unwrap_or_else(|| p.default_limits())
    }
}
