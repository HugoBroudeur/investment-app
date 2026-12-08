use serde::{Deserialize, Serialize};

/// Which column (0-based) holds each field. None = not in the file.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq, Default)]
pub struct ColumnMapping {
    pub name: Option<usize>,
    pub isin: Option<usize>,
    pub sedol: Option<usize>,
    pub ticker: Option<usize>,
    pub units: Option<usize>,
    pub price: Option<usize>,
    pub value: Option<usize>,
    pub book_cost: Option<usize>,
    pub price_date: Option<usize>,
    /// Prices are in pence. None = decide from the header and the cells.
    pub price_in_pence: Option<bool>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct ImportInput {
    /// The CSV file's text.
    pub text: String,
    /// None = detect from the header row.
    pub mapping: Option<ColumnMapping>,
    #[serde(default)]
    pub remove_missing: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ImportRowDto {
    /// 1-based line in the file.
    pub line: usize,
    pub name: String,
    pub isin: Option<String>,
    pub units: Option<String>,
    pub price: Option<String>,
    pub price_currency: Option<String>,
    pub value: Option<String>,
    pub book_cost: Option<String>,
    pub asset_class_label: String,
    /// `new`, `update` or `skip` (with `error`).
    pub action: String,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ImportPreviewDto {
    /// The export format recognised, if any (e.g. "Scottish Widows share dealing valuation").
    pub format: Option<String>,
    /// 1-based line of the header row.
    pub header_line: usize,
    pub headers: Vec<String>,
    pub mapping: ColumnMapping,
    pub rows: Vec<ImportRowDto>,
    pub added: usize,
    pub updated: usize,
    /// Holdings not in the file: removed if `remove_missing`, kept otherwise.
    pub missing: Vec<String>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ImportResultDto {
    pub added: usize,
    pub updated: usize,
    pub removed: usize,
    pub kept: usize,
}
