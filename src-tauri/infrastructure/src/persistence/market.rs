//! Market data tables: the ticker lookup cache and the ledger of provider calls.

use std::str::FromStr;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use chrono::NaiveDate;
use invest_core::ports::{Bar, BudgetLedger, CachedHistory, CachedQuote, HistoryCache, Interval, Listing, PortError, Quote, QuoteCache, TickerCacheSummary, TickerInfo, TickerInfoRepository};
use rust_decimal::Decimal;
use invest_core::value_objects::{Currency, InstrumentKind, ProviderId};
use rusqlite::{OptionalExtension, Row, params};

use super::Database;

pub struct SqliteTickerInfoRepository {
    db: Database,
}

impl SqliteTickerInfoRepository {
    pub fn new(db: Database) -> Self {
        Self { db }
    }
}

const COLS: &str = "provider, ticker, found, symbol, name, kind, provider_type, region, currency, fetched_on";

fn row_to_info(r: &Row) -> rusqlite::Result<Option<TickerInfo>> {
    let provider: String = r.get(0)?;
    let Some(provider) = ProviderId::from_id(&provider) else { return Ok(None) };
    let ticker: String = r.get(1)?;
    let found: bool = r.get(2)?;
    let fetched: String = r.get(9)?;
    let listing = if found {
        Some(Listing {
            ticker: ticker.clone(),
            symbol: r.get::<_, Option<String>>(3)?.unwrap_or_default(),
            name: r.get::<_, Option<String>>(4)?.unwrap_or_default(),
            kind: r.get::<_, Option<String>>(5)?.as_deref().and_then(InstrumentKind::from_id),
            provider_type: r.get::<_, Option<String>>(6)?.unwrap_or_default(),
            region: r.get::<_, Option<String>>(7)?.unwrap_or_default(),
            currency: r.get::<_, Option<String>>(8)?.as_deref().and_then(Currency::from_code),
        })
    } else {
        None
    };
    Ok(Some(TickerInfo { provider, ticker, listing, fetched_on: NaiveDate::from_str(&fetched).unwrap_or_default() }))
}

impl TickerInfoRepository for SqliteTickerInfoRepository {
    fn get(&self, provider: ProviderId, ticker: &str) -> Result<Option<TickerInfo>, PortError> {
        self.db
            .with(|c| c.query_row(&format!("SELECT {COLS} FROM ticker_info WHERE provider = ?1 AND ticker = ?2"), params![provider.id(), ticker.to_uppercase()], row_to_info).optional())
            .map(Option::flatten)
    }

    fn find_listing(&self, ticker: &str) -> Result<Option<Listing>, PortError> {
        self.db
            .with(|c| {
                c.query_row(
                    &format!("SELECT {COLS} FROM ticker_info WHERE ticker = ?1 AND found = 1 ORDER BY fetched_on DESC LIMIT 1"),
                    [ticker.to_uppercase()],
                    row_to_info,
                )
                .optional()
            })
            .map(|o| o.flatten().and_then(|i| i.listing))
    }

    fn save(&self, i: &TickerInfo) -> Result<(), PortError> {
        let l = i.listing.as_ref();
        self.db.with(|c| {
            c.execute(
                &format!("INSERT OR REPLACE INTO ticker_info ({COLS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)"),
                params![
                    i.provider.id(),
                    i.ticker.to_uppercase(),
                    l.is_some(),
                    l.map(|l| l.symbol.clone()),
                    l.map(|l| l.name.clone()),
                    l.and_then(|l| l.kind).map(|k| k.id()),
                    l.map(|l| l.provider_type.clone()),
                    l.map(|l| l.region.clone()),
                    l.and_then(|l| l.currency).map(|c| c.code()),
                    i.fetched_on.to_string(),
                ],
            )
            .map(|_| ())
        })
    }

    fn summary(&self, provider: ProviderId) -> Result<TickerCacheSummary, PortError> {
        self.db.with(|c| {
            c.query_row(
                "SELECT COALESCE(SUM(found = 1), 0), COALESCE(SUM(found = 0), 0) FROM ticker_info WHERE provider = ?1",
                [provider.id()],
                |r| Ok(TickerCacheSummary { found: r.get(0)?, not_listed: r.get(1)? }),
            )
        })
    }
}

