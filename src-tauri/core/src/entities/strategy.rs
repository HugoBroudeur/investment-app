//! An investment strategy: target weights per asset class and a rebalancing band. The famous
//! ones come from the library (`services::strategy_library`); my own are saved through the
//! `StrategyRepository` port.

use rust_decimal::Decimal;

use crate::errors::DomainError;
use crate::value_objects::AssetClass;

/// `lib:<key>` for a library strategy, `own:<n>` for one of mine.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct StrategyId(pub String);

impl StrategyId {
    pub fn library(key: &str) -> Self {
        Self(format!("lib:{key}"))
    }
    pub fn own(n: i64) -> Self {
        Self(format!("own:{n}"))
    }
    /// The number of one of my strategies.
    pub fn own_number(&self) -> Option<i64> {
        self.0.strip_prefix("own:")?.parse().ok()
    }
    pub fn is_library(&self) -> bool {
        self.0.starts_with("lib:")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub label: String,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetWeight {
    pub asset_class: AssetClass,
    /// % of the portfolio.
    pub weight_pct: Decimal,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Strategy {
    /// None: not saved yet.
    pub id: Option<StrategyId>,
    pub name: String,
    /// Who designed it ("Craig Israelsen").
    pub author: String,
    pub description: String,
    pub links: Vec<Link>,
    pub targets: Vec<TargetWeight>,
    /// Rebalance when an asset class is this many percentage points off its target.
    pub band_pct: Decimal,
}

/// Weights may be thirds or twelfths written to 2 decimals: they must add up to 100 within this.
const SUM_TOLERANCE: Decimal = Decimal::from_parts(10, 0, 0, false, 2); // 0.10

impl Strategy {
    pub fn validate(&self) -> Result<(), DomainError> {
        let bad = |m: String| Err(DomainError::invalid("strategy", m));
        if self.name.trim().is_empty() {
            return bad("a strategy needs a name".into());
        }
        if self.targets.is_empty() {
            return bad("a strategy needs at least one asset class".into());
        }
        for (i, t) in self.targets.iter().enumerate() {
            if t.weight_pct <= Decimal::ZERO || t.weight_pct > Decimal::ONE_HUNDRED {
                return bad(format!("{}: the weight must be between 0 and 100%", t.asset_class.label()));
            }
            if t.asset_class == AssetClass::Unclassified {
                return bad("\"Unclassified\" can't be a target".into());
            }
            if self.targets[..i].iter().any(|o| o.asset_class == t.asset_class) {
                return bad(format!("{} is there twice", t.asset_class.label()));
            }
        }
        let sum = self.total_weight();
        if (sum - Decimal::ONE_HUNDRED).abs() > SUM_TOLERANCE {
            return bad(format!("the weights add up to {}%, not 100%", sum.normalize()));
        }
        if self.band_pct < Decimal::ZERO || self.band_pct > Decimal::from(50) {
            return bad("the rebalancing band must be between 0 and 50 points".into());
        }
        Ok(())
    }

    pub fn total_weight(&self) -> Decimal {
        self.targets.iter().map(|t| t.weight_pct).sum()
    }

    /// The target of an asset class, as a share of 1, scaled so the targets add up to exactly 1.
    pub fn share(&self, class: AssetClass) -> f64 {
        use rust_decimal::prelude::ToPrimitive;
        let total = self.total_weight();
        if total.is_zero() {
            return 0.0;
        }
        self.targets.iter().filter(|t| t.asset_class == class).map(|t| (t.weight_pct / total).to_f64().unwrap_or(0.0)).sum()
    }
}

#[cfg(test)]
mod tests {
    use rust_decimal::dec;

    use super::*;

    fn s(targets: &[(AssetClass, Decimal)]) -> Strategy {
        Strategy {
            id: None,
            name: "Mine".into(),
            author: String::new(),
            description: String::new(),
            links: vec![],
            targets: targets.iter().map(|(c, w)| TargetWeight { asset_class: *c, weight_pct: *w }).collect(),
            band_pct: dec!(5),
        }
    }

    #[test]
    fn weights_must_add_up_and_classes_be_unique() {
        assert!(s(&[(AssetClass::GlobalEquity, dec!(60)), (AssetClass::GovernmentBonds, dec!(40))]).validate().is_ok());
        // thirds written to 2 decimals are fine
        assert!(s(&[(AssetClass::GlobalEquity, dec!(33.33)), (AssetClass::Gold, dec!(33.33)), (AssetClass::Cash, dec!(33.33))]).validate().is_ok());
        assert!(s(&[(AssetClass::GlobalEquity, dec!(60)), (AssetClass::GovernmentBonds, dec!(30))]).validate().is_err());
        assert!(s(&[(AssetClass::Gold, dec!(50)), (AssetClass::Gold, dec!(50))]).validate().is_err());
        assert!(s(&[(AssetClass::Unclassified, dec!(100))]).validate().is_err());
        let thirds = s(&[(AssetClass::GlobalEquity, dec!(33.33)), (AssetClass::Gold, dec!(33.33)), (AssetClass::Cash, dec!(33.33))]);
        assert!((thirds.share(AssetClass::Gold) - 1.0 / 3.0).abs() < 1e-9);
    }

    #[test]
    fn ids() {
        assert_eq!(StrategyId::own(3).own_number(), Some(3));
        assert!(StrategyId::library("ivy").is_library() && StrategyId::library("ivy").own_number().is_none());
    }
}
