use invest_application::dto::{HoldingInput, ImportInput, ImportPreviewDto, ImportResultDto, PortfolioDto, PortfolioSort, ReferenceDataDto};
use invest_application::queries;
use tauri::State;

use super::{CmdResult, msg};
use crate::state::AppState;

#[tauri::command]
pub async fn get_portfolio(state: State<'_, AppState>, sort: Option<PortfolioSort>) -> CmdResult<PortfolioDto> {
    state.get_portfolio.execute(sort.unwrap_or_default()).map_err(msg)
}

#[tauri::command]
pub fn reference_data() -> ReferenceDataDto {
    queries::reference_data()
}

#[tauri::command]
pub async fn save_holding(state: State<'_, AppState>, holding: HoldingInput) -> CmdResult<i64> {
    state.save_holding.execute(holding).map_err(msg)
}

#[tauri::command]
pub async fn delete_holding(state: State<'_, AppState>, id: i64) -> CmdResult<()> {
    state.delete_holding.execute(id).map_err(msg)
}

#[tauri::command]
pub async fn import_preview(state: State<'_, AppState>, input: ImportInput) -> CmdResult<ImportPreviewDto> {
    state.import_holdings.preview(input).map_err(msg)
}

#[tauri::command]
pub async fn import_apply(state: State<'_, AppState>, input: ImportInput) -> CmdResult<ImportResultDto> {
    state.import_holdings.apply(input).map_err(msg)
}
