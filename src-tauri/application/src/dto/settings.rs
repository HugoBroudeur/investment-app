use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ProviderDto {
    pub id: String,
    pub name: String,
    /// Where the API key is: `keychain`, `environment` or `none`. The key itself never leaves
    /// the backend.
    pub key: String,
    pub calls_per_day: u32,
    pub calls_per_minute: Option<u32>,
    pub default_calls_per_day: u32,
    pub default_calls_per_minute: Option<u32>,
    /// Can the app fetch data from it yet?
    pub implemented: bool,
    /// What it is asked first for (`MarketRequest::provider_order`), e.g. "latest prices".
    pub first_for: Vec<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct SettingsDto {
    pub providers: Vec<ProviderDto>,
    /// Where the app keeps its data.
    pub data_dir: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct ProviderLimitsInput {
    pub provider: String,
    pub calls_per_day: u32,
    pub calls_per_minute: Option<u32>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct SettingsInput {
    pub limits: Vec<ProviderLimitsInput>,
}
