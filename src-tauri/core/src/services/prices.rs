//! Rules for prices from a provider: when a cached quote is still good, and the pence / pounds
//! check before a quote replaces a holding's price.

use std::time::{Duration, SystemTime};

use rust_decimal::Decimal;

use crate::entities::{Holding, PriceQuote, PriceSource};
use crate::ports::Quote;
use crate::value_objects::{Currency, Price, ProviderId};

/// A quote fetched less than this long ago isn't asked again. Prices are end-of-day for this
/// app's use (signals, not trading), so a few hours is fresh enough and keeps the free budget.
pub const QUOTE_FRESH_FOR: Duration = Duration::from_secs(6 * 3600);

pub fn is_fresh(fetched_at: SystemTime, now: SystemTime) -> bool {
    now.duration_since(fetched_at).map(|age| age < QUOTE_FRESH_FOR).unwrap_or(true)
}

/// The quote as a price in `currency`, corrected for pence / pounds: LSE lines are quoted in
/// pence or pounds, and a provider can get the unit wrong. If the quote is about 100× off the
/// holding's last price, the other unit is meant.
pub fn quote_price(quote: &Quote, currency: Currency, last: Option<&Price>) -> Price {
    let price = Price::new(quote.price, currency);
    let (Some(new), Some(old)) = (price.in_gbp(), last.and_then(Price::in_gbp)) else { return price };
    if old.amount().is_zero() || new.amount().is_zero() {
        return price;
    }
    let ratio = new.amount() / old.amount();
    let near = |target: Decimal| ratio > target / Decimal::TWO && ratio < target * Decimal::TWO;
    match currency {
        Currency::Gbp if near(Decimal::ONE_HUNDRED) => Price::new(quote.price, Currency::Gbx),
        Currency::Gbx if near(Decimal::ONE / Decimal::ONE_HUNDRED) => Price::new(quote.price, Currency::Gbp),
        _ => price,
    }
}

/// Puts the quote on the holding unless its price is already from a later day. Returns whether
/// it changed.
pub fn apply_quote(h: &mut Holding, quote: &Quote, currency: Currency, provider: ProviderId) -> bool {
    if h.price.as_ref().is_some_and(|p| p.as_of > quote.as_of) {
        return false;
    }
    let price = quote_price(quote, currency, h.price.as_ref().map(|p| &p.price));
    let new = PriceQuote { price, as_of: quote.as_of, source: PriceSource::Provider(provider) };
    if h.price.as_ref() == Some(&new) {
        return false;
    }
    h.price = Some(new);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;
    use rust_decimal::dec;

    fn quote(price: Decimal, day: u32) -> Quote {
        Quote { symbol: "VUSA.LON".into(), price, as_of: NaiveDate::from_ymd_opt(2026, 11, day).unwrap(), previous_close: None }
    }

    #[test]
    fn freshness() {
        let t0 = SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000);
        assert!(is_fresh(t0, t0 + Duration::from_secs(3600)));
        assert!(!is_fresh(t0, t0 + QUOTE_FRESH_FOR));
    }

    #[test]
    fn pence_and_pounds_are_reconciled_with_the_last_price() {
        let last = Price::new(dec!(9012), Currency::Gbx); // £90.12
        // the provider says GBP but means pence
        assert_eq!(quote_price(&quote(dec!(9100), 28), Currency::Gbp, Some(&last)), Price::new(dec!(9100), Currency::Gbx));
        // the provider says GBX but means pounds
        assert_eq!(quote_price(&quote(dec!(91.00), 28), Currency::Gbx, Some(&last)), Price::new(dec!(91.00), Currency::Gbp));
        // a real move is kept as is
        assert_eq!(quote_price(&quote(dec!(8000), 28), Currency::Gbx, Some(&last)), Price::new(dec!(8000), Currency::Gbx));
        // no last price: as the provider says
        assert_eq!(quote_price(&quote(dec!(91), 28), Currency::Gbp, None), Price::new(dec!(91), Currency::Gbp));
    }
}
