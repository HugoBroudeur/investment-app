//! Settings kept in `<data dir>/settings.json`. The file's shape is this adapter's business:
//! it maps to and from the domain's `AppSettings`.

use std::collections::BTreeMap;
use std::path::PathBuf;

use invest_core::entities::{AlertSchedule, AppSettings, EmailSettings, SmtpSecurity, StrategyId};
use invest_core::ports::{PortError, SettingsRepository};
use invest_core::value_objects::{ProviderId, ProviderLimits};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Default)]
struct LimitsFile {
    calls_per_day: u32,
    #[serde(default)]
    calls_per_minute: Option<u32>,
}

#[derive(Serialize, Deserialize, Default)]
struct EmailFile {
    #[serde(default)]
    smtp_host: String,
    #[serde(default)]
    smtp_port: u16,
    /// starttls | tls
    #[serde(default)]
    security: String,
    #[serde(default)]
    username: String,
    #[serde(default)]
    from: String,
    #[serde(default)]
    to: String,
}

#[derive(Serialize, Deserialize)]
struct AlertsFile {
    #[serde(default)]
    enabled: bool,
    #[serde(default = "default_every")]
    every_minutes: u32,
    #[serde(default)]
    quiet_from_hour: Option<u32>,
    #[serde(default)]
    quiet_to_hour: Option<u32>,
    #[serde(default)]
    refresh_prices: bool,
}

fn default_every() -> u32 {
    60
}

#[derive(Serialize, Deserialize, Default)]
struct SettingsFile {
    #[serde(default)]
    limits: BTreeMap<String, LimitsFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    followed_strategy: Option<String>,
    #[serde(default)]
    email: Option<EmailFile>,
    #[serde(default)]
    alerts: Option<AlertsFile>,
}

pub struct JsonSettingsRepository {
    path: PathBuf,
}

impl JsonSettingsRepository {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }
}

fn storage(e: impl std::fmt::Display) -> PortError {
    PortError::Storage(format!("settings: {e}"))
}

impl SettingsRepository for JsonSettingsRepository {
    fn load(&self) -> Result<AppSettings, PortError> {
        let file: SettingsFile = match std::fs::read_to_string(&self.path) {
            Ok(s) => serde_json::from_str(&s).map_err(storage)?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => SettingsFile::default(),
            Err(e) => return Err(storage(e)),
        };
        Ok(AppSettings {
            limits: file
                .limits
                .into_iter()
                .filter_map(|(k, v)| Some((ProviderId::from_id(&k)?, ProviderLimits { calls_per_day: v.calls_per_day, calls_per_minute: v.calls_per_minute })))
                .collect(),
            followed_strategy: file.followed_strategy.map(StrategyId),
            email: file
                .email
                .map(|e| EmailSettings {
                    smtp_host: e.smtp_host,
                    smtp_port: e.smtp_port,
                    security: if e.security == "tls" { SmtpSecurity::Tls } else { SmtpSecurity::StartTls },
                    username: e.username,
                    from: e.from,
                    to: e.to,
                })
                .unwrap_or_default(),
            alerts: file
                .alerts
                .map(|a| AlertSchedule { enabled: a.enabled, every_minutes: a.every_minutes.max(5), quiet_from_hour: a.quiet_from_hour, quiet_to_hour: a.quiet_to_hour, refresh_prices: a.refresh_prices })
                .unwrap_or_default(),
        })
    }

    fn save(&self, s: &AppSettings) -> Result<(), PortError> {
        let file = SettingsFile {
            limits: s
                .limits
                .iter()
                .map(|(p, l)| (p.id().to_string(), LimitsFile { calls_per_day: l.calls_per_day, calls_per_minute: l.calls_per_minute }))
                .collect(),
            followed_strategy: s.followed_strategy.as_ref().map(|id| id.0.clone()),
            email: Some(EmailFile {
                smtp_host: s.email.smtp_host.clone(),
                smtp_port: s.email.smtp_port,
                security: match s.email.security {
                    SmtpSecurity::Tls => "tls".into(),
                    SmtpSecurity::StartTls => "starttls".into(),
                },
                username: s.email.username.clone(),
                from: s.email.from.clone(),
                to: s.email.to.clone(),
            }),
            alerts: Some(AlertsFile {
                enabled: s.alerts.enabled,
                every_minutes: s.alerts.every_minutes,
                quiet_from_hour: s.alerts.quiet_from_hour,
                quiet_to_hour: s.alerts.quiet_to_hour,
                refresh_prices: s.alerts.refresh_prices,
            }),
        };
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir).map_err(storage)?;
        }
        // write then rename, so a crash never leaves half a file
        let tmp = self.path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(&file).map_err(storage)?).map_err(storage)?;
        std::fs::rename(&tmp, &self.path).map_err(storage)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_file_gives_defaults_and_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let repo = JsonSettingsRepository::new(dir.path().join("settings.json"));
        assert_eq!(repo.load().unwrap(), AppSettings::default());
        let mut s = AppSettings { followed_strategy: Some(StrategyId::own(2)), ..Default::default() };
        s.email = EmailSettings { smtp_host: "smtp.example.org".into(), smtp_port: 465, security: SmtpSecurity::Tls, username: "me".into(), from: "me@example.org".into(), to: "me@example.org".into() };
        s.alerts = AlertSchedule { enabled: true, every_minutes: 30, quiet_from_hour: None, quiet_to_hour: None, refresh_prices: true };
        s.limits.insert(ProviderId::AlphaVantage, ProviderLimits { calls_per_day: 75, calls_per_minute: None });
        repo.save(&s).unwrap();
        assert_eq!(repo.load().unwrap(), s);
    }

    #[test]
    fn an_older_file_with_a_chosen_provider_still_loads() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, r#"{"active_provider":"stooq","limits":{"stooq":{"calls_per_day":50},"eodhd":{"calls_per_day":15}}}"#).unwrap();
        let s = JsonSettingsRepository::new(path).load().unwrap();
        assert_eq!(s.limits.len(), 1, "unknown providers are dropped");
        assert_eq!(s.limits_for(ProviderId::Eodhd).calls_per_day, 15);
    }
}
