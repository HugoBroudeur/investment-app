//! Dip detection: a big fall in something that is normally calm. From weekly adjusted closes
//! (dividends reinvested), measures how far the price is below its 52-week high and its 40-week
//! (≈ 200-day) average, how calm it normally is (volatility before the last quarter), and how
//! rare a fall this deep has been in its own history. Statistics, so floats.
//!
//! A suggestion with its reasons, not advice: a fall can be the start of a longer one.

use crate::ports::Bar;
use rust_decimal::prelude::ToPrimitive;

/// What counts as "stable": annualised volatility at most this, and at least this much history.
pub const MAX_STABLE_VOLATILITY: f64 = 0.25;
pub const MIN_YEARS: f64 = 5.0;
/// A dip: at least this far below the 52-week high…
pub const MIN_DROP: f64 = 0.10;
/// …and deeper than this share of its past weeks.
pub const MIN_RARITY: f64 = 0.80;

#[derive(Debug, Clone, PartialEq)]
pub struct DipAnalysis {
    pub weeks: usize,
    pub years: f64,
    pub last: f64,
    pub last_date: chrono::NaiveDate,
    pub high_52w: f64,
    /// 0.15 = 15% below the 52-week high.
    pub drop_from_high: f64,
    pub ma_40w: f64,
    /// Positive: below the 40-week average.
    pub below_ma: f64,
    /// Annualised volatility of weekly returns, before the last 13 weeks (up to 3 years).
    pub volatility: f64,
    /// Share of past weeks that were less far below their 52-week high than now (0–1).
    pub rarity: f64,
    /// Change over the last 4 weeks: still falling (< 0) or recovering.
    pub change_4w: f64,
    pub stable: bool,
    pub flagged: bool,
    /// 0–100: depth (40), rarity (40), calm (20).
    pub score: u32,
    pub reasons: Vec<String>,
}

fn pct(x: f64) -> String {
    format!("{:.1}%", x * 100.0)
}

/// Drawdown from the trailing 52-week high at each week (from week 52 on).
fn drawdowns(p: &[f64]) -> Vec<f64> {
    (51..p.len())
        .map(|i| {
            let hi = p[i + 1 - 52..=i].iter().cloned().fold(f64::MIN, f64::max);
            if hi > 0.0 { 1.0 - p[i] / hi } else { 0.0 }
        })
        .collect()
}

/// None with fewer than two years of weekly bars.
pub fn analyse(bars: &[Bar]) -> Option<DipAnalysis> {
    let p: Vec<f64> = bars.iter().filter_map(|b| b.adjusted_close.to_f64()).filter(|x| *x > 0.0).collect();
    if p.len() < 104 || p.len() != bars.len() {
        return None;
    }
    let n = p.len();
    let last = p[n - 1];
    let high_52w = p[n - 52..].iter().cloned().fold(f64::MIN, f64::max);
    let drop_from_high = 1.0 - last / high_52w;
    let ma_40w = p[n - 40..].iter().sum::<f64>() / 40.0;
    let below_ma = 1.0 - last / ma_40w;
    // normal volatility: up to 3 years of weekly log returns, ending a quarter ago
    let base = &p[n.saturating_sub(13 + 157)..n - 13];
    let r: Vec<f64> = base.windows(2).map(|w| (w[1] / w[0]).ln()).collect();
    let mean = r.iter().sum::<f64>() / r.len() as f64;
    let volatility = (r.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (r.len() as f64 - 1.0)).sqrt() * 52f64.sqrt();
    let dd = drawdowns(&p);
    let past = &dd[..dd.len() - 1];
    let rarity = if past.is_empty() { 0.0 } else { past.iter().filter(|d| **d < drop_from_high).count() as f64 / past.len() as f64 };
    let change_4w = last / p[n - 5] - 1.0;
    let years = (bars[n - 1].date - bars[0].date).num_days() as f64 / 365.25;
    let stable = volatility <= MAX_STABLE_VOLATILITY && years >= MIN_YEARS;
    let flagged = stable && drop_from_high >= MIN_DROP && rarity >= MIN_RARITY;
    let score = ((drop_from_high / 0.30).clamp(0.0, 1.0) * 40.0 + rarity * 40.0 + (1.0 - (volatility / 0.35).min(1.0)) * 20.0).round() as u32;

    let mut reasons = vec![format!("{} below its 52-week high", pct(drop_from_high))];
    if below_ma > 0.0 {
        reasons.push(format!("{} below its 40-week average", pct(below_ma)));
    }
    reasons.push(format!("deeper than {:.0}% of the weeks in its {:.0} years of history", rarity * 100.0, years.floor()));
    reasons.push(if volatility <= MAX_STABLE_VOLATILITY {
        format!("normally calm: {} volatility a year", pct(volatility))
    } else {
        format!("not calm: {} volatility a year (stable is {} or less)", pct(volatility), pct(MAX_STABLE_VOLATILITY))
    });
    if years < MIN_YEARS {
        reasons.push(format!("only {years:.1} years of history ({MIN_YEARS:.0} wanted)"));
    }
    reasons.push(if change_4w < 0.0 { format!("still falling: {} over 4 weeks", pct(change_4w)) } else { format!("up {} over the last 4 weeks", pct(change_4w)) });

    Some(DipAnalysis { weeks: n, years, last, last_date: bars[n - 1].date, high_52w, drop_from_high, ma_40w, below_ma, volatility, rarity, change_4w, stable, flagged, score, reasons })
}

