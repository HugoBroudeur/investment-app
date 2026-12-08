use chrono::NaiveDate;
use invest_core::entities::{Holding, Instrument, PriceQuote, PriceSource};
use invest_core::services::classify::{guess_asset_class, guess_kind};
use invest_core::value_objects::{AssetClass, Currency, InstrumentKind, Isin, Money, Price};
use rust_decimal::Decimal;

use crate::AppError;
use crate::dto::ColumnMapping;
use crate::parse;

#[derive(Debug, Clone)]
pub struct ParsedRow {
    /// 1-based line in the file.
    pub line: usize,
    /// The name as read, for showing rows that failed.
    pub name: String,
    pub holding: Result<Holding, String>,
    /// The value column, when there is one (shown in the preview).
    pub value: Option<Decimal>,
}

#[derive(Debug, Clone)]
pub struct ParsedSnapshot {
    /// A known export format, when the header row matches one.
    pub format: Option<&'static str>,
    pub header_line: usize,
    pub headers: Vec<String>,
    pub mapping: ColumnMapping,
    pub rows: Vec<ParsedRow>,
    pub warnings: Vec<String>,
}

/// The file's records with their 1-based line numbers (blank lines are skipped by the reader).
fn records(text: &str) -> Result<Vec<(usize, Vec<String>)>, AppError> {
    let first = text.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    let delimiter = [b',', b';', b'\t']
        .into_iter()
        .max_by_key(|d| first.bytes().filter(|b| b == d).count())
        .unwrap_or(b',');
    let body = text.trim_start_matches('\u{feff}');
    let mut rd = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .delimiter(delimiter)
        .from_reader(body.as_bytes());
    let mut out = Vec::new();
    for r in rd.records() {
        let r = r.map_err(|e| AppError::invalid(format!("the file isn't valid CSV: {e}")))?;
        // the reader's own line count skips blank lines: count from the byte offset
        let mut at = r.position().map(|p| p.byte() as usize).unwrap_or(0).min(body.len());
        // the position can be on the blank lines before the record
        while at < body.len() && matches!(body.as_bytes()[at], b'\n' | b'\r') {
            at += 1;
        }
        let line = body.as_bytes()[..at].iter().filter(|&&b| b == b'\n').count() + 1;
        out.push((line, r.iter().map(|c| c.trim().to_string()).collect()));
    }
    Ok(out)
}

/// Name of the Scottish Widows share dealing valuation export.
pub const SCOTTISH_WIDOWS: &str = "Scottish Widows share dealing valuation";

/// Known export formats, recognised by their exact header row.
///
/// Scottish Widows share dealing (Account valuation → export):
/// `Company,Holding,Avg Cost,Book Cost,Latest Price,Valuation,+ / -,+ / -` where Company is the
/// ticker (EPIC), Holding the units, prices in pence (`*` = delayed price), amounts in £, and a
/// last row with only the totals.
fn known_format(lower: &[String]) -> Option<(&'static str, ColumnMapping)> {
    let h: Vec<&str> = lower.iter().map(|s| s.trim()).collect();
    if h.len() >= 6 && h[..6] == ["company", "holding", "avg cost", "book cost", "latest price", "valuation"] {
        return Some((
            SCOTTISH_WIDOWS,
            ColumnMapping {
                name: Some(0),
                ticker: Some(0),
                units: Some(1),
                book_cost: Some(3),
                price: Some(4),
                value: Some(5),
                price_in_pence: Some(true),
                ..Default::default()
            },
        ));
    }
    None
}

/// Recognises the columns of a header row: a known export format, or else by column names, most
/// specific fields first, so "Book cost" isn't taken for a value and "Price date" isn't taken
/// for a price.
pub fn detect_mapping(headers: &[String]) -> ColumnMapping {
    detect(headers).1
}

fn detect(headers: &[String]) -> (Option<&'static str>, ColumnMapping) {
    let lower: Vec<String> = headers.iter().map(|h| h.to_lowercase()).collect();
    if let Some((name, m)) = known_format(&lower) {
        return (Some(name), m);
    }
    let average = |h: &str| h.contains("avg") || h.contains("average");
    let mut taken = vec![false; headers.len()];
    let mut find = |pred: &dyn Fn(&str) -> bool| -> Option<usize> {
        let i = lower.iter().enumerate().position(|(i, h)| !taken[i] && pred(h))?;
        taken[i] = true;
        Some(i)
    };
    let isin = find(&|h| h.contains("isin"));
    let sedol = find(&|h| h.contains("sedol"));
    let ticker = find(&|h| ["ticker", "symbol", "epic"].iter().any(|w| h.contains(w)));
    let price_date = find(&|h| h.contains("date") || h.contains("as at"));
    // an average cost per unit is not the book cost, nor the price
    let book_cost = find(&|h| h.contains("book cost")).or_else(|| find(&|h| !average(h) && ["cost", "invested", "amount paid", "purchase"].iter().any(|w| h.contains(w))));
    let value = find(&|h| ["value", "valuation", "worth"].iter().any(|w| h.contains(w)));
    let price = find(&|h| !average(h) && h.contains("price"));
    let units = find(&|h| ["unit", "quantity", "qty", "shares", "holding", "no. of", "number of"].iter().any(|w| h.contains(w)));
    let name = find(&|h| ["fund", "name", "investment", "description", "security", "stock", "asset", "holding", "company"].iter().any(|w| h.contains(w)));
    let price_in_pence = price.and_then(|i| {
        let h = &lower[i];
        (h.contains("(p)") || h.contains("pence") || h.contains("gbx")).then_some(true)
    });
    (None, ColumnMapping { name, isin, sedol, ticker, units, price, value, book_cost, price_date, price_in_pence })
}

