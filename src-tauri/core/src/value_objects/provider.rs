/// A market data provider the app can use: every one with a key is used, each within its own
/// budget (no provider is chosen in Settings).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ProviderId {
    AlphaVantage,
    Eodhd,
    Fmp,
}

impl ProviderId {
    /// Every provider with an adapter. Which one is asked first depends on the request
    /// (`MarketRequest::provider_order`).
    pub const ALL: [ProviderId; 3] = [ProviderId::AlphaVantage, ProviderId::Eodhd, ProviderId::Fmp];

    pub fn id(self) -> &'static str {
        match self {
            ProviderId::AlphaVantage => "alpha_vantage",
            ProviderId::Eodhd => "eodhd",
            ProviderId::Fmp => "fmp",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            ProviderId::AlphaVantage => "Alpha Vantage",
            ProviderId::Eodhd => "EODHD",
            ProviderId::Fmp => "Financial Modeling Prep",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.id() == id)
    }

    /// Name of the secret holding this provider's API key.
    pub fn api_key_secret(self) -> &'static str {
        match self {
            ProviderId::AlphaVantage => "alpha_vantage_api_key",
            ProviderId::Eodhd => "eodhd_api_key",
            ProviderId::Fmp => "fmp_api_key",
        }
    }

    /// Shortest time between two calls. Alpha Vantage's free plan allows 1 request per second;
    /// a margin keeps network jitter from putting two calls in the same second.
    pub fn min_gap(self) -> std::time::Duration {
        match self {
            ProviderId::AlphaVantage => std::time::Duration::from_millis(1500),
            ProviderId::Eodhd | ProviderId::Fmp => std::time::Duration::from_millis(300),
        }
    }

    /// Free-plan limits, used until I change them in Settings (to be checked on each
    /// provider's site: they change).
    pub fn default_limits(self) -> ProviderLimits {
        match self {
            ProviderId::AlphaVantage => ProviderLimits { calls_per_day: 25, calls_per_minute: Some(5) },
            ProviderId::Eodhd => ProviderLimits { calls_per_day: 20, calls_per_minute: None },
            ProviderId::Fmp => ProviderLimits { calls_per_day: 250, calls_per_minute: None },
        }
    }
}

/// How many calls a provider allows. Editable in Settings, never hard-coded at call sites.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProviderLimits {
    pub calls_per_day: u32,
    pub calls_per_minute: Option<u32>,
}

/// What a request costs on its provider, known before it is sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ApiCost {
    pub calls: u32,
}

impl ApiCost {
    pub const FREE: ApiCost = ApiCost { calls: 0 };
    pub const ONE_CALL: ApiCost = ApiCost { calls: 1 };
}
