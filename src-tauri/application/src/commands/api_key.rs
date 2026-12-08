use std::sync::Arc;

use invest_core::ports::SecretStore;
use invest_core::value_objects::ProviderId;

use crate::AppError;

fn provider(id: &str) -> Result<ProviderId, AppError> {
    ProviderId::from_id(id).ok_or_else(|| AppError::invalid(format!("unknown provider \"{id}\"")))
}

/// Saves a provider's API key in the OS keychain.
pub struct SetApiKey {
    secrets: Arc<dyn SecretStore>,
}

impl SetApiKey {
    pub fn new(secrets: Arc<dyn SecretStore>) -> Self {
        Self { secrets }
    }

    pub fn execute(&self, provider_id: &str, key: &str) -> Result<(), AppError> {
        let p = provider(provider_id)?;
        let key = key.trim();
        if key.is_empty() || key.len() > 256 || key.chars().any(|c| c.is_whitespace() || c.is_control()) {
            return Err(AppError::invalid(format!("that doesn't look like a {} API key", p.name())));
        }
        Ok(self.secrets.set(p.api_key_secret(), key)?)
    }
}

/// Removes a provider's API key from the OS keychain.
pub struct ClearApiKey {
    secrets: Arc<dyn SecretStore>,
}

impl ClearApiKey {
    pub fn new(secrets: Arc<dyn SecretStore>) -> Self {
        Self { secrets }
    }

    pub fn execute(&self, provider_id: &str) -> Result<(), AppError> {
        Ok(self.secrets.delete(provider(provider_id)?.api_key_secret())?)
    }
}
