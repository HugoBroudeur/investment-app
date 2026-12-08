//! The SQLite database (`<data dir>/investment.db`) and the repositories on it.

use std::path::Path;
use std::str::FromStr;
use std::sync::{Arc, Mutex};

use chrono::NaiveDate;
use invest_core::entities::{Holding, HoldingId, Instrument, PriceQuote, PriceSource};
use invest_core::ports::{PortError, PortfolioRepository};
use invest_core::value_objects::{AssetClass, Currency, InstrumentKind, Isin, Money, Price, ProviderId};
use rusqlite::{Connection, OptionalExtension, Row, params};
use rust_decimal::Decimal;

/// Schema changes, applied in order; `PRAGMA user_version` records how many have run.
const MIGRATIONS: &[&str] = &[
    "CREATE TABLE holding (
        id            INTEGER PRIMARY KEY AUTOINCREMENT, -- ids are never reused
        name          TEXT NOT NULL,
        isin          TEXT,
        sedol         TEXT,
        ticker        TEXT,
        kind          TEXT NOT NULL,
        asset_class   TEXT NOT NULL,
        units         TEXT NOT NULL,      -- decimal as text: never floats for money
        book_cost     TEXT,
        price         TEXT,
        price_currency TEXT,
        price_date    TEXT,               -- YYYY-MM-DD
        price_source  TEXT,               -- manual | import | <provider id>
        notes         TEXT NOT NULL DEFAULT '',
        updated_at    TEXT NOT NULL DEFAULT (datetime('now'))
    );",
    // what providers said about tickers (cache: each ticker is asked once per provider)
    "CREATE TABLE ticker_info (
        provider      TEXT NOT NULL,
        ticker        TEXT NOT NULL,
        found         INTEGER NOT NULL,   -- 0: not listed by the provider
        symbol        TEXT,
        name          TEXT,
        kind          TEXT,
        provider_type TEXT,
        region        TEXT,
        currency      TEXT,
        fetched_on    TEXT NOT NULL,
        PRIMARY KEY (provider, ticker)
    );
    -- every call made to a provider, for the API budget
    CREATE TABLE api_call (
        id        INTEGER PRIMARY KEY,
        provider  TEXT NOT NULL,
        feature   TEXT NOT NULL,
        at_ms     INTEGER NOT NULL
    );
    CREATE INDEX api_call_by_time ON api_call (provider, at_ms);",
    // the latest quote per provider symbol (price cache)
    "CREATE TABLE quote (
        provider       TEXT NOT NULL,
        symbol         TEXT NOT NULL,
        price          TEXT NOT NULL,     -- decimal as text, in the listing's currency
        as_of          TEXT NOT NULL,     -- trading day, YYYY-MM-DD
        previous_close TEXT,
        fetched_at_ms  INTEGER NOT NULL,
        PRIMARY KEY (provider, symbol)
    );",
    // price histories (weekly / monthly bars), one series per provider symbol and interval
    "CREATE TABLE history_series (
        provider      TEXT NOT NULL,
        symbol        TEXT NOT NULL,
        interval      TEXT NOT NULL,     -- weekly | monthly
        fetched_at_ms INTEGER NOT NULL,
        PRIMARY KEY (provider, symbol, interval)
    );
    CREATE TABLE history_bar (
        provider       TEXT NOT NULL,
        symbol         TEXT NOT NULL,
        interval       TEXT NOT NULL,
        date           TEXT NOT NULL,    -- YYYY-MM-DD
        close          TEXT NOT NULL,    -- decimal as text
        adjusted_close TEXT NOT NULL,
        PRIMARY KEY (provider, symbol, interval, date),
        FOREIGN KEY (provider, symbol, interval) REFERENCES history_series ON DELETE CASCADE
    );",
    // my own strategies (the famous ones are in the code)
    "CREATE TABLE strategy (
        id          INTEGER PRIMARY KEY AUTOINCREMENT,
        name        TEXT NOT NULL,
        author      TEXT NOT NULL DEFAULT '',
        description TEXT NOT NULL DEFAULT '',
        links       TEXT NOT NULL DEFAULT '',   -- one \"label<TAB>url\" per line
        band_pct    TEXT NOT NULL
    );
    CREATE TABLE strategy_target (
        strategy_id INTEGER NOT NULL REFERENCES strategy ON DELETE CASCADE,
        position    INTEGER NOT NULL,
        asset_class TEXT NOT NULL,
        weight_pct  TEXT NOT NULL,
        PRIMARY KEY (strategy_id, position)
    );",
    // alert rules and the alerts sent
    "CREATE TABLE alert_rule (
        id             INTEGER PRIMARY KEY AUTOINCREMENT,
        kind           TEXT NOT NULL,     -- price_above | price_below | rebalance | dip
        ticker         TEXT,
        price_gbp      TEXT,              -- decimal as text
        min_score      INTEGER,
        enabled        INTEGER NOT NULL,
        cooldown_hours INTEGER NOT NULL,
        last_sent_ms   INTEGER
    );
    CREATE TABLE alert_event (
        id      INTEGER PRIMARY KEY,
        at_ms   INTEGER NOT NULL,
        subject TEXT NOT NULL,
        body    TEXT NOT NULL,
        error   TEXT
    );",
    // the opportunity explorer's watchlist
    "CREATE TABLE watch_item (
        ticker   TEXT PRIMARY KEY,
        name     TEXT NOT NULL,
        added_ms INTEGER NOT NULL
    );",
    // trackers I add to the bundled catalogue (key: the ticker, else the name)
    "CREATE TABLE tracker (
        key         TEXT PRIMARY KEY,
        ticker      TEXT,
        name        TEXT NOT NULL,
        issuer      TEXT NOT NULL,
        index_name  TEXT NOT NULL,
        asset_class TEXT NOT NULL,
        kind        TEXT NOT NULL,     -- etf | fund
        income      TEXT NOT NULL,     -- acc | dist
        ocf_pct     REAL,
        added_ms    INTEGER NOT NULL
    );",
];

