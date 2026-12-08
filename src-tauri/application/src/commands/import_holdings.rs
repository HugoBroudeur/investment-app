use std::sync::Arc;

use invest_core::entities::Holding;
use invest_core::ports::{Clock, PortfolioRepository, TickerInfoRepository};
use invest_core::services::enrich::apply_listing;
use invest_core::services::merge::merge_snapshot;

use crate::AppError;
use crate::dto::{ImportInput, ImportPreviewDto, ImportResultDto, ImportRowDto};
use crate::import::parse_snapshot;
use crate::mappers::{money, plain};

/// Imports a statement / export (CSV) of my holdings: first a preview of what would change,
/// then the import itself.
pub struct ImportHoldings {
    repo: Arc<dyn PortfolioRepository>,
    /// Tickers already looked up: new holdings get their names from it.
    info: Arc<dyn TickerInfoRepository>,
    clock: Arc<dyn Clock>,
}

impl ImportHoldings {
    pub fn new(repo: Arc<dyn PortfolioRepository>, info: Arc<dyn TickerInfoRepository>, clock: Arc<dyn Clock>) -> Self {
        Self { repo, info, clock }
    }

    pub fn preview(&self, input: ImportInput) -> Result<ImportPreviewDto, AppError> {
        let snap = parse_snapshot(&input.text, input.mapping, self.clock.today())?;
        let existing = self.repo.list()?;
        let ok: Vec<Holding> = snap.rows.iter().filter_map(|r| r.holding.as_ref().ok().cloned()).collect();
        let merged = merge_snapshot(&existing, &ok, true);
        let missing = existing
            .iter()
            .filter(|e| !merged.holdings.iter().any(|m| m.id.is_some() && m.id == e.id))
            .map(|e| e.instrument.name.clone())
            .collect();

        let rows = snap
            .rows
            .iter()
            .map(|r| match &r.holding {
                Ok(h) => ImportRowDto {
                    line: r.line,
                    name: h.instrument.name.clone(),
                    isin: h.instrument.isin.as_ref().map(|i| i.to_string()),
                    units: Some(plain(h.units)),
                    price: h.price.as_ref().map(|q| plain(q.price.amount)),
                    price_currency: h.price.as_ref().map(|q| q.price.currency.code().into()),
                    value: h.value().map(|v| money(v.amount())).or(r.value.map(money)),
                    book_cost: h.book_cost.map(|c| money(c.amount())),
                    asset_class_label: h.instrument.asset_class.label().into(),
                    action: if existing.iter().any(|e| e.same_instrument(&h.instrument)) { "update" } else { "new" }.into(),
                    error: None,
                },
                Err(e) => ImportRowDto {
                    line: r.line,
                    name: r.name.clone(),
                    isin: None,
                    units: None,
                    price: None,
                    price_currency: None,
                    value: r.value.map(money),
                    book_cost: None,
                    asset_class_label: String::new(),
                    action: "skip".into(),
                    error: Some(e.clone()),
                },
            })
            .collect();

        Ok(ImportPreviewDto {
            format: snap.format.map(Into::into),
            header_line: snap.header_line,
            headers: snap.headers,
            mapping: snap.mapping,
            rows,
            added: merged.counts.added,
            updated: merged.counts.updated,
            missing,
            warnings: snap.warnings,
        })
    }

    pub fn apply(&self, input: ImportInput) -> Result<ImportResultDto, AppError> {
        let snap = parse_snapshot(&input.text, input.mapping, self.clock.today())?;
        let ok: Vec<Holding> = snap.rows.into_iter().filter_map(|r| r.holding.ok()).collect();
        if ok.is_empty() {
            return Err(AppError::invalid("nothing to import: no row could be read"));
        }
        let existing = self.repo.list()?;
        let mut merged = merge_snapshot(&existing, &ok, input.remove_missing);
        for h in &mut merged.holdings {
            if let Some(t) = h.instrument.ticker.clone() {
                if let Some(l) = self.info.find_listing(&t)? {
                    apply_listing(h, &l);
                }
            }
        }
        self.repo.replace_all(&merged.holdings)?;
        let c = merged.counts;
        Ok(ImportResultDto { added: c.added, updated: c.updated, removed: c.removed, kept: c.kept })
    }
}
