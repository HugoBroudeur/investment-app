use std::sync::Arc;

use invest_core::ports::SettingsRepository;
use invest_core::value_objects::{ProviderId, ProviderLimits};

use crate::AppError;
use crate::dto::SettingsInput;

pub struct UpdateSettings {
    settings: Arc<dyn SettingsRepository>,
}

impl UpdateSettings {
    pub fn new(settings: Arc<dyn SettingsRepository>) -> Self {
        Self { settings }
    }

    pub fn execute(&self, input: SettingsInput) -> Result<(), AppError> {
        let mut s = self.settings.load()?;
        for l in input.limits {
            let p = ProviderId::from_id(&l.provider).ok_or_else(|| AppError::invalid(format!("unknown provider \"{}\"", l.provider)))?;
            if l.calls_per_day == 0 {
                return Err(AppError::invalid(format!("{}: calls per day must be at least 1", p.name())));
            }
            let limits = ProviderLimits { calls_per_day: l.calls_per_day, calls_per_minute: l.calls_per_minute.filter(|&n| n > 0) };
            if limits == p.default_limits() {
                s.limits.remove(&p);
            } else {
                s.limits.insert(p, limits);
            }
        }
        Ok(self.settings.save(&s)?)
    }
}
