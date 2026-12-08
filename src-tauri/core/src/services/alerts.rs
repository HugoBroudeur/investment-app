//! Which alert rules fire, given what the app knows now (prices held, drift, dips found), and
//! whether an email may go now (cooldown, quiet hours).

use std::time::{Duration, SystemTime};

use rust_decimal::Decimal;

use crate::entities::{AlertCondition, AlertRule, AlertSchedule};

/// What a check knows.
#[derive(Debug, Clone, Default)]
pub struct AlertContext {
    /// Ticker → (holding name, price in £, price date).
    pub prices: Vec<(String, String, Decimal, String)>,
    /// The drift summary when outside the band: (strategy, max drift in points, the lines).
    pub drift: Option<(String, Decimal, Vec<String>)>,
    /// Dips found by the opportunity scan: (ticker, name, score 0–100, why).
    pub dips: Vec<(String, String, u32, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fired {
    pub rule_id: Option<i64>,
    /// One line for the subject.
    pub title: String,
    /// The reasoning and data behind it.
    pub details: Vec<String>,
}

pub fn in_cooldown(rule: &AlertRule, now: SystemTime) -> bool {
    rule.last_sent.is_some_and(|t| now.duration_since(t).is_ok_and(|d| d < Duration::from_secs(rule.cooldown_hours as u64 * 3600)))
}

/// Is `hour` (0–23, local) inside the quiet hours?
pub fn is_quiet(s: &AlertSchedule, hour: u32) -> bool {
    match (s.quiet_from_hour, s.quiet_to_hour) {
        (Some(a), Some(b)) if a == b => false,
        (Some(a), Some(b)) if a < b => hour >= a && hour < b,
        (Some(a), Some(b)) => hour >= a || hour < b,
        _ => false,
    }
}

fn gbp(d: Decimal) -> String {
    format!("£{}", d.round_dp(4).normalize())
}

/// The rules that fire now (enabled, out of cooldown, condition met).
pub fn evaluate(rules: &[AlertRule], ctx: &AlertContext, now: SystemTime) -> Vec<Fired> {
    let mut out = Vec::new();
    for r in rules.iter().filter(|r| r.enabled && !in_cooldown(r, now)) {
        let price = |t: &str| ctx.prices.iter().find(|(tk, ..)| tk.eq_ignore_ascii_case(t));
        match &r.condition {
            AlertCondition::PriceAbove { ticker, price_gbp } => {
                if let Some((ticker, name, p, day)) = price(ticker).filter(|(_, _, p, _)| p >= price_gbp) {
                    out.push(Fired {
                        rule_id: r.id,
                        title: format!("{ticker} at {} (at or above {})", gbp(*p), gbp(*price_gbp)),
                        details: vec![format!("{name} ({ticker}): {} on {day}, your threshold was {} or more.", gbp(*p), gbp(*price_gbp)), "If you want to sell, place the order yourself on Scottish Widows.".into()],
                    });
                }
            }
            AlertCondition::PriceBelow { ticker, price_gbp } => {
                if let Some((ticker, name, p, day)) = price(ticker).filter(|(_, _, p, _)| p <= price_gbp) {
                    out.push(Fired {
                        rule_id: r.id,
                        title: format!("{ticker} at {} (at or below {})", gbp(*p), gbp(*price_gbp)),
                        details: vec![format!("{name} ({ticker}): {} on {day}, your threshold was {} or less.", gbp(*p), gbp(*price_gbp)), "If you want to buy, place the order yourself on Scottish Widows.".into()],
                    });
                }
            }
            AlertCondition::Rebalance => {
                if let Some((strategy, max, lines)) = &ctx.drift {
                    let mut details = vec![format!("Your portfolio is up to {} points away from {strategy}'s targets:", max.round_dp(1))];
                    details.extend(lines.iter().cloned());
                    out.push(Fired { rule_id: r.id, title: format!("Time to rebalance ({strategy})"), details });
                }
            }
            AlertCondition::Dip { min_score } => {
                let dips: Vec<_> = ctx.dips.iter().filter(|d| d.2 >= *min_score).collect();
                if !dips.is_empty() {
                    out.push(Fired {
                        rule_id: r.id,
                        title: format!("{} dip{} in stable instruments", dips.len(), if dips.len() == 1 { "" } else { "s" }),
                        details: dips.iter().map(|(t, n, s, why)| format!("{n} ({t}), score {s}: {why}")).collect(),
                    });
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use rust_decimal::dec;

    use super::*;

    fn rule(c: AlertCondition) -> AlertRule {
        AlertRule { id: Some(1), condition: c, enabled: true, cooldown_hours: 24, last_sent: None }
    }

    #[test]
    fn thresholds_cooldown_and_quiet_hours() {
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000);
        let ctx = AlertContext { prices: vec![("VUSA".into(), "Vanguard S&P 500".into(), dec!(91), "2026-11-27".into())], ..Default::default() };
        let above = rule(AlertCondition::PriceAbove { ticker: "vusa".into(), price_gbp: dec!(90) });
        let below = rule(AlertCondition::PriceBelow { ticker: "VUSA".into(), price_gbp: dec!(80) });
        let fired = evaluate(&[above.clone(), below], &ctx, now);
        assert_eq!(fired.len(), 1);
        assert_eq!(fired[0].title, "VUSA at £91 (at or above £90)");
        let recent = AlertRule { last_sent: Some(now - Duration::from_secs(3600)), ..above.clone() };
        assert!(evaluate(&[recent], &ctx, now).is_empty(), "sent an hour ago, cooldown 24 h");
        assert!(evaluate(&[AlertRule { enabled: false, ..above }], &ctx, now).is_empty());

        let s = AlertSchedule { quiet_from_hour: Some(22), quiet_to_hour: Some(7), ..Default::default() };
        assert!(is_quiet(&s, 23) && is_quiet(&s, 3) && !is_quiet(&s, 7) && !is_quiet(&s, 12));
        let day = AlertSchedule { quiet_from_hour: Some(9), quiet_to_hour: Some(17), ..s };
        assert!(is_quiet(&day, 9) && !is_quiet(&day, 17));
    }

    #[test]
    fn rebalance_and_dips() {
        let now = SystemTime::UNIX_EPOCH;
        let ctx = AlertContext {
            drift: Some(("7Twelve".into(), dec!(6.2), vec!["US equity: 22.9% (target 16.7%) → sell £3,245".into()])),
            dips: vec![("ULVR".into(), "Unilever".into(), 72, "−18% from its 52-week high".into()), ("X".into(), "X".into(), 30, "small".into())],
            ..Default::default()
        };
        let f = evaluate(&[rule(AlertCondition::Rebalance), rule(AlertCondition::Dip { min_score: 60 })], &ctx, now);
        assert_eq!(f[0].title, "Time to rebalance (7Twelve)");
        assert_eq!((f[1].title.as_str(), f[1].details.len()), ("1 dip in stable instruments", 1));
    }
}
