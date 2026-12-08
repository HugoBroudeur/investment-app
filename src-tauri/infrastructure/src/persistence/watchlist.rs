//! The opportunity explorer's watchlist (`watch_item`).

use std::time::{SystemTime, UNIX_EPOCH};

use invest_core::ports::{PortError, WatchItem, WatchlistRepository};
use rusqlite::params;

use super::Database;

pub struct SqliteWatchlistRepository {
    db: Database,
}

impl SqliteWatchlistRepository {
    pub fn new(db: Database) -> Self {
        Self { db }
    }
}

impl WatchlistRepository for SqliteWatchlistRepository {
    fn list(&self) -> Result<Vec<WatchItem>, PortError> {
        self.db.with(|c| {
            let mut st = c.prepare("SELECT ticker, name FROM watch_item ORDER BY added_ms, ticker")?;
            st.query_map([], |r| Ok(WatchItem { ticker: r.get(0)?, name: r.get(1)? }))?.collect()
        })
    }

    fn add(&self, i: &WatchItem) -> Result<(), PortError> {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0);
        self.db.with(|c| {
            c.execute(
                "INSERT INTO watch_item (ticker, name, added_ms) VALUES (?1, ?2, ?3) ON CONFLICT(ticker) DO UPDATE SET name = excluded.name",
                params![i.ticker, i.name, now],
            )
            .map(|_| ())
        })
    }

    fn remove(&self, ticker: &str) -> Result<(), PortError> {
        self.db.with(|c| c.execute("DELETE FROM watch_item WHERE ticker = ?1", [ticker]).map(|_| ()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_rename_remove() {
        let r = SqliteWatchlistRepository::new(Database::in_memory().unwrap());
        r.add(&WatchItem { ticker: "ULVR".into(), name: "Unilever".into() }).unwrap();
        r.add(&WatchItem { ticker: "DGE".into(), name: "Diageo".into() }).unwrap();
        r.add(&WatchItem { ticker: "ULVR".into(), name: "Unilever plc".into() }).unwrap();
        let l = r.list().unwrap();
        assert_eq!(l.len(), 2);
        assert!(l.iter().any(|i| i.name == "Unilever plc"));
        r.remove("DGE").unwrap();
        assert_eq!(r.list().unwrap().len(), 1);
    }
}
