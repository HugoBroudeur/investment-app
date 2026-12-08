//! Completing a holding from what a provider knows about its ticker: full name, kind and a
//! first guess of the asset class. Only fills what I haven't set myself: a name that is still
//! the ticker, kind *Other*, asset class *Unclassified*.

use crate::entities::Holding;
use crate::ports::Listing;
use crate::services::classify::{guess_asset_class, guess_kind};
use crate::value_objects::{AssetClass, InstrumentKind};

/// Returns whether anything changed.
pub fn apply_listing(h: &mut Holding, l: &Listing) -> bool {
    let i = &mut h.instrument;
    let mut changed = false;
    if i.name.trim().eq_ignore_ascii_case(&l.ticker) && !l.name.trim().is_empty() {
        i.name = l.name.trim().to_string();
        changed = true;
    }
    if i.kind == InstrumentKind::Other {
        // the name knows investment trusts, which providers list as plain equities
        let kind = match guess_kind(&l.name) {
            InstrumentKind::InvestmentTrust | InstrumentKind::Etf => Some(guess_kind(&l.name)),
            _ => l.kind,
        };
        if let Some(k) = kind.filter(|k| *k != InstrumentKind::Other) {
            i.kind = k;
            changed = true;
        }
    }
    if i.asset_class == AssetClass::Unclassified {
        let class = guess_asset_class(&l.name);
        if class != AssetClass::Unclassified {
            i.asset_class = class;
            changed = true;
        }
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::Instrument;
    use rust_decimal::Decimal;

    fn h(name: &str, kind: InstrumentKind, class: AssetClass) -> Holding {
        Holding {
            id: None,
            instrument: Instrument { name: name.into(), isin: None, sedol: None, ticker: Some("VUSA".into()), kind, asset_class: class },
            units: Decimal::ONE,
            book_cost: None,
            price: None,
            notes: String::new(),
        }
    }

    fn listing(name: &str, kind: InstrumentKind) -> Listing {
        Listing { ticker: "VUSA".into(), symbol: "VUSA.LON".into(), name: name.into(), kind: Some(kind), provider_type: "ETF".into(), region: "United Kingdom".into(), currency: None }
    }

    #[test]
    fn fills_only_what_i_have_not_set() {
        let mut a = h("VUSA", InstrumentKind::Other, AssetClass::Unclassified);
        assert!(apply_listing(&mut a, &listing("Vanguard S&P 500 UCITS ETF", InstrumentKind::Etf)));
        assert_eq!((a.instrument.name.as_str(), a.instrument.kind, a.instrument.asset_class), ("Vanguard S&P 500 UCITS ETF", InstrumentKind::Etf, AssetClass::UsEquity));

        let mut b = h("My S&P tracker", InstrumentKind::Fund, AssetClass::GlobalEquity);
        assert!(!apply_listing(&mut b, &listing("Vanguard S&P 500 UCITS ETF", InstrumentKind::Etf)));
        assert_eq!(b.instrument.name, "My S&P tracker");

        let mut c = h("VUSA", InstrumentKind::Other, AssetClass::Unclassified);
        apply_listing(&mut c, &listing("F&C Investment Trust PLC", InstrumentKind::Stock));
        assert_eq!(c.instrument.kind, InstrumentKind::InvestmentTrust);
    }
}
