//! How a tracker has done, from its weekly adjusted closes (dividends included): returns over
//! 1, 3, 5 and 10 years and since the first price, volatility and the worst fall. Statistics,
//! so floats.

use chrono::{Months, NaiveDate};
use rust_decimal::prelude::ToPrimitive;

use crate::ports::Bar;

#[derive(Debug, Clone, PartialEq)]
pub struct Performance {
    pub first_date: NaiveDate,
    pub last_date: NaiveDate,
    pub last: f64,
    pub years: f64,
    /// Total return over the last year (0.12 = +12%).
    pub return_1y: Option<f64>,
    /// Yearly (annualised) returns.
    pub return_3y_pa: Option<f64>,
    pub return_5y_pa: Option<f64>,
    pub return_10y_pa: Option<f64>,
    pub since_start_pa: Option<f64>,
    /// Of weekly returns over the last 3 years (or all if shorter), a year.
    pub volatility: Option<f64>,
    /// Worst fall from a high, over the whole history (-0.34 = -34%), and when it bottomed.
    pub max_drawdown: f64,
    pub max_drawdown_date: NaiveDate,
    /// Below the highest price so far, now.
    pub from_high: f64,
}

/// Bars sorted by date with a positive price.
fn prices(bars: &[Bar]) -> Vec<(NaiveDate, f64)> {
    let mut p: Vec<(NaiveDate, f64)> = bars.iter().filter_map(|b| Some((b.date, b.adjusted_close.to_f64()?))).filter(|(_, x)| *x > 0.0).collect();
    p.sort_by_key(|(d, _)| *d);
    p
}

/// The price `years` before the last one: the last bar on or before that day, if the history
/// reaches back that far (within two weeks).
fn price_years_ago(p: &[(NaiveDate, f64)], years: u32) -> Option<f64> {
    let (last, _) = *p.last()?;
    let target = last.checked_sub_months(Months::new(12 * years))?;
    if p[0].0 > target + chrono::Duration::days(14) {
        return None;
    }
    p.iter().rev().find(|(d, _)| *d <= target).or(p.first()).map(|(_, x)| *x)
}

fn annualised(total: f64, years: f64) -> f64 {
    total.powf(1.0 / years) - 1.0
}

pub fn performance(bars: &[Bar]) -> Option<Performance> {
    let p = prices(bars);
    if p.len() < 2 {
        return None;
    }
    let (first_date, first) = p[0];
    let (last_date, last) = *p.last()?;
    let years = (last_date - first_date).num_days() as f64 / 365.25;
    let over = |n: u32| price_years_ago(&p, n).map(|then| annualised(last / then, n as f64));

    let recent = &p[p.len().saturating_sub(157)..];
    let rets: Vec<f64> = recent.windows(2).map(|w| (w[1].1 / w[0].1).ln()).collect();
    let volatility = (rets.len() >= 10).then(|| {
        let mean = rets.iter().sum::<f64>() / rets.len() as f64;
        let var = rets.iter().map(|r| (r - mean).powi(2)).sum::<f64>() / (rets.len() - 1) as f64;
        (var * 52.0).sqrt()
    });

    let (mut high, mut max_dd, mut dd_date) = (first, 0.0_f64, first_date);
    for (d, x) in &p {
        high = high.max(*x);
        let dd = x / high - 1.0;
        if dd < max_dd {
            (max_dd, dd_date) = (dd, *d);
        }
    }
    Some(Performance {
        first_date,
        last_date,
        last,
        years,
        return_1y: price_years_ago(&p, 1).map(|then| last / then - 1.0),
        return_3y_pa: over(3),
        return_5y_pa: over(5),
        return_10y_pa: over(10),
        since_start_pa: (years >= 1.0).then(|| annualised(last / first, years)),
        volatility,
        max_drawdown: max_dd,
        max_drawdown_date: dd_date,
        from_high: last / high - 1.0,
    })
}

#[cfg(test)]
mod tests {
    use rust_decimal::Decimal;
    use rust_decimal::prelude::FromPrimitive;

    use super::*;

    fn weekly(prices: &[f64]) -> Vec<Bar> {
        let start = NaiveDate::from_ymd_opt(2016, 1, 1).unwrap();
        prices
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let x = Decimal::from_f64(*p).unwrap();
                Bar { date: start + chrono::Duration::weeks(i as i64), close: x, adjusted_close: x }
            })
            .collect()
    }

    #[test]
    fn steady_growth_gives_the_same_yearly_return_over_every_period() {
        // +10% a year, compounded weekly, for 11 years
        let bars = weekly(&(0..=574).map(|w| 100.0 * 1.1_f64.powf(w as f64 * 7.0 / 365.25)).collect::<Vec<_>>());
        let p = performance(&bars).unwrap();
        for r in [p.return_1y, p.return_3y_pa, p.return_5y_pa, p.return_10y_pa, p.since_start_pa] {
            assert!((r.unwrap() - 0.10).abs() < 0.005, "{r:?}");
        }
        assert!(p.volatility.unwrap() < 1e-6 && p.max_drawdown == 0.0 && p.from_high == 0.0);
    }

    #[test]
    fn short_histories_and_falls() {
        // 2 years: up to 200, down to 120 (-40%), back to 150
        let mut v: Vec<f64> = (0..=40).map(|w| 100.0 + 2.5 * w as f64).collect();
        v.extend((1..=40).map(|w| 200.0 - 2.0 * w as f64));
        v.extend((1..=25).map(|w| 120.0 + 1.2 * w as f64));
        let p = performance(&weekly(&v)).unwrap();
        assert!(p.return_3y_pa.is_none() && p.return_5y_pa.is_none() && p.return_1y.is_some());
        assert!((p.max_drawdown + 0.40).abs() < 1e-9 && (p.from_high + 0.25).abs() < 1e-9);
        assert_eq!(p.max_drawdown_date, NaiveDate::from_ymd_opt(2016, 1, 1).unwrap() + chrono::Duration::weeks(80));
        assert!(p.volatility.unwrap() > 0.0);
        assert!(performance(&weekly(&[100.0])).is_none());
    }
}
