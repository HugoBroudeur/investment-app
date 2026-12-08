use chrono::NaiveDate;
use rust_decimal::Decimal;

use crate::errors::DomainError;
use crate::value_objects::{AssetClass, InstrumentKind, Isin, Money, Price, ProviderId};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct HoldingId(pub i64);

/// What is held: a fund, ETF, share… identified by ISIN when known.
#[derive(Debug, Clone, PartialEq)]
pub struct Instrument {
    pub name: String,
    pub isin: Option<Isin>,
    pub sedol: Option<String>,
    /// Exchange ticker as I know it (e.g. `VWRL`); provider-specific symbols come later.
    pub ticker: Option<String>,
    pub kind: InstrumentKind,
    pub asset_class: AssetClass,
}

/// Where a price came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PriceSource {
    /// Typed in by hand.
    Manual,
    /// From an imported statement / export.
    Import,
    /// From a market data provider.
    Provider(ProviderId),
}

/// A unit price at a date.
#[derive(Debug, Clone, PartialEq)]
pub struct PriceQuote {
    pub price: Price,
    pub as_of: NaiveDate,
    pub source: PriceSource,
}

/// A position in the ISA: how many units of an instrument I own and what they cost me.
#[derive(Debug, Clone, PartialEq)]
pub struct Holding {
    /// None until saved.
    pub id: Option<HoldingId>,
    pub instrument: Instrument,
    pub units: Decimal,
    /// Total paid for the units (book cost), when known.
    pub book_cost: Option<Money>,
    pub price: Option<PriceQuote>,
    pub notes: String,
}

impl Holding {
    /// Checks the rules every holding must follow.
    pub fn validate(&self) -> Result<(), DomainError> {
        if self.instrument.name.trim().is_empty() {
            return Err(DomainError::invalid("name", "a holding needs a name"));
        }
        if self.units < Decimal::ZERO {
            return Err(DomainError::invalid("units", "cannot be negative"));
        }
        if self.book_cost.is_some_and(|c| c.amount() < Decimal::ZERO) {
            return Err(DomainError::invalid("book cost", "cannot be negative"));
        }
        if self.price.as_ref().is_some_and(|p| p.price.amount < Decimal::ZERO) {
            return Err(DomainError::invalid("price", "cannot be negative"));
        }
        Ok(())
    }

    /// Market value in GBP. Cash is held as units of £1. None when there is no price, or the
    /// price is in a currency that needs an exchange rate.
    pub fn value(&self) -> Option<Money> {
        if self.instrument.kind == InstrumentKind::Cash {
            return Some(Money(self.units));
        }
        let unit = self.price.as_ref()?.price.in_gbp()?;
        // half a penny rounds up, as statements do (63 × 41.695 = £2,626.785 → £2,626.79)
        Some(Money((unit.amount() * self.units).round_dp_with_strategy(2, rust_decimal::RoundingStrategy::MidpointAwayFromZero)))
    }

    /// Is this the same instrument as `other`? Same ISIN, or (without ISINs) same SEDOL, or
    /// same ticker, or the same name ignoring case and spaces. (The ticker match lets me rename
    /// a holding imported as `VUSA` and still have the next import update it.)
    pub fn same_instrument(&self, other: &Instrument) -> bool {
        let a = &self.instrument;
        if let (Some(x), Some(y)) = (&a.isin, &other.isin) {
            return x == y;
        }
        if let (Some(x), Some(y)) = (&a.sedol, &other.sedol) {
            return x.eq_ignore_ascii_case(y);
        }
        if let (Some(x), Some(y)) = (&a.ticker, &other.ticker) {
            return x.eq_ignore_ascii_case(y);
        }
        normalise(&a.name) == normalise(&other.name)
    }
}

fn normalise(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}
