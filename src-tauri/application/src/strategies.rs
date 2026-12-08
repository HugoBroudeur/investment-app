//! Strategies: the library and my own, the one I follow, and how far the portfolio has drifted
//! from it.

use std::str::FromStr;
use std::sync::Arc;

use invest_core::entities::{Link, Strategy, StrategyId, TargetWeight};
use invest_core::ports::{PortfolioRepository, SettingsRepository, StrategyRepository};
use invest_core::services::drift::drift;
use invest_core::services::strategy_library::{self, example_fund};
use invest_core::services::valuation::value_portfolio;
use invest_core::value_objects::AssetClass;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::AppError;
use crate::mappers::money;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LinkDto {
    pub label: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct TargetDto {
    pub asset_class: String,
    pub label: String,
    pub family: String,
    pub weight_pct: String,
    /// A UK-listed ETF for it (also its proxy in backtests).
    pub example_ticker: Option<String>,
    pub example_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct StrategyDto {
    pub id: String,
    pub name: String,
    pub author: String,
    pub description: String,
    pub links: Vec<LinkDto>,
    pub targets: Vec<TargetDto>,
    pub band_pct: String,
    /// One of mine (editable), not the library's.
    pub own: bool,
    pub followed: bool,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Default)]
pub struct TargetInput {
    pub asset_class: String,
    pub weight_pct: String,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Default)]
