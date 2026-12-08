//! Secrets in the OS keychain (Secret Service on Linux: KWallet / GNOME Keyring), service
//! `investment-app`. When the keychain has no entry, a development fallback reads an
//! environment variable (`ALPHAVANTAGE_API_KEY`, `FMP_API_KEY`, `EODHD_API_KEY`).
//!
//! Error messages never include a secret's value.

use invest_core::ports::{PortError, Secret, SecretSource, SecretStore};

const SERVICE: &str = "investment-app";

/// Environment variables read when the keychain has no entry.
const ENV_FALLBACK: &[(&str, &str)] = &[("alpha_vantage_api_key", "ALPHAVANTAGE_API_KEY"), ("fmp_api_key", "FMP_API_KEY"), ("eodhd_api_key", "EODHD_API_KEY")];

pub struct KeyringSecretStore;

fn entry(name: &str) -> Result<keyring::Entry, PortError> {
    keyring::Entry::new(SERVICE, name).map_err(|e| PortError::Secrets(e.to_string()))
}

impl SecretStore for KeyringSecretStore {
    fn get(&self, name: &str) -> Result<Option<Secret>, PortError> {
        let from_keychain = match entry(name).and_then(|e| e.get_password().map_err(|e| PortError::Secrets(e.to_string()))) {
            Ok(v) => Some(v),
            Err(_) => None,
        };
        if let Some(value) = from_keychain {
            return Ok(Some(Secret { value, source: SecretSource::Keychain }));
        }
        let env = ENV_FALLBACK.iter().find(|(n, _)| *n == name).and_then(|(_, var)| std::env::var(var).ok());
        Ok(env.filter(|v| !v.trim().is_empty()).map(|v| Secret { value: v.trim().to_string(), source: SecretSource::Environment }))
    }

    fn set(&self, name: &str, value: &str) -> Result<(), PortError> {
        entry(name)?
            .set_password(value)
            .map_err(|e| PortError::Secrets(format!("couldn't save to the keychain (is KWallet / a Secret Service running?): {e}")))
    }

    fn delete(&self, name: &str) -> Result<(), PortError> {
        match entry(name)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(PortError::Secrets(e.to_string())),
        }
    }
}
