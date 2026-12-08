//! Parsing user and file input (numbers, dates) into domain values.

use chrono::NaiveDate;
use rust_decimal::Decimal;
use std::str::FromStr;

/// A number as typed or exported: `£1,234.56`, `1 234,56`? (no: UK format only), `(12.30)`,
/// `250.5p`. Returns the value and whether it was marked as pence. `-`, `n/a` and empty → None.
pub fn number(raw: &str) -> Result<Option<(Decimal, bool)>, String> {
    // Scottish Widows marks delayed prices with a leading `*`
    let mut s = raw.trim().trim_start_matches('*').trim().to_string();
    if s.is_empty() || matches!(s.to_ascii_lowercase().as_str(), "-" | "n/a" | "na" | "--") {
        return Ok(None);
    }
    let mut negative = false;
    if s.starts_with('(') && s.ends_with(')') {
        negative = true;
        s = s[1..s.len() - 1].to_string();
    }
    let lower = s.to_ascii_lowercase();
    let pence = lower.ends_with('p') || lower.ends_with("gbx");
    let cleaned: String = lower
        .trim_end_matches("gbx")
        .trim_end_matches("gbp")
        .trim_end_matches('p')
        .chars()
        .filter(|c| !matches!(c, '£' | '$' | '€' | ',' | ' ' | '\u{a0}'))
        .collect();
    let cleaned = cleaned.trim_start_matches("gbp").trim_end_matches('%');
    let mut d = Decimal::from_str(cleaned).map_err(|_| format!("\"{}\" is not a number", raw.trim()))?;
    if negative {
        d = -d;
    }
    Ok(Some((d, pence)))
}

/// A required number in a form field.
pub fn decimal_field(field: &str, raw: &str) -> Result<Decimal, String> {
    match number(raw) {
        Ok(Some((d, _))) => Ok(d),
        Ok(None) => Err(format!("{field} is required")),
        Err(e) => Err(format!("{field}: {e}")),
    }
}

/// An optional number in a form field.
pub fn optional_decimal_field(field: &str, raw: Option<&str>) -> Result<Option<Decimal>, String> {
    match raw.map(number).transpose() {
        Ok(v) => Ok(v.flatten().map(|(d, _)| d)),
        Err(e) => Err(format!("{field}: {e}")),
    }
}

/// `2026-11-27`, `27/11/2026`, `27-11-2026`, `27 Nov 2026`, `27-Nov-2026`.
pub fn date(raw: &str) -> Option<NaiveDate> {
    let s = raw.trim();
    // a date with a time after it
    let s = s.split(['T', ' ']).next().filter(|p| p.len() >= 8 && !p.chars().any(char::is_alphabetic)).unwrap_or(s);
    ["%Y-%m-%d", "%d/%m/%Y", "%d-%m-%Y", "%d.%m.%Y", "%d %b %Y", "%d-%b-%Y", "%d %B %Y", "%d/%m/%y"]
        .iter()
        .find_map(|f| NaiveDate::parse_from_str(s, f).ok())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal::dec;

    #[test]
    fn numbers() {
        assert_eq!(number("£1,234.56").unwrap(), Some((dec!(1234.56), false)));
        assert_eq!(number(" 250.5p ").unwrap(), Some((dec!(250.5), true)));
        assert_eq!(number("(12.30)").unwrap(), Some((dec!(-12.30), false)));
        assert_eq!(number("GBP 10").unwrap(), Some((dec!(10), false)));
        assert_eq!(number("*22155.00p").unwrap(), Some((dec!(22155.00), true)));
        assert_eq!(number("£-814.44").unwrap(), Some((dec!(-814.44), false)));
        assert_eq!(number("-").unwrap(), None);
        assert_eq!(number("").unwrap(), None);
        assert!(number("abc").is_err());
    }

    #[test]
    fn dates() {
        let d = NaiveDate::from_ymd_opt(2026, 11, 27);
        for s in ["2026-11-27", "27/11/2026", "27 Nov 2026", "27-Nov-2026", "2026-11-27T10:00:00"] {
            assert_eq!(date(s), d, "{s}");
        }
        assert_eq!(date("soon"), None);
    }
}
