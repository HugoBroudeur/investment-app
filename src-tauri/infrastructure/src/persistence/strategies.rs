//! My own strategies: `strategy` and its `strategy_target` rows.

use std::str::FromStr;

use invest_core::entities::{Link, Strategy, StrategyId, TargetWeight};
use invest_core::ports::{PortError, StrategyRepository};
use invest_core::value_objects::AssetClass;
use rust_decimal::Decimal;
use rusqlite::params;

use super::Database;

pub struct SqliteStrategyRepository {
    db: Database,
}

impl SqliteStrategyRepository {
    pub fn new(db: Database) -> Self {
        Self { db }
    }
}

fn links_text(links: &[Link]) -> String {
    links.iter().map(|l| format!("{}\t{}", l.label.replace(['\t', '\n'], " "), l.url.replace(['\t', '\n'], ""))).collect::<Vec<_>>().join("\n")
}

fn links_from(text: &str) -> Vec<Link> {
    text.lines().filter_map(|l| l.split_once('\t')).map(|(label, url)| Link { label: label.into(), url: url.into() }).collect()
}

impl StrategyRepository for SqliteStrategyRepository {
    fn list(&self) -> Result<Vec<Strategy>, PortError> {
        self.db.with(|c| {
            let mut st = c.prepare("SELECT id, name, author, description, links, band_pct FROM strategy ORDER BY name COLLATE NOCASE, id")?;
            let rows: Vec<(i64, String, String, String, String, String)> =
                st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)))?.collect::<Result<_, _>>()?;
            let mut targets = c.prepare("SELECT asset_class, weight_pct FROM strategy_target WHERE strategy_id = ?1 ORDER BY position")?;
            let mut out = Vec::new();
            for (id, name, author, description, links, band) in rows {
                let t = targets
                    .query_map([id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
                    .filter_map(|r| r.ok())
                    .filter_map(|(c, w)| Some(TargetWeight { asset_class: AssetClass::from_id(&c)?, weight_pct: Decimal::from_str(&w).ok()? }))
                    .collect();
                out.push(Strategy {
                    id: Some(StrategyId::own(id)),
                    name,
                    author,
                    description,
                    links: links_from(&links),
                    targets: t,
                    band_pct: Decimal::from_str(&band).unwrap_or(Decimal::from(5)),
                });
            }
            Ok(out)
        })
    }

    fn save(&self, s: &Strategy) -> Result<StrategyId, PortError> {
        let existing = match &s.id {
            None => None,
            Some(id) => Some(id.own_number().ok_or_else(|| PortError::Storage(format!("{} is not one of my strategies", id.0)))?),
        };
        self.db.with(|c| {
            let tx = c.transaction()?;
            let id = match existing {
                Some(id) => {
                    let n = tx.execute(
                        "UPDATE strategy SET name = ?2, author = ?3, description = ?4, links = ?5, band_pct = ?6 WHERE id = ?1",
                        params![id, s.name, s.author, s.description, links_text(&s.links), s.band_pct.to_string()],
                    )?;
                    if n == 0 {
                        return Err(rusqlite::Error::QueryReturnedNoRows);
                    }
                    tx.execute("DELETE FROM strategy_target WHERE strategy_id = ?1", [id])?;
                    id
                }
                None => {
                    tx.execute(
                        "INSERT INTO strategy (name, author, description, links, band_pct) VALUES (?1, ?2, ?3, ?4, ?5)",
                        params![s.name, s.author, s.description, links_text(&s.links), s.band_pct.to_string()],
                    )?;
                    tx.last_insert_rowid()
                }
            };
            for (i, t) in s.targets.iter().enumerate() {
                tx.execute(
                    "INSERT INTO strategy_target (strategy_id, position, asset_class, weight_pct) VALUES (?1, ?2, ?3, ?4)",
                    params![id, i as i64, t.asset_class.id(), t.weight_pct.to_string()],
                )?;
            }
            tx.commit()?;
            Ok(StrategyId::own(id))
        })
    }

    fn delete(&self, id: &StrategyId) -> Result<(), PortError> {
        let Some(n) = id.own_number() else { return Err(PortError::Storage(format!("{} is not one of my strategies", id.0))) };
        self.db.with(|c| c.execute("DELETE FROM strategy WHERE id = ?1", [n]).map(|_| ()))
    }
}

#[cfg(test)]
mod tests {
    use rust_decimal::dec;

    use super::*;

    #[test]
    fn round_trip_update_delete() {
        let repo = SqliteStrategyRepository::new(Database::in_memory().unwrap());
        let mut s = Strategy {
            id: None,
            name: "Mine".into(),
            author: "me".into(),
            description: "gold-heavy".into(),
            links: vec![Link { label: "notes".into(), url: "https://example.org/a".into() }],
            targets: vec![TargetWeight { asset_class: AssetClass::Gold, weight_pct: dec!(33.33) }, TargetWeight { asset_class: AssetClass::GlobalEquity, weight_pct: dec!(66.67) }],
            band_pct: dec!(4),
        };
        let id = repo.save(&s).unwrap();
        s.id = Some(id.clone());
        assert_eq!(repo.list().unwrap(), vec![s.clone()]);
        s.targets.pop();
        s.targets[0].weight_pct = dec!(100);
        assert_eq!(repo.save(&s).unwrap(), id);
        assert_eq!(repo.list().unwrap()[0].targets.len(), 1);
        repo.delete(&id).unwrap();
        assert!(repo.list().unwrap().is_empty());
        assert!(repo.save(&Strategy { id: Some(StrategyId::library("ivy")), ..s }).is_err());
    }
}
