use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct HoldingRowDto {
    pub id: i64,
    pub name: String,
    pub isin: Option<String>,
    pub sedol: Option<String>,
    pub ticker: Option<String>,
    pub kind: String,
    pub kind_label: String,
    pub asset_class: String,
    pub asset_class_label: String,
    /// `equity`, `bonds`… (the UI colours by it).
    pub asset_family: String,
    pub units: String,
    pub price: Option<String>,
    pub price_currency: Option<String>,
    pub price_date: Option<String>,
    /// `manual`, `import`, or a provider id.
    pub price_source: Option<String>,
    pub value: Option<String>,
    pub book_cost: Option<String>,
    pub gain: Option<String>,
    pub gain_pct: Option<String>,
    pub weight_pct: Option<String>,
    /// Why there is no value, when there isn't one.
    pub unvalued_reason: Option<String>,
    pub notes: String,
    /// Can a provider price it? `covered`, `not_listed` (the provider doesn't list it:
    /// the price stays manual), `not_looked_up`, `no_ticker`; None for cash.
    pub coverage: Option<String>,
    /// Says why, for a tooltip.
    pub coverage_note: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct AllocationDto {
    pub asset_class: String,
    pub family: String,
    pub label: String,
    pub value: String,
    pub weight_pct: String,
    pub holdings: usize,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct FamilyDto {
    pub family: String,
    pub label: String,
    pub value: String,
    pub weight_pct: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct PortfolioDto {
    pub rows: Vec<HoldingRowDto>,
    pub total_value: String,
    /// Book cost and value of the holdings that have both.
    pub costed_book_cost: String,
    pub costed_value: String,
    pub total_gain: Option<String>,
    pub total_gain_pct: Option<String>,
    pub allocation: Vec<AllocationDto>,
    /// Value per asset family, largest first.
    pub families: Vec<FamilyDto>,
    pub holdings: usize,
    pub unvalued: usize,
    pub without_cost: usize,
    /// Oldest and newest price dates among the holdings.
    pub oldest_price: Option<String>,
    pub newest_price: Option<String>,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum PortfolioSortKey {
    Name,
    AssetClass,
    Units,
    Price,
    #[default]
    Value,
    BookCost,
    Gain,
    GainPct,
    PriceDate,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq, Default)]
pub struct PortfolioSort {
    #[serde(default)]
    pub key: PortfolioSortKey,
    #[serde(default)]
    pub desc: bool,
}

/// A holding as typed in the edit form.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Default)]
pub struct HoldingInput {
    /// None = a new holding.
    pub id: Option<i64>,
    pub name: String,
    pub isin: Option<String>,
    pub sedol: Option<String>,
    pub ticker: Option<String>,
    pub kind: String,
    pub asset_class: String,
    pub units: String,
    pub book_cost: Option<String>,
    pub price: Option<String>,
    /// `GBP` or `GBX` (pence)…
    pub price_currency: String,
    /// Defaults to today when a price is given.
    pub price_date: Option<String>,
    #[serde(default)]
    pub notes: String,
}

/// The lists the edit form chooses from.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ReferenceDataDto {
    pub asset_classes: Vec<super::OptionDto>,
    pub kinds: Vec<super::OptionDto>,
    pub currencies: Vec<super::OptionDto>,
}