pub struct StrategyInput {
    /// None: a new strategy.
    pub id: Option<String>,
    pub name: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub links: Vec<LinkDto>,
    pub targets: Vec<TargetInput>,
    pub band_pct: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct DriftRowDto {
    pub asset_class: String,
    pub label: String,
    pub family: String,
    pub target_pct: String,
    pub actual_pct: String,
    pub drift_pct: String,
    pub outside_band: bool,
    /// £ to buy (positive) or sell (negative) to be back on target.
    pub trade: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct DriftDto {
    pub strategy_id: String,
    pub strategy_name: String,
    pub band_pct: String,
    pub total_value: String,
    pub rows: Vec<DriftRowDto>,
    pub max_drift_pct: String,
    pub needs_rebalancing: bool,
    /// % of the portfolio with no asset class: it can't be matched to a target.
    pub unclassified_pct: String,
}

pub struct Strategies {
    repo: Arc<dyn StrategyRepository>,
    settings: Arc<dyn SettingsRepository>,
    portfolio: Arc<dyn PortfolioRepository>,
}

pub(crate) fn target_dtos(s: &Strategy) -> Vec<TargetDto> {
    s.targets
        .iter()
        .map(|t| {
            let ex = example_fund(t.asset_class);
            TargetDto {
                asset_class: t.asset_class.id().into(),
                label: t.asset_class.label().into(),
                family: t.asset_class.family().id().into(),
                weight_pct: t.weight_pct.normalize().to_string(),
                example_ticker: ex.map(|e| e.ticker.into()),
                example_name: ex.map(|e| e.name.into()),
            }
        })
        .collect()
}

fn to_dto(s: &Strategy, followed: &StrategyId) -> StrategyDto {
    let id = s.id.clone().unwrap_or_else(|| StrategyId(String::new()));
    StrategyDto {
        own: !id.is_library(),
        followed: &id == followed,
        id: id.0,
        name: s.name.clone(),
        author: s.author.clone(),
        description: s.description.clone(),
        links: s.links.iter().map(|l| LinkDto { label: l.label.clone(), url: l.url.clone() }).collect(),
        targets: target_dtos(s),
        band_pct: s.band_pct.normalize().to_string(),
    }
}

fn dec(field: &str, s: &str) -> Result<Decimal, AppError> {
    Decimal::from_str(s.trim().trim_end_matches('%')).map_err(|_| AppError::invalid(format!("{field}: \"{s}\" is not a number")))
}

impl Strategies {
    pub fn new(repo: Arc<dyn StrategyRepository>, settings: Arc<dyn SettingsRepository>, portfolio: Arc<dyn PortfolioRepository>) -> Self {
        Self { repo, settings, portfolio }
    }

    /// The library first, then mine.
    pub fn all(&self) -> Result<Vec<Strategy>, AppError> {
        let mut all = strategy_library::library();
        all.extend(self.repo.list()?);
        Ok(all)
    }

    pub fn get(&self, id: &str) -> Result<Strategy, AppError> {
        self.all()?.into_iter().find(|s| s.id.as_ref().is_some_and(|i| i.0 == id)).ok_or_else(|| AppError::NotFound(format!("strategy {id}")))
    }

    pub fn list(&self) -> Result<Vec<StrategyDto>, AppError> {
        let followed = self.settings.load()?.followed();
        Ok(self.all()?.iter().map(|s| to_dto(s, &followed)).collect())
    }

    pub fn save(&self, input: StrategyInput) -> Result<StrategyDto, AppError> {
        if let Some(id) = &input.id {
            if StrategyId(id.clone()).own_number().is_none() {
                return Err(AppError::invalid("the library's strategies can't be changed: save a copy"));
            }
        }
        let mut targets = Vec::new();
        for t in &input.targets {
            let class = AssetClass::from_id(&t.asset_class).ok_or_else(|| AppError::invalid(format!("unknown asset class \"{}\"", t.asset_class)))?;
            targets.push(TargetWeight { asset_class: class, weight_pct: dec(class.label(), &t.weight_pct)? });
        }
        let s = Strategy {
            id: input.id.map(StrategyId),
            name: input.name.trim().into(),
            author: input.author.trim().into(),
            description: input.description.trim().into(),
            links: input.links.into_iter().filter(|l| !l.url.trim().is_empty()).map(|l| Link { label: l.label.trim().into(), url: l.url.trim().into() }).collect(),
            targets,
            band_pct: dec("rebalancing band", &input.band_pct)?,
        };
        s.validate()?;
        if let Some(bad) = s.links.iter().find(|l| !(l.url.starts_with("https://") || l.url.starts_with("http://"))) {
            return Err(AppError::invalid(format!("the link \"{}\" must start with https://", bad.url)));
        }
        let id = self.repo.save(&s)?;
        let saved = Strategy { id: Some(id), ..s };
        Ok(to_dto(&saved, &self.settings.load()?.followed()))
    }

    /// Deletes one of mine; if it was followed, the default is followed again.
    pub fn delete(&self, id: &str) -> Result<(), AppError> {
        let id = StrategyId(id.into());
        if id.own_number().is_none() {
            return Err(AppError::invalid("the library's strategies can't be deleted"));
        }
        self.repo.delete(&id)?;
        let mut s = self.settings.load()?;
        if s.followed_strategy.as_ref() == Some(&id) {
            s.followed_strategy = None;
            self.settings.save(&s)?;
        }
        Ok(())
    }

    pub fn follow(&self, id: &str) -> Result<(), AppError> {
        let strategy = self.get(id)?;
        let mut s = self.settings.load()?;
        s.followed_strategy = strategy.id;
        Ok(self.settings.save(&s)?)
    }

    /// The followed strategy, or the default if it was deleted.
    pub fn followed(&self) -> Result<Strategy, AppError> {
        let id = self.settings.load()?.followed();
        self.get(&id.0).or_else(|_| self.get(&StrategyId::library(strategy_library::DEFAULT_FOLLOWED).0))
    }

    /// How far the portfolio is from the followed strategy.
    pub fn drift(&self) -> Result<DriftDto, AppError> {
        let strategy = self.followed()?;
        let val = value_portfolio(&self.portfolio.list()?);
        let d = drift(&strategy, &val);
        let unclassified = val.allocation.iter().filter(|s| s.asset_class == AssetClass::Unclassified).map(|s| s.weight_pct).sum::<Decimal>();
        Ok(DriftDto {
            strategy_id: strategy.id.map(|i| i.0).unwrap_or_default(),
            strategy_name: strategy.name,
            band_pct: strategy.band_pct.normalize().to_string(),
            total_value: money(val.total_value.amount()),
            rows: d
                .classes
                .iter()
                .map(|r| DriftRowDto {
                    asset_class: r.asset_class.id().into(),
                    label: r.asset_class.label().into(),
                    family: r.asset_class.family().id().into(),
                    target_pct: money(r.target_pct),
                    actual_pct: money(r.actual_pct),
                    drift_pct: money(r.drift_pct),
                    outside_band: r.outside_band,
                    trade: money(r.trade.amount()),
                })
                .collect(),
            max_drift_pct: money(d.max_drift_pct),
            needs_rebalancing: d.needs_rebalancing,
            unclassified_pct: money(unclassified),
        })
    }
}
