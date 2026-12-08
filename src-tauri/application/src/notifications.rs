//! Email alerts: the SMTP settings (password in the keychain), the rules, and the check the
//! scheduler runs: evaluate the rules on what the app knows, and send one email with everything
//! that fired, unless it's quiet hours. Every email says why, with the data; the app never
//! places orders.

use std::str::FromStr;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use invest_core::entities::{AlertCondition, AlertRule, AlertSchedule, EmailSettings, SMTP_PASSWORD_SECRET, SmtpSecurity};
use invest_core::ports::{AlertEvent, AlertRepository, Clock, Email, Notifier, PortfolioRepository, SecretStore, SettingsRepository};
use invest_core::services::alerts::{AlertContext, evaluate, is_quiet};
use invest_core::services::email_presets::{self, EmailPreset};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::AppError;
use crate::strategies::Strategies;

/// Dips found by the opportunity scan (phase 5): (ticker, name, score 0–100, why).
pub trait DipSource: Send + Sync {
    fn dips(&self) -> Result<Vec<(String, String, u32, String)>, AppError>;
}

fn ms(t: SystemTime) -> u64 {
    t.duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// A known email provider, for the quick setup.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct EmailPresetDto {
    pub id: String,
    pub name: String,
    pub domains: Vec<String>,
    pub host: String,
    pub port: u16,
    pub security: String,
    pub password_page: String,
    pub steps: Vec<String>,
    pub note: Option<String>,
}

impl From<&EmailPreset> for EmailPresetDto {
    fn from(p: &EmailPreset) -> Self {
        Self {
            id: p.id.into(),
            name: p.name.into(),
            domains: p.domains.iter().map(|d| d.to_string()).collect(),
            host: p.host.into(),
            port: p.port,
            security: if p.security == SmtpSecurity::Tls { "tls".into() } else { "starttls".into() },
            password_page: p.password_page.into(),
            steps: p.steps.iter().map(|d| d.to_string()).collect(),
            note: p.note.map(str::to_string),
        }
    }
}

