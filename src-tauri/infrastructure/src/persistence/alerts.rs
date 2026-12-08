//! Alert rules (`alert_rule`) and the alerts sent (`alert_event`).

use std::str::FromStr;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use invest_core::entities::{AlertCondition, AlertRule};
use invest_core::ports::{AlertEvent, AlertRepository, PortError};
use rust_decimal::Decimal;
use rusqlite::params;

use super::Database;

pub struct SqliteAlertRepository {
    db: Database,
}

impl SqliteAlertRepository {
    pub fn new(db: Database) -> Self {
        Self { db }
    }
}

fn ms(t: SystemTime) -> i64 {
    t.duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

fn time(ms: i64) -> SystemTime {
    UNIX_EPOCH + Duration::from_millis(ms.max(0) as u64)
}

impl AlertRepository for SqliteAlertRepository {
    fn list(&self) -> Result<Vec<AlertRule>, PortError> {
        self.db.with(|c| {
            let mut st = c.prepare("SELECT id, kind, ticker, price_gbp, min_score, enabled, cooldown_hours, last_sent_ms FROM alert_rule ORDER BY id")?;
            let rows = st.query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, Option<String>>(3)?,
                    r.get::<_, Option<u32>>(4)?,
                    r.get::<_, bool>(5)?,
                    r.get::<_, u32>(6)?,
                    r.get::<_, Option<i64>>(7)?,
                ))
            })?;
            Ok(rows
                .filter_map(|r| r.ok())
                .filter_map(|(id, kind, ticker, price, score, enabled, cooldown, last)| {
                    let price = || price.as_deref().and_then(|p| Decimal::from_str(p).ok());
                    let condition = match kind.as_str() {
                        "price_above" => AlertCondition::PriceAbove { ticker: ticker?, price_gbp: price()? },
                        "price_below" => AlertCondition::PriceBelow { ticker: ticker?, price_gbp: price()? },
                        "rebalance" => AlertCondition::Rebalance,
                        "dip" => AlertCondition::Dip { min_score: score.unwrap_or(60) },
                        _ => return None,
                    };
                    Some(AlertRule { id: Some(id), condition, enabled, cooldown_hours: cooldown, last_sent: last.map(time) })
                })
                .collect())
        })
    }

    fn save(&self, r: &AlertRule) -> Result<i64, PortError> {
        let (ticker, price, score) = match &r.condition {
            AlertCondition::PriceAbove { ticker, price_gbp } | AlertCondition::PriceBelow { ticker, price_gbp } => (Some(ticker.trim().to_uppercase()), Some(price_gbp.to_string()), None),
            AlertCondition::Rebalance => (None, None, None),
            AlertCondition::Dip { min_score } => (None, None, Some(*min_score)),
        };
        let last = r.last_sent.map(ms);
        self.db.with(|c| match r.id {
            Some(id) => {
                c.execute(
                    "UPDATE alert_rule SET kind = ?2, ticker = ?3, price_gbp = ?4, min_score = ?5, enabled = ?6, cooldown_hours = ?7, last_sent_ms = ?8 WHERE id = ?1",
                    params![id, r.condition.id(), ticker, price, score, r.enabled, r.cooldown_hours, last],
                )?;
                Ok(id)
            }
            None => {
                c.execute(
                    "INSERT INTO alert_rule (kind, ticker, price_gbp, min_score, enabled, cooldown_hours, last_sent_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    params![r.condition.id(), ticker, price, score, r.enabled, r.cooldown_hours, last],
                )?;
                Ok(c.last_insert_rowid())
            }
        })
    }

    fn delete(&self, id: i64) -> Result<(), PortError> {
        self.db.with(|c| c.execute("DELETE FROM alert_rule WHERE id = ?1", [id]).map(|_| ()))
    }

    fn mark_sent(&self, ids: &[i64], at: SystemTime) -> Result<(), PortError> {
        self.db.with(|c| {
            for id in ids {
                c.execute("UPDATE alert_rule SET last_sent_ms = ?2 WHERE id = ?1", params![id, ms(at)])?;
            }
            Ok(())
        })
    }

    fn record(&self, e: &AlertEvent) -> Result<(), PortError> {
        self.db.with(|c| {
            c.execute("INSERT INTO alert_event (at_ms, subject, body, error) VALUES (?1, ?2, ?3, ?4)", params![ms(e.at), e.subject, e.body, e.error])?;
            // a few hundred is plenty
            c.execute("DELETE FROM alert_event WHERE id NOT IN (SELECT id FROM alert_event ORDER BY at_ms DESC LIMIT 500)", []).map(|_| ())
        })
    }

    fn recent(&self, limit: usize) -> Result<Vec<AlertEvent>, PortError> {
        self.db.with(|c| {
            let mut st = c.prepare("SELECT at_ms, subject, body, error FROM alert_event ORDER BY at_ms DESC, id DESC LIMIT ?1")?;
            st.query_map([limit as i64], |r| Ok(AlertEvent { at: time(r.get(0)?), subject: r.get(1)?, body: r.get(2)?, error: r.get(3)? }))?.collect()
        })
    }
}

#[cfg(test)]
mod tests {
    use rust_decimal::dec;

    use super::*;

    #[test]
    fn rules_and_events_round_trip() {
        let repo = SqliteAlertRepository::new(Database::in_memory().unwrap());
        let r = AlertRule { id: None, condition: AlertCondition::PriceBelow { ticker: "vusa".into(), price_gbp: dec!(85.5) }, enabled: true, cooldown_hours: 24, last_sent: None };
        let id = repo.save(&r).unwrap();
        repo.save(&AlertRule { id: None, condition: AlertCondition::Dip { min_score: 70 }, ..r.clone() }).unwrap();
        let at = UNIX_EPOCH + Duration::from_millis(1_800_000_000_000);
        repo.mark_sent(&[id], at).unwrap();
        let list = repo.list().unwrap();
        assert_eq!(list[0], AlertRule { id: Some(id), condition: AlertCondition::PriceBelow { ticker: "VUSA".into(), price_gbp: dec!(85.5) }, last_sent: Some(at), ..r });
        assert_eq!(list[1].condition, AlertCondition::Dip { min_score: 70 });
        repo.delete(id).unwrap();
        assert_eq!(repo.list().unwrap().len(), 1);

        repo.record(&AlertEvent { at, subject: "a".into(), body: "b".into(), error: None }).unwrap();
        repo.record(&AlertEvent { at: at + Duration::from_secs(1), subject: "c".into(), body: "d".into(), error: Some("refused".into()) }).unwrap();
        let recent = repo.recent(10).unwrap();
        assert_eq!((recent[0].subject.as_str(), recent[0].error.as_deref(), recent.len()), ("c", Some("refused"), 2));
    }
}
