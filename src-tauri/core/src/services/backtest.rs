//! Backtests: how a set of target weights would have grown, month by month, with rebalancing
//! back to the targets whenever an asset class drifts past the band. Floats are fine here: this
//! is statistics, not money held.
//!
//! Each asset class is stood for by one price history (monthly adjusted closes, so dividends are
//! reinvested). Every strategy compared runs over the same months.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use rust_decimal::prelude::ToPrimitive;

use crate::ports::Bar;
use crate::value_objects::AssetClass;

/// (year, month)
pub type Month = (i32, u32);

/// Monthly prices of one asset class (the last bar of each month).
pub type MonthlyPrices = BTreeMap<Month, f64>;

pub fn monthly(bars: &[Bar]) -> MonthlyPrices {
    use chrono::Datelike;
    // bars are oldest first: a later bar of the same month replaces an earlier one
    bars.iter().filter_map(|b| Some(((b.date.year(), b.date.month()), b.adjusted_close.to_f64()?))).filter(|(_, p)| *p > 0.0).collect()
}

/// The months every one of these price series has, from `from` on.
pub fn common_months<'a>(series: impl IntoIterator<Item = &'a MonthlyPrices>, from: Option<Month>) -> Vec<Month> {
    let mut it = series.into_iter();
    let Some(first) = it.next() else { return vec![] };
    let mut months: BTreeSet<Month> = first.keys().copied().collect();
    for s in it {
        months.retain(|m| s.contains_key(m));
    }
    months.into_iter().filter(|m| from.is_none_or(|f| *m >= f)).collect()
}

#[derive(Debug, Clone, PartialEq)]
pub struct BacktestResult {
    /// Value at the end of each month, starting at 1.0 on the first month.
    pub values: Vec<f64>,
    /// Compound annual growth rate (0.07 = 7% a year).
    pub cagr: f64,
    /// Annualised standard deviation of the monthly returns.
    pub volatility: f64,
    /// The largest fall from a high, as a positive share (0.25 = −25%).
    pub max_drawdown: f64,
    /// (annual mean return − risk-free) / volatility.
    pub sharpe: Option<f64>,
    pub rebalances: u32,
}

/// Runs `weights` (shares adding up to 1) over `months`, which every class's prices must cover.
/// `band`: rebalance when a class is this far from its weight (0.05 = 5 points; 0 = monthly).
/// `risk_free`: annual rate for the Sharpe ratio.
pub fn backtest(weights: &[(AssetClass, f64)], prices: &HashMap<AssetClass, MonthlyPrices>, months: &[Month], band: f64, risk_free: f64) -> Option<BacktestResult> {
    if months.len() < 2 || weights.is_empty() {
        return None;
    }
    let price = |c: AssetClass, m: Month| prices.get(&c).and_then(|p| p.get(&m)).copied();
    let total_w: f64 = weights.iter().map(|(_, w)| w).sum();
    if total_w <= 0.0 {
        return None;
    }
    let w: Vec<(AssetClass, f64)> = weights.iter().map(|(c, x)| (*c, x / total_w)).collect();
    let mut held: Vec<f64> = w.iter().map(|(_, x)| *x).collect();
    let mut values = vec![1.0];
    let mut rebalances = 0;
    for pair in months.windows(2) {
        for (i, (c, _)) in w.iter().enumerate() {
            let (a, b) = (price(*c, pair[0])?, price(*c, pair[1])?);
            held[i] *= b / a;
        }
        let v: f64 = held.iter().sum();
        values.push(v);
        if w.iter().enumerate().any(|(i, (_, x))| (held[i] / v - x).abs() > band) {
            for (i, (_, x)) in w.iter().enumerate() {
                held[i] = v * x;
            }
            rebalances += 1;
        }
    }
    let returns: Vec<f64> = values.windows(2).map(|p| p[1] / p[0] - 1.0).collect();
    let n = returns.len() as f64;
    let mean = returns.iter().sum::<f64>() / n;
    let var = if n > 1.0 { returns.iter().map(|r| (r - mean).powi(2)).sum::<f64>() / (n - 1.0) } else { 0.0 };
    let volatility = var.sqrt() * 12f64.sqrt();
    let end = *values.last()?;
    let cagr = end.powf(12.0 / n) - 1.0;
    let mut peak = f64::MIN;
    let mut max_drawdown: f64 = 0.0;
    for v in &values {
        peak = peak.max(*v);
        max_drawdown = max_drawdown.max(1.0 - v / peak);
    }
    let sharpe = (volatility > 1e-9).then(|| (mean * 12.0 - risk_free) / volatility);
    Some(BacktestResult { values, cagr, volatility, max_drawdown, sharpe, rebalances })
}

/// The annual growth of one price series over `months` (for a risk-free rate from a cash fund).
pub fn annual_growth(prices: &MonthlyPrices, months: &[Month]) -> Option<f64> {
    let (a, b) = (prices.get(months.first()?)?, prices.get(months.last()?)?);
    let n = (months.len() - 1) as f64;
    (n > 0.0).then(|| (b / a).powf(12.0 / n) - 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn series(start: f64, growth: &[f64]) -> MonthlyPrices {
        let mut p = start;
        let mut out = BTreeMap::new();
        out.insert((2020, 1), p);
        for (i, g) in growth.iter().enumerate() {
            p *= 1.0 + g;
            out.insert((2020 + (i as i32 + 1) / 12, ((i + 1) % 12 + 1) as u32), p);
        }
        out
    }

    #[test]
    fn one_asset_growing_one_percent_a_month() {
        let p = HashMap::from([(AssetClass::GlobalEquity, series(100.0, &[0.01; 24]))]);
        let months = common_months(p.values(), None);
        assert_eq!(months.len(), 25);
        let r = backtest(&[(AssetClass::GlobalEquity, 1.0)], &p, &months, 0.05, 0.0).unwrap();
        assert!((r.values.last().unwrap() - 1.01f64.powi(24)).abs() < 1e-9);
        assert!((r.cagr - (1.01f64.powi(12) - 1.0)).abs() < 1e-9);
        assert!(r.volatility < 1e-9 && r.max_drawdown == 0.0 && r.sharpe.is_none());
    }

    #[test]
    fn rebalancing_drawdown_and_common_months() {
        // equity doubles then halves; bonds flat
        let eq = series(100.0, &[0.5, 0.33333333, -0.5, 0.0]);
        let bonds = series(50.0, &[0.0; 6]);
        let p = HashMap::from([(AssetClass::GlobalEquity, eq), (AssetClass::GovernmentBonds, bonds)]);
        let months = common_months(p.values(), None);
        assert_eq!(months.len(), 5, "only the months both have");
        let w = [(AssetClass::GlobalEquity, 0.5), (AssetClass::GovernmentBonds, 0.5)];
        let banded = backtest(&w, &p, &months, 0.05, 0.0).unwrap();
        let never = backtest(&w, &p, &months, 1.0, 0.0).unwrap();
        assert!(banded.rebalances >= 2 && never.rebalances == 0);
        // never rebalanced: 0.5 × (1 + 1) at the end = 1.0 → equity back where it started
        assert!((never.values.last().unwrap() - 1.0).abs() < 1e-6);
        assert!(never.max_drawdown > 0.3 && never.max_drawdown < 0.34, "{}", never.max_drawdown);
        assert!(banded.max_drawdown < never.max_drawdown, "rebalancing took profits before the fall");
        assert_eq!(common_months(p.values(), Some((2020, 3))).first(), Some(&(2020, 3)));
    }
}