fn is_header(m: &ColumnMapping) -> bool {
    m.name.is_some() && (m.units.is_some() || m.value.is_some())
}

/// Parses a CSV snapshot. Without a mapping, the header row is the first row whose columns
/// look like a holdings table (statements often start with a few lines about the account).
pub fn parse_snapshot(text: &str, mapping: Option<ColumnMapping>, today: NaiveDate) -> Result<ParsedSnapshot, AppError> {
    let recs = records(text)?;
    let header_idx = recs
        .iter()
        .position(|(_, r)| is_header(&detect_mapping(r)))
        .ok_or_else(|| AppError::invalid("no header row found: the file needs a column with the fund names and one with the units or the value"))?;
    let (header_line, headers) = recs[header_idx].clone();
    let (format, detected) = detect(&headers);
    let mapping = mapping.unwrap_or(detected);
    if mapping.name.is_none() {
        return Err(AppError::invalid("choose the column with the fund names"));
    }
    if mapping.units.is_none() && mapping.value.is_none() {
        return Err(AppError::invalid("choose the column with the units (or the value)"));
    }

    let mut warnings = Vec::new();
    if mapping.price.is_none() && mapping.value.is_some() {
        warnings.push("No price column: prices are worked out as value ÷ units.".to_string());
    }
    if mapping.book_cost.is_none() {
        warnings.push("No book cost column: gains can't be shown until book costs are added.".to_string());
    }

    let mut rows = Vec::new();
    for (line, rec) in recs.iter().skip(header_idx + 1) {
        let cell = |c: Option<usize>| c.and_then(|c| rec.get(c)).map(String::as_str).unwrap_or("");
        let name = cell(mapping.name).to_string();
        if rec.iter().all(|c| c.is_empty()) {
            continue;
        }
        let lname = name.to_lowercase();
        if name.is_empty() || lname.starts_with("total") || lname == "grand total" {
            continue;
        }
        let value = parse::number(cell(mapping.value)).ok().flatten().map(|(d, _)| d);
        let holding = row_to_holding(&name, &mapping, &cell, today);
        rows.push(ParsedRow { line: *line, name, holding, value });
    }
    if rows.is_empty() {
        warnings.push("No holdings found under the header row.".to_string());
    }
    Ok(ParsedSnapshot { format, header_line, headers, mapping, rows, warnings })
}

