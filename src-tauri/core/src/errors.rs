use thiserror::Error;

/// A rule of the domain was broken (bad identifier, impossible value…).
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum DomainError {
    #[error("invalid ISIN \"{0}\"")]
    InvalidIsin(String),
    #[error("{field}: {reason}")]
    InvalidValue { field: &'static str, reason: String },
}

impl DomainError {
    pub fn invalid(field: &'static str, reason: impl Into<String>) -> Self {
        Self::InvalidValue { field, reason: reason.into() }
    }
}
