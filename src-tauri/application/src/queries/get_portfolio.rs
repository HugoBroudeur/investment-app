use std::cmp::Ordering;
use std::sync::Arc;

use invest_core::value_objects::ProviderId;
use invest_core::entities::Holding;
use invest_core::ports::{PortfolioRepository, SettingsRepository, TickerInfoRepository};
use invest_core::value_objects::InstrumentKind;
use invest_core::services::valuation::value_portfolio;

use crate::AppError;
use crate::dto::{AllocationDto, FamilyDto, PortfolioDto, PortfolioSort, PortfolioSortKey};
use crate::mappers::{holding_row, money};

/// The portfolio as shown on the Portfolio tab: every holding valued, sorted, with totals and
/// the split by asset class.
pub struct GetPortfolio {
    repo: Arc<dyn PortfolioRepository>,
    /// For flagging the holdings no provider can price.
    coverage: Option<(Arc<dyn TickerInfoRepository>, Arc<dyn SettingsRepository>)>,
}

impl GetPortfolio {
    pub fn new(repo: Arc<dyn PortfolioRepository>) -> Self {
        Self { repo, coverage: None }
    }

    pub fn with_coverage(mut self, info: Arc<dyn TickerInfoRepository>, settings: Arc<dyn SettingsRepository>) -> Self {
        self.coverage = Some((info, settings));
        self
    }

    /// Whether a provider can price a holding, and why not.
    fn coverage(&self, h: &Holding) -> Result<(Option<String>, Option<String>), AppError> {
        let Some((info, _)) = &self.coverage else { return Ok((None, None)) };
        if h.instrument.kind == InstrumentKind::Cash {
            return Ok((None, None));
        }
        let Some(ticker) = h.instrument.ticker.as_deref().map(str::trim).filter(|t| !t.is_empty()) else {
            return Ok((Some("no_ticker".into()), Some("No ticker: no provider can price it. Its price comes from imports or is typed in.".into())));
        };
        let ticker = ticker.to_uppercase();
        if info.find_listing(&ticker)?.is_some() {
            return Ok((Some("covered".into()), None));
        }
        let asked: Vec<&str> = ProviderId::ALL.into_iter().filter_map(|p| info.get(p, &ticker).ok().flatten().map(|_| p.name())).collect();
        Ok(if asked.is_empty() {
            (Some("not_looked_up".into()), Some(format!("{ticker} hasn't been looked up yet (Look up tickers).")))
        } else {
            (
                Some("not_listed".into()),
                Some(format!("{} doesn't list {ticker} on the LSE (common for UK funds / OEICs): its price stays the one imported or typed in.", asked.join(", "))),
            )
        })
    }

    pub fn execute(&self, sort: PortfolioSort) -> Result<PortfolioDto, AppError> {
        let holdings = self.repo.list()?;
        let val = value_portfolio(&holdings);

        let mut order: Vec<usize> = (0..holdings.len()).collect();
        let by = |a: &usize, b: &usize| -> Ordering {
            let (ha, hb) = (&holdings[*a], &holdings[*b]);
            let (va, vb) = (&val.holdings[*a], &val.holdings[*b]);
            // missing values sort last whatever the direction
            fn opt<T: Ord>(a: Option<T>, b: Option<T>, desc: bool) -> Ordering {
                match (a, b) {
                    (Some(a), Some(b)) => if desc { b.cmp(&a) } else { a.cmp(&b) },
                    (Some(_), None) => Ordering::Less,
                    (None, Some(_)) => Ordering::Greater,
                    (None, None) => Ordering::Equal,
                }
            }
            let d = sort.desc;
            let primary = match sort.key {
                PortfolioSortKey::Name => opt(Some(ha.instrument.name.to_lowercase()), Some(hb.instrument.name.to_lowercase()), d),
                PortfolioSortKey::AssetClass => opt(Some(ha.instrument.asset_class.label()), Some(hb.instrument.asset_class.label()), d),
                PortfolioSortKey::Units => opt(Some(ha.units), Some(hb.units), d),
                PortfolioSortKey::Price => opt(ha.price.as_ref().and_then(|q| q.price.in_gbp()), hb.price.as_ref().and_then(|q| q.price.in_gbp()), d),
                PortfolioSortKey::Value => opt(va.value, vb.value, d),
                PortfolioSortKey::BookCost => opt(ha.book_cost, hb.book_cost, d),
                PortfolioSortKey::Gain => opt(va.gain, vb.gain, d),
                PortfolioSortKey::GainPct => opt(va.gain_pct, vb.gain_pct, d),
                PortfolioSortKey::PriceDate => opt(ha.price.as_ref().map(|q| q.as_of), hb.price.as_ref().map(|q| q.as_of), d),
            };
            primary.then_with(|| ha.instrument.name.to_lowercase().cmp(&hb.instrument.name.to_lowercase()))
        };
        order.sort_by(by);

        let dates: Vec<_> = holdings.iter().filter_map(|h| h.price.as_ref().map(|q| q.as_of)).collect();
        Ok(PortfolioDto {
            rows: order
                .iter()
                .map(|&i| {
                    let mut row = holding_row(&holdings[i], &val.holdings[i]);
                    (row.coverage, row.coverage_note) = self.coverage(&holdings[i])?;
                    Ok(row)
                })
                .collect::<Result<_, AppError>>()?,
            total_value: money(val.total_value.amount()),
            costed_book_cost: money(val.costed_book_cost.amount()),
            costed_value: money(val.costed_value.amount()),
            total_gain: val.total_gain.map(|m| money(m.amount())),
            total_gain_pct: val.total_gain_pct.map(money),
            allocation: val
                .allocation
                .iter()
                .map(|s| AllocationDto {
                    asset_class: s.asset_class.id().into(),
                    family: s.asset_class.family().id().into(),
                    label: s.asset_class.label().into(),
                    value: money(s.value.amount()),
                    weight_pct: money(s.weight_pct),
                    holdings: s.holdings,
                })
                .collect(),
            families: val
                .families
                .iter()
                .map(|s| FamilyDto { family: s.family.id().into(), label: s.family.label().into(), value: money(s.value.amount()), weight_pct: money(s.weight_pct) })
                .collect(),
            holdings: holdings.len(),
            unvalued: val.unvalued,
            without_cost: holdings.iter().filter(|h| h.book_cost.is_none() && h.instrument.kind != invest_core::value_objects::InstrumentKind::Cash).count(),
            oldest_price: dates.iter().min().map(|d| d.to_string()),
            newest_price: dates.iter().max().map(|d| d.to_string()),
        })
    }
}