fn storage(e: impl std::fmt::Display) -> PortError {
    PortError::Storage(e.to_string())
}

/// One connection shared by the repositories.
#[derive(Clone)]
pub struct Database(Arc<Mutex<Connection>>);

impl Database {
    pub fn open(path: &Path) -> Result<Self, PortError> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(storage)?;
        }
        Self::init(Connection::open(path).map_err(storage)?)
    }

    pub fn in_memory() -> Result<Self, PortError> {
        Self::init(Connection::open_in_memory().map_err(storage)?)
    }

    fn init(conn: Connection) -> Result<Self, PortError> {
        conn.pragma_update(None, "journal_mode", "WAL").map_err(storage)?;
        conn.pragma_update(None, "foreign_keys", "ON").map_err(storage)?;
        let done: usize = conn.pragma_query_value(None, "user_version", |r| r.get(0)).map_err(storage)?;
        for (i, m) in MIGRATIONS.iter().enumerate().skip(done) {
            conn.execute_batch(m).map_err(|e| PortError::Storage(format!("migration {}: {e}", i + 1)))?;
            conn.pragma_update(None, "user_version", i + 1).map_err(storage)?;
        }
        Ok(Self(Arc::new(Mutex::new(conn))))
    }

    pub(crate) fn with<T>(&self, f: impl FnOnce(&mut Connection) -> rusqlite::Result<T>) -> Result<T, PortError> {
        let mut c = self.0.lock().map_err(|_| PortError::Storage("database lock poisoned".into()))?;
        f(&mut c).map_err(storage)
    }
}

pub struct SqlitePortfolioRepository {
    db: Database,
}

impl SqlitePortfolioRepository {
    pub fn new(db: Database) -> Self {
        Self { db }
    }
}

const COLUMNS: &str = "id, name, isin, sedol, ticker, kind, asset_class, units, book_cost, price, price_currency, price_date, price_source, notes";

