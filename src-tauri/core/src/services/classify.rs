//! First guess of an instrument's kind and asset class from its name, for imported holdings.
//! Always editable afterwards: it is only a guess.

use crate::value_objects::{AssetClass, InstrumentKind};

fn has(name: &str, words: &[&str]) -> bool {
    words.iter().any(|w| name.contains(w))
}

pub fn guess_kind(name: &str) -> InstrumentKind {
    let n = format!(" {} ", name.to_lowercase());
    if has(&n, &[" cash", "money market"]) && !has(&n, &["cashflow"]) {
        InstrumentKind::Cash
    } else if has(&n, &[" etf", "ucits etf", "ishares", "spdr", "xtrackers"]) {
        InstrumentKind::Etf
    } else if has(&n, &[" plc", "investment trust", " trust "]) && !has(&n, &["unit trust"]) {
        InstrumentKind::InvestmentTrust
    } else if has(&n, &[" fund", " oeic", "unit trust", " acc", " inc", "class "]) {
        InstrumentKind::Fund
    } else {
        InstrumentKind::Other
    }
}

pub fn guess_asset_class(name: &str) -> AssetClass {
    let n = format!(" {} ", name.to_lowercase());
    if has(&n, &[" cash", "money market", "liquidity"]) {
        AssetClass::Cash
    } else if has(&n, &["index-linked", "index linked", "inflation", " tips", "linker"]) {
        AssetClass::InflationLinkedBonds
    } else if has(&n, &[" bond", " debt", "fixed income"]) && has(&n, &["emerging", "global", "world", "aggregate"]) {
        AssetClass::GlobalBonds
    } else if has(&n, &["gilt", "government bond", "treasury", "sovereign"]) {
        AssetClass::GovernmentBonds
    } else if has(&n, &["corporate bond", "credit", "high yield", "sterling bond", "investment grade"]) {
        AssetClass::CorporateBonds
    } else if has(&n, &[" bond", "fixed interest", "fixed income", "aggregate"]) {
        AssetClass::GlobalBonds
    } else if has(&n, &["property", "real estate", "reit"]) {
        AssetClass::Property
    } else if has(&n, &[" gold"]) {
        AssetClass::Gold
    } else if has(&n, &["commodit"]) {
        AssetClass::Commodities
    } else if has(&n, &["natural resource", "mining", "energy", "infrastructure"]) {
        AssetClass::NaturalResources
    } else if has(&n, &["emerging", " em ", "asia pacific ex", "china", "india"]) {
        AssetClass::EmergingEquity
    } else if has(&n, &["small cap", "smallcap", "smaller compan", "small-cap", "mid cap", "mid-cap", "russell 2000"]) {
        AssetClass::SmallCapEquity
    } else if has(&n, &["mixed", "multi-asset", "multi asset", "managed", "balanced", "lifestrategy", "portfolio"]) {
        AssetClass::MultiAsset
    } else if has(&n, &[" uk ", "ftse 100", "ftse 250", "all share", "all-share", "british", "u.k."]) {
        AssetClass::UkEquity
    } else if has(&n, &[" us ", "u.s.", "s&p", "american", "north america", "nasdaq", " usa "]) {
        AssetClass::UsEquity
    } else if has(&n, &["ex us", "ex-us", "developed world ex", "europe", "japan", "pacific", "international"]) {
        AssetClass::DevelopedExUsEquity
    } else if has(&n, &["global", "world", "all-world", "all world", "msci acwi"]) {
        AssetClass::GlobalEquity
    } else {
        AssetClass::Unclassified
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn common_fund_names() {
        assert_eq!(guess_asset_class("Scottish Widows UK Index Fund A Acc"), AssetClass::UkEquity);
        assert_eq!(guess_asset_class("Vanguard FTSE All-World UCITS ETF"), AssetClass::GlobalEquity);
        assert_eq!(guess_asset_class("iShares Index-Linked Gilt Index"), AssetClass::InflationLinkedBonds);
        assert_eq!(guess_asset_class("L&G Global Emerging Markets Index"), AssetClass::EmergingEquity);
        assert_eq!(guess_asset_class("Vanguard LifeStrategy 60% Equity"), AssetClass::MultiAsset);
        assert_eq!(guess_asset_class("Cash"), AssetClass::Cash);
        assert_eq!(guess_kind("Vanguard FTSE All-World UCITS ETF"), InstrumentKind::Etf);
        assert_eq!(guess_kind("Scottish Widows UK Index Fund A Acc"), InstrumentKind::Fund);
        assert_eq!(guess_kind("Cash"), InstrumentKind::Cash);
        // ETF names as providers give them
        assert_eq!(guess_asset_class("Vanguard S&P 500 UCITS ETF"), AssetClass::UsEquity);
        assert_eq!(guess_asset_class("iShares S&P SmallCap 600 UCITS ETF"), AssetClass::SmallCapEquity);
        assert_eq!(guess_asset_class("Vanguard USD Emerging Markets Government Bond UCITS ETF"), AssetClass::GlobalBonds);
        assert_eq!(guess_asset_class("Vanguard USD Corporate Bond UCITS ETF"), AssetClass::CorporateBonds);
        assert_eq!(guess_asset_class("iShares $ TIPS UCITS ETF"), AssetClass::InflationLinkedBonds);
        assert_eq!(guess_asset_class("iShares UK Property UCITS ETF"), AssetClass::Property);
        assert_eq!(guess_asset_class("Vanguard FTSE Developed Europe UCITS ETF"), AssetClass::DevelopedExUsEquity);
    }
}
