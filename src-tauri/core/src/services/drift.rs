//! How far the portfolio is from a strategy's targets, per asset class, and what it would take to
//! get back: the trade per class, in £.

use rust_decimal::Decimal;

use crate::entities::Strategy;
use crate::services::valuation::PortfolioValuation;
use crate::value_objects::{AssetClass, Money};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassDrift {
    pub asset_class: AssetClass,
    pub target_pct: Decimal,
    pub actual_pct: Decimal,
    /// actual − target, in percentage points.
    pub drift_pct: Decimal,
    /// Further from the target than the band.
    pub outside_band: bool,
    /// £ to buy (positive) or sell (negative) to be back on target.
    pub trade: Money,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Drift {
    /// Targets first (in the strategy's order), then classes held that it has no target for.
    pub classes: Vec<ClassDrift>,
    /// The largest drift, in points (absolute).
    pub max_drift_pct: Decimal,
    pub needs_rebalancing: bool,
}

pub fn drift(strategy: &Strategy, valuation: &PortfolioValuation) -> Drift {
    let total = valuation.total_value.amount();
    let total_target = strategy.total_weight();
    let held = |c: AssetClass| valuation.allocation.iter().find(|s| s.asset_class == c);
    let mut classes: Vec<AssetClass> = strategy.targets.iter().map(|t| t.asset_class).collect();
    classes.extend(valuation.allocation.iter().map(|s| s.asset_class).filter(|c| !strategy.targets.iter().any(|t| t.asset_class == *c)));

    let rows: Vec<ClassDrift> = classes
        .into_iter()
        .map(|c| {
            // targets scaled to add up to exactly 100
            let target = strategy
                .targets
                .iter()
                .find(|t| t.asset_class == c)
                .map(|t| if total_target.is_zero() { Decimal::ZERO } else { t.weight_pct * Decimal::ONE_HUNDRED / total_target })
                .unwrap_or_default();
            let (value, actual) = held(c).map(|s| (s.value.amount(), s.weight_pct)).unwrap_or_default();
            let d = actual - target;
            ClassDrift {
                asset_class: c,
                target_pct: target.round_dp(2),
                actual_pct: actual.round_dp(2),
                drift_pct: d.round_dp(2),
                outside_band: d.abs() > strategy.band_pct,
                trade: Money::gbp((total * target / Decimal::ONE_HUNDRED - value).round_dp(2)),
            }
        })
        .collect();
    let max = rows.iter().map(|r| r.drift_pct.abs()).max().unwrap_or_default();
    Drift { needs_rebalancing: total > Decimal::ZERO && rows.iter().any(|r| r.outside_band), classes: rows, max_drift_pct: max }
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;
    use rust_decimal::dec;

    use super::*;
    use crate::entities::{Holding, Instrument, PriceQuote, PriceSource, TargetWeight};
    use crate::services::valuation::value_portfolio;
    use crate::value_objects::{Currency, InstrumentKind, Price};

    fn holding(class: AssetClass, gbp: Decimal) -> Holding {
        Holding {
            id: None,
            instrument: Instrument { name: class.label().into(), isin: None, sedol: None, ticker: None, kind: InstrumentKind::Fund, asset_class: class },
            units: gbp,
            book_cost: None,
            price: Some(PriceQuote { price: Price { amount: dec!(1), currency: Currency::Gbp }, as_of: NaiveDate::from_ymd_opt(2026, 11, 27).unwrap(), source: PriceSource::Manual }),
            notes: String::new(),
        }
    }

    #[test]
    fn drift_per_class_with_trades_and_band() {
        let s = Strategy {
            id: None,
            name: "60/40".into(),
            author: String::new(),
            description: String::new(),
            links: vec![],
            targets: vec![TargetWeight { asset_class: AssetClass::GlobalEquity, weight_pct: dec!(60) }, TargetWeight { asset_class: AssetClass::GovernmentBonds, weight_pct: dec!(40) }],
            band_pct: dec!(5),
        };
        // £7,000 equity, £2,500 gilts, £500 gold (no target)
        let v = value_portfolio(&[holding(AssetClass::GlobalEquity, dec!(7000)), holding(AssetClass::GovernmentBonds, dec!(2500)), holding(AssetClass::Gold, dec!(500))]);
        let d = drift(&s, &v);
        let rows: Vec<_> = d.classes.iter().map(|r| (r.asset_class, r.target_pct, r.actual_pct, r.drift_pct, r.outside_band, r.trade.amount())).collect();
        assert_eq!(rows, [
            (AssetClass::GlobalEquity, dec!(60), dec!(70), dec!(10), true, dec!(-1000)),
            (AssetClass::GovernmentBonds, dec!(40), dec!(25), dec!(-15), true, dec!(1500)),
            (AssetClass::Gold, dec!(0), dec!(5), dec!(5), false, dec!(-500)),
        ]);
        assert!(d.needs_rebalancing);
        assert_eq!(d.max_drift_pct, dec!(15));
    }
}
