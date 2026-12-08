/// What kind of market exposure a holding gives. The list follows the asset classes used by
/// multi-asset strategies (the 7/12 portfolio and the others), seen from a UK investor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum AssetClass {
    UkEquity,
    UsEquity,
    GlobalEquity,
    DevelopedExUsEquity,
    EmergingEquity,
    SmallCapEquity,
    Property,
    NaturalResources,
    Commodities,
    Gold,
    GovernmentBonds,
    InflationLinkedBonds,
    CorporateBonds,
    GlobalBonds,
    Cash,
    MultiAsset,
    Unclassified,
}

impl AssetClass {
    pub const ALL: [AssetClass; 17] = [
        AssetClass::UkEquity,
        AssetClass::UsEquity,
        AssetClass::GlobalEquity,
        AssetClass::DevelopedExUsEquity,
        AssetClass::EmergingEquity,
        AssetClass::SmallCapEquity,
        AssetClass::Property,
        AssetClass::NaturalResources,
        AssetClass::Commodities,
        AssetClass::Gold,
        AssetClass::GovernmentBonds,
        AssetClass::InflationLinkedBonds,
        AssetClass::CorporateBonds,
        AssetClass::GlobalBonds,
        AssetClass::Cash,
        AssetClass::MultiAsset,
        AssetClass::Unclassified,
    ];

    /// Stable identifier (storage, API).
    pub fn id(self) -> &'static str {
        match self {
            AssetClass::UkEquity => "uk_equity",
            AssetClass::UsEquity => "us_equity",
            AssetClass::GlobalEquity => "global_equity",
            AssetClass::DevelopedExUsEquity => "developed_ex_us_equity",
            AssetClass::EmergingEquity => "emerging_equity",
            AssetClass::SmallCapEquity => "small_cap_equity",
            AssetClass::Property => "property",
            AssetClass::NaturalResources => "natural_resources",
            AssetClass::Commodities => "commodities",
            AssetClass::Gold => "gold",
            AssetClass::GovernmentBonds => "government_bonds",
            AssetClass::InflationLinkedBonds => "inflation_linked_bonds",
            AssetClass::CorporateBonds => "corporate_bonds",
            AssetClass::GlobalBonds => "global_bonds",
            AssetClass::Cash => "cash",
            AssetClass::MultiAsset => "multi_asset",
            AssetClass::Unclassified => "unclassified",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            AssetClass::UkEquity => "UK equity",
            AssetClass::UsEquity => "US equity",
            AssetClass::GlobalEquity => "Global equity",
            AssetClass::DevelopedExUsEquity => "Developed ex-US equity",
            AssetClass::EmergingEquity => "Emerging markets equity",
            AssetClass::SmallCapEquity => "Small-cap equity",
            AssetClass::Property => "Property / REITs",
            AssetClass::NaturalResources => "Natural resources",
            AssetClass::Commodities => "Commodities",
            AssetClass::Gold => "Gold",
            AssetClass::GovernmentBonds => "Government bonds (gilts)",
            AssetClass::InflationLinkedBonds => "Inflation-linked bonds",
            AssetClass::CorporateBonds => "Corporate bonds",
            AssetClass::GlobalBonds => "Global bonds",
            AssetClass::Cash => "Cash",
            AssetClass::MultiAsset => "Multi-asset",
            AssetClass::Unclassified => "Unclassified",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|a| a.id() == id)
    }

    /// The broad family the class belongs to (the split strategies are first judged on).
    pub fn family(self) -> AssetFamily {
        use AssetClass::*;
        match self {
            UkEquity | UsEquity | GlobalEquity | DevelopedExUsEquity | EmergingEquity | SmallCapEquity => AssetFamily::Equity,
            GovernmentBonds | InflationLinkedBonds | CorporateBonds | GlobalBonds => AssetFamily::Bonds,
            Cash => AssetFamily::Cash,
            NaturalResources | Commodities | Gold => AssetFamily::RealAssets,
            Property => AssetFamily::Property,
            MultiAsset => AssetFamily::MultiAsset,
            Unclassified => AssetFamily::Unclassified,
        }
    }
}

/// Broad groups of asset classes: equity, bonds, cash… (the UI colours by family).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum AssetFamily {
    Equity,
    Bonds,
    Cash,
    RealAssets,
    Property,
    MultiAsset,
    Unclassified,
}

impl AssetFamily {
    pub fn id(self) -> &'static str {
        match self {
            AssetFamily::Equity => "equity",
            AssetFamily::Bonds => "bonds",
            AssetFamily::Cash => "cash",
            AssetFamily::RealAssets => "real_assets",
            AssetFamily::Property => "property",
            AssetFamily::MultiAsset => "multi_asset",
            AssetFamily::Unclassified => "unclassified",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            AssetFamily::Equity => "Equity",
            AssetFamily::Bonds => "Bonds",
            AssetFamily::Cash => "Cash",
            AssetFamily::RealAssets => "Gold & commodities",
            AssetFamily::Property => "Property",
            AssetFamily::MultiAsset => "Multi-asset",
            AssetFamily::Unclassified => "Unclassified",
        }
    }
}
