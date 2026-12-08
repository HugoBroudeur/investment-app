//! A tracker (index ETF or index fund) in the catalogue: what can be bought, without calling
//! any market data provider. Bundled with the app; I can add the ones it lacks.

use crate::value_objects::{AssetClass, InstrumentKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Income {
    /// Dividends reinvested.
    Accumulating,
    /// Dividends paid out.
    Distributing,
}

impl Income {
    pub fn id(self) -> &'static str {
        match self {
            Income::Accumulating => "acc",
            Income::Distributing => "dist",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "acc" => Some(Income::Accumulating),
            "dist" => Some(Income::Distributing),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Tracker {
    /// LSE ticker (EPIC) of an ETF; None for an OEIC / unit trust.
    pub ticker: Option<String>,
    pub name: String,
    pub issuer: String,
    /// The index it tracks.
    pub index: String,
    pub asset_class: AssetClass,
    /// `Etf` or `Fund`.
    pub kind: InstrumentKind,
    pub income: Income,
    /// Ongoing charge, % a year (approximate).
    pub ocf_pct: Option<f64>,
    /// Added by me (else bundled).
    pub custom: bool,
}

impl Tracker {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.trim().is_empty() {
            return Err("a tracker needs a name".into());
        }
        if !matches!(self.kind, InstrumentKind::Etf | InstrumentKind::Fund) {
            return Err("a tracker is an ETF or an index fund".into());
        }
        if let Some(t) = &self.ticker {
            if t.is_empty() || t.len() > 12 || !t.chars().all(|c| c.is_ascii_alphanumeric() || c == '.') {
                return Err(format!("\"{t}\" doesn't look like an LSE ticker (e.g. VWRL)"));
            }
        }
        if self.kind == InstrumentKind::Etf && self.ticker.is_none() {
            return Err("an ETF needs its LSE ticker".into());
        }
        if self.ocf_pct.is_some_and(|o| !(0.0..=5.0).contains(&o)) {
            return Err("the ongoing charge goes from 0 to 5% a year".into());
        }
        Ok(())
    }
}
