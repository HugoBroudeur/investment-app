use crate::errors::DomainError;

/// International Securities Identification Number: 2-letter country code, 9 alphanumerics and a
/// check digit (e.g. `GB00B3X7QG63`). Parsing checks the format and the check digit.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Isin(String);

impl Isin {
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        let s: String = raw.trim().to_ascii_uppercase();
        let bad = || DomainError::InvalidIsin(raw.trim().to_string());
        let b = s.as_bytes();
        if b.len() != 12
            || !b[..2].iter().all(u8::is_ascii_uppercase)
            || !b[2..11].iter().all(u8::is_ascii_alphanumeric)
            || !b[11].is_ascii_digit()
        {
            return Err(bad());
        }
        if !luhn_ok(&s) {
            return Err(bad());
        }
        Ok(Isin(s))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for Isin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// Letters become two digits (A = 10 … Z = 35), then the Luhn check runs on the digit string.
fn luhn_ok(s: &str) -> bool {
    let mut digits = Vec::with_capacity(24);
    for c in s.chars() {
        let v = c.to_digit(36).unwrap_or(0);
        if v >= 10 {
            digits.push(v / 10);
            digits.push(v % 10);
        } else {
            digits.push(v);
        }
    }
    let sum: u32 = digits
        .iter()
        .rev()
        .enumerate()
        .map(|(i, &d)| if i % 2 == 1 { let x = d * 2; if x > 9 { x - 9 } else { x } } else { d })
        .sum();
    sum % 10 == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_isins_parse() {
        for s in ["GB00B3X7QG63", "US0378331005", "IE00B3RBWM25", " gb00b3x7qg63 "] {
            assert!(Isin::parse(s).is_ok(), "{s}");
        }
        assert_eq!(Isin::parse("gb00b3x7qg63").unwrap().as_str(), "GB00B3X7QG63");
    }

    #[test]
    fn bad_isins_are_refused() {
        for s in ["GB00B3X7QG64", "GB00B3X7QG6", "1200B3X7QG63", ""] {
            assert!(Isin::parse(s).is_err(), "{s}");
        }
    }
}
