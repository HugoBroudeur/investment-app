//! Backtests of strategies (and my current allocation) over the same months, from the monthly
//! price histories of each asset class's example fund. Reads the history cache only: what's
//! missing is fetched first by the history job (`plan` says what it costs).

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use invest_core::ports::{Interval, PortfolioRepository};
use invest_core::services::backtest::{MonthlyPrices, annual_growth, backtest, common_months, monthly};
use invest_core::services::strategy_library::example_fund;
use invest_core::services::valuation::value_portfolio;
use invest_core::value_objects::AssetClass;
use rust_decimal::prelude::ToPrimitive;
use serde::{Deserialize, Serialize};

use crate::AppError;
use crate::market_data::{FetchHistory, HistoryPlanDto};
use crate::strategies::Strategies;

/// The id of "my portfolio" among the series.
pub const PORTFOLIO: &str = "portfolio";

#[derive(Debug, Clone, Deserialize, PartialEq, Default)]
pub struct BacktestInput {
    pub strategies: Vec<String>,
    #[serde(default)]
    pub include_portfolio: bool,
    /// Start in January of this year (None: as far back as every history goes).
    #[serde(default)]
    pub from_year: Option<i32>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct BacktestSeriesDto {
    pub id: String,
    pub name: String,
    /// Growth of 1 at each month end.
    pub values: Vec<f64>,
    pub cagr_pct: f64,
    pub volatility_pct: f64,
    pub max_drawdown_pct: f64,
    pub sharpe: Option<f64>,
    pub rebalances: u32,
    /// Asset classes left out (no fund stands for them), with their weight.
    pub left_out: Vec<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct SkippedDto {
    pub id: String,
    pub name: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct BacktestDto {
    /// Month ends, "YYYY-MM".
    pub months: Vec<String>,
    pub series: Vec<BacktestSeriesDto>,
    pub skipped: Vec<SkippedDto>,
    /// The risk-free rate used for Sharpe (the cash fund's growth over the period), in %.
    pub risk_free_pct: f64,
    pub risk_free_from: Option<String>,
    /// The fund standing for each asset class used.
    pub proxies: Vec<(String, String)>,
}

struct Subject {
    id: String,
    name: String,
    weights: Vec<(AssetClass, f64)>,
    band: f64,
    left_out: Vec<String>,
}

pub struct Backtests {
    strategies: Arc<Strategies>,
    history: Arc<FetchHistory>,
    portfolio: Arc<dyn PortfolioRepository>,
}

fn round(x: f64, dp: i32) -> f64 {
    let f = 10f64.powi(dp);
    (x * f).round() / f
}

impl Backtests {
    pub fn new(strategies: Arc<Strategies>, history: Arc<FetchHistory>, portfolio: Arc<dyn PortfolioRepository>) -> Self {
        Self { strategies, history, portfolio }
    }

    fn subjects(&self, input: &BacktestInput) -> Result<Vec<Subject>, AppError> {
        let mut out = Vec::new();
        for id in &input.strategies {
            let s = self.strategies.get(id)?;
            out.push(Subject {
                id: id.clone(),
                name: s.name.clone(),
                weights: s.targets.iter().map(|t| (t.asset_class, s.share(t.asset_class))).collect(),
                band: s.band_pct.to_f64().unwrap_or(5.0) / 100.0,
                left_out: vec![],
            });
        }
        if input.include_portfolio {
            let val = value_portfolio(&self.portfolio.list()?);
            let total = val.total_value.amount().to_f64().unwrap_or(0.0);
            if total > 0.0 {
                let band = self.strategies.followed()?.band_pct.to_f64().unwrap_or(5.0) / 100.0;
                let (mut weights, mut left_out) = (Vec::new(), Vec::new());
                for s in &val.allocation {
                    let w = s.value.amount().to_f64().unwrap_or(0.0) / total;
                    if example_fund(s.asset_class).is_some() {
                        weights.push((s.asset_class, w));
                    } else {
                        left_out.push(format!("{} ({:.1}%)", s.asset_class.label(), w * 100.0));
                    }
                }
                out.push(Subject { id: PORTFOLIO.into(), name: "My portfolio".into(), weights, band, left_out });
            }
        }
        Ok(out)
    }

    /// Every ticker the backtest needs: each class's example fund, and the cash fund (risk-free).
    pub fn tickers(&self, input: &BacktestInput) -> Result<Vec<String>, AppError> {
        let mut t: BTreeSet<String> = BTreeSet::new();
        for s in self.subjects(input)? {
            t.extend(s.weights.iter().filter_map(|(c, _)| example_fund(*c)).map(|f| f.ticker.to_string()));
        }
        if let Some(cash) = example_fund(AssetClass::Cash) {
            t.insert(cash.ticker.into());
        }
        Ok(t.into_iter().collect())
    }

    pub fn plan(&self, input: &BacktestInput) -> Result<HistoryPlanDto, AppError> {
        self.history.plan(&self.tickers(input)?, Interval::Monthly)
    }

    fn prices(&self, class: AssetClass) -> Result<Option<MonthlyPrices>, AppError> {
        let Some(f) = example_fund(class) else { return Ok(None) };
        Ok(self.history.bars(f.ticker, Interval::Monthly)?.map(|b| monthly(&b)).filter(|m| m.len() >= 2))
    }

    pub fn run(&self, input: &BacktestInput) -> Result<BacktestDto, AppError> {
        let subjects = self.subjects(input)?;
        let mut prices: HashMap<AssetClass, MonthlyPrices> = HashMap::new();
        let mut skipped = Vec::new();
        let mut runnable = Vec::new();
        for s in subjects {
            let mut missing = Vec::new();
            for (c, _) in &s.weights {
                if !prices.contains_key(c) {
                    match self.prices(*c)? {
                        Some(p) => {
                            prices.insert(*c, p);
                        }
                        None => missing.push(example_fund(*c).map_or_else(|| c.label().to_string(), |f| f.ticker.to_string())),
                    }
                }
            }
            if s.weights.is_empty() {
                skipped.push(SkippedDto { id: s.id, name: s.name, reason: "nothing in it has a fund to stand for it".into() });
            } else if !missing.is_empty() {
                skipped.push(SkippedDto { id: s.id, name: s.name, reason: format!("no price history yet for {}", missing.join(", ")) });
            } else {
                runnable.push(s);
            }
        }
        let used: BTreeSet<AssetClass> = runnable.iter().flat_map(|s| s.weights.iter().map(|(c, _)| *c)).collect();
        let months = common_months(used.iter().filter_map(|c| prices.get(c)), input.from_year.map(|y| (y, 1)));
        if !runnable.is_empty() && months.len() < 13 {
            return Err(AppError::invalid(format!(
                "the histories have only {} month{} in common: a backtest needs at least a year",
                months.len(),
                if months.len() == 1 { "" } else { "s" }
            )));
        }
        let cash = self.prices(AssetClass::Cash)?;
        let rf = cash.as_ref().and_then(|c| {
            let m: Vec<_> = months.iter().copied().filter(|m| c.contains_key(m)).collect();
            (m.len() == months.len()).then(|| annual_growth(c, &m)).flatten()
        });
        let series = runnable
            .into_iter()
            .filter_map(|s| {
                let r = backtest(&s.weights, &prices, &months, s.band, rf.unwrap_or(0.0))?;
                Some(BacktestSeriesDto {
                    id: s.id,
                    name: s.name,
                    values: r.values.iter().map(|v| round(*v, 4)).collect(),
                    cagr_pct: round(r.cagr * 100.0, 2),
                    volatility_pct: round(r.volatility * 100.0, 2),
                    max_drawdown_pct: round(r.max_drawdown * 100.0, 2),
                    sharpe: r.sharpe.map(|x| round(x, 2)),
                    rebalances: r.rebalances,
                    left_out: s.left_out,
                })
            })
            .collect();
        Ok(BacktestDto {
            months: months.iter().map(|(y, m)| format!("{y:04}-{m:02}")).collect(),
            series,
            skipped,
            risk_free_pct: round(rf.unwrap_or(0.0) * 100.0, 2),
            risk_free_from: rf.and(example_fund(AssetClass::Cash)).map(|f| f.ticker.into()),
            proxies: used.iter().filter_map(|c| example_fund(*c).map(|f| (c.label().to_string(), format!("{} · {}", f.ticker, f.name)))).collect(),
        })
    }
}
