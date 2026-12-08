use invest_application::dto::{SettingsDto, SettingsInput};
use invest_application::market_data::{KeyTestDto, KeyTestStep};
use tauri::State;

use super::{CmdResult, msg};
use crate::state::AppState;

#[tauri::command]
pub async fn get_settings(state: State<'_, AppState>) -> CmdResult<SettingsDto> {
    state.get_settings.execute().map_err(msg)
}

#[tauri::command]
pub async fn update_settings(state: State<'_, AppState>, settings: SettingsInput) -> CmdResult<SettingsDto> {
    state.update_settings.execute(settings).map_err(msg)?;
    state.get_settings.execute().map_err(msg)
}

/// The key goes from the Settings form to the keychain; it is never sent back to the UI.
#[tauri::command]
pub async fn set_api_key(state: State<'_, AppState>, provider: String, key: String) -> CmdResult<SettingsDto> {
    state.set_api_key.execute(&provider, &key).map_err(msg)?;
    state.get_settings.execute().map_err(msg)
}

#[tauri::command]
pub async fn clear_api_key(state: State<'_, AppState>, provider: String) -> CmdResult<SettingsDto> {
    state.clear_api_key.execute(&provider).map_err(msg)?;
    state.get_settings.execute().map_err(msg)
}

/// "Test key": one call with the provider's key. Waits its turn in the queue (a few seconds at
/// most); if the queue is held up longer (a back-off, the per-minute limit), says so.
#[tauri::command]
pub async fn test_api_key(state: State<'_, AppState>, provider: String) -> CmdResult<KeyTestDto> {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    loop {
        match state.test_api_key.step(&provider).map_err(msg)? {
            KeyTestStep::Done(d) => return Ok(d),
            KeyTestStep::Wait(d) if std::time::Instant::now() + d <= deadline => std::thread::sleep(d),
            KeyTestStep::Wait(d) => {
                return Ok(KeyTestDto { ok: false, message: format!("Not sent: the queue is busy for {} s more (per-minute limit or a back-off). Try again then.", d.as_secs().max(1)) });
            }
        }
    }
}
