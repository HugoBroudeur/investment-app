//! Sending one request down the provider chain (`ProviderRegistry::chain`): the request's best
//! provider first (`MarketRequest::provider_order`); when it is out of calls (the app's budget or the provider's own limit), the
//! plan refuses, or it has nothing for the symbol, the next one. Each attempt goes through the
//! API queue, so it is budgeted, spaced and logged like any other call.

use std::sync::Arc;
use std::time::Duration;

use invest_core::entities::AppSettings;
use invest_core::ports::{BudgetLedger, Clock, MarketDataProvider, MarketRequest, ProviderError};
use invest_core::services::budget::{Feature, left_today};
use invest_core::value_objects::ProviderId;
use serde::Serialize;

use super::budget::usage;

use super::queue::{ApiQueue, Queued};
use super::registry::ProviderRegistry;
use crate::AppError;

/// One provider of the chain, and what it has left today for a feature.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ViaDto {
    pub provider: String,
    pub name: String,
    pub calls_left: u32,
}

/// The chain for a feature, with each provider's calls left today.
pub(crate) fn via(providers: &ProviderRegistry, ledger: &dyn BudgetLedger, settings: &AppSettings, feature: Feature, request: MarketRequest, now: std::time::SystemTime) -> Result<Vec<ViaDto>, AppError> {
    providers
        .chain(request, now)
        .iter()
        .map(|p| {
            let u = usage(ledger, p.id(), now)?;
            Ok(ViaDto { provider: p.id().id().into(), name: p.id().name().into(), calls_left: left_today(settings.limits_for(p.id()), &u, feature) })
        })
        .collect()
}

/// The provider a job is shown and logged under: the first of its chain, else of its order.
pub(crate) fn lead(providers: &ProviderRegistry, request: MarketRequest, now: std::time::SystemTime) -> ProviderId {
    providers.chain(request, now).first().or(providers.order(request).first()).map(|p| p.id()).unwrap_or(request.provider_order()[0])
}

/// "Alpha Vantage, then EODHD": for the UI.
pub(crate) fn names(via: &[ViaDto]) -> String {
    via.iter().map(|v| v.name.as_str()).collect::<Vec<_>>().join(", then ")
}

pub(crate) enum Tried<T> {
    /// The provider that answered, and its answer.
    Got(Arc<dyn MarketDataProvider>, T),
    /// The first provider to try can't send yet: try the step again after this long.
    Wait(Duration),
    /// Every provider that answered said it has nothing for the item (these ones), and none
    /// failed: the item fails, the run goes on.
    Nothing(Vec<ProviderId>, String),
    /// Providers were asked and none had it (one failed): this item fails, the run goes on.
    Failed(String),
    /// No provider can be asked now (all out of calls, or no key): the run stops.
    Stopped(String),
}

pub(crate) struct Request<'a> {
    pub settings: &'a AppSettings,
    pub feature: Feature,
    pub kind: MarketRequest,
    /// For the log, from the provider's symbol: `quote VUSA.LON`.
    pub what: &'a dyn Fn(&str) -> String,
    /// The provider's symbol for the item (by its naming rule).
    pub ticker: &'a str,
}

/// Tries each provider of the chain in turn. `call` sends the request for a provider symbol;
/// `empty` says when an answer has nothing (the next provider is tried).
pub(crate) fn send<T>(
    providers: &ProviderRegistry,
    queue: &ApiQueue,
    clock: &dyn Clock,
    r: Request<'_>,
    call: impl Fn(&dyn MarketDataProvider, &str) -> Result<T, ProviderError>,
    summary: impl Fn(&T) -> String,
    empty: impl Fn(&T) -> bool,
) -> Result<Tried<T>, AppError> {
    let chain = providers.chain(r.kind, clock.now());
    if chain.is_empty() {
        return Ok(Tried::Stopped(format!("no provider can be asked now ({})", providers.why_none(r.kind, clock.now()))));
    }
    // what each provider said; `answered`: one had a look at this item (not just "no more calls")
    let mut notes: Vec<String> = Vec::new();
    let mut answered = false;
    let mut empty_on: Vec<ProviderId> = Vec::new();
    let mut errored = false;
    let mut wait: Option<Duration> = None;
    let last = chain.len() - 1;
    for (i, p) in chain.iter().enumerate() {
        let id = p.id();
        let symbol = p.lse_symbol(r.ticker);
        let what = (r.what)(&symbol);
        let cost = p.cost(r.kind);
        let limits = r.settings.limits_for(id);
        // out of calls today: on to the next one quietly (the last one still logs its refusal)
        if i < last
            && let Some(reason) = queue.out_of_budget(id, limits, r.feature, cost)?
        {
            notes.push(format!("{}: {reason}", id.name()));
            continue;
        }
        match queue.send(id, limits, r.feature, cost, &what, || call(p.as_ref(), &symbol), &summary)? {
            // a provider that can't send yet: wait for it, unless a later one answers
            Queued::Wait(d) if wait.is_none() && notes.is_empty() => return Ok(Tried::Wait(d)),
            Queued::Wait(d) => {
                wait = Some(wait.map_or(d, |w| w.min(d)));
                notes.push(format!("{}: busy", id.name()));
            }
            Queued::Refused(reason) => notes.push(format!("{}: {reason}", id.name())),
            Queued::Sent(Ok(v)) if empty(&v) => {
                answered = true;
                empty_on.push(id);
                notes.push(format!("{}: nothing for {symbol}", id.name()));
            }
            Queued::Sent(Ok(v)) => return Ok(Tried::Got(p.clone(), v)),
            Queued::Sent(Err(e)) if e.stops_a_run() => {
                providers.set_out(id, &e, clock.now());
                notes.push(format!("{}: {e}", id.name()));
            }
            Queued::Sent(Err(e)) => {
                answered = true;
                errored = true;
                notes.push(format!("{}: {e}", id.name()));
            }
        }
    }
    let notes = notes.join("; ");
    Ok(match (answered, wait) {
        (true, _) if !errored => Tried::Nothing(empty_on, notes),
        (true, _) => Tried::Failed(notes),
        (false, Some(d)) => Tried::Wait(d),
        (false, None) => Tried::Stopped(notes),
    })
}
