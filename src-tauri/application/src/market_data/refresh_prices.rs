//! Refreshing the holdings' prices: one quote per looked-up ticker, through the API queue and
//! budget, from the best provider for prices (EODHD) or, when it is out of calls or has no price, the next one
//! with a key (`fallback`). Quotes are cached per provider
//! (`core::services::prices::QUOTE_FRESH_FOR`): a ticker with a recent quote on any provider
//! isn't asked again.
//!
//! Like the ticker lookup, the presentation layer runs it as a loop of `step()`s.

use std::collections::BTreeMap;
use std::sync::Arc;

use invest_core::entities::Holding;
use invest_core::ports::{BudgetLedger, CachedQuote, Clock, Listing, MarketRequest, PortfolioRepository, QuoteCache, SettingsRepository, TickerInfoRepository};
use invest_core::services::budget::Feature;
use invest_core::services::prices::{apply_quote, is_fresh};
use invest_core::value_objects::{Currency, InstrumentKind, ProviderId};
use rust_decimal::Decimal;
use serde::Serialize;

use super::fallback::{self, Request, Tried, ViaDto};
use super::registry::ProviderRegistry;
use super::queue::ApiQueue;
use super::run::{Control, RunStep};
use crate::AppError;

const FEATURE: Feature = Feature::Prices;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct RefreshPlanDto {
    pub provider: String,
    pub provider_name: String,
    pub supported: bool,
    /// Tickers whose quote is due.
    pub to_refresh: Vec<String>,
    /// Tickers with a recent quote (not asked again yet).
    pub fresh: usize,
    /// Tickers not looked up yet: run the ticker lookup first.
    pub not_looked_up: Vec<String>,
    /// Holdings the provider can't price (not listed, or no ticker): their price stays manual.
    pub not_covered: Vec<String>,
    pub calls_needed: u32,
    /// On all the providers of the chain.
    pub calls_left_today: u32,
    /// The providers asked, in order, with their calls left.
    pub via: Vec<ViaDto>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RefreshStep {
    /// One quote fetched. `price` None: the provider has no quote for it.
    Priced {
        ticker: String,
        symbol: String,
        /// The provider that answered.
        provider: String,
        price: Option<String>,
        currency: Option<String>,
        as_of: Option<String>,
        /// Change from the previous close, in %.
        change_pct: Option<String>,
        holdings_updated: usize,
    },
    Failed { ticker: String, reason: String },
    Wait { millis: u64 },
    Done,
    Stopped { reason: String },
}

impl RunStep for RefreshStep {
    fn control(&self) -> Control {
        match self {
            RefreshStep::Priced { .. } => Control::Next,
            RefreshStep::Failed { ticker, .. } => Control::Skip(ticker.clone()),
            RefreshStep::Wait { millis } => Control::Wait(std::time::Duration::from_millis(*millis)),
            RefreshStep::Done | RefreshStep::Stopped { .. } => Control::End,
        }
    }
}

pub struct RefreshPrices {
    portfolio: Arc<dyn PortfolioRepository>,
    info: Arc<dyn TickerInfoRepository>,
    quotes: Arc<dyn QuoteCache>,
    settings: Arc<dyn SettingsRepository>,
    ledger: Arc<dyn BudgetLedger>,
    providers: ProviderRegistry,
    queue: Arc<ApiQueue>,
    clock: Arc<dyn Clock>,
}

/// The holdings sorted out for one provider.
struct Targets {
    /// Ticker → its listing, one per ticker.
    listed: BTreeMap<String, Listing>,
    not_looked_up: Vec<String>,
    not_covered: Vec<String>,
}

fn ticker_of(h: &Holding) -> Option<String> {
    h.instrument.ticker.as_ref().map(|t| t.trim().to_uppercase()).filter(|t| !t.is_empty())
}

/// The listing's currency; LSE lines without one are taken as pence (the usual quote), and the
/// pence / pounds check against the last price corrects it if needed.
fn currency_of(l: &Listing) -> Currency {
    l.currency.unwrap_or(Currency::Gbx)
}

impl RefreshPrices {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        portfolio: Arc<dyn PortfolioRepository>,
        info: Arc<dyn TickerInfoRepository>,
        quotes: Arc<dyn QuoteCache>,
        settings: Arc<dyn SettingsRepository>,
        ledger: Arc<dyn BudgetLedger>,
        providers: ProviderRegistry,
        queue: Arc<ApiQueue>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self { portfolio, info, quotes, settings, ledger, providers, queue, clock }
    }

    fn targets(&self, holdings: &[Holding]) -> Result<Targets, AppError> {
        let mut t = Targets { listed: BTreeMap::new(), not_looked_up: Vec::new(), not_covered: Vec::new() };
        for h in holdings.iter().filter(|h| h.instrument.kind != InstrumentKind::Cash) {
            let Some(ticker) = ticker_of(h) else {
                t.not_covered.push(h.instrument.name.clone());
                continue;
            };
            // the listing any provider's lookup found; looked up and found nowhere: not covered
            match self.info.find_listing(&ticker)? {
                Some(l) => {
                    t.listed.insert(ticker, l);
                }
                None if looked_up(self.info.as_ref(), &ticker)? => t.not_covered.push(ticker),
                None => t.not_looked_up.push(ticker),
            }
        }
        t.not_looked_up.dedup();
        t.not_covered.dedup();
        Ok(t)
    }

    /// Puts a quote on every holding with that ticker; returns how many changed.
    fn apply(&self, p: ProviderId, ticker: &str, listing: &Listing, quote: &invest_core::ports::Quote) -> Result<usize, AppError> {
        let mut n = 0;
        for mut h in self.portfolio.list()? {
            if ticker_of(&h).as_deref() == Some(ticker) && h.instrument.kind != InstrumentKind::Cash && apply_quote(&mut h, quote, currency_of(listing), p) {
                self.portfolio.save(&h)?;
                n += 1;
            }
        }
        Ok(n)
    }

    /// The freshest recent quote of a ticker on any provider.
    fn fresh_quote(&self, ticker: &str) -> Result<Option<CachedQuote>, AppError> {
        let now = self.clock.now();
        let mut best: Option<CachedQuote> = None;
        for pr in self.providers.all() {
            if let Some(c) = self.quotes.get(pr.id(), &pr.lse_symbol(ticker))?
                && is_fresh(c.fetched_at, now)
                && best.as_ref().is_none_or(|b| c.fetched_at > b.fetched_at)
            {
                best = Some(c);
            }
        }
        Ok(best)
    }

    /// Tickers whose quote is due; puts fresh cached quotes on the holdings on the way (no call).
    fn due(&self, t: &Targets, skip: &[String]) -> Result<(Vec<String>, usize), AppError> {
        let mut due = Vec::new();
        let mut fresh = 0;
        for (ticker, l) in &t.listed {
            match self.fresh_quote(ticker)? {
                Some(c) => {
                    fresh += 1;
                    self.apply(c.provider, ticker, l, &c.quote)?;
                }
                None if skip.contains(ticker) => {}
                None => due.push(ticker.clone()),
            }
        }
        Ok((due, fresh))
    }

    pub fn plan(&self) -> Result<RefreshPlanDto, AppError> {
        let s = self.settings.load()?;
        let p = fallback::lead(&self.providers, MarketRequest::LatestQuote, self.clock.now());
        let t = self.targets(&self.portfolio.list()?)?;
        let (due, fresh) = self.due(&t, &[])?;
        let per_call = self.providers.get(p).map(|pr| pr.cost(MarketRequest::LatestQuote).calls).unwrap_or(1);
        let via = fallback::via(&self.providers, self.ledger.as_ref(), &s, FEATURE, MarketRequest::LatestQuote, self.clock.now())?;
        Ok(RefreshPlanDto {
            provider: p.id().into(),
            provider_name: if via.is_empty() { p.name().into() } else { fallback::names(&via) },
            supported: !self.providers.order(MarketRequest::LatestQuote).is_empty(),
            calls_needed: per_call * due.len() as u32,
            to_refresh: due,
            fresh,
            not_looked_up: t.not_looked_up,
            not_covered: t.not_covered,
            calls_left_today: via.iter().map(|v| v.calls_left).sum(),
            via,
        })
    }

    /// At the start of a run: the quotes still fresh are answered by the cache (logged and
    /// counted as cache hits).
    pub fn begin(&self) -> Result<(), AppError> {
        let p = fallback::lead(&self.providers, MarketRequest::LatestQuote, self.clock.now());
        let t = self.targets(&self.portfolio.list()?)?;
        let (_, fresh) = self.due(&t, &[])?;
        let hours = invest_core::services::prices::QUOTE_FRESH_FOR.as_secs() / 3600;
        self.queue.cache_hits(p, FEATURE, fresh as u32, &format!("{fresh} quote{} fetched less than {hours} h ago: not asked again", if fresh == 1 { "" } else { "s" }));
        Ok(())
    }

    /// Fetches the next due quote. `skip`: tickers that failed in this run.
    pub fn step(&self, skip: &[String]) -> Result<RefreshStep, AppError> {
        let s = self.settings.load()?;
        let t = self.targets(&self.portfolio.list()?)?;
        let Some(ticker) = self.due(&t, skip)?.0.into_iter().next() else { return Ok(RefreshStep::Done) };
        let listing = t.listed[&ticker].clone();

        let what = |symbol: &str| format!("quote {symbol}");
        let summary = |q: &Option<invest_core::ports::Quote>| match q {
            Some(q) => format!("{} on {}", q.price.normalize(), q.as_of),
            None => "no quote".into(),
        };
        let r = Request { settings: &s, feature: FEATURE, kind: MarketRequest::LatestQuote, what: &what, ticker: &ticker };
        let (provider, quote) = match fallback::send(&self.providers, &self.queue, self.clock.as_ref(), r, |pr, sym| pr.latest_quote(sym), summary, Option::is_none)? {
            Tried::Got(pr, Some(q)) => (pr.id(), q),
            Tried::Got(_, None) => return Ok(RefreshStep::Failed { ticker, reason: "no quote".into() }),
            Tried::Wait(d) => return Ok(RefreshStep::Wait { millis: d.as_millis().max(1) as u64 }),
            Tried::Failed(reason) | Tried::Nothing(_, reason) => return Ok(RefreshStep::Failed { ticker, reason }),
            Tried::Stopped(reason) => return Ok(RefreshStep::Stopped { reason }),
        };
        let p = provider;
        self.quotes.save(&CachedQuote { provider: p, quote: quote.clone(), fetched_at: self.clock.now() })?;
        let updated = self.apply(p, &ticker, &listing, &quote)?;
        let change_pct = quote
            .previous_close
            .filter(|c| !c.is_zero())
            .map(|c| ((quote.price - c) / c * Decimal::ONE_HUNDRED).round_dp(2).to_string());
        Ok(RefreshStep::Priced {
            ticker,
            symbol: quote.symbol.clone(),
            provider: p.id().into(),
            price: Some(quote.price.normalize().to_string()),
            currency: Some(currency_of(&listing).code().into()),
            as_of: Some(quote.as_of.to_string()),
            change_pct,
            holdings_updated: updated,
        })
    }
}

/// Whether a ticker was looked up on any provider (found or not).
pub(crate) fn looked_up(info: &dyn invest_core::ports::TickerInfoRepository, ticker: &str) -> Result<bool, AppError> {
    for p in ProviderId::ALL {
        if info.get(p, ticker)?.is_some() {
            return Ok(true);
        }
    }
    Ok(false)
}
