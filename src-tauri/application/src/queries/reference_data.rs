use invest_core::value_objects::{AssetClass, Currency, InstrumentKind};

use crate::dto::{OptionDto, ReferenceDataDto};

pub fn reference_data() -> ReferenceDataDto {
    let o = |id: &str, label: &str| OptionDto { id: id.into(), label: label.into() };
    ReferenceDataDto {
        asset_classes: AssetClass::ALL.iter().map(|a| o(a.id(), a.label())).collect(),
        kinds: InstrumentKind::ALL.iter().map(|k| o(k.id(), k.label())).collect(),
        currencies: Currency::ALL
            .iter()
            .map(|c| o(c.code(), match c {
                Currency::Gbp => "£ (GBP)",
                Currency::Gbx => "pence (GBX)",
                Currency::Usd => "$ (USD)",
                Currency::Eur => "€ (EUR)",
            }))
            .collect(),
    }
}
