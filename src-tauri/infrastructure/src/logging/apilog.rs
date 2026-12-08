//! The API log file: `<data dir>/logs/api.log`, one line per entry
//! (`<UTC time> <provider> <KIND> <feature> <message>`), rotated to `api.log.1` past 5 MB. The
//! last `KEEP` entries are also kept in memory for the API tab.

use std::collections::VecDeque;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;

use chrono::{DateTime, Utc};
use invest_core::ports::{ApiLog, ApiLogEntry};

const KEEP: usize = 300;
const MAX_BYTES: u64 = 5 * 1024 * 1024;

pub struct FileApiLog {
    path: PathBuf,
    max_bytes: u64,
    recent: Mutex<VecDeque<ApiLogEntry>>,
}

impl FileApiLog {
    pub fn new(path: PathBuf) -> Self {
        Self { path, max_bytes: MAX_BYTES, recent: Mutex::new(VecDeque::new()) }
    }
}

/// Cuts anything after `apikey=` (any case) up to the next `&`, space or quote. Adapters already
/// keep keys out of their errors; this is the second line of defence.
fn redact(s: &str) -> String {
    let lower = s.to_ascii_lowercase();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while let Some(at) = lower[i..].find("apikey=") {
        let start = i + at + "apikey=".len();
        out.push_str(&s[i..start]);
        out.push_str("***");
        i = s[start..].find(|c: char| c == '&' || c.is_whitespace() || c == '"' || c == '\'').map_or(s.len(), |e| start + e);
    }
    out.push_str(&s[i..]);
    out
}

fn line(e: &ApiLogEntry) -> String {
    let at: DateTime<Utc> = e.at.into();
    format!("{} {:<13} {:<7} {:<8} {}", at.format("%Y-%m-%d %H:%M:%S%.3fZ"), e.provider.id(), e.kind.code(), e.feature, e.message.replace('\n', " "))
}

impl ApiLog for FileApiLog {
    fn write(&self, mut entry: ApiLogEntry) {
        entry.message = redact(&entry.message);
        let mut recent = self.recent.lock().unwrap_or_else(|e| e.into_inner());
        // the file is written under the lock so lines never interleave
        if let Some(dir) = self.path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if std::fs::metadata(&self.path).is_ok_and(|m| m.len() > self.max_bytes) {
            let _ = std::fs::rename(&self.path, self.path.with_extension("log.1"));
        }
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&self.path) {
            let _ = writeln!(f, "{}", line(&entry));
        }
        if recent.len() >= KEEP {
            recent.pop_front();
        }
        recent.push_back(entry);
    }

    fn recent(&self) -> Vec<ApiLogEntry> {
        self.recent.lock().unwrap_or_else(|e| e.into_inner()).iter().cloned().collect()
    }

    fn location(&self) -> String {
        self.path.display().to_string()
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, UNIX_EPOCH};

    use invest_core::ports::ApiLogKind;
    use invest_core::value_objects::ProviderId;

    use super::*;

    fn entry(msg: &str) -> ApiLogEntry {
        ApiLogEntry {
            at: UNIX_EPOCH + Duration::from_millis(1_795_274_480_423),
            provider: ProviderId::AlphaVantage,
            kind: ApiLogKind::Call,
            feature: "prices".into(),
            message: msg.into(),
        }
    }

    #[test]
    fn keys_are_redacted() {
        assert_eq!(redact("GET /query?function=X&apikey=SECRET123&symbol=VUSA"), "GET /query?function=X&apikey=***&symbol=VUSA");
        assert_eq!(redact("ApiKey=abc def apikey=xyz"), "ApiKey=*** def apikey=***");
        assert_eq!(redact("no key here"), "no key here");
    }

    #[test]
    fn writes_lines_keeps_recent_and_rotates() {
        let dir = tempfile::tempdir().unwrap();
        let mut log = FileApiLog::new(dir.path().join("logs/api.log"));
        log.max_bytes = 200;
        log.write(entry("quote VUSA.LON: 9100 (412 ms)"));
        let text = std::fs::read_to_string(dir.path().join("logs/api.log")).unwrap();
        assert_eq!(text, "2026-11-21 15:21:20.423Z alpha_vantage CALL    prices   quote VUSA.LON: 9100 (412 ms)\n");
        log.write(entry("apikey=SECRET"));
        assert!(!std::fs::read_to_string(dir.path().join("logs/api.log")).unwrap().contains("SECRET"));
        assert_eq!(log.recent()[1].message, "apikey=***");
        // past max_bytes the file moves to api.log.1 and a new one starts
        log.write(entry(&"x".repeat(150)));
        log.write(entry("after rotation"));
        assert!(dir.path().join("logs/api.log.1").exists());
        assert!(std::fs::read_to_string(dir.path().join("logs/api.log")).unwrap().contains("after rotation"));
        assert_eq!(log.recent().len(), 4);
    }
}