#[cfg(test)]
mod tests {
    use chrono::{Duration, NaiveDate};
    use rust_decimal::Decimal;

    use super::*;

    fn bars(prices: &[f64]) -> Vec<Bar> {
        let d0 = NaiveDate::from_ymd_opt(2015, 1, 2).unwrap();
        prices
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let d = Decimal::from_f64_retain(*p).unwrap().round_dp(4);
                Bar { date: d0 + Duration::weeks(i as i64), close: d, adjusted_close: d }
            })
            .collect()
    }

    /// Calm growth with a small wiggle, `weeks` long.
    fn calm(weeks: usize) -> Vec<f64> {
        (0..weeks).map(|i| 100.0 * 1.0015f64.powi(i as i32) * (1.0 + 0.01 * ((i % 4) as f64 - 1.5))).collect()
    }

    #[test]
    fn a_rare_fall_in_a_calm_series_is_flagged() {
        let mut p = calm(400);
        let top = *p.last().unwrap();
        for i in 0..8 {
            p.push(top * (1.0 - 0.025 * (i + 1) as f64)); // −20% over 8 weeks
        }
        let a = analyse(&bars(&p)).unwrap();
        assert!(a.stable && a.flagged, "{a:?}");
        assert!((a.drop_from_high - 0.20).abs() < 0.02, "{}", a.drop_from_high);
        assert!(a.rarity > 0.99 && a.score >= 70, "{a:?}");
        assert!(a.reasons[0].ends_with("below its 52-week high") && a.reasons.last().unwrap().starts_with("still falling"));
    }

    #[test]
    fn calm_at_a_high_or_wild_or_short_is_not() {
        let a = analyse(&bars(&calm(400))).unwrap();
        assert!(!a.flagged && a.drop_from_high < 0.03);
        // ±12% a week swings: not stable, whatever the fall
        let mut wild: Vec<f64> = (0..400).map(|i| 100.0 * if i % 2 == 0 { 1.12 } else { 0.9 }).collect();
        wild.extend((1..=8).map(|i| 100.0 * (1.0 - 0.04 * i as f64)));
        let w = analyse(&bars(&wild)).unwrap();
        assert!(!w.stable && !w.flagged && w.reasons.iter().any(|r| r.starts_with("not calm")));
        assert!(analyse(&bars(&calm(100))).is_none());
        // 3 years: too short to call stable
        let mut short = calm(160);
        let top = *short.last().unwrap();
        short.extend((1..=8).map(|i| top * (1.0 - 0.025 * i as f64)));
        let s = analyse(&bars(&short)).unwrap();
        assert!(!s.stable && s.reasons.iter().any(|r| r.starts_with("only 3.")), "{:?}", s.reasons);
    }
}
