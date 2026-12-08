//! The tracker catalogue: the bundled list (`src-tauri/data/trackers.json`, compiled in) and the
//! ones I add (`tracker` table).

use std::time::{SystemTime, UNIX_EPOCH};

use invest_core::entities::{Income, Tracker};
use invest_core::ports::{PortError, TrackerCatalog};
use invest_core::value_objects::{AssetClass, InstrumentKind};
use rusqlite::params;
use serde::Deserialize;

use super::Database;

const BUNDLED: &str = include_str!("../../../data/trackers.json");

#[derive(Deserialize)]
struct File {
    trackers: Vec<Entry>,
}

#[derive(Deserialize)]
struct Entry {
    ticker: Option<String>,
    name: String,
    issuer: String,
    index: String,
    asset_class: String,
    kind: String,
    income: String,
    ocf_pct: Option<f64>,
}

fn tracker(e: Entry, custom: bool) -> Result<Tracker, String> {
    let t = Tracker {
        ticker: e.ticker.map(|t| t.trim().to_uppercase()).filter(|t| !t.is_empty()),
        asset_class: AssetClass::from_id(&e.asset_class).ok_or_else(|| format!("{}: asset class \"{}\"", e.name, e.asset_class))?,
        kind: InstrumentKind::from_id(&e.kind).ok_or_else(|| format!("{}: kind \"{}\"", e.name, e.kind))?,
        income: Income::from_id(&e.income).ok_or_else(|| format!("{}: income \"{}\"", e.name, e.income))?,
        name: e.name,
        issuer: e.issuer,
        index: e.index,
        ocf_pct: e.ocf_pct,
        custom,
    };
    t.validate().map(|_| t).map_err(|m| m.to_string())
}

/// The bundled list, checked.
pub fn bundled() -> Result<Vec<Tracker>, PortError> {
    let f: File = serde_json::from_str(BUNDLED).map_err(|e| PortError::Storage(format!("trackers.json: {e}")))?;
    f.trackers.into_iter().map(|e| tracker(e, false).map_err(|m| PortError::Storage(format!("trackers.json: {m}")))).collect()
}

fn key(t: &Tracker) -> String {
    t.ticker.clone().unwrap_or_else(|| t.name.trim().to_string())
}

pub struct SqliteTrackerCatalog {
    db: Database,
}

impl SqliteTrackerCatalog {
    pub fn new(db: Database) -> Self {
        Self { db }
    }
}

impl TrackerCatalog for SqliteTrackerCatalog {
    fn list(&self) -> Result<Vec<Tracker>, PortError> {
        let mine: Vec<Entry> = self.db.with(|c| {
            let mut st = c.prepare("SELECT ticker, name, issuer, index_name, asset_class, kind, income, ocf_pct FROM tracker ORDER BY added_ms, key")?;
            st.query_map([], |r| {
                Ok(Entry { ticker: r.get(0)?, name: r.get(1)?, issuer: r.get(2)?, index: r.get(3)?, asset_class: r.get(4)?, kind: r.get(5)?, income: r.get(6)?, ocf_pct: r.get(7)? })
            })?
            .collect()
        })?;
        let mine: Vec<Tracker> = mine.into_iter().filter_map(|e| tracker(e, true).ok()).collect();
        let mut out: Vec<Tracker> = bundled()?.into_iter().filter(|b| !mine.iter().any(|m| key(m) == key(b))).collect();
        out.extend(mine);
        Ok(out)
    }

    fn add(&self, t: &Tracker) -> Result<(), PortError> {
        t.validate().map_err(PortError::Storage)?;
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0);
        self.db.with(|c| {
            c.execute(
                "INSERT INTO tracker (key, ticker, name, issuer, index_name, asset_class, kind, income, ocf_pct, added_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
                 ON CONFLICT(key) DO UPDATE SET ticker = excluded.ticker, name = excluded.name, issuer = excluded.issuer,
                   index_name = excluded.index_name, asset_class = excluded.asset_class, kind = excluded.kind,
                   income = excluded.income, ocf_pct = excluded.ocf_pct",
                params![key(t), t.ticker, t.name.trim(), t.issuer.trim(), t.index.trim(), t.asset_class.id(), t.kind.id(), t.income.id(), t.ocf_pct, now],
            )
            .map(|_| ())
        })
    }

    fn remove(&self, key: &str) -> Result<(), PortError> {
        self.db.with(|c| c.execute("DELETE FROM tracker WHERE key = ?1", [key]).map(|_| ()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bundled_list_reads_and_has_unique_tickers() {
        let b = bundled().unwrap();
        assert!(b.len() > 90, "{}", b.len());
        let mut tickers: Vec<&String> = b.iter().filter_map(|t| t.ticker.as_ref()).collect();
        let n = tickers.len();
        tickers.sort();
        tickers.dedup();
        assert_eq!(tickers.len(), n, "a ticker appears twice");
        assert!(b.iter().any(|t| t.ticker.as_deref() == Some("VUSA") && t.asset_class == AssetClass::UsEquity));
        assert!(b.iter().any(|t| t.kind == InstrumentKind::Fund && t.ticker.is_none()));
    }

    #[test]
    fn mine_are_added_replace_bundled_ones_and_can_be_removed() {
        let c = SqliteTrackerCatalog::new(Database::in_memory().unwrap());
        let n = c.list().unwrap().len();
        let mut t = Tracker {
            ticker: Some("XDEW".into()),
            name: "Xtrackers S&P 500 Equal Weight".into(),
            issuer: "Xtrackers (DWS)".into(),
            index: "S&P 500 Equal Weight".into(),
            asset_class: AssetClass::UsEquity,
            kind: InstrumentKind::Etf,
            income: Income::Accumulating,
            ocf_pct: Some(0.2),
            custom: true,
        };
        c.add(&t).unwrap();
        assert_eq!(c.list().unwrap().len(), n + 1);
        t.ticker = Some("VUSA".into());
        t.name = "My VUSA".into();
        c.add(&t).unwrap();
        let l = c.list().unwrap();
        assert_eq!(l.len(), n + 1, "replaces the bundled VUSA");
        assert!(l.iter().any(|x| x.name == "My VUSA" && x.custom));
        c.remove("XDEW").unwrap();
        c.remove("VUSA").unwrap();
        assert_eq!(c.list().unwrap().len(), n);
        t.ticker = None; // an ETF without a ticker
        assert!(c.add(&t).is_err());
    }
}
