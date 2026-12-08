//! Alert rules: what to email me about. Checked by the scheduler while the app runs.

use std::time::SystemTime;

use rust_decimal::Decimal;

use crate::errors::DomainError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AlertCondition {
    /// A holding's price (in £) at or above this.
    PriceAbove { ticker: String, price_gbp: Decimal },
    /// A holding's price (in £) at or below this.
    PriceBelow { ticker: String, price_gbp: Decimal },
    /// The portfolio has drifted past the followed strategy's band: time to rebalance.
    Rebalance,
    /// The opportunity scan flagged a dip at least this strong (score 0–100).
    Dip { min_score: u32 },
}

impl AlertCondition {
    pub fn id(&self) -> &'static str {
        match self {
            AlertCondition::PriceAbove { .. } => "price_above",
            AlertCondition::PriceBelow { .. } => "price_below",
            AlertCondition::Rebalance => "rebalance",
            AlertCondition::Dip { .. } => "dip",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlertRule {
    pub id: Option<i64>,
    pub condition: AlertCondition,
    pub enabled: bool,
    /// Not sent again within this many hours of the last time.
    pub cooldown_hours: u32,
    pub last_sent: Option<SystemTime>,
}

impl AlertRule {
    pub fn validate(&self) -> Result<(), DomainError> {
        match &self.condition {
            AlertCondition::PriceAbove { ticker, price_gbp } | AlertCondition::PriceBelow { ticker, price_gbp } => {
                if ticker.trim().is_empty() {
                    return Err(DomainError::invalid("alert", "a price alert needs a ticker"));
                }
                if *price_gbp <= Decimal::ZERO {
                    return Err(DomainError::invalid("alert", "the price must be above zero"));
                }
            }
            AlertCondition::Dip { min_score } if *min_score > 100 => return Err(DomainError::invalid("alert", "the score goes from 0 to 100")),
            _ => {}
        }
        if self.cooldown_hours > 24 * 90 {
            return Err(DomainError::invalid("alert", "the cooldown is at most 90 days"));
        }
        Ok(())
    }
}

/// Where alerts go. The SMTP password is a secret (`smtp_password`), not here.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EmailSettings {
    pub smtp_host: String,
    pub smtp_port: u16,
    pub security: SmtpSecurity,
    pub username: String,
    pub from: String,
    pub to: String,
}

impl EmailSettings {
    pub fn is_set(&self) -> bool {
        !self.smtp_host.trim().is_empty() && !self.from.trim().is_empty() && !self.to.trim().is_empty()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SmtpSecurity {
    /// STARTTLS on port 587 (most providers).
    #[default]
    StartTls,
    /// TLS from the start, port 465.
    Tls,
}

/// When alerts are checked and sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AlertSchedule {
    pub enabled: bool,
    pub every_minutes: u32,
    /// No email between these hours (local time, start inclusive, end exclusive; may wrap past
    /// midnight). Alerts found then wait for the end.
    pub quiet_from_hour: Option<u32>,
    pub quiet_to_hour: Option<u32>,
    /// Refresh the portfolio's prices (API budget) before each check.
    pub refresh_prices: bool,
}

impl Default for AlertSchedule {
    fn default() -> Self {
        Self { enabled: false, every_minutes: 60, quiet_from_hour: Some(22), quiet_to_hour: Some(7), refresh_prices: false }
    }
}

pub const SMTP_PASSWORD_SECRET: &str = "smtp_password";
