//! "Test key" in Settings: one request with a provider's key, through the queue and budget like
//! any other call (so it is counted and logged).

use std::sync::Arc;
use std::time::Duration;

use invest_core::ports::{MarketRequest, ProviderError, SettingsRepository};
use invest_core::services::budget::Feature;
use invest_core::value_objects::ProviderId;
use serde::Serialize;

use super::queue::{ApiQueue, Queued};
use super::registry::ProviderRegistry;
use crate::AppError;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct KeyTestDto {
    pub ok: bool,
    pub message: String,
}

/// What `step` says: the answer, or how long to wait for the queue.
#[derive(Debug, PartialEq)]
pub enum KeyTestStep {
    Done(KeyTestDto),
    Wait(Duration),
}

pub struct TestApiKey {
    settings: Arc<dyn SettingsRepository>,
    providers: ProviderRegistry,
    queue: Arc<ApiQueue>,
}

impl TestApiKey {
    pub fn new(settings: Arc<dyn SettingsRepository>, providers: ProviderRegistry, queue: Arc<ApiQueue>) -> Self {
        Self { settings, providers, queue }
    }

    /// One try: the caller waits and tries again on `Wait` (a test is never queued for long).
    pub fn step(&self, provider_id: &str) -> Result<KeyTestStep, AppError> {
        let p = ProviderId::from_id(provider_id).ok_or_else(|| AppError::invalid(format!("unknown provider \"{provider_id}\"")))?;
        let provider = self.providers.get(p)?;
        let limits = self.settings.load()?.limits_for(p);
        let cost = provider.cost(MarketRequest::TestKey);
        let done = |ok: bool, message: String| Ok(KeyTestStep::Done(KeyTestDto { ok, message }));
        match self.queue.send(p, limits, Feature::KeyTest, cost, "key test", || provider.test_key(), |s| s.clone())? {
            Queued::Wait(d) => Ok(KeyTestStep::Wait(d)),
            Queued::Refused(reason) => done(false, format!("Not sent: {reason}.")),
            Queued::Sent(Ok(answer)) => done(true, format!("The key works: {} answered ({answer}).", p.name())),
            Queued::Sent(Err(ProviderError::NoApiKey)) => done(false, format!("No {} key to test: paste one above.", p.name())),
            Queued::Sent(Err(ProviderError::Refused(m))) => done(false, format!("The key was refused: {m}")),
            Queued::Sent(Err(ProviderError::RateLimited(m))) => done(false, format!("The key is valid but today's limit is reached: {m}")),
            Queued::Sent(Err(e)) => done(false, format!("Couldn't tell: {e}")),
        }
    }
}
