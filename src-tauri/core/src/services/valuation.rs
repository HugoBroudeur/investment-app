//! What the portfolio is worth: value, gain and weight of each holding, totals and the split by
//! asset class.

use std::collections::BTreeMap;

use rust_decimal::Decimal;

use crate::entities::Holding;
use crate::value_objects::{AssetClass, AssetFamily, Money};

#[derive(Debug, Clone, PartialEq)]
pub struct HoldingValuation {
    /// Index of the holding in the list given to [`value_portfolio`].
    pub index: usize,
    pub value: Option<Money>,
    /// value − book cost, when both are known.
    pub gain: Option<Money>,
    /// gain / book cost × 100.
    pub gain_pct: Option<Decimal>,
    /// Share of the valued total, in %.
    pub weight_pct: Option<Decimal>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AllocationSlice {
    pub asset_class: AssetClass,
    pub value: Money,
    pub weight_pct: Decimal,
    pub holdings: usize,
}

/// Value per asset family (equity, bonds…).
#[derive(Debug, Clone, PartialEq)]
pub struct FamilySlice {
    pub family: AssetFamily,
    pub value: Money,
    pub weight_pct: Decimal,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PortfolioValuation {
    pub holdings: Vec<HoldingValuation>,
    /// Sum of the holdings that have a value.
    pub total_value: Money,
    /// Book cost and value of the holdings that have both (so the gain compares like for like).
    pub costed_book_cost: Money,
    pub costed_value: Money,
    pub total_gain: Option<Money>,
    pub total_gain_pct: Option<Decimal>,
    /// Largest first.
    pub allocation: Vec<AllocationSlice>,
    /// Largest first.
    pub families: Vec<FamilySlice>,
    /// Holdings left out of the totals (no price, or a price that needs an exchange rate).
    pub unvalued: usize,
}

fn pct(part: Decimal, whole: Decimal) -> Option<Decimal> {
    (!whole.is_zero()).then(|| (part / whole * Decimal::ONE_HUNDRED).round_dp(2))
}

pub fn value_portfolio(holdings: &[Holding]) -> PortfolioValuation {
    let values: Vec<Option<Money>> = holdings.iter().map(Holding::value).collect();
    let total_value: Money = values.iter().flatten().copied().sum();

    let mut costed_book_cost = Money::ZERO;
    let mut costed_value = Money::ZERO;
    let mut by_class: BTreeMap<AssetClass, (Money, usize)> = BTreeMap::new();

    let rows = holdings
        .iter()
        .zip(&values)
        .enumerate()
        .map(|(index, (h, value))| {
            let gain = match (value, h.book_cost) {
                (Some(v), Some(c)) => {
                    costed_book_cost = costed_book_cost + c;
                    costed_value = costed_value + *v;
                    Some(*v - c)
                }
                _ => None,
            };
            if let Some(v) = value {
                let e = by_class.entry(h.instrument.asset_class).or_insert((Money::ZERO, 0));
                e.0 = e.0 + *v;
                e.1 += 1;
            }
            HoldingValuation {
                index,
                value: *value,
                gain,
                gain_pct: gain.zip(h.book_cost).and_then(|(g, c)| pct(g.amount(), c.amount())),
                weight_pct: value.and_then(|v| pct(v.amount(), total_value.amount())),
            }
        })
        .collect();

    let mut allocation: Vec<AllocationSlice> = by_class
        .into_iter()
        .map(|(asset_class, (value, n))| AllocationSlice {
            asset_class,
            value,
            weight_pct: pct(value.amount(), total_value.amount()).unwrap_or_default(),
            holdings: n,
        })
        .collect();
    allocation.sort_by(|a, b| b.value.cmp(&a.value));

    let mut by_family: BTreeMap<AssetFamily, Money> = BTreeMap::new();
    for s in &allocation {
        let v = by_family.entry(s.asset_class.family()).or_insert(Money::ZERO);
        *v = *v + s.value;
    }
    let mut families: Vec<FamilySlice> = by_family
        .into_iter()
        .map(|(family, value)| FamilySlice { family, value, weight_pct: pct(value.amount(), total_value.amount()).unwrap_or_default() })
        .collect();
    families.sort_by(|a, b| b.value.cmp(&a.value));

    let has_cost = !costed_book_cost.amount().is_zero();
    PortfolioValuation {
        holdings: rows,
        total_value,
        costed_book_cost,
        costed_value,
        total_gain: has_cost.then(|| costed_value - costed_book_cost),
        total_gain_pct: has_cost.then(|| pct((costed_value - costed_book_cost).amount(), costed_book_cost.amount())).flatten(),
        allocation,
        families,
        unvalued: values.iter().filter(|v| v.is_none()).count(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::{Instrument, PriceQuote, PriceSource};
    use crate::value_objects::{Currency, InstrumentKind, Price};
    use chrono::NaiveDate;
    use rust_decimal::dec;

    fn holding(name: &str, class: AssetClass, units: Decimal, price: Option<Price>, cost: Option<Decimal>) -> Holding {
        Holding {
            id: None,
            instrument: Instrument { name: name.into(), isin: None, sedol: None, ticker: None, kind: InstrumentKind::Fund, asset_class: class },
            units,
            book_cost: cost.map(Money),
            price: price.map(|price| PriceQuote { price, as_of: NaiveDate::from_ymd_opt(2026, 11, 27).unwrap(), source: PriceSource::Manual }),
            notes: String::new(),
        }
    }

    #[test]
    fn values_weights_and_gains() {
        let hs = vec![
            holding("A", AssetClass::UkEquity, dec!(100), Some(Price::new(dec!(250), Currency::Gbx)), Some(dec!(200))),
            holding("B", AssetClass::GlobalBonds, dec!(30), Some(Price::new(dec!(25), Currency::Gbp)), None),
            holding("C", AssetClass::UkEquity, dec!(10), None, Some(dec!(50))),
        ];
        let v = value_portfolio(&hs);
        assert_eq!(v.total_value, Money(dec!(1000)));
        assert_eq!(v.holdings[0].value, Some(Money(dec!(250))));
        assert_eq!(v.holdings[0].gain, Some(Money(dec!(50))));
        assert_eq!(v.holdings[0].gain_pct, Some(dec!(25)));
        assert_eq!(v.holdings[0].weight_pct, Some(dec!(25)));
        assert_eq!(v.holdings[1].weight_pct, Some(dec!(75)));
        assert_eq!(v.holdings[2].value, None);
        assert_eq!(v.unvalued, 1);
        // only A has both a value and a cost
        assert_eq!(v.total_gain, Some(Money(dec!(50))));
        assert_eq!(v.allocation[0].asset_class, AssetClass::GlobalBonds);
        assert_eq!(v.allocation[1].holdings, 1);
    }

    #[test]
    fn families_add_up_their_classes() {
        let p = |n| Some(Price::new(Decimal::from(n), Currency::Gbp));
        let hs = vec![
            holding("UK", AssetClass::UkEquity, dec!(1), p(300), None),
            holding("US", AssetClass::UsEquity, dec!(1), p(300), None),
            holding("Gilts", AssetClass::GovernmentBonds, dec!(1), p(250), None),
            holding("Gold", AssetClass::Gold, dec!(1), p(150), None),
        ];
        let v = value_portfolio(&hs);
        let f: Vec<_> = v.families.iter().map(|s| (s.family, s.weight_pct)).collect();
        assert_eq!(f, vec![(AssetFamily::Equity, dec!(60)), (AssetFamily::Bonds, dec!(25)), (AssetFamily::RealAssets, dec!(15))]);
    }

    #[test]
    fn half_pennies_round_up() {
        let h = holding("VEUR", AssetClass::DevelopedExUsEquity, dec!(63), Some(Price::new(dec!(4169.50), Currency::Gbx)), None);
        assert_eq!(h.value(), Some(Money(dec!(2626.79))));
    }

    #[test]
    fn cash_is_valued_at_face_value() {
        let mut h = holding("Cash", AssetClass::Cash, dec!(123.45), None, None);
        h.instrument.kind = InstrumentKind::Cash;
        assert_eq!(value_portfolio(&[h]).total_value, Money(dec!(123.45)));
    }

    #[test]
    fn empty_portfolio() {
        let v = value_portfolio(&[]);
        assert_eq!(v.total_value, Money::ZERO);
        assert_eq!(v.total_gain, None);
        assert!(v.allocation.is_empty());
    }
}