fn row_to_holding<'a>(name: &str, m: &ColumnMapping, cell: &dyn Fn(Option<usize>) -> &'a str, today: NaiveDate) -> Result<Holding, String> {
    let num = |c: Option<usize>, field: &str| parse::number(cell(c)).map_err(|e| format!("{field}: {e}"));
    let units = num(m.units, "units")?.map(|(d, _)| d);
    let value = num(m.value, "value")?.map(|(d, _)| d);
    let price = num(m.price, "price")?;
    let book_cost = num(m.book_cost, "book cost")?.map(|(d, _)| Money::gbp(d));
    let isin = match cell(m.isin) {
        "" => None,
        s => Some(Isin::parse(s).map_err(|e| e.to_string())?),
    };
    let opt = |c: Option<usize>| Some(cell(c).to_string()).filter(|s| !s.is_empty());
    let as_of = parse::date(cell(m.price_date)).unwrap_or(today);

    let mut kind = guess_kind(name);
    let mut asset_class = guess_asset_class(name);
    // A cash line usually only has a value.
    if kind == InstrumentKind::Cash || (units.is_none() && price.is_none() && name.to_lowercase().contains("cash")) {
        kind = InstrumentKind::Cash;
        asset_class = AssetClass::Cash;
    }

    let (units, quote) = if kind == InstrumentKind::Cash {
        (units.or(value).ok_or("no amount")?, None)
    } else {
        let units = units.ok_or("no units")?;
        let quote = match price {
            Some((amount, pence_cell)) => {
                let pence = m.price_in_pence.unwrap_or(pence_cell);
                Some(Price::new(amount, if pence { Currency::Gbx } else { Currency::Gbp }))
            }
            None => match value {
                Some(v) if !units.is_zero() => Some(Price::new((v / units).round_dp(6), Currency::Gbp)),
                _ => None,
            },
        };
        (units, quote.map(|price| PriceQuote { price, as_of, source: PriceSource::Import }))
    };

    let h = Holding {
        id: None,
        instrument: Instrument { name: name.trim().to_string(), isin, sedol: opt(m.sedol), ticker: opt(m.ticker).map(|t| t.to_uppercase()), kind, asset_class },
        units,
        book_cost,
        price: quote,
        notes: String::new(),
    };
    h.validate().map_err(|e| e.to_string())?;
    Ok(h)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal::dec;

    fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 11, 29).unwrap()
    }

    #[test]
    fn statement_with_preamble_pence_and_totals() {
        let text = "\u{feff}Account,Stocks and Shares ISA\nValuation as at,27/11/2026\n\n\
            Fund name,ISIN,Units,Price (p),Value (£),Book cost (£)\n\
            Scottish Widows UK Index A Acc,GB00B3X7QG63,\"1,000.5\",250.00,\"2,501.25\",\"2,000.00\"\n\
            Global Bond Fund,,40,,\"1,000.00\",\n\
            Cash,,,,\"123.45\",\n\
            Total,,,,\"3,624.70\",\n";
        let s = parse_snapshot(text, None, today()).unwrap();
        assert_eq!(s.header_line, 4);
        assert_eq!(s.mapping.price_in_pence, Some(true));
        assert_eq!(s.rows.len(), 3);

        let a = s.rows[0].holding.as_ref().unwrap();
        assert_eq!(a.units, dec!(1000.5));
        assert_eq!(a.instrument.isin.as_ref().unwrap().as_str(), "GB00B3X7QG63");
        assert_eq!(a.instrument.asset_class, AssetClass::UkEquity);
        assert_eq!(a.price.as_ref().unwrap().price, Price::new(dec!(250), Currency::Gbx));
        assert_eq!(a.value(), Some(Money(dec!(2501.25))));
        assert_eq!(a.book_cost, Some(Money(dec!(2000))));

        // no price: value ÷ units, in pounds
        let b = s.rows[1].holding.as_ref().unwrap();
        assert_eq!(b.price.as_ref().unwrap().price, Price::new(dec!(25), Currency::Gbp));

        let c = s.rows[2].holding.as_ref().unwrap();
        assert_eq!((c.instrument.kind, c.units), (InstrumentKind::Cash, dec!(123.45)));
    }

    /// The Scottish Widows export, with made-up numbers.
    #[test]
    fn scottish_widows_export() {
        let text = "Company,Holding,Avg Cost,Book Cost,Latest Price,Valuation,+ / -,+ / -\n\
            VUSA,100,6000.00p,£6000.00,*10000.50p,£10000.50,£4000.50,66.68%\n\
            IUKP,500,500.1234p,£2500.62,*450.00p,£2250.00,£-250.62,-10.02%\n\
            ,,,,Total,£12250.50,£3749.88,30.61%\n";
        let s = parse_snapshot(text, None, today()).unwrap();
        assert_eq!(s.format, Some(SCOTTISH_WIDOWS));
        assert_eq!(s.rows.len(), 2, "the totals row is skipped");
        let v = s.rows[0].holding.as_ref().unwrap();
        assert_eq!((v.instrument.name.as_str(), v.instrument.ticker.as_deref(), v.units), ("VUSA", Some("VUSA"), dec!(100)));
        assert_eq!(v.price.as_ref().unwrap().price, Price::new(dec!(10000.50), Currency::Gbx));
        assert_eq!(v.book_cost, Some(Money(dec!(6000.00))));
        assert_eq!(v.value(), Some(Money(dec!(10000.50))));
        let i = s.rows[1].holding.as_ref().unwrap();
        assert_eq!(i.value(), Some(Money(dec!(2250.00))));
        assert_eq!(i.book_cost, Some(Money(dec!(2500.62))));
    }

    #[test]
    fn average_cost_is_not_the_book_cost() {
        let m = detect_mapping(&["Name".into(), "Units".into(), "Avg cost".into(), "Cost".into(), "Avg price".into(), "Price".into()]);
        assert_eq!((m.book_cost, m.price), (Some(3), Some(5)));
    }

    #[test]
    fn semicolons_and_bad_rows() {
        let text = "Investment;Quantity;Price\nFund A;10;1.5\nFund B;lots;2\n";
        let s = parse_snapshot(text, None, today()).unwrap();
        assert!(s.rows[0].holding.is_ok());
        assert!(s.rows[1].holding.as_ref().unwrap_err().contains("units"));
    }

    #[test]
    fn no_header_is_an_error() {
        assert!(parse_snapshot("a,b\n1,2\n", None, today()).is_err());
    }
}
