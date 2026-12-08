//! Notifications tab: email settings, alert rules, recent alerts, "check now".

use invest_application::notifications::{AlertEventDto, AlertRuleDto, CheckDto, EmailPresetDto, NotificationSettingsDto, QuickSetupDto};
use tauri::State;

use super::{CmdResult, msg};
use crate::state::AppState;

#[tauri::command]
pub async fn get_notifications(state: State<'_, AppState>) -> CmdResult<NotificationSettingsDto> {
    state.notifications.get().map_err(msg)
}

#[tauri::command]
pub async fn update_notifications(state: State<'_, AppState>, settings: NotificationSettingsDto) -> CmdResult<NotificationSettingsDto> {
    let s = state.notifications.update(settings).map_err(msg)?;
    crate::scheduler::reschedule();
    Ok(s)
}

/// The password goes to the keychain and never comes back to the UI.
#[tauri::command]
pub async fn set_smtp_password(state: State<'_, AppState>, password: String) -> CmdResult<NotificationSettingsDto> {
    state.notifications.set_password(&password).map_err(msg)?;
    state.notifications.get().map_err(msg)
}

#[tauri::command]
pub async fn clear_smtp_password(state: State<'_, AppState>) -> CmdResult<NotificationSettingsDto> {
    state.notifications.clear_password().map_err(msg)?;
    state.notifications.get().map_err(msg)
}

#[tauri::command]
pub async fn send_test_email(state: State<'_, AppState>) -> CmdResult<String> {
    state.notifications.send_test().map_err(msg)
}

#[tauri::command]
pub async fn list_alert_rules(state: State<'_, AppState>) -> CmdResult<Vec<AlertRuleDto>> {
    state.notifications.rules().map_err(msg)
}

#[tauri::command]
pub async fn save_alert_rule(state: State<'_, AppState>, rule: AlertRuleDto) -> CmdResult<AlertRuleDto> {
    state.notifications.save_rule(rule).map_err(msg)
}

#[tauri::command]
pub async fn delete_alert_rule(state: State<'_, AppState>, id: i64) -> CmdResult<()> {
    state.notifications.delete_rule(id).map_err(msg)
}

#[tauri::command]
pub async fn recent_alerts(state: State<'_, AppState>) -> CmdResult<Vec<AlertEventDto>> {
    state.notifications.recent().map_err(msg)
}

/// Checks the rules now (quiet hours ignored), with the prices the app has.
#[tauri::command]
pub async fn check_alerts_now(state: State<'_, AppState>) -> CmdResult<CheckDto> {
    state.notifications.check(crate::scheduler::local_hour(), true).map_err(msg)
}

/// When the next scheduled check is (ms since the epoch), if alerts are on.
#[tauri::command]
pub fn next_alert_check() -> Option<u64> {
    crate::scheduler::next_check()
}

/// The known email providers for the quick setup.
#[tauri::command]
pub fn email_presets(state: State<'_, AppState>) -> Vec<EmailPresetDto> {
    state.notifications.presets()
}

/// Sets up email from one address and its provider's app password, then sends a test email.
#[tauri::command]
pub async fn email_quick_setup(state: State<'_, AppState>, address: String, preset: String, password: String) -> CmdResult<QuickSetupDto> {
    let r = state.notifications.quick_setup(&address, &preset, &password).map_err(msg)?;
    crate::scheduler::reschedule();
    Ok(r)
}
