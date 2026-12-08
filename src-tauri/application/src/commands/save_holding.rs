use std::sync::Arc;

use invest_core::entities::{Holding, HoldingId, Instrument, PriceQuote, PriceSource};
use invest_core::ports::{Clock, PortfolioRepository};
use invest_core::value_objects::{AssetClass, Currency, InstrumentKind, Isin, Money, Price};

use crate::dto::HoldingInput;
use crate::{AppError, parse};

/// Adds or edits a holding from the edit form.
pub struct SaveHolding {
    repo: Arc<dyn PortfolioRepository>,
    clock: Arc<dyn Clock>,
}

impl SaveHolding {
    pub fn new(repo: Arc<dyn PortfolioRepository>, clock: Arc<dyn Clock>) -> Self {
        Self { repo, clock }
    }

    pub fn execute(&self, input: HoldingInput) -> Result<i64, AppError> {
        let existing = match input.id {
            Some(id) => Some(self.repo.get(HoldingId(id))?.ok_or_else(|| AppError::NotFound(format!("holding {id}")))?),
            None => None,
        };
        let holding = to_holding(&input, existing.as_ref(), self.clock.today())?;
        holding.validate()?;
        Ok(self.repo.save(&holding)?.0)
    }
}

fn opt(s: &Option<String>) -> Option<String> {
    s.as_ref().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

fn to_holding(i: &HoldingInput, existing: Option<&Holding>, today: chrono::NaiveDate) -> Result<Holding, AppError> {
    let kind = InstrumentKind::from_id(&i.kind).ok_or_else(|| AppError::invalid(format!("unknown kind \"{}\"", i.kind)))?;
    let asset_class = AssetClass::from_id(&i.asset_class).ok_or_else(|| AppError::invalid(format!("unknown asset class \"{}\"", i.asset_class)))?;
    let isin = opt(&i.isin).map(|s| Isin::parse(&s)).transpose()?;
    let units = parse::decimal_field(if kind == InstrumentKind::Cash { "amount" } else { "units" }, &i.units).map_err(AppError::Invalid)?;
    let book_cost = parse::optional_decimal_field("book cost", i.book_cost.as_deref()).map_err(AppError::Invalid)?.map(Money::gbp);

    let price = if kind == InstrumentKind::Cash {
        None
    } else {
        match parse::optional_decimal_field("price", i.price.as_deref()).map_err(AppError::Invalid)? {
            None => None,
            Some(amount) => {
                let currency = Currency::from_code(&i.price_currency).ok_or_else(|| AppError::invalid(format!("unknown currency \"{}\"", i.price_currency)))?;
                let as_of = match opt(&i.price_date) {
                    Some(d) => parse::date(&d).ok_or_else(|| AppError::invalid(format!("price date: \"{d}\" is not a date")))?,
                    None => today,
                };
                let price = Price::new(amount, currency);
                // An unchanged price keeps where it came from; a changed one is now manual.
                let source = existing
                    .and_then(|h| h.price.as_ref())
                    .filter(|q| q.price == price && q.as_of == as_of)
                    .map(|q| q.source)
                    .unwrap_or(PriceSource::Manual);
                Some(PriceQuote { price, as_of, source })
            }
        }
    };

    Ok(Holding {
        id: i.id.map(HoldingId),
        instrument: Instrument {
            name: i.name.trim().to_string(),
            isin,
            sedol: opt(&i.sedol),
            ticker: opt(&i.ticker).map(|t| t.to_uppercase()),
            kind,
            asset_class,
        },
        units,
        book_cost,
        price,
        notes: i.notes.trim().to_string(),
    })
}
