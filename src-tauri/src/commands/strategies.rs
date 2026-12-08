//! Strategies tab and the drift panel of the Portfolio tab.

use invest_application::backtests::{BacktestDto, BacktestInput};
use invest_application::market_data::HistoryPlanDto;
use invest_application::strategies::{DriftDto, StrategyDto, StrategyInput};
use tauri::State;

use super::{CmdResult, msg};
use crate::state::AppState;

#[tauri::command]
pub async fn list_strategies(state: State<'_, AppState>) -> CmdResult<Vec<StrategyDto>> {
    state.strategies.list().map_err(msg)
}

#[tauri::command]
pub async fn save_strategy(state: State<'_, AppState>, strategy: StrategyInput) -> CmdResult<StrategyDto> {
    state.strategies.save(strategy).map_err(msg)
}

#[tauri::command]
pub async fn delete_strategy(state: State<'_, AppState>, id: String) -> CmdResult<()> {
    state.strategies.delete(&id).map_err(msg)
}

#[tauri::command]
pub async fn follow_strategy(state: State<'_, AppState>, id: String) -> CmdResult<()> {
    state.strategies.follow(&id).map_err(msg)
}

#[tauri::command]
pub async fn get_drift(state: State<'_, AppState>) -> CmdResult<DriftDto> {
    state.strategies.drift().map_err(msg)
}

/// What the backtest needs fetched first (monthly histories of each class's fund).
#[tauri::command]
pub async fn backtest_plan(state: State<'_, AppState>, input: BacktestInput) -> CmdResult<HistoryPlanDto> {
    state.backtests.plan(&input).map_err(msg)
}

/// The tickers to give `history_start` (interval "monthly").
#[tauri::command]
pub async fn backtest_tickers(state: State<'_, AppState>, input: BacktestInput) -> CmdResult<Vec<String>> {
    state.backtests.tickers(&input).map_err(msg)
}

#[tauri::command]
pub async fn run_backtest(state: State<'_, AppState>, input: BacktestInput) -> CmdResult<BacktestDto> {
    state.backtests.run(&input).map_err(msg)
}
