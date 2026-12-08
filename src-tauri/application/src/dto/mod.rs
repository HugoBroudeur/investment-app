//! What use cases take and return. Amounts are decimal strings (never floats), dates ISO
//! `YYYY-MM-DD`, enums their stable `id()`.

mod import;
mod portfolio;
mod settings;

pub use import::*;
pub use portfolio::*;
pub use settings::*;

use serde::Serialize;

/// An enum value for a select box.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct OptionDto {
    pub id: String,
    pub label: String,
}
