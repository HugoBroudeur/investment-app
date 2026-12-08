//! Presentation: the Tauri app. Builds the adapters and use cases once (`state.rs`, the
//! composition root) and exposes them as commands to the UI (`commands/`).

mod apilog;
mod broker;
mod scheduler;
mod commands;
mod state;
mod tray;
mod watcher;

pub fn run() {
    let state = match state::AppState::build() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("investment-app: can't start: {e}");
            std::process::exit(1);
        }
    };
    let api_log = state.api_log.clone();
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(move |app| {
            api_log.attach(app.handle().clone());
            scheduler::start(app.handle().clone());
            if let Err(e) = tray::install(app.handle()) {
                // no tray on this desktop: closing the window quits, as before
                eprintln!("investment-app: no tray icon: {e}");
            }
            Ok(())
        })
        .on_window_event(tray::on_window_event)
        .manage(watcher::Watcher::new(state.downloads.clone(), state.clock.clone()))
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            commands::portfolio::get_portfolio,
            commands::portfolio::reference_data,
            commands::portfolio::save_holding,
            commands::portfolio::delete_holding,
            commands::portfolio::import_preview,
            commands::portfolio::import_apply,
            commands::settings::get_settings,
            commands::settings::update_settings,
            commands::settings::set_api_key,
            commands::settings::clear_api_key,
            commands::settings::test_api_key,
            broker::open_broker_in_browser,
            broker::open_link,
            commands::market::api_budget,
            commands::market::api_status,
            commands::market::identify_plan,
            commands::market::identify_start,
            commands::market::identify_stop,
            commands::market::prices_plan,
            commands::market::prices_start,
            commands::market::prices_stop,
            commands::notifications::get_notifications,
            commands::notifications::update_notifications,
            commands::notifications::set_smtp_password,
            commands::notifications::clear_smtp_password,
            commands::notifications::send_test_email,
            commands::notifications::email_presets,
            commands::notifications::email_quick_setup,
            commands::notifications::list_alert_rules,
            commands::notifications::save_alert_rule,
            commands::notifications::delete_alert_rule,
            commands::notifications::recent_alerts,
            commands::notifications::check_alerts_now,
            commands::notifications::next_alert_check,
            commands::opportunities::watchlist,
            commands::opportunities::watchlist_suggestions,
            commands::opportunities::watch_add,
            commands::opportunities::watch_remove,
            commands::opportunities::opportunities_plan,
            commands::opportunities::opportunities_tickers,
            commands::opportunities::scan_opportunities,
            commands::trackers::tracker_catalog,
            commands::trackers::my_trackers,
            commands::trackers::trackers_plan,
            commands::trackers::trackers_tickers,
            commands::trackers::tracker_add,
            commands::trackers::tracker_remove,
            commands::strategies::list_strategies,
            commands::strategies::save_strategy,
            commands::strategies::delete_strategy,
            commands::strategies::follow_strategy,
            commands::strategies::get_drift,
            commands::strategies::backtest_plan,
            commands::strategies::backtest_tickers,
            commands::strategies::run_backtest,
            commands::market::history_plan,
            commands::market::history_start,
            commands::market::history_stop,
            watcher::start_download_watch,
            watcher::stop_download_watch,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
