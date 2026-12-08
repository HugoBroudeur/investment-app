//! Suggestions for the opportunity explorer's watchlist: large, long-established LSE companies
//! with steady dividends, and broad funds. A starting point to edit, not a recommendation.

pub struct Suggestion {
    pub ticker: &'static str,
    pub name: &'static str,
    pub why: &'static str,
}

pub fn suggestions() -> Vec<Suggestion> {
    let s = |ticker, name, why| Suggestion { ticker, name, why };
    vec![
        s("ULVR", "Unilever", "consumer staples, dividends for decades"),
        s("DGE", "Diageo", "consumer staples, long dividend record"),
        s("RKT", "Reckitt Benckiser", "consumer staples"),
        s("GSK", "GSK", "pharmaceuticals, steady dividend"),
        s("AZN", "AstraZeneca", "pharmaceuticals, FTSE 100's largest"),
        s("REL", "RELX", "information services, steady growth"),
        s("SSE", "SSE", "utility (renewables, networks)"),
        s("LGEN", "Legal & General", "insurer, high dividend"),
        s("VWRL", "Vanguard FTSE All-World UCITS ETF", "the whole world's shares"),
        s("VUKE", "Vanguard FTSE 100 UCITS ETF", "the UK's largest companies"),
        s("VUSA", "Vanguard S&P 500 UCITS ETF", "the largest US companies"),
    ]
}
