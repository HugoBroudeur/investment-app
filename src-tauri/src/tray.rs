//! The tray icon: keeps the alert checks running with the window closed. Closing the window
//! hides it to the tray while scheduled alerts are on (else the app quits as usual); the tray
//! menu shows the window again, runs a check now, or quits.

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, WindowEvent};

use std::sync::atomic::{AtomicBool, Ordering};

use crate::state::AppState;

/// Set once the tray is up: without it a hidden window couldn't be shown again.
static INSTALLED: AtomicBool = AtomicBool::new(false);

pub fn show(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

/// Hide to the tray instead of closing, when scheduled checks are on (and there is a tray).
pub fn keep_running(app: &AppHandle) -> bool {
    INSTALLED.load(Ordering::SeqCst)
        && app.state::<AppState>().notifications.schedule().map(|s| s.enabled).unwrap_or(false)
}

fn check_now(app: &AppHandle) {
    let app = app.clone();
    let _ = std::thread::Builder::new().name("alerts-now".into()).spawn(move || {
        let result = app.state::<AppState>().notifications.check(crate::scheduler::local_hour(), true);
        let _ = app.emit_to("main", "alerts", result.map_err(|e| e.to_string()));
    });
}

pub fn install(app: &AppHandle) -> tauri::Result<()> {
    let show_i = MenuItem::with_id(app, "show", "Show window", true, None::<&str>)?;
    let check_i = MenuItem::with_id(app, "check", "Check alerts now", true, None::<&str>)?;
    let quit_i = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&show_i, &check_i, &sep, &quit_i])?;
    let mut tray = TrayIconBuilder::with_id("main")
        .tooltip("Investments: alerts are checked while this runs")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, e| match e.id.as_ref() {
            "show" => show(app),
            "check" => check_now(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, e| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                show(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    INSTALLED.store(true, Ordering::SeqCst);
    Ok(())
}

/// Window close: hide to the tray while alerts are scheduled.
pub fn on_window_event(window: &tauri::Window, event: &WindowEvent) {
    if let WindowEvent::CloseRequested { api, .. } = event {
        if window.label() == "main" && keep_running(window.app_handle()) {
            api.prevent_close();
            let _ = window.hide();
        }
    }
}
