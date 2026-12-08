use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use invest_core::ports::{MarketDataProvider, MarketRequest, ProviderError};
use invest_core::value_objects::ProviderId;

use super::budget::day_start;
use crate::AppError;

/// The providers that have an adapter. There's no provider to choose: every request goes down
/// `chain`, the providers in `MarketRequest::provider_order` that have a key. A provider that
/// answered "no more today", "not on your plan" or "bad key" is left out of the chain for a
/// while (`set_out`), so later requests don't spend a call to hear it again.
#[derive(Clone, Default)]
pub struct ProviderRegistry {
    list: Vec<Arc<dyn MarketDataProvider>>,
    out: Arc<Mutex<HashMap<ProviderId, (SystemTime, String)>>>,
}

/// How long a provider stays out of the chain after a plan or key refusal (a new key or plan
/// may come meanwhile).
const OUT_AFTER_REFUSAL: Duration = Duration::from_secs(3600);

impl ProviderRegistry {
    pub fn new(providers: Vec<Arc<dyn MarketDataProvider>>) -> Self {
        Self { list: providers, out: Arc::default() }
    }

    pub fn has(&self, id: ProviderId) -> bool {
        self.list.iter().any(|p| p.id() == id)
    }

    pub fn get(&self, id: ProviderId) -> Result<Arc<dyn MarketDataProvider>, AppError> {
        self.list.iter().find(|p| p.id() == id).cloned().ok_or_else(|| {
            AppError::invalid(format!("{} isn't supported yet", id.name()))
        })
    }

    /// Every provider with an adapter.
    pub fn all(&self) -> impl Iterator<Item = &Arc<dyn MarketDataProvider>> {
        self.list.iter()
    }

    /// Why a provider is out of the chain now, if it is.
    pub fn out_reason(&self, id: ProviderId, now: SystemTime) -> Option<String> {
        let mut out = self.out.lock().unwrap_or_else(|e| e.into_inner());
        match out.get(&id) {
            Some((until, why)) if *until > now => Some(why.clone()),
            Some(_) => {
                out.remove(&id);
                None
            }
            None => None,
        }
    }

    /// Leaves a provider out after an error that the next requests would get too: a daily
    /// limit until midnight UTC, a refusal for an hour.
    pub fn set_out(&self, id: ProviderId, error: &ProviderError, now: SystemTime) {
        let until = match error {
            ProviderError::RateLimited(_) => day_start(now) + Duration::from_secs(86_400),
            ProviderError::NoApiKey | ProviderError::Refused(_) => now + OUT_AFTER_REFUSAL,
            _ => return,
        };
        self.out.lock().unwrap_or_else(|e| e.into_inner()).insert(id, (until, error.to_string()));
    }

    /// The providers to try for a request, best first, with a key; those left out for now are
    /// skipped. Empty when none can be used (`why_none` says why).
    pub fn chain(&self, request: MarketRequest, now: SystemTime) -> Vec<Arc<dyn MarketDataProvider>> {
        self.order(request).into_iter().filter(|p| p.has_key() && self.out_reason(p.id(), now).is_none()).collect()
    }

    /// The providers with an adapter, in the request's order.
    pub fn order(&self, request: MarketRequest) -> Vec<Arc<dyn MarketDataProvider>> {
        request.provider_order().into_iter().filter_map(|id| self.get(id).ok()).collect()
    }

    /// Whether any provider has a key (no call).
    pub fn any_key(&self) -> bool {
        self.list.iter().any(|p| p.has_key())
    }

    /// Why no provider can be asked now.
    pub fn why_none(&self, request: MarketRequest, now: SystemTime) -> String {
        let order = self.order(request);
        if order.is_empty() {
            return "no provider is supported".into();
        }
        if !order.iter().any(|p| p.has_key()) {
            return "no API key: add one in Settings".into();
        }
        order
            .iter()
            .map(|p| match self.out_reason(p.id(), now) {
                _ if !p.has_key() => format!("{}: no API key", p.id().name()),
                Some(why) => format!("{}: {why}", p.id().name()),
                None => format!("{}: available", p.id().name()),
            })
            .collect::<Vec<_>>()
            .join("; ")
    }
}
