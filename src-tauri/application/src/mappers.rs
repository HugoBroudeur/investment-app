//! Domain → DTO.

use invest_core::entities::{Holding, PriceSource};
use invest_core::services::valuation::HoldingValuation;
use invest_core::value_objects::{Currency, InstrumentKind};
use rust_decimal::Decimal;

use crate::dto::HoldingRowDto;

pub fn money(d: Decimal) -> String {
    format!("{:.2}", d.round_dp(2))
}

pub fn plain(d: Decimal) -> String {
    d.normalize().to_string()
}

pub fn price_source(s: PriceSource) -> String {
    match s {
        PriceSource::Manual => "manual".into(),
        PriceSource::Import => "import".into(),
        PriceSource::Provider(p) => p.id().into(),
    }
}

pub fn holding_row(h: &Holding, v: &HoldingValuation) -> HoldingRowDto {
    let i = &h.instrument;
    let unvalued_reason = match (&h.price, v.value) {
        (_, Some(_)) => None,
        (None, None) => Some("no price".to_string()),
        (Some(q), None) if q.price.currency != Currency::Gbp && q.price.currency != Currency::Gbx => {
            Some(format!("price in {} needs an exchange rate", q.price.currency.code()))
        }
        (Some(_), None) => Some("can't be valued".to_string()),
    };
    HoldingRowDto {
        id: h.id.map(|i| i.0).unwrap_or_default(),
        name: i.name.clone(),
        isin: i.isin.as_ref().map(|x| x.to_string()),
        sedol: i.sedol.clone(),
        ticker: i.ticker.clone(),
        kind: i.kind.id().into(),
        kind_label: i.kind.label().into(),
        asset_class: i.asset_class.id().into(),
        asset_class_label: i.asset_class.label().into(),
        asset_family: i.asset_class.family().id().into(),
        units: plain(h.units),
        price: if i.kind == InstrumentKind::Cash { None } else { h.price.as_ref().map(|q| plain(q.price.amount)) },
        price_currency: h.price.as_ref().map(|q| q.price.currency.code().into()),
        price_date: h.price.as_ref().map(|q| q.as_of.to_string()),
        price_source: h.price.as_ref().map(|q| price_source(q.source)),
        value: v.value.map(|m| money(m.amount())),
        book_cost: h.book_cost.map(|m| money(m.amount())),
        gain: v.gain.map(|m| money(m.amount())),
        gain_pct: v.gain_pct.map(money),
        weight_pct: v.weight_pct.map(money),
        unvalued_reason,
        notes: h.notes.clone(),
        coverage: None,
        coverage_note: None,
    }
}
