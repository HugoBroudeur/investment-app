//! The API log as the app uses it: the file log (infrastructure), plus an `api-log` event to the
//! window for each new entry, so the API tab and the top bar's budget follow live.

use std::sync::{Arc, OnceLock};

use invest_application::market_data::ApiLogEntryDto;
use invest_core::ports::{ApiLog, ApiLogEntry};
use tauri::{AppHandle, Emitter};

pub struct EmittingApiLog {
    inner: Arc<dyn ApiLog>,
    /// Set once the app runs (the log is built before the window exists).
    app: OnceLock<AppHandle>,
}

impl EmittingApiLog {
    pub fn new(inner: Arc<dyn ApiLog>) -> Self {
        Self { inner, app: OnceLock::new() }
    }

    pub fn attach(&self, app: AppHandle) {
        let _ = self.app.set(app);
    }
}

impl ApiLog for EmittingApiLog {
    fn write(&self, entry: ApiLogEntry) {
        self.inner.write(entry);
        // what the inner log kept (redacted), not what was passed in
        if let (Some(app), Some(e)) = (self.app.get(), self.inner.recent().last()) {
            let _ = app.emit_to("main", "api-log", ApiLogEntryDto::from(e));
        }
    }

    fn recent(&self) -> Vec<ApiLogEntry> {
        self.inner.recent()
    }

    fn location(&self) -> String {
        self.inner.location()
    }
}
