//! Price histories: when a cached one is due again, and cleaning what providers send.

use std::time::{Duration, SystemTime};

use rust_decimal::Decimal;

use crate::ports::{Bar, Interval};

/// How long a fetched history is good for. The last bar is the current (unfinished) week or
/// month: weekly histories are fetched again each day (dips need the latest week), monthly ones
/// each week (backtests only need finished months).
pub fn fresh_for(interval: Interval) -> Duration {
    match interval {
        Interval::Daily | Interval::Weekly => Duration::from_secs(20 * 3600),
        Interval::Monthly => Duration::from_secs(7 * 86_400),
    }
}

pub fn is_fresh(interval: Interval, fetched_at: SystemTime, now: SystemTime) -> bool {
    now.duration_since(fetched_at).is_ok_and(|age| age < fresh_for(interval))
}

/// Cleans a history: sorted oldest first, one bar a date, no zero or negative prices, and bars
/// ~100× off their neighbours (a pence price read as pounds, or back: it happens on LSE lines)
/// put back in the unit of the bars around them.
pub fn clean(mut bars: Vec<Bar>) -> Vec<Bar> {
    bars.retain(|b| b.close > Decimal::ZERO && b.adjusted_close > Decimal::ZERO);
    bars.sort_by_key(|b| b.date);
    bars.dedup_by_key(|b| b.date);
    let hundred = Decimal::ONE_HUNDRED;
    for i in 1..bars.len() {
        let prev = bars[i - 1].adjusted_close;
        let r = bars[i].adjusted_close / prev;
        // a real move of 30× in one bar doesn't happen to the funds and shares held here
        let factor = if r > Decimal::from(30) && r < Decimal::from(300) {
            Some(Decimal::ONE / hundred)
        } else if r < Decimal::ONE / Decimal::from(30) && r > Decimal::ONE / Decimal::from(300) {
            Some(hundred)
        } else {
            None
        };
        if let Some(f) = factor {
            bars[i].close *= f;
            bars[i].adjusted_close *= f;
        }
    }
    bars
}

/// One history from the same instrument's histories on several providers (each cleaned, oldest
/// first): the one that goes back furthest, continued with the newer bars of the one that ends
/// last. The newer part is scaled to join at the latest date both have, since providers adjust
/// for dividends from different bases. A history with no date in common isn't joined.
pub fn splice(mut histories: Vec<Vec<Bar>>) -> Vec<Bar> {
    histories.retain(|h| !h.is_empty());
    // furthest back first; of those, the longest
    histories.sort_by(|a, b| a[0].date.cmp(&b[0].date).then(b.len().cmp(&a.len())));
    let mut it = histories.into_iter();
    let Some(mut base) = it.next() else { return Vec::new() };
    for other in it {
        let (Some(b_last), Some(o_last)) = (base.last(), other.last()) else { continue };
        if o_last.date <= b_last.date {
            continue;
        }
        // the latest date both have
        let Some((bi, oi)) = other.iter().enumerate().rev().find_map(|(oi, o)| base.binary_search_by_key(&o.date, |b| b.date).ok().map(|bi| (bi, oi))) else { continue };
        let ratio = base[bi].adjusted_close / other[oi].adjusted_close;
        base.truncate(bi + 1);
        base.extend(other[oi + 1..].iter().map(|o| Bar { date: o.date, close: o.close, adjusted_close: (o.adjusted_close * ratio).round_dp(6) }));
    }
    base
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;
    use rust_decimal::dec;

    use super::*;

    fn bar(d: u32, p: Decimal) -> Bar {
        Bar { date: NaiveDate::from_ymd_opt(2026, 1, d).unwrap(), close: p, adjusted_close: p }
    }

    #[test]
    fn histories_from_two_providers_join_where_they_meet() {
        // a long history ending on the 4th, a short one (another base: half the prices) to the 6th
        let long = vec![bar(1, dec!(100)), bar(2, dec!(102)), bar(3, dec!(104)), bar(4, dec!(103))];
        let short = vec![bar(3, dec!(52)), bar(4, dec!(51.6)), bar(5, dec!(52)), bar(6, dec!(53))];
        let s = splice(vec![short.clone(), long.clone()]);
        let p: Vec<_> = s.iter().map(|b| (b.date.format("%d").to_string(), b.adjusted_close)).collect();
        // joined on the 4th (the latest date in both): 103 / 51.6 scales the 5th and 6th
        assert_eq!(p.len(), 6);
        assert_eq!(p[3], ("04".into(), dec!(103)));
        assert_eq!(p[5].0, "06");
        assert!((p[5].1 - dec!(105.794574)).abs() < dec!(0.00001), "{}", p[5].1);
        // nothing newer, or nothing in common: the long one as it is
        assert_eq!(splice(vec![long.clone(), vec![bar(2, dec!(1))]]), long);
        assert_eq!(splice(vec![long.clone(), vec![bar(9, dec!(1)), bar(10, dec!(1))]]), long);
        assert!(splice(vec![]).is_empty());
    }

    #[test]
    fn cleaning_sorts_dedups_and_fixes_pence_glitches() {
        let bars = clean(vec![bar(3, dec!(91.5)), bar(1, dec!(9000)), bar(2, dec!(9100)), bar(2, dec!(9100)), bar(4, dec!(0)), bar(5, dec!(9200))]);
        let p: Vec<_> = bars.iter().map(|b| (b.date.format("%d").to_string(), b.adjusted_close)).collect();
        assert_eq!(p, [("01".into(), dec!(9000)), ("02".into(), dec!(9100)), ("03".into(), dec!(9150.0)), ("05".into(), dec!(9200))]);
        // the other way: pence among pounds
        let bars = clean(vec![bar(1, dec!(90)), bar(2, dec!(9100)), bar(3, dec!(92))]);
        assert_eq!(bars[1].adjusted_close, dec!(91.00));
    }

    #[test]
    fn freshness_per_interval() {
        let t = SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000);
        assert!(is_fresh(Interval::Weekly, t, t + Duration::from_secs(19 * 3600)));
        assert!(!is_fresh(Interval::Weekly, t, t + Duration::from_secs(21 * 3600)));
        assert!(is_fresh(Interval::Monthly, t, t + Duration::from_secs(6 * 86_400)));
    }
}
