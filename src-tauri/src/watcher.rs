//! Runs the downloads watch (application `DownloadWatch`) in the background after the import
//! button opened Scottish Widows in the browser, and tells the UI what it sees through the
//! `download-watch` event. One watch at a time; it stops when the export is found, when stopped
//! from the UI, or after `TIMEOUT`.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use invest_application::commands::{DownloadWatch, FoundExportDto, IgnoredFileDto, WatchEvent};
use invest_core::ports::{Clock, DownloadsFolder};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

const TIMEOUT: Duration = Duration::from_secs(15 * 60);
const EVERY: Duration = Duration::from_millis(1500);
const EVENT: &str = "download-watch";

#[derive(Serialize, Clone)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum WatchMessage {
    Watching { folder: String, until_ms: u64 },
    Ignored(IgnoredFileDto),
    Found(FoundExportDto),
    /// `reason`: found, stopped, timeout, or an error.
    Stopped { reason: String },
}

pub struct Watcher {
    /// Bumped by each start and stop: a running watch whose number is no longer current ends.
    generation: AtomicU64,
    folder: Arc<dyn DownloadsFolder>,
    clock: Arc<dyn Clock>,
}

impl Watcher {
    pub fn new(folder: Arc<dyn DownloadsFolder>, clock: Arc<dyn Clock>) -> Self {
        Self { generation: AtomicU64::new(0), folder, clock }
    }
}

fn send(app: &AppHandle, m: WatchMessage) {
    let _ = app.emit_to("main", EVENT, m);
}

#[tauri::command]
pub fn start_download_watch(app: AppHandle, watcher: State<'_, Watcher>) -> Result<(), String> {
    let generation = watcher.generation.fetch_add(1, Ordering::SeqCst) + 1;
    let mut watch = DownloadWatch::new(watcher.folder.clone(), watcher.clock.clone(), SystemTime::now());
    let until = SystemTime::now() + TIMEOUT;
    send(&app, WatchMessage::Watching {
        folder: watch.location(),
        until_ms: until.duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0),
    });
    std::thread::Builder::new()
        .name("download-watch".into())
        .spawn(move || {
            let end = Instant::now() + TIMEOUT;
            let current = || app.state::<Watcher>().generation.load(Ordering::SeqCst) == generation;
            let reason = loop {
                if !current() {
                    return; // stopped or replaced: whoever did it reports
                }
                if Instant::now() >= end {
                    break "timeout".to_string();
                }
                match watch.poll() {
                    Ok(events) => {
                        let mut found = false;
                        for e in events {
                            match e {
                                WatchEvent::Found(f) => {
                                    found = true;
                                    send(&app, WatchMessage::Found(f));
                                    break;
                                }
                                WatchEvent::Ignored(i) => send(&app, WatchMessage::Ignored(i)),
                            }
                        }
                        if found {
                            break "found".to_string();
                        }
                    }
                    Err(e) => break e.to_string(),
                }
                std::thread::sleep(EVERY);
            };
            if current() {
                send(&app, WatchMessage::Stopped { reason });
            }
        })
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn stop_download_watch(app: AppHandle, watcher: State<'_, Watcher>) {
    watcher.generation.fetch_add(1, Ordering::SeqCst);
    send(&app, WatchMessage::Stopped { reason: "stopped".into() });
}
