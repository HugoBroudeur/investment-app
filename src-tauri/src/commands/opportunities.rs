//! Opportunities tab: the watchlist, the cost of fetching weekly histories, and the dip scan
//! (cache only; the fetch is the history job with interval "weekly").

use invest_application::market_data::HistoryPlanDto;
use invest_application::opportunities::{ScanDto, SuggestionDto, WatchItemDto};
use tauri::State;

use super::{CmdResult, msg};
use crate::state::AppState;

#[tauri::command]
pub async fn watchlist(state: State<'_, AppState>, with_holdings: bool) -> CmdResult<Vec<WatchItemDto>> {
    state.opportunities.items(with_holdings).map_err(msg)
}

#[tauri::command]
pub async fn watchlist_suggestions(state: State<'_, AppState>) -> CmdResult<Vec<SuggestionDto>> {
    state.opportunities.suggestions().map_err(msg)
}

#[tauri::command]
pub async fn watch_add(state: State<'_, AppState>, ticker: String, name: String) -> CmdResult<()> {
    state.opportunities.add(&ticker, &name).map_err(msg)
}

#[tauri::command]
pub async fn watch_remove(state: State<'_, AppState>, ticker: String) -> CmdResult<()> {
    state.opportunities.remove(&ticker).map_err(msg)
}

#[tauri::command]
pub async fn opportunities_plan(state: State<'_, AppState>, with_holdings: bool) -> CmdResult<HistoryPlanDto> {
    state.opportunities.plan(with_holdings).map_err(msg)
}

#[tauri::command]
pub async fn opportunities_tickers(state: State<'_, AppState>, with_holdings: bool) -> CmdResult<Vec<String>> {
    state.opportunities.tickers(with_holdings).map_err(msg)
}

#[tauri::command]
pub async fn scan_opportunities(state: State<'_, AppState>, with_holdings: bool) -> CmdResult<ScanDto> {
    state.opportunities.scan(with_holdings).map_err(msg)
}
