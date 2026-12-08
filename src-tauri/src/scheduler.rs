//! Checks the alert rules on a schedule while the app runs (Notifications → every N minutes),
//! optionally refreshing the portfolio's prices first (through the API budget). Each check's
//! result goes to the window as an `alerts` event.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use invest_application::market_data::{Control, RunStep};
use tauri::{AppHandle, Emitter, Manager};

use crate::state::AppState;

/// The next check, ms since the epoch (0: alerts off / not planned yet).
static NEXT: AtomicU64 = AtomicU64::new(0);

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

pub fn local_hour() -> u32 {
    use chrono::Timelike;
    chrono::Local::now().hour()
}

pub fn next_check() -> Option<u64> {
    Some(NEXT.load(Ordering::SeqCst)).filter(|t| *t != 0)
}

/// After the settings change: plan the next check from now.
pub fn reschedule() {
    NEXT.store(0, Ordering::SeqCst);
}

/// Refreshes the due prices, waiting for the queue as the background jobs do (5 minutes at most).
fn refresh_prices(state: &AppState) {
    if crate::commands::market::prices_running() {
        return; // a refresh I started is already doing it
    }
    let deadline = Instant::now() + Duration::from_secs(300);
    let mut skip = Vec::new();
    while Instant::now() < deadline {
        let Ok(step) = state.refresh_prices.step(&skip) else { return };
        match step.control() {
            Control::End => return,
            Control::Skip(t) => skip.push(t),
            Control::Next => {}
            Control::Wait(d) => std::thread::sleep(d.min(deadline.saturating_duration_since(Instant::now()))),
        }
    }
}

pub fn start(app: AppHandle) {
    let _ = std::thread::Builder::new().name("alerts".into()).spawn(move || {
        loop {
            std::thread::sleep(Duration::from_secs(20));
            let state = app.state::<AppState>();
            let Ok(schedule) = state.notifications.schedule() else { continue };
            if !schedule.enabled {
                NEXT.store(0, Ordering::SeqCst);
                continue;
            }
            let every = schedule.every_minutes.max(5) as u64 * 60_000;
            let next = NEXT.load(Ordering::SeqCst);
            if next == 0 {
                // first check a minute after start (or after a settings change)
                NEXT.store(now_ms() + 60_000, Ordering::SeqCst);
                continue;
            }
            if now_ms() < next {
                continue;
            }
            if schedule.refresh_prices {
                let _ = state.refresh_prices.begin();
                refresh_prices(&state);
                let _ = app.emit_to("main", "prices", serde_json::json!({ "step": { "kind": "done" }, "running": false }));
            }
            let result = state.notifications.check(local_hour(), false);
            NEXT.store(now_ms() + every, Ordering::SeqCst);
            let _ = app.emit_to("main", "alerts", result.map_err(|e| e.to_string()));
        }
    });
}
