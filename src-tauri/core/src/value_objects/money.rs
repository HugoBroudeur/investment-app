use rust_decimal::Decimal;

/// Currency of a price. UK prices are often quoted in pence (GBX): 1 GBP = 100 GBX.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Currency {
    Gbp,
    Gbx,
    Usd,
    Eur,
}

impl Currency {
    pub const ALL: [Currency; 4] = [Currency::Gbp, Currency::Gbx, Currency::Usd, Currency::Eur];

    pub fn code(self) -> &'static str {
        match self {
            Currency::Gbp => "GBP",
            Currency::Gbx => "GBX",
            Currency::Usd => "USD",
            Currency::Eur => "EUR",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.code().eq_ignore_ascii_case(code))
    }
}

/// An amount of money in pounds sterling (the ISA's currency). Values, costs and gains are
/// always kept in GBP.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Money(pub Decimal);

impl Money {
    pub const ZERO: Money = Money(Decimal::ZERO);
    pub fn gbp(amount: Decimal) -> Self {
        Money(amount)
    }
    pub fn amount(self) -> Decimal {
        self.0
    }
}

impl std::ops::Add for Money {
    type Output = Money;
    fn add(self, o: Money) -> Money {
        Money(self.0 + o.0)
    }
}

impl std::ops::Sub for Money {
    type Output = Money;
    fn sub(self, o: Money) -> Money {
        Money(self.0 - o.0)
    }
}

impl std::iter::Sum for Money {
    fn sum<I: Iterator<Item = Money>>(iter: I) -> Money {
        iter.fold(Money::ZERO, |a, b| a + b)
    }
}

/// The price of one unit of an instrument, in the currency it is quoted in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Price {
    pub amount: Decimal,
    pub currency: Currency,
}

impl Price {
    pub fn new(amount: Decimal, currency: Currency) -> Self {
        Self { amount, currency }
    }

    /// The price in GBP, when it can be known without an exchange rate.
    pub fn in_gbp(&self) -> Option<Money> {
        match self.currency {
            Currency::Gbp => Some(Money(self.amount)),
            Currency::Gbx => Some(Money(self.amount / Decimal::ONE_HUNDRED)),
            Currency::Usd | Currency::Eur => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal::dec;

    #[test]
    fn pence_are_converted_to_pounds() {
        assert_eq!(Price::new(dec!(123.45), Currency::Gbx).in_gbp(), Some(Money(dec!(1.2345))));
        assert_eq!(Price::new(dec!(2), Currency::Gbp).in_gbp(), Some(Money(dec!(2))));
        assert_eq!(Price::new(dec!(2), Currency::Usd).in_gbp(), None);
    }
}
