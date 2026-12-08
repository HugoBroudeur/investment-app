//! Looking up the holdings' tickers (`VUSA`, `VHYL`…: what the Scottish Widows export gives) on
//! the providers (FMP first, then the next one when it's out of calls: `fallback`), to learn each one's full name and kind (most are ETFs) and guess its
//! asset class. One call per ticker, asked once (cached), within the API budget.
//!
//! The presentation layer runs it as a loop: `step()` looks up one ticker and says what happened,
//! or how long to wait for the per-minute limit, or that it's finished.

use std::collections::BTreeSet;
use std::sync::Arc;

use invest_core::entities::Holding;
use invest_core::ports::{BudgetLedger, Clock, MarketRequest, PortfolioRepository, SettingsRepository, TickerInfo, TickerInfoRepository};
use invest_core::services::budget::Feature;
use invest_core::services::enrich::apply_listing;
use invest_core::value_objects::InstrumentKind;
use serde::Serialize;

use super::fallback::{self, Request, Tried, ViaDto};
use super::queue::ApiQueue;
use super::refresh_prices::looked_up;
use super::registry::ProviderRegistry;
use super::run::{Control, RunStep};
use crate::AppError;

const FEATURE: Feature = Feature::Identify;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct IdentifyPlanDto {
    pub provider: String,
    pub provider_name: String,
    /// Is there a provider that can do lookups (an adapter)?
    pub supported: bool,
    /// Tickers not looked up yet on any provider.
    pub to_look_up: Vec<String>,
    /// Tickers already looked up (found or not).
    pub known: usize,
    pub calls_needed: u32,
    /// On all the providers of the chain.
    pub calls_left_today: u32,
    /// The providers asked, in order, with their calls left.
    pub via: Vec<ViaDto>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum IdentifyStep {
    /// One ticker looked up. `name` None: the provider doesn't list it on the LSE.
    Looked { ticker: String, name: Option<String>, symbol: Option<String>, provider: String, holdings_updated: usize },
    /// That ticker's lookup failed; the others can go on.
    Failed { ticker: String, reason: String },
    /// Waiting for its turn in the queue (gap between calls, per-minute limit, or a "too fast"
    /// answer): try again after this long.
    Wait { millis: u64 },
    /// Nothing left to look up.
    Done,
    /// The run can't go on (budget used, no key, provider refusing…).
    Stopped { reason: String },
}

impl RunStep for IdentifyStep {
    fn control(&self) -> Control {
        match self {
            IdentifyStep::Looked { .. } => Control::Next,
            IdentifyStep::Failed { ticker, .. } => Control::Skip(ticker.clone()),
            IdentifyStep::Wait { millis } => Control::Wait(std::time::Duration::from_millis(*millis)),
            IdentifyStep::Done | IdentifyStep::Stopped { .. } => Control::End,
        }
    }
}

pub struct IdentifyTickers {
    portfolio: Arc<dyn PortfolioRepository>,
    info: Arc<dyn TickerInfoRepository>,
    settings: Arc<dyn SettingsRepository>,
    ledger: Arc<dyn BudgetLedger>,
    providers: ProviderRegistry,
    queue: Arc<ApiQueue>,
    clock: Arc<dyn Clock>,
}

fn tickers(holdings: &[Holding]) -> BTreeSet<String> {
    holdings
        .iter()
        .filter(|h| h.instrument.kind != InstrumentKind::Cash)
        .filter_map(|h| h.instrument.ticker.as_ref().map(|t| t.trim().to_uppercase()))
        .filter(|t| !t.is_empty())
        .collect()
}

impl IdentifyTickers {
    pub fn new(
        portfolio: Arc<dyn PortfolioRepository>,
        info: Arc<dyn TickerInfoRepository>,
        settings: Arc<dyn SettingsRepository>,
        ledger: Arc<dyn BudgetLedger>,
        providers: ProviderRegistry,
        queue: Arc<ApiQueue>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self { portfolio, info, settings, ledger, providers, queue, clock }
    }

    /// Tickers not looked up on any provider yet (less `skip`), and how many were.
    fn pending(&self, skip: &[String]) -> Result<(Vec<String>, usize), AppError> {
        let all = tickers(&self.portfolio.list()?);
        let mut todo = Vec::new();
        let mut known = 0;
        for t in all {
            if looked_up(self.info.as_ref(), &t)? {
                known += 1;
            } else if !skip.contains(&t) {
                todo.push(t);
            }
        }
        Ok((todo, known))
    }

    pub fn plan(&self) -> Result<IdentifyPlanDto, AppError> {
        let s = self.settings.load()?;
        let r = MarketRequest::FindLseListing;
        let p = fallback::lead(&self.providers, r, self.clock.now());
        let (todo, known) = self.pending(&[])?;
        let per_call = self.providers.get(p).map(|pr| pr.cost(r).calls).unwrap_or(1);
        let via = fallback::via(&self.providers, self.ledger.as_ref(), &s, FEATURE, r, self.clock.now())?;
        Ok(IdentifyPlanDto {
            provider: p.id().into(),
            provider_name: if via.is_empty() { p.name().into() } else { fallback::names(&via) },
            supported: !self.providers.order(r).is_empty(),
            calls_needed: per_call * todo.len() as u32,
            to_look_up: todo,
            known,
            calls_left_today: via.iter().map(|v| v.calls_left).sum(),
            via,
        })
    }

    /// At the start of a run: the tickers already looked up are answered by the cache (logged
    /// and counted as cache hits).
    pub fn begin(&self) -> Result<(), AppError> {
        let p = fallback::lead(&self.providers, MarketRequest::FindLseListing, self.clock.now());
        let (_, known) = self.pending(&[])?;
        self.queue.cache_hits(p, FEATURE, known as u32, &format!("{known} ticker{} already looked up: not asked again", if known == 1 { "" } else { "s" }));
        Ok(())
    }

    /// Looks up the next ticker down the provider chain. `skip`: tickers whose lookup failed in
    /// this run. A provider that doesn't list it passes it to the next one.
    pub fn step(&self, skip: &[String]) -> Result<IdentifyStep, AppError> {
        let s = self.settings.load()?;
        let Some(ticker) = self.pending(skip)?.0.into_iter().next() else { return Ok(IdentifyStep::Done) };

        let what = |_: &str| format!("lookup {ticker}");
        let summary = |l: &Option<invest_core::ports::Listing>| match l {
            Some(l) => format!("{} · {}", l.symbol, l.name),
            None => "not listed on the LSE".into(),
        };
        let r = Request { settings: &s, feature: FEATURE, kind: MarketRequest::FindLseListing, what: &what, ticker: &ticker };
        // "not on the LSE" from one provider: the next one is asked; from all: not listed
        let (p, listing) = match fallback::send(&self.providers, &self.queue, self.clock.as_ref(), r, |pr, _| pr.find_lse_listing(&ticker), summary, Option::is_none)? {
            Tried::Got(pr, l) => (pr.id(), l),
            Tried::Nothing(on, _) => {
                for p in &on[1..] {
                    self.info.save(&TickerInfo { provider: *p, ticker: ticker.clone(), listing: None, fetched_on: self.clock.today() })?;
                }
                (on[0], None)
            }
            Tried::Wait(d) => return Ok(IdentifyStep::Wait { millis: d.as_millis().max(1) as u64 }),
            Tried::Failed(reason) => return Ok(IdentifyStep::Failed { ticker, reason }),
            Tried::Stopped(reason) => return Ok(IdentifyStep::Stopped { reason }),
        };
        self.info.save(&TickerInfo { provider: p, ticker: ticker.clone(), listing: listing.clone(), fetched_on: self.clock.today() })?;

        let mut updated = 0;
        if let Some(l) = &listing {
            for mut h in self.portfolio.list()? {
                if h.instrument.ticker.as_deref().is_some_and(|t| t.eq_ignore_ascii_case(&ticker)) && apply_listing(&mut h, l) {
                    self.portfolio.save(&h)?;
                    updated += 1;
                }
            }
        }
        Ok(IdentifyStep::Looked {
            ticker,
            name: listing.as_ref().map(|l| l.name.clone()),
            symbol: listing.map(|l| l.symbol),
            provider: p.id().into(),
            holdings_updated: updated,
        })
    }
}
