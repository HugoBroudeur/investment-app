//! Reading a holdings snapshot (a statement or export saved as CSV) into domain holdings.
//!
//! The Scottish Widows export format isn't fixed here: the header row is found and its columns
//! recognised by name, and the mapping can be corrected in the UI before importing.

mod csv_snapshot;

pub use csv_snapshot::{ParsedRow, ParsedSnapshot, SCOTTISH_WIDOWS, parse_snapshot};