/// What the quick setup did: the settings are saved even when the test email failed.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct QuickSetupDto {
    pub settings: NotificationSettingsDto,
    pub sent: bool,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct NotificationSettingsDto {
    pub smtp_host: String,
    pub smtp_port: u16,
    /// starttls | tls
    pub security: String,
    pub username: String,
    pub from: String,
    pub to: String,
    /// Output only: is a password saved?
    #[serde(default)]
    pub password_set: bool,
    pub enabled: bool,
    pub every_minutes: u32,
    pub quiet_from_hour: Option<u32>,
    pub quiet_to_hour: Option<u32>,
    pub refresh_prices: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct AlertRuleDto {
    pub id: Option<i64>,
    /// price_above | price_below | rebalance | dip
    pub kind: String,
    pub ticker: Option<String>,
    pub price_gbp: Option<String>,
    pub min_score: Option<u32>,
    pub enabled: bool,
    pub cooldown_hours: u32,
    /// Output only.
    #[serde(default)]
    pub last_sent: Option<u64>,
    /// Output only: the rule in words.
    #[serde(default)]
    pub description: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct AlertEventDto {
    pub at: u64,
    pub subject: String,
    pub body: String,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct CheckDto {
    /// Rules that fired.
    pub fired: usize,
    pub sent: bool,
    pub message: String,
}

pub struct Notifications {
    settings: Arc<dyn SettingsRepository>,
    secrets: Arc<dyn SecretStore>,
    repo: Arc<dyn AlertRepository>,
    notifier: Arc<dyn Notifier>,
    portfolio: Arc<dyn PortfolioRepository>,
    strategies: Arc<Strategies>,
    dips: Option<Arc<dyn DipSource>>,
    clock: Arc<dyn Clock>,
}

const FOOTER: &str = "\n--\nSent by investment-app. Suggestions for you alone, not financial advice: the app never places orders. Place any order yourself on your Scottish Widows account.";

fn describe(c: &AlertCondition) -> String {
    match c {
        AlertCondition::PriceAbove { ticker, price_gbp } => format!("{ticker} at or above £{}", price_gbp.normalize()),
        AlertCondition::PriceBelow { ticker, price_gbp } => format!("{ticker} at or below £{}", price_gbp.normalize()),
        AlertCondition::Rebalance => "Portfolio outside the followed strategy's band".into(),
        AlertCondition::Dip { min_score } => format!("A dip in a stable instrument, score {min_score} or more"),
    }
}

fn rule_dto(r: &AlertRule) -> AlertRuleDto {
    let (ticker, price, score) = match &r.condition {
        AlertCondition::PriceAbove { ticker, price_gbp } | AlertCondition::PriceBelow { ticker, price_gbp } => (Some(ticker.clone()), Some(price_gbp.normalize().to_string()), None),
        AlertCondition::Rebalance => (None, None, None),
        AlertCondition::Dip { min_score } => (None, None, Some(*min_score)),
    };
    AlertRuleDto {
        id: r.id,
        kind: r.condition.id().into(),
        ticker,
        price_gbp: price,
        min_score: score,
        enabled: r.enabled,
        cooldown_hours: r.cooldown_hours,
        last_sent: r.last_sent.map(ms),
        description: describe(&r.condition),
    }
}

impl Notifications {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        settings: Arc<dyn SettingsRepository>,
        secrets: Arc<dyn SecretStore>,
        repo: Arc<dyn AlertRepository>,
        notifier: Arc<dyn Notifier>,
        portfolio: Arc<dyn PortfolioRepository>,
        strategies: Arc<Strategies>,
        dips: Option<Arc<dyn DipSource>>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self { settings, secrets, repo, notifier, portfolio, strategies, dips, clock }
    }

    pub fn schedule(&self) -> Result<AlertSchedule, AppError> {
        Ok(self.settings.load()?.alerts)
    }

    pub fn get(&self) -> Result<NotificationSettingsDto, AppError> {
        let s = self.settings.load()?;
        let (e, a) = (&s.email, &s.alerts);
        Ok(NotificationSettingsDto {
            smtp_host: e.smtp_host.clone(),
            smtp_port: e.smtp_port,
            security: match e.security {
                SmtpSecurity::Tls => "tls".into(),
                SmtpSecurity::StartTls => "starttls".into(),
            },
            username: e.username.clone(),
            from: e.from.clone(),
            to: e.to.clone(),
            password_set: self.secrets.get(SMTP_PASSWORD_SECRET)?.is_some(),
            enabled: a.enabled,
            every_minutes: a.every_minutes,
            quiet_from_hour: a.quiet_from_hour,
            quiet_to_hour: a.quiet_to_hour,
            refresh_prices: a.refresh_prices,
        })
    }

    pub fn update(&self, i: NotificationSettingsDto) -> Result<NotificationSettingsDto, AppError> {
        if !(5..=24 * 60).contains(&i.every_minutes) {
            return Err(AppError::invalid("check every 5 minutes to 24 hours"));
        }
        if i.quiet_from_hour.is_some_and(|h| h > 23) || i.quiet_to_hour.is_some_and(|h| h > 23) {
            return Err(AppError::invalid("quiet hours go from 0 to 23"));
        }
        let mut s = self.settings.load()?;
        s.email = EmailSettings {
            smtp_host: i.smtp_host.trim().into(),
            smtp_port: i.smtp_port,
            security: if i.security == "tls" { SmtpSecurity::Tls } else { SmtpSecurity::StartTls },
            username: i.username.trim().into(),
            from: i.from.trim().into(),
            to: i.to.trim().into(),
        };
        if i.enabled && !s.email.is_set() {
            return Err(AppError::invalid("set the SMTP server, from and to before turning alerts on"));
        }
        s.alerts = AlertSchedule { enabled: i.enabled, every_minutes: i.every_minutes, quiet_from_hour: i.quiet_from_hour, quiet_to_hour: i.quiet_to_hour, refresh_prices: i.refresh_prices };
        self.settings.save(&s)?;
        self.get()
    }

    pub fn set_password(&self, password: &str) -> Result<(), AppError> {
        if password.is_empty() || password.len() > 512 {
            return Err(AppError::invalid("that doesn't look like a password"));
        }
        Ok(self.secrets.set(SMTP_PASSWORD_SECRET, password)?)
    }

    pub fn presets(&self) -> Vec<EmailPresetDto> {
        email_presets::presets().iter().map(EmailPresetDto::from).collect()
    }

    /// One address for everything: the provider's server, the address as login, sender and
    /// recipient, the app password to the keychain (empty: keep the saved one); then a test
    /// email. The schedule and rules are left as they are.
    pub fn quick_setup(&self, address: &str, preset_id: &str, password: &str) -> Result<QuickSetupDto, AppError> {
        let address = address.trim();
        if !email_presets::looks_like_address(address) {
            return Err(AppError::invalid(format!("\"{address}\" doesn't look like an email address")));
        }
        let preset = email_presets::by_id(preset_id).ok_or_else(|| AppError::invalid(format!("unknown email provider \"{preset_id}\"")))?;
        let password: String = password.chars().filter(|c| !c.is_whitespace()).collect();
        if password.is_empty() && self.secrets.get(SMTP_PASSWORD_SECRET)?.is_none() {
            return Err(AppError::invalid(format!("paste the app password from {}", preset.name)));
        }
        let mut s = self.settings.load()?;
        s.email = EmailSettings {
            smtp_host: preset.host.into(),
            smtp_port: preset.port,
            security: preset.security,
            username: address.into(),
            from: address.into(),
            to: address.into(),
        };
        self.settings.save(&s)?;
        if !password.is_empty() {
            self.set_password(&password)?;
        }
        let (sent, message) = match self.send_test() {
            Ok(m) => (true, m),
            Err(e) => {
                let text = e.to_string();
                let lower = text.to_lowercase();
                let login = ["535", "534", "authentication", "credentials", "username and password"].iter().any(|k| lower.contains(k));
                (false, if login { format!("{} ({text})", preset.login_hint) } else { format!("Saved, but the test email failed: {text}") })
            }
        };
        Ok(QuickSetupDto { settings: self.get()?, sent, message })
    }

    pub fn clear_password(&self) -> Result<(), AppError> {
        Ok(self.secrets.delete(SMTP_PASSWORD_SECRET)?)
    }

    fn send(&self, email: &Email) -> Result<(), AppError> {
        let s = self.settings.load()?;
        let password = self.secrets.get(SMTP_PASSWORD_SECRET)?;
        Ok(self.notifier.send(&s.email, password.as_ref().map(|p| p.value.as_str()), email)?)
    }

    pub fn send_test(&self) -> Result<String, AppError> {
        let to = self.settings.load()?.email.to;
        self.send(&Email { subject: "Test from investment-app".into(), body: format!("This is a test: alerts will arrive like this.{FOOTER}") })?;
        Ok(format!("Sent to {to}: check your inbox (and the spam folder)."))
    }

    pub fn rules(&self) -> Result<Vec<AlertRuleDto>, AppError> {
        Ok(self.repo.list()?.iter().map(rule_dto).collect())
    }

    pub fn save_rule(&self, i: AlertRuleDto) -> Result<AlertRuleDto, AppError> {
        let price = || -> Result<Decimal, AppError> {
            let p = i.price_gbp.as_deref().unwrap_or("").trim().trim_start_matches('£');
            Decimal::from_str(p).map_err(|_| AppError::invalid(format!("\"{p}\" is not a price in £")))
        };
        let ticker = || i.ticker.clone().unwrap_or_default().trim().to_uppercase();
        let condition = match i.kind.as_str() {
            "price_above" => AlertCondition::PriceAbove { ticker: ticker(), price_gbp: price()? },
            "price_below" => AlertCondition::PriceBelow { ticker: ticker(), price_gbp: price()? },
            "rebalance" => AlertCondition::Rebalance,
            "dip" => AlertCondition::Dip { min_score: i.min_score.unwrap_or(60) },
            k => return Err(AppError::invalid(format!("unknown alert \"{k}\""))),
        };
        let last_sent = match i.id {
            Some(id) => self.repo.list()?.into_iter().find(|r| r.id == Some(id)).and_then(|r| r.last_sent),
            None => None,
        };
        let rule = AlertRule { id: i.id, condition, enabled: i.enabled, cooldown_hours: i.cooldown_hours, last_sent };
        rule.validate()?;
        let id = self.repo.save(&rule)?;
        Ok(rule_dto(&AlertRule { id: Some(id), ..rule }))
    }

    pub fn delete_rule(&self, id: i64) -> Result<(), AppError> {
        Ok(self.repo.delete(id)?)
    }

    pub fn recent(&self) -> Result<Vec<AlertEventDto>, AppError> {
        Ok(self.repo.recent(50)?.into_iter().map(|e| AlertEventDto { at: ms(e.at), subject: e.subject, body: e.body, error: e.error }).collect())
    }

    fn context(&self) -> Result<AlertContext, AppError> {
        let mut ctx = AlertContext::default();
        for h in self.portfolio.list()? {
            if let (Some(t), Some(q)) = (h.instrument.ticker.as_ref().filter(|t| !t.trim().is_empty()), h.price.as_ref()) {
                if let Some(p) = q.price.in_gbp() {
                    ctx.prices.push((t.trim().to_uppercase(), h.instrument.name.clone(), p.amount(), q.as_of.to_string()));
                }
            }
        }
        let d = self.strategies.drift()?;
        if d.needs_rebalancing {
            let lines = d
                .rows
                .iter()
                .filter(|r| r.outside_band)
                .map(|r| {
                    let trade: Decimal = r.trade.parse().unwrap_or_default();
                    format!(
                        "- {}: {}% now, target {}% ({} points): {} £{}",
                        r.label,
                        r.actual_pct,
                        r.target_pct,
                        r.drift_pct,
                        if trade > Decimal::ZERO { "buy" } else { "sell" },
                        trade.abs().round_dp(0)
                    )
                })
                .collect();
            ctx.drift = Some((d.strategy_name, d.max_drift_pct.parse().unwrap_or_default(), lines));
        }
        if let Some(src) = &self.dips {
            ctx.dips = src.dips()?;
        }
        Ok(ctx)
    }

    /// One check: evaluates the rules and emails what fired. `local_hour`: now, local (for the
    /// quiet hours). `manual`: "Check now" (ignores the quiet hours).
    pub fn check(&self, local_hour: u32, manual: bool) -> Result<CheckDto, AppError> {
        let s = self.settings.load()?;
        let now = self.clock.now();
        let rules = self.repo.list()?;
        if rules.iter().all(|r| !r.enabled) {
            return Ok(CheckDto { fired: 0, sent: false, message: "No alert rule is on.".into() });
        }
        let fired = evaluate(&rules, &self.context()?, now);
        if fired.is_empty() {
            return Ok(CheckDto { fired: 0, sent: false, message: "Nothing to tell: no rule fired.".into() });
        }
        if !manual && is_quiet(&s.alerts, local_hour) {
            return Ok(CheckDto { fired: fired.len(), sent: false, message: format!("{} alert(s) held: quiet hours until {}:00.", fired.len(), s.alerts.quiet_to_hour.unwrap_or(0)) });
        }
        let subject = if fired.len() == 1 { fired[0].title.clone() } else { format!("{} alerts: {}", fired.len(), fired.iter().map(|f| f.title.as_str()).collect::<Vec<_>>().join("; ")) };
        let body = fired.iter().map(|f| format!("{}\n{}", f.title, f.details.join("\n"))).collect::<Vec<_>>().join("\n\n") + FOOTER;
        let email = Email { subject: subject.chars().take(160).collect(), body };
        let result = self.send(&email);
        self.repo.record(&AlertEvent { at: now, subject: email.subject.clone(), body: email.body.clone(), error: result.as_ref().err().map(|e| e.to_string()) })?;
        match result {
            Ok(()) => {
                self.repo.mark_sent(&fired.iter().filter_map(|f| f.rule_id).collect::<Vec<_>>(), now)?;
                Ok(CheckDto { fired: fired.len(), sent: true, message: format!("Sent: {}", email.subject) })
            }
            Err(e) => Ok(CheckDto { fired: fired.len(), sent: false, message: format!("Couldn't send: {e}") }),
        }
    }
}