fn bad(col: &str, v: &str) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, format!("bad {col} \"{v}\"").into())
}

fn dec(col: &str, v: Option<String>) -> rusqlite::Result<Option<Decimal>> {
    v.map(|s| Decimal::from_str(&s).map_err(|_| bad(col, &s))).transpose()
}

fn row_to_holding(r: &Row) -> rusqlite::Result<Holding> {
    let kind: String = r.get(5)?;
    let class: String = r.get(6)?;
    let isin: Option<String> = r.get(2)?;
    let price = dec("price", r.get(9)?)?;
    let currency: Option<String> = r.get(10)?;
    let date: Option<String> = r.get(11)?;
    let source: Option<String> = r.get(12)?;
    let quote = match (price, currency, date) {
        (Some(amount), Some(c), Some(d)) => Some(PriceQuote {
            price: Price::new(amount, Currency::from_code(&c).ok_or_else(|| bad("currency", &c))?),
            as_of: NaiveDate::from_str(&d).map_err(|_| bad("price_date", &d))?,
            source: match source.as_deref() {
                Some("import") => PriceSource::Import,
                Some(p) => ProviderId::from_id(p).map(PriceSource::Provider).unwrap_or(PriceSource::Manual),
                None => PriceSource::Manual,
            },
        }),
        _ => None,
    };
    Ok(Holding {
        id: Some(HoldingId(r.get(0)?)),
        instrument: Instrument {
            name: r.get(1)?,
            isin: isin.map(|s| Isin::parse(&s).map_err(|_| bad("isin", &s))).transpose()?,
            sedol: r.get(3)?,
            ticker: r.get(4)?,
            kind: InstrumentKind::from_id(&kind).unwrap_or(InstrumentKind::Other),
            asset_class: AssetClass::from_id(&class).unwrap_or(AssetClass::Unclassified),
        },
        units: dec("units", Some(r.get(7)?))?.unwrap_or_default(),
        book_cost: dec("book_cost", r.get(8)?)?.map(Money::gbp),
        price: quote,
        notes: r.get(13)?,
    })
}

fn price_source(s: PriceSource) -> String {
    match s {
        PriceSource::Manual => "manual".into(),
        PriceSource::Import => "import".into(),
        PriceSource::Provider(p) => p.id().into(),
    }
}

fn save_on(c: &Connection, h: &Holding) -> rusqlite::Result<HoldingId> {
    let i = &h.instrument;
    let q = h.price.as_ref();
    let values = params![
        i.name,
        i.isin.as_ref().map(|x| x.to_string()),
        i.sedol,
        i.ticker,
        i.kind.id(),
        i.asset_class.id(),
        h.units.to_string(),
        h.book_cost.map(|m| m.amount().to_string()),
        q.map(|q| q.price.amount.to_string()),
        q.map(|q| q.price.currency.code()),
        q.map(|q| q.as_of.to_string()),
        q.map(|q| price_source(q.source)),
        h.notes,
    ];
    match h.id {
        Some(id) => {
            let n = c.execute(
                "UPDATE holding SET name=?1, isin=?2, sedol=?3, ticker=?4, kind=?5, asset_class=?6, units=?7, book_cost=?8,
                 price=?9, price_currency=?10, price_date=?11, price_source=?12, notes=?13, updated_at=datetime('now') WHERE id=?14",
                rusqlite::params_from_iter(values.iter().copied().chain(std::iter::once(&id.0 as &dyn rusqlite::ToSql))),
            )?;
            if n == 0 {
                return Err(rusqlite::Error::QueryReturnedNoRows);
            }
            Ok(id)
        }
        None => {
            c.execute(
                "INSERT INTO holding (name, isin, sedol, ticker, kind, asset_class, units, book_cost, price, price_currency, price_date, price_source, notes)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                values,
            )?;
            Ok(HoldingId(c.last_insert_rowid()))
        }
    }
}

