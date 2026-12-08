//! The famous strategies, mapped onto the app's asset classes, and an example UK-listed ETF per
//! asset class (what a UK ISA can actually hold; also the proxy whose price history stands for
//! the class in backtests).
//!
//! The originals are mostly American (US stocks as "domestic", Treasuries as bonds). Seen from
//! a UK ISA: "total stock market" → US equity or global equity as the original intends,
//! Treasuries → government bonds (gilts), TIPS → inflation-linked gilts, T-bills → cash.

use rust_decimal::Decimal;
use rust_decimal::dec;

use crate::entities::{Link, Strategy, StrategyId, TargetWeight};
use crate::value_objects::AssetClass;

/// A UK-listed fund standing for an asset class.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExampleFund {
    /// LSE ticker (EPIC).
    pub ticker: &'static str,
    pub name: &'static str,
}

/// The example (and backtest proxy) for each asset class. None: no single fund fits (multi-asset,
/// unclassified).
pub fn example_fund(class: AssetClass) -> Option<ExampleFund> {
    use AssetClass::*;
    let f = |ticker, name| Some(ExampleFund { ticker, name });
    match class {
        UkEquity => f("VUKE", "Vanguard FTSE 100 UCITS ETF"),
        UsEquity => f("VUSA", "Vanguard S&P 500 UCITS ETF"),
        GlobalEquity => f("VWRL", "Vanguard FTSE All-World UCITS ETF"),
        DevelopedExUsEquity => f("VERX", "Vanguard FTSE Developed Europe ex UK UCITS ETF"),
        EmergingEquity => f("VFEM", "Vanguard FTSE Emerging Markets UCITS ETF"),
        SmallCapEquity => f("WLDS", "iShares MSCI World Small Cap UCITS ETF"),
        Property => f("IWDP", "iShares Developed Markets Property Yield UCITS ETF"),
        NaturalResources => f("SPGP", "iShares Gold Producers UCITS ETF"),
        Commodities => f("CMOP", "Invesco Bloomberg Commodity UCITS ETF"),
        Gold => f("SGLN", "iShares Physical Gold ETC"),
        GovernmentBonds => f("IGLT", "iShares Core UK Gilts UCITS ETF"),
        InflationLinkedBonds => f("INXG", "iShares £ Index-Linked Gilts UCITS ETF"),
        CorporateBonds => f("SLXX", "iShares Core £ Corp Bond UCITS ETF"),
        GlobalBonds => f("VAGP", "Vanguard Global Aggregate Bond UCITS ETF (GBP hedged)"),
        Cash => f("ERNS", "iShares £ Ultrashort Bond UCITS ETF"),
        MultiAsset | Unclassified => None,
    }
}

fn link(label: &str, url: &str) -> Link {
    Link { label: label.into(), url: url.into() }
}

fn strategy(key: &str, name: &str, author: &str, description: &str, links: Vec<Link>, band: Decimal, targets: &[(AssetClass, Decimal)]) -> Strategy {
    Strategy {
        id: Some(StrategyId::library(key)),
        name: name.into(),
        author: author.into(),
        description: description.into(),
        links,
        targets: targets.iter().map(|(c, w)| TargetWeight { asset_class: *c, weight_pct: *w }).collect(),
        band_pct: band,
    }
}

/// The key of the strategy I follow unless I choose another.
pub const DEFAULT_FOLLOWED: &str = "seven_twelve";

const PC: &str = "portfoliocharts.com";

