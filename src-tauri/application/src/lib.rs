//! Use cases of the app, on top of the domain (`invest-core`) and its ports. Commands change
//! things, queries read them; both take and return DTOs, never domain entities, so the
//! presentation layer depends only on this crate's types.

pub mod backtests;
pub mod commands;
pub mod dto;
mod error;
pub mod import;
mod mappers;
pub mod notifications;
pub mod opportunities;
pub mod market_data;
mod parse;
pub mod queries;
pub mod strategies;
pub mod trackers;

pub use error::AppError;
#[cfg(test)]
mod tests;
