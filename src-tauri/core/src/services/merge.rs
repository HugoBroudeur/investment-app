//! Applying an imported snapshot of holdings (a statement or export) to the stored portfolio.
//!
//! A snapshot says what I hold *now*: matched holdings take its units, price and book cost but
//! keep what I set by hand (asset class, kind, ticker, notes); new ones are added; holdings
//! missing from the snapshot are removed only when asked.

use crate::entities::Holding;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MergeCounts {
    pub added: usize,
    pub updated: usize,
    pub removed: usize,
    pub kept: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MergeResult {
    /// The full new list of holdings.
    pub holdings: Vec<Holding>,
    pub counts: MergeCounts,
}

pub fn merge_snapshot(existing: &[Holding], snapshot: &[Holding], remove_missing: bool) -> MergeResult {
    let mut counts = MergeCounts::default();
    let mut used = vec![false; existing.len()];
    let mut out: Vec<Holding> = Vec::with_capacity(existing.len() + snapshot.len());

    for new in snapshot {
        let found = existing.iter().enumerate().find(|(i, h)| !used[*i] && h.same_instrument(&new.instrument));
        match found {
            Some((i, old)) => {
                used[i] = true;
                let mut h = old.clone();
                h.units = new.units;
                if new.price.is_some() {
                    h.price = new.price.clone();
                }
                if new.book_cost.is_some() {
                    h.book_cost = new.book_cost;
                }
                if h.instrument.isin.is_none() {
                    h.instrument.isin = new.instrument.isin.clone();
                }
                if h.instrument.sedol.is_none() {
                    h.instrument.sedol = new.instrument.sedol.clone();
                }
                counts.updated += 1;
                out.push(h);
            }
            None => {
                counts.added += 1;
                out.push(Holding { id: None, ..new.clone() });
            }
        }
    }
    for (i, h) in existing.iter().enumerate() {
        if used[i] {
            continue;
        }
        if remove_missing {
            counts.removed += 1;
        } else {
            counts.kept += 1;
            out.push(h.clone());
        }
    }
    MergeResult { holdings: out, counts }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::{HoldingId, Instrument};
    use crate::value_objects::{AssetClass, InstrumentKind, Isin, Money};
    use rust_decimal::dec;

    fn h(id: Option<i64>, name: &str, isin: Option<&str>, units: rust_decimal::Decimal) -> Holding {
        Holding {
            id: id.map(HoldingId),
            instrument: Instrument {
                name: name.into(),
                isin: isin.map(|s| Isin::parse(s).unwrap()),
                sedol: None,
                ticker: None,
                kind: InstrumentKind::Fund,
                asset_class: AssetClass::Unclassified,
            },
            units,
            book_cost: None,
            price: None,
            notes: String::new(),
        }
    }

    #[test]
    fn matches_by_isin_then_name_and_keeps_manual_fields() {
        let mut a = h(Some(1), "UK Index", Some("GB00B3X7QG63"), dec!(10));
        a.instrument.asset_class = AssetClass::UkEquity;
        a.notes = "core".into();
        let existing = vec![a, h(Some(2), "Old Fund", None, dec!(5))];
        let mut snap_a = h(None, "UK Index Fund (renamed)", Some("GB00B3X7QG63"), dec!(12));
        snap_a.book_cost = Some(Money(dec!(100)));
        let snapshot = vec![snap_a, h(None, "New Fund", None, dec!(3))];

        let r = merge_snapshot(&existing, &snapshot, false);
        assert_eq!(r.counts, MergeCounts { added: 1, updated: 1, removed: 0, kept: 1 });
        let a = &r.holdings[0];
        assert_eq!((a.id, a.units, a.instrument.asset_class, a.notes.as_str()), (Some(HoldingId(1)), dec!(12), AssetClass::UkEquity, "core"));
        assert_eq!(a.book_cost, Some(Money(dec!(100))));
        assert_eq!(r.holdings[1].id, None);

        let r = merge_snapshot(&existing, &snapshot, true);
        assert_eq!(r.counts.removed, 1);
        assert_eq!(r.holdings.len(), 2);
    }

    #[test]
    fn a_renamed_holding_still_matches_by_ticker() {
        let mut mine = h(Some(1), "Vanguard S&P 500 UCITS ETF", None, dec!(100));
        mine.instrument.ticker = Some("VUSA".into());
        let mut imported = h(None, "VUSA", None, dec!(110));
        imported.instrument.ticker = Some("VUSA".into());
        let r = merge_snapshot(&[mine], &[imported], true);
        assert_eq!(r.counts, MergeCounts { added: 0, updated: 1, removed: 0, kept: 0 });
        assert_eq!((r.holdings[0].instrument.name.as_str(), r.holdings[0].units), ("Vanguard S&P 500 UCITS ETF", dec!(110)));
    }
}
