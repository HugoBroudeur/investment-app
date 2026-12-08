//! The domain of the investment app: what a portfolio, a holding, a price and a data provider
//! are, and the rules that apply to them. Pure Rust: no I/O, no async runtime, no JSON, no SQL.
//! The outside world is reached only through the traits in [`ports`], implemented by the
//! infrastructure crate.

pub mod entities;
pub mod errors;
pub mod ports;
pub mod services;
pub mod value_objects;