pub fn library() -> Vec<Strategy> {
    use AssetClass::*;
    let twelfth = dec!(8.33);
    vec![
        strategy(
            "seven_twelve",
            "7Twelve",
            "Craig Israelsen",
            "Twelve funds in equal weights across seven asset classes: US large, mid and small caps, \
             developed and emerging markets, property, natural resources, commodities, bonds, \
             inflation-linked bonds, international bonds and cash. Broad diversification, rebalanced \
             back to equal twelfths. Here the three US size funds become US equity (two twelfths) and \
             small caps (one twelfth).",
            vec![link(&format!("7Twelve on {PC}"), "https://portfoliocharts.com/portfolios/7twelve-portfolio/")],
            dec!(3),
            &[
                (UsEquity, dec!(16.67)),
                (SmallCapEquity, twelfth),
                (DevelopedExUsEquity, twelfth),
                (EmergingEquity, twelfth),
                (Property, twelfth),
                (NaturalResources, twelfth),
                (Commodities, twelfth),
                (GovernmentBonds, twelfth),
                (InflationLinkedBonds, twelfth),
                (GlobalBonds, twelfth),
                (Cash, twelfth),
            ],
        ),
        strategy(
            "sixty_forty",
            "Classic 60/40",
            "Traditional balanced portfolio",
            "60% shares for growth, 40% bonds to soften the falls. The benchmark most other \
             strategies are compared with. Here: global shares and UK gilts.",
            vec![link(&format!("Classic 60/40 on {PC}"), "https://portfoliocharts.com/portfolios/classic-60-40-portfolio/")],
            dec!(5),
            &[(GlobalEquity, dec!(60)), (GovernmentBonds, dec!(40))],
        ),
        strategy(
            "three_fund",
            "Three-fund portfolio",
            "Bogleheads (Taylor Larimore)",
            "Home-market shares, international shares and bonds, each in one low-cost index fund. \
             Simple and cheap; the US original holds US stocks as home market: here US equity 48%, \
             developed ex-US 32%, gilts 20%.",
            vec![
                link("Bogleheads wiki", "https://www.bogleheads.org/wiki/Three-fund_portfolio"),
                link(&format!("Three-fund on {PC}"), "https://portfoliocharts.com/portfolios/three-fund-portfolio/"),
            ],
            dec!(5),
            &[(UsEquity, dec!(48)), (DevelopedExUsEquity, dec!(32)), (GovernmentBonds, dec!(20))],
        ),
        strategy(
            "all_weather",
            "All Weather",
            "Ray Dalio (Bridgewater), as popularised by Tony Robbins",
            "Balanced by risk rather than by money, to hold up whatever the economy does (growth or \
             recession, inflation or deflation): 30% shares, 55% government bonds (long and \
             intermediate), 7.5% gold, 7.5% commodities.",
            vec![
                link("Bridgewater: The All Weather Story", "https://www.bridgewater.com/research-and-insights/the-all-weather-story"),
                link(&format!("All Seasons on {PC}"), "https://portfoliocharts.com/portfolios/all-seasons-portfolio/"),
            ],
            dec!(5),
            &[(UsEquity, dec!(30)), (GovernmentBonds, dec!(55)), (Gold, dec!(7.5)), (Commodities, dec!(7.5))],
        ),
        strategy(
            "permanent",
            "Permanent Portfolio",
            "Harry Browne",
            "Four equal parts, one for each economic season: shares (prosperity), long government \
             bonds (deflation), gold (inflation) and cash (recession). Rebalanced when a part leaves \
             15–35%.",
            vec![link(&format!("Permanent Portfolio on {PC}"), "https://portfoliocharts.com/portfolios/permanent-portfolio/")],
            dec!(10),
            &[(GlobalEquity, dec!(25)), (GovernmentBonds, dec!(25)), (Gold, dec!(25)), (Cash, dec!(25))],
        ),
        strategy(
            "golden_butterfly",
            "Golden Butterfly",
            "Tyler (portfoliocharts.com)",
            "The Permanent Portfolio with a tilt to growth: total market and small-cap value shares, \
             long and short bonds, and gold, 20% each.",
            vec![link(&format!("Golden Butterfly on {PC}"), "https://portfoliocharts.com/portfolios/golden-butterfly-portfolio/")],
            dec!(5),
            &[(UsEquity, dec!(20)), (SmallCapEquity, dec!(20)), (GovernmentBonds, dec!(20)), (Cash, dec!(20)), (Gold, dec!(20))],
        ),
        strategy(
            "swensen",
            "Swensen (Yale model for individuals)",
            "David Swensen, Unconventional Success",
            "The Yale endowment's manager's portfolio for individual investors: mostly equity, spread \
             across home, developed and emerging markets and property, with government and \
             inflation-linked bonds for safety.",
            vec![
                link(&format!("Swensen on {PC}"), "https://portfoliocharts.com/portfolios/swensen-portfolio/"),
                link("Bogleheads: lazy portfolios", "https://www.bogleheads.org/wiki/Lazy_portfolios"),
            ],
            dec!(5),
            &[
                (UsEquity, dec!(30)),
                (DevelopedExUsEquity, dec!(15)),
                (EmergingEquity, dec!(5)),
                (Property, dec!(20)),
                (GovernmentBonds, dec!(15)),
                (InflationLinkedBonds, dec!(15)),
            ],
        ),
        strategy(
            "coffeehouse",
            "Coffeehouse",
            "Bill Schultheis",
            "40% bonds and six equity funds of 10% each (large, large value, small, small value, \
             international, property): diversified, then left alone except for rebalancing.",
            vec![
                link(&format!("Coffeehouse on {PC}"), "https://portfoliocharts.com/portfolios/coffeehouse-portfolio/"),
                link("Bogleheads: lazy portfolios", "https://www.bogleheads.org/wiki/Lazy_portfolios"),
            ],
            dec!(5),
            &[(GovernmentBonds, dec!(40)), (UsEquity, dec!(20)), (SmallCapEquity, dec!(20)), (DevelopedExUsEquity, dec!(10)), (Property, dec!(10))],
        ),
        strategy(
            "ivy",
            "Ivy Portfolio",
            "Mebane Faber, after the Harvard and Yale endowments",
            "Five equal parts: home shares, foreign shares, bonds, property and commodities. Faber's \
             book adds a trend rule (hold each part only above its 10-month average); here it is the \
             plain buy-and-rebalance version.",
            vec![
                link(&format!("Ivy on {PC}"), "https://portfoliocharts.com/portfolios/ivy-portfolio/"),
                link("Bogleheads: lazy portfolios", "https://www.bogleheads.org/wiki/Lazy_portfolios"),
            ],
            dec!(5),
            &[(UsEquity, dec!(20)), (DevelopedExUsEquity, dec!(20)), (GovernmentBonds, dec!(20)), (Property, dec!(20)), (Commodities, dec!(20))],
        ),
    ]
}

pub fn find(id: &StrategyId) -> Option<Strategy> {
    library().into_iter().find(|s| s.id.as_ref() == Some(id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_library_strategy_is_valid_and_has_examples() {
        let lib = library();
        assert_eq!(lib.len(), 9);
        for s in &lib {
            s.validate().unwrap_or_else(|e| panic!("{}: {e}", s.name));
            assert!(!s.links.is_empty(), "{}", s.name);
            for t in &s.targets {
                assert!(example_fund(t.asset_class).is_some(), "{}: no example for {:?}", s.name, t.asset_class);
            }
        }
        assert!(find(&StrategyId::library(DEFAULT_FOLLOWED)).is_some());
    }
}
