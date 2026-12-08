/// The legal/trading form of an instrument.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InstrumentKind {
    /// OEIC / unit trust: priced once a day, not traded on an exchange.
    Fund,
    Etf,
    InvestmentTrust,
    Stock,
    Bond,
    Cash,
    Other,
}

impl InstrumentKind {
    pub const ALL: [InstrumentKind; 7] = [
        InstrumentKind::Fund,
        InstrumentKind::Etf,
        InstrumentKind::InvestmentTrust,
        InstrumentKind::Stock,
        InstrumentKind::Bond,
        InstrumentKind::Cash,
        InstrumentKind::Other,
    ];

    pub fn id(self) -> &'static str {
        match self {
            InstrumentKind::Fund => "fund",
            InstrumentKind::Etf => "etf",
            InstrumentKind::InvestmentTrust => "investment_trust",
            InstrumentKind::Stock => "stock",
            InstrumentKind::Bond => "bond",
            InstrumentKind::Cash => "cash",
            InstrumentKind::Other => "other",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            InstrumentKind::Fund => "Fund (OEIC / unit trust)",
            InstrumentKind::Etf => "ETF",
            InstrumentKind::InvestmentTrust => "Investment trust",
            InstrumentKind::Stock => "Share",
            InstrumentKind::Bond => "Bond / gilt",
            InstrumentKind::Cash => "Cash",
            InstrumentKind::Other => "Other",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.id() == id)
    }
}
