//! Trackers tab: the catalogue (bundled, no API calls) and my trackers' histories (the fetch is
//! the history job with interval "weekly" or "daily"; the rest reads the cache).

use invest_application::market_data::HistoryPlanDto;
use invest_application::trackers::{MyTrackerDto, TrackerDto};
use tauri::State;

use super::{CmdResult, msg};
use crate::state::AppState;

#[tauri::command]
pub async fn tracker_catalog(state: State<'_, AppState>) -> CmdResult<Vec<TrackerDto>> {
    state.trackers.catalog().map_err(msg)
}

#[tauri::command]
pub async fn my_trackers(state: State<'_, AppState>) -> CmdResult<Vec<MyTrackerDto>> {
    state.trackers.mine().map_err(msg)
}

#[tauri::command]
pub async fn trackers_plan(state: State<'_, AppState>, interval_id: String) -> CmdResult<HistoryPlanDto> {
    let interval = invest_core::ports::Interval::from_id(&interval_id).ok_or_else(|| format!("unknown interval \"{interval_id}\""))?;
    state.trackers.plan(interval).map_err(msg)
}

#[tauri::command]
pub async fn trackers_tickers(state: State<'_, AppState>) -> CmdResult<Vec<String>> {
    state.trackers.tickers().map_err(msg)
}

#[tauri::command]
pub async fn tracker_add(state: State<'_, AppState>, tracker: TrackerDto) -> CmdResult<()> {
    state.trackers.add(tracker).map_err(msg)
}

#[tauri::command]
pub async fn tracker_remove(state: State<'_, AppState>, key: String) -> CmdResult<()> {
    state.trackers.remove(&key).map_err(msg)
}