pub struct SqliteBudgetLedger {
    db: Database,
}

impl SqliteBudgetLedger {
    pub fn new(db: Database) -> Self {
        Self { db }
    }
}

fn ms(t: SystemTime) -> i64 {
    t.duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

impl BudgetLedger for SqliteBudgetLedger {
    fn record(&self, provider: ProviderId, feature: &str, at: SystemTime) -> Result<(), PortError> {
        self.db.with(|c| {
            c.execute("INSERT INTO api_call (provider, feature, at_ms) VALUES (?1, ?2, ?3)", params![provider.id(), feature, ms(at)])?;
            // a year of history is plenty
            c.execute("DELETE FROM api_call WHERE at_ms < ?1", [ms(at) - 366 * 86_400_000]).map(|_| ())
        })
    }

    fn calls_since(&self, provider: ProviderId, since: SystemTime) -> Result<Vec<SystemTime>, PortError> {
        self.db.with(|c| {
            let mut st = c.prepare("SELECT at_ms FROM api_call WHERE provider = ?1 AND at_ms >= ?2 ORDER BY at_ms")?;
            st.query_map(params![provider.id(), ms(since)], |r| Ok(UNIX_EPOCH + Duration::from_millis(r.get::<_, i64>(0)? as u64)))?.collect()
        })
    }

    fn calls_per_feature_since(&self, provider: ProviderId, since: SystemTime) -> Result<Vec<(String, u32)>, PortError> {
        self.db.with(|c| {
            let mut st = c.prepare("SELECT feature, COUNT(*) FROM api_call WHERE provider = ?1 AND at_ms >= ?2 GROUP BY feature ORDER BY feature")?;
            st.query_map(params![provider.id(), ms(since)], |r| Ok((r.get(0)?, r.get(1)?)))?.collect()
        })
    }
}

pub struct SqliteQuoteCache {
    db: Database,
}

impl SqliteQuoteCache {
    pub fn new(db: Database) -> Self {
        Self { db }
    }
}

impl QuoteCache for SqliteQuoteCache {
    fn get(&self, provider: ProviderId, symbol: &str) -> Result<Option<CachedQuote>, PortError> {
        self.db
            .with(|c| {
                c.query_row(
                    "SELECT price, as_of, previous_close, fetched_at_ms FROM quote WHERE provider = ?1 AND symbol = ?2",
                    params![provider.id(), symbol],
                    |r| {
                        let price: String = r.get(0)?;
                        let as_of: String = r.get(1)?;
                        let prev: Option<String> = r.get(2)?;
                        let at: i64 = r.get(3)?;
                        Ok((price, as_of, prev, at))
                    },
                )
                .optional()
            })
            .map(|row| {
                row.and_then(|(price, as_of, prev, at)| {
                    Some(CachedQuote {
                        provider,
                        quote: Quote {
                            symbol: symbol.to_string(),
                            price: Decimal::from_str(&price).ok()?,
                            as_of: NaiveDate::from_str(&as_of).ok()?,
                            previous_close: prev.and_then(|p| Decimal::from_str(&p).ok()),
                        },
                        fetched_at: UNIX_EPOCH + Duration::from_millis(at.max(0) as u64),
                    })
                })
            })
    }

    fn save(&self, q: &CachedQuote) -> Result<(), PortError> {
        self.db.with(|c| {
            c.execute(
                "INSERT OR REPLACE INTO quote (provider, symbol, price, as_of, previous_close, fetched_at_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![q.provider.id(), q.quote.symbol, q.quote.price.to_string(), q.quote.as_of.to_string(), q.quote.previous_close.map(|d| d.to_string()), ms(q.fetched_at)],
            )
            .map(|_| ())
        })
    }

    fn fetched_times(&self, provider: ProviderId) -> Result<Vec<SystemTime>, PortError> {
        self.db.with(|c| {
            let mut st = c.prepare("SELECT fetched_at_ms FROM quote WHERE provider = ?1")?;
            st.query_map([provider.id()], |r| Ok(UNIX_EPOCH + Duration::from_millis(r.get::<_, i64>(0)?.max(0) as u64)))?.collect()
        })
    }
}

pub struct SqliteHistoryCache {
    db: Database,
}

impl SqliteHistoryCache {
    pub fn new(db: Database) -> Self {
        Self { db }
    }
}

impl HistoryCache for SqliteHistoryCache {
    fn get(&self, provider: ProviderId, symbol: &str, interval: Interval) -> Result<Option<CachedHistory>, PortError> {
        self.db.with(|c| {
            let at: Option<i64> = c
                .query_row(
                    "SELECT fetched_at_ms FROM history_series WHERE provider = ?1 AND symbol = ?2 AND interval = ?3",
                    params![provider.id(), symbol, interval.id()],
                    |r| r.get(0),
                )
                .optional()?;
            let Some(at) = at else { return Ok(None) };
            let mut st = c.prepare("SELECT date, close, adjusted_close FROM history_bar WHERE provider = ?1 AND symbol = ?2 AND interval = ?3 ORDER BY date")?;
            let bars = st
                .query_map(params![provider.id(), symbol, interval.id()], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))?
                .filter_map(|row| {
                    let (d, c, a) = row.ok()?;
                    Some(Bar { date: NaiveDate::from_str(&d).ok()?, close: Decimal::from_str(&c).ok()?, adjusted_close: Decimal::from_str(&a).ok()? })
                })
                .collect();
            Ok(Some(CachedHistory { provider, symbol: symbol.into(), interval, bars, fetched_at: UNIX_EPOCH + Duration::from_millis(at.max(0) as u64) }))
        })
    }

    fn save(&self, h: &CachedHistory) -> Result<(), PortError> {
        self.db.with(|c| {
            let tx = c.transaction()?;
            let key = params![h.provider.id(), h.symbol, h.interval.id()];
            tx.execute("DELETE FROM history_bar WHERE provider = ?1 AND symbol = ?2 AND interval = ?3", key)?;
            tx.execute(
                "INSERT OR REPLACE INTO history_series (provider, symbol, interval, fetched_at_ms) VALUES (?1, ?2, ?3, ?4)",
                params![h.provider.id(), h.symbol, h.interval.id(), ms(h.fetched_at)],
            )?;
            {
                let mut st = tx.prepare("INSERT INTO history_bar (provider, symbol, interval, date, close, adjusted_close) VALUES (?1, ?2, ?3, ?4, ?5, ?6)")?;
                for b in &h.bars {
                    st.execute(params![h.provider.id(), h.symbol, h.interval.id(), b.date.to_string(), b.close.to_string(), b.adjusted_close.to_string()])?;
                }
            }
            tx.commit()
        })
    }

    fn fetched_times(&self, provider: ProviderId) -> Result<Vec<(Interval, SystemTime)>, PortError> {
        self.db.with(|c| {
            let mut st = c.prepare("SELECT interval, fetched_at_ms FROM history_series WHERE provider = ?1")?;
            let rows = st.query_map([provider.id()], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?;
            Ok(rows.filter_map(|r| r.ok()).filter_map(|(i, at)| Some((Interval::from_id(&i)?, UNIX_EPOCH + Duration::from_millis(at.max(0) as u64)))).collect())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quote_cache_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let cache = SqliteQuoteCache::new(Database::open(&dir.path().join("t.db")).unwrap());
        let q = CachedQuote {
            provider: ProviderId::AlphaVantage,
            quote: Quote { symbol: "VUSA.LON".into(), price: rust_decimal::dec!(9012.5), as_of: NaiveDate::from_ymd_opt(2026, 11, 27).unwrap(), previous_close: None },
            fetched_at: UNIX_EPOCH + Duration::from_millis(1_800_000_000_123),
        };
        assert_eq!(cache.get(ProviderId::AlphaVantage, "VUSA.LON").unwrap(), None);
        cache.save(&q).unwrap();
        assert_eq!(cache.get(ProviderId::AlphaVantage, "VUSA.LON").unwrap(), Some(q.clone()));
        assert_eq!(cache.get(ProviderId::Fmp, "VUSA.LON").unwrap(), None);
        assert_eq!(cache.fetched_times(ProviderId::AlphaVantage).unwrap(), vec![q.fetched_at]);
        assert!(cache.fetched_times(ProviderId::Fmp).unwrap().is_empty());
    }

    #[test]
    fn ticker_cache_round_trip() {
        let repo = SqliteTickerInfoRepository::new(Database::in_memory().unwrap());
        let day = NaiveDate::from_ymd_opt(2026, 11, 29).unwrap();
        let listing = Listing {
            ticker: "VUSA".into(),
            symbol: "VUSA.LON".into(),
            name: "Vanguard S&P 500 UCITS ETF".into(),
            kind: Some(InstrumentKind::Etf),
            provider_type: "ETF".into(),
            region: "United Kingdom".into(),
            currency: Some(Currency::Gbx),
        };
        let found = TickerInfo { provider: ProviderId::AlphaVantage, ticker: "VUSA".into(), listing: Some(listing.clone()), fetched_on: day };
        repo.save(&found).unwrap();
        repo.save(&TickerInfo { provider: ProviderId::AlphaVantage, ticker: "XEUM".into(), listing: None, fetched_on: day }).unwrap();
        assert_eq!(repo.get(ProviderId::AlphaVantage, "vusa").unwrap(), Some(found));
        assert_eq!(repo.get(ProviderId::AlphaVantage, "XEUM").unwrap().unwrap().listing, None);
        assert_eq!(repo.get(ProviderId::Fmp, "VUSA").unwrap(), None);
        assert_eq!(repo.find_listing("VUSA").unwrap(), Some(listing));
        assert_eq!(repo.find_listing("XEUM").unwrap(), None);
        assert_eq!(repo.summary(ProviderId::AlphaVantage).unwrap(), TickerCacheSummary { found: 1, not_listed: 1 });
        assert_eq!(repo.summary(ProviderId::Fmp).unwrap(), TickerCacheSummary::default());
    }

    #[test]
    fn ledger_counts_per_provider_and_time() {
        let l = SqliteBudgetLedger::new(Database::in_memory().unwrap());
        let t = |s: u64| UNIX_EPOCH + Duration::from_secs(1_795_000_000 + s);
        for s in [0, 10, 20] {
            l.record(ProviderId::AlphaVantage, "identify", t(s)).unwrap();
        }
        l.record(ProviderId::Fmp, "identify", t(5)).unwrap();
        l.record(ProviderId::AlphaVantage, "prices", t(30)).unwrap();
        assert_eq!(l.calls_per_feature_since(ProviderId::AlphaVantage, t(10)).unwrap(), vec![("identify".into(), 2), ("prices".into(), 1)]);
        assert_eq!(l.calls_since(ProviderId::AlphaVantage, t(10)).unwrap(), vec![t(10), t(20), t(30)]);
        assert_eq!(l.calls_since(ProviderId::Fmp, t(0)).unwrap().len(), 1);
    }

    #[test]
    fn history_cache_round_trip_and_replace() {
        let cache = SqliteHistoryCache::new(Database::in_memory().unwrap());
        let d = |m: u32| NaiveDate::from_ymd_opt(2026, m, 28).unwrap();
        let bar = |m: u32, p: i64| Bar { date: d(m), close: Decimal::from(p), adjusted_close: Decimal::from(p) };
        let h = CachedHistory {
            provider: ProviderId::AlphaVantage,
            symbol: "VUSA.LON".into(),
            interval: Interval::Monthly,
            bars: vec![bar(1, 90), bar(2, 91)],
            fetched_at: UNIX_EPOCH + Duration::from_millis(1_800_000_000_000),
        };
        assert_eq!(cache.get(ProviderId::AlphaVantage, "VUSA.LON", Interval::Monthly).unwrap(), None);
        cache.save(&h).unwrap();
        assert_eq!(cache.get(ProviderId::AlphaVantage, "VUSA.LON", Interval::Monthly).unwrap(), Some(h.clone()));
        assert_eq!(cache.get(ProviderId::AlphaVantage, "VUSA.LON", Interval::Weekly).unwrap(), None);
        let h2 = CachedHistory { bars: vec![bar(1, 90), bar(2, 91), bar(3, 92)], ..h };
        cache.save(&h2).unwrap();
        assert_eq!(cache.get(ProviderId::AlphaVantage, "VUSA.LON", Interval::Monthly).unwrap().unwrap().bars.len(), 3);
        assert_eq!(cache.fetched_times(ProviderId::AlphaVantage).unwrap(), vec![(Interval::Monthly, h2.fetched_at)]);
    }
}
