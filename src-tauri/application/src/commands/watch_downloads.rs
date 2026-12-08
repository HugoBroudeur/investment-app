//! Watching the downloads folder for the Scottish Widows valuation export, after the import
//! button opened the site in the browser.
//!
//! Only `.csv` files that appear after the watch started are looked at, once they stop changing
//! (the browser has finished writing them). A file is offered only if it *is* a Scottish Widows
//! valuation export: its header row is exactly that export's, and every holding row reads
//! (units, prices, amounts). Anything else — another CSV downloaded meanwhile — is reported as
//! ignored with the reason, and never imported.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use invest_core::ports::{Clock, DownloadedFile, DownloadsFolder};
use serde::Serialize;

use crate::AppError;
use crate::import::{SCOTTISH_WIDOWS, parse_snapshot};

/// Bigger files aren't valuation exports.
pub const MAX_EXPORT_BYTES: u64 = 2 * 1024 * 1024;
/// Files a little older than the watch's start still count (clock and file-system rounding).
const SLACK: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct FoundExportDto {
    pub file_name: String,
    pub path: String,
    pub text: String,
    pub holdings: usize,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct IgnoredFileDto {
    pub file_name: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum WatchEvent {
    Found(FoundExportDto),
    Ignored(IgnoredFileDto),
}

/// Is this text a Scottish Widows valuation export? Ok(number of holdings) or the reason not.
pub fn check_scottish_widows_export(text: &str, clock: &dyn Clock) -> Result<usize, String> {
    if text.contains('\0') {
        return Err("not a text file".into());
    }
    let snap = parse_snapshot(text, None, clock.today()).map_err(|_| "not a Scottish Widows valuation export (no holdings table)".to_string())?;
    if snap.format != Some(SCOTTISH_WIDOWS) {
        let header = snap.headers.join(", ");
        return Err(format!("not a Scottish Widows valuation export (columns: {})", if header.len() > 80 { format!("{}…", &header[..header.char_indices().nth(80).map(|(i, _)| i).unwrap_or(header.len())]) } else { header }));
    }
    if let Some(bad) = snap.rows.iter().find(|r| r.holding.is_err()) {
        return Err(format!("line {} can't be read: {}", bad.line, bad.holding.as_ref().unwrap_err()));
    }
    if snap.rows.is_empty() {
        return Err("the export has no holdings".into());
    }
    Ok(snap.rows.len())
}

pub struct DownloadWatch {
    folder: Arc<dyn DownloadsFolder>,
    clock: Arc<dyn Clock>,
    started: SystemTime,
    /// Size and time of each new file at the last poll, until it stops changing.
    pending: HashMap<String, (u64, SystemTime)>,
    /// Files already decided on.
    done: HashSet<String>,
}

impl DownloadWatch {
    pub fn new(folder: Arc<dyn DownloadsFolder>, clock: Arc<dyn Clock>, started: SystemTime) -> Self {
        Self { folder, clock, started, pending: HashMap::new(), done: HashSet::new() }
    }

    pub fn location(&self) -> String {
        self.folder.location()
    }

    fn is_new(&self, f: &DownloadedFile) -> bool {
        f.name.to_lowercase().ends_with(".csv") && f.modified + SLACK >= self.started && !self.done.contains(&f.path)
    }

    /// One look at the folder. Call it every second or two.
    pub fn poll(&mut self) -> Result<Vec<WatchEvent>, AppError> {
        let mut events = Vec::new();
        let files: Vec<DownloadedFile> = self.folder.list_csv()?.into_iter().filter(|f| self.is_new(f)).collect();
        for f in files {
            let now = (f.size, f.modified);
            // still being written: wait until two looks agree
            if self.pending.insert(f.path.clone(), now) != Some(now) || f.size == 0 {
                continue;
            }
            self.pending.remove(&f.path);
            self.done.insert(f.path.clone());
            let ignored = |reason: String| WatchEvent::Ignored(IgnoredFileDto { file_name: f.name.clone(), reason });
            if f.size > MAX_EXPORT_BYTES {
                events.push(ignored("too big to be a valuation export".into()));
                continue;
            }
            let text = match self.folder.read_text(&f.path, MAX_EXPORT_BYTES) {
                Ok(t) => t,
                Err(e) => {
                    events.push(ignored(format!("can't be read: {e}")));
                    continue;
                }
            };
            match check_scottish_widows_export(&text, self.clock.as_ref()) {
                Ok(holdings) => events.push(WatchEvent::Found(FoundExportDto { file_name: f.name.clone(), path: f.path.clone(), text, holdings })),
                Err(reason) => events.push(ignored(reason)),
            }
        }
        Ok(events)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;
    use invest_core::ports::PortError;
    use std::sync::Mutex;

    struct Clk;
    impl Clock for Clk {
        fn today(&self) -> NaiveDate {
            NaiveDate::from_ymd_opt(2026, 11, 29).unwrap()
        }
        fn now(&self) -> SystemTime {
            SystemTime::UNIX_EPOCH
        }
    }

    #[derive(Default)]
    struct Folder(Mutex<Vec<(DownloadedFile, String)>>);
    impl Folder {
        fn put(&self, name: &str, text: &str, modified: SystemTime) {
            let mut g = self.0.lock().unwrap();
            g.retain(|(f, _)| f.name != name);
            g.push((DownloadedFile { path: format!("/dl/{name}"), name: name.into(), size: text.len() as u64, modified }, text.into()));
        }
    }
    impl DownloadsFolder for Folder {
        fn location(&self) -> String {
            "/dl".into()
        }
        fn list_csv(&self) -> Result<Vec<DownloadedFile>, PortError> {
            Ok(self.0.lock().unwrap().iter().map(|(f, _)| f.clone()).collect())
        }
        fn read_text(&self, path: &str, _: u64) -> Result<String, PortError> {
            Ok(self.0.lock().unwrap().iter().find(|(f, _)| f.path == path).unwrap().1.clone())
        }
    }

    const SW: &str = "Company,Holding,Avg Cost,Book Cost,Latest Price,Valuation,+ / -,+ / -\n\
        VUSA,100,6000.00p,£6000.00,*10000.50p,£10000.50,£4000.50,66.68%\n\
        ,,,,Total,£10000.50,£4000.50,66.68%\n";

    #[test]
    fn offers_only_a_finished_scottish_widows_export_that_is_new() {
        let t0 = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
        let folder = Arc::new(Folder::default());
        folder.put("old.csv", SW, t0 - Duration::from_secs(3600));
        let mut w = DownloadWatch::new(folder.clone(), Arc::new(Clk), t0);
        assert!(w.poll().unwrap().is_empty());

        folder.put("bank.csv", "Date,Description,Amount\n2026-11-01,Coffee,-3.20\n", t0 + Duration::from_secs(1));
        folder.put("portfolio.csv", &SW[..40], t0 + Duration::from_secs(2));
        assert!(w.poll().unwrap().is_empty(), "first sight: wait for the files to stop changing");
        // the export finishes downloading
        folder.put("portfolio.csv", SW, t0 + Duration::from_secs(3));
        let ev = w.poll().unwrap();
        assert_eq!(ev.len(), 1);
        assert!(matches!(&ev[0], WatchEvent::Ignored(i) if i.file_name == "bank.csv" && i.reason.contains("not a Scottish Widows")), "{ev:?}");
        let ev = w.poll().unwrap();
        assert!(matches!(&ev[..], [WatchEvent::Found(f)] if f.file_name == "portfolio.csv" && f.holdings == 1), "{ev:?}");
        assert!(w.poll().unwrap().is_empty(), "each file is decided once");
    }

    #[test]
    fn a_broken_export_is_refused() {
        let bad = SW.replace("VUSA,100,", "VUSA,lots,");
        let e = check_scottish_widows_export(&bad, &Clk).unwrap_err();
        assert!(e.contains("line 2"), "{e}");
        assert!(check_scottish_widows_export("\0\0binary", &Clk).is_err());
        assert!(check_scottish_widows_export("Fund,Units\nA,1\n", &Clk).unwrap_err().contains("not a Scottish Widows"));
        assert_eq!(check_scottish_widows_export(SW, &Clk), Ok(1));
    }
}
