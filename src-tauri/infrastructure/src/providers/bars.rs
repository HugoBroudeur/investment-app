//! Helpers shared by the adapters whose providers only give daily closes (EODHD).

use chrono::{Datelike, NaiveDate};
use invest_core::ports::{Bar, Interval, Quote};

/// Daily bars → the last trading day of each week / month (daily: as they are).
pub(crate) fn by_period(days: Vec<Bar>, interval: Interval) -> Vec<Bar> {
    let period = |d: NaiveDate| match interval {
        Interval::Daily => (d.year(), d.ordinal()),
        Interval::Weekly => (d.iso_week().year(), d.iso_week().week()),
        Interval::Monthly => (d.year(), d.month()),
    };
    let mut bars: Vec<Bar> = Vec::new();
    for bar in days {
        match bars.last_mut() {
            Some(last) if period(last.date) == period(bar.date) => *last = bar,
            _ => bars.push(bar),
        }
    }
    bars
}

/// The last close, with the one before as the previous close.
pub(crate) fn last_quote(symbol: &str, days: &[Bar]) -> Option<Quote> {
    let last = days.last()?;
    Some(Quote { symbol: symbol.into(), price: last.close, as_of: last.date, previous_close: days.len().checked_sub(2).map(|i| days[i].close) })
}