impl PortfolioRepository for SqlitePortfolioRepository {
    fn list(&self) -> Result<Vec<Holding>, PortError> {
        self.db.with(|c| {
            let mut st = c.prepare(&format!("SELECT {COLUMNS} FROM holding ORDER BY id"))?;
            st.query_map([], row_to_holding)?.collect()
        })
    }

    fn get(&self, id: HoldingId) -> Result<Option<Holding>, PortError> {
        self.db.with(|c| c.query_row(&format!("SELECT {COLUMNS} FROM holding WHERE id = ?1"), [id.0], row_to_holding).optional())
    }

    fn save(&self, h: &Holding) -> Result<HoldingId, PortError> {
        self.db.with(|c| save_on(c, h)).map_err(|e| match (e, h.id) {
            (PortError::Storage(m), Some(id)) if m.contains("no rows") => PortError::NotFound(format!("holding {}", id.0)),
            (e, _) => e,
        })
    }

    fn delete(&self, id: HoldingId) -> Result<(), PortError> {
        self.db.with(|c| c.execute("DELETE FROM holding WHERE id = ?1", [id.0]).map(|_| ()))
    }

    fn replace_all(&self, holdings: &[Holding]) -> Result<(), PortError> {
        self.db.with(|c| {
            let tx = c.transaction()?;
            let keep: Vec<i64> = holdings.iter().filter_map(|h| h.id.map(|i| i.0)).collect();
            let stored: Vec<i64> = tx.prepare("SELECT id FROM holding")?.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
            for id in stored.into_iter().filter(|id| !keep.contains(id)) {
                tx.execute("DELETE FROM holding WHERE id = ?1", [id])?;
            }
            for h in holdings {
                save_on(&tx, h)?;
            }
            tx.commit()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal::dec;

    fn holding(name: &str) -> Holding {
        Holding {
            id: None,
            instrument: Instrument {
                name: name.into(),
                isin: Some(Isin::parse("GB00B3X7QG63").unwrap()),
                sedol: Some("B3X7QG6".into()),
                ticker: None,
                kind: InstrumentKind::Fund,
                asset_class: AssetClass::UkEquity,
            },
            units: dec!(1000.123456),
            book_cost: Some(Money(dec!(2000.10))),
            price: Some(PriceQuote {
                price: Price::new(dec!(250.5), Currency::Gbx),
                as_of: NaiveDate::from_ymd_opt(2026, 11, 27).unwrap(),
                source: PriceSource::Provider(ProviderId::AlphaVantage),
            }),
            notes: "n".into(),
        }
    }

    #[test]
    fn round_trip_update_delete_replace() {
        let repo = SqlitePortfolioRepository::new(Database::in_memory().unwrap());
        let id = repo.save(&holding("A")).unwrap();
        let got = repo.get(id).unwrap().unwrap();
        assert_eq!(got, Holding { id: Some(id), ..holding("A") });

        let mut edited = got.clone();
        edited.units = dec!(5);
        edited.price = None;
        repo.save(&edited).unwrap();
        assert_eq!(repo.get(id).unwrap().unwrap(), edited);
        assert!(matches!(repo.save(&Holding { id: Some(HoldingId(99)), ..edited.clone() }), Err(PortError::NotFound(_))));

        let b = repo.save(&holding("B")).unwrap();
        repo.replace_all(&[edited.clone(), holding("C")]).unwrap();
        let names: Vec<_> = repo.list().unwrap().into_iter().map(|h| h.instrument.name).collect();
        assert_eq!(names, ["A", "C"]);
        assert!(repo.get(b).unwrap().is_none());

        repo.delete(id).unwrap();
        assert_eq!(repo.list().unwrap().len(), 1);
    }

    #[test]
    fn migrations_run_once_on_a_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("x.db");
        SqlitePortfolioRepository::new(Database::open(&path).unwrap()).save(&holding("A")).unwrap();
        assert_eq!(SqlitePortfolioRepository::new(Database::open(&path).unwrap()).list().unwrap().len(), 1);
    }
}
