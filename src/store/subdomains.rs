//! Subdomain queries.

use crate::model::Subdomain;
use crate::store::{Store, Upsert};
use anyhow::Result;
use rusqlite::{params, OptionalExtension};

fn map_subdomain(row: &rusqlite::Row<'_>) -> rusqlite::Result<Subdomain> {
    Ok(Subdomain {
        id: row.get(0)?,
        target_id: row.get(1)?,
        host: row.get(2)?,
        source: row.get(3)?,
        alive: row.get::<_, i64>(4)? != 0,
        tech: row.get(5)?,
        first_seen: row.get(6)?,
    })
}

impl Store {
    /// Insert or update a subdomain. Returns whether the row was new.
    pub fn upsert_subdomain(
        &self,
        target_id: i64,
        host: &str,
        source: &str,
        alive: bool,
        tech: &[String],
    ) -> Result<Upsert> {
        let existing: Option<(i64, String, bool)> = self
            .conn
            .query_row(
                "SELECT id, tech, alive FROM subdomains WHERE target_id = ?1 AND host = ?2",
                params![target_id, host],
                |row| {
                    Ok((
                        row.get::<_, i64>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, i64>(2)? != 0,
                    ))
                },
            )
            .optional()?;
        let alive = alive as i64;
        match existing {
            Some((id, existing_tech, was_alive)) => {
                let merged = merge_tech(&existing_tech, tech);
                self.conn.execute(
                    "UPDATE subdomains
                     SET alive = ?1, tech = ?2,
                         source = CASE WHEN ?3 = '' THEN source ELSE ?3 END
                     WHERE id = ?4",
                    params![(alive != 0 || was_alive) as i64, merged, source, id],
                )?;
                Ok(Upsert::Updated)
            }
            None => {
                let tech_json = serde_json::to_string(tech)?;
                self.conn.execute(
                    "INSERT INTO subdomains (target_id, host, source, alive, tech)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![target_id, host, source, alive, tech_json],
                )?;
                Ok(Upsert::Inserted)
            }
        }
    }

    /// Look up a subdomain id by target and host.
    pub fn find_subdomain(&self, target_id: i64, host: &str) -> Result<Option<i64>> {
        let id = self
            .conn
            .query_row(
                "SELECT id FROM subdomains WHERE target_id = ?1 AND host = ?2",
                params![target_id, host],
                |row| row.get::<_, i64>(0),
            )
            .optional()?;
        Ok(id)
    }

    /// Fetch one subdomain by id.
    pub fn get_subdomain(&self, id: i64) -> Result<Option<Subdomain>> {
        let subdomain = self
            .conn
            .query_row(
                "SELECT id, target_id, host, source, alive, tech, first_seen
                 FROM subdomains WHERE id = ?1",
                params![id],
                map_subdomain,
            )
            .optional()?;
        Ok(subdomain)
    }

    /// List every subdomain of a target.
    pub fn list_subdomains(&self, target_id: i64) -> Result<Vec<Subdomain>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, target_id, host, source, alive, tech, first_seen
             FROM subdomains WHERE target_id = ?1 ORDER BY host",
        )?;
        let rows = stmt.query_map(params![target_id], map_subdomain)?;
        let mut subdomains = Vec::new();
        for row in rows {
            subdomains.push(row?);
        }
        Ok(subdomains)
    }

    /// Delete a subdomain. Returns the number of deleted rows.
    pub fn delete_subdomain(&self, id: i64) -> Result<usize> {
        let changed = self
            .conn
            .execute("DELETE FROM subdomains WHERE id = ?1", params![id])?;
        Ok(changed)
    }
}

fn merge_tech(existing: &str, incoming: &[String]) -> String {
    let mut list: Vec<String> = serde_json::from_str(existing).unwrap_or_default();
    for tech in incoming {
        if !list.iter().any(|known| known == tech) {
            list.push(tech.clone());
        }
    }
    serde_json::to_string(&list).unwrap_or_else(|_| "[]".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upsert_adds_then_updates() {
        let store = Store::open_in_memory().expect("store");
        let target = store.insert_target("acme", "", "").expect("target");
        let tech = vec!["nginx".to_string()];
        assert_eq!(
            store
                .upsert_subdomain(target, "www.acme.test", "subfinder", false, &tech)
                .expect("insert"),
            Upsert::Inserted
        );
        assert_eq!(
            store
                .upsert_subdomain(
                    target,
                    "www.acme.test",
                    "httpx",
                    true,
                    &["react".to_string()]
                )
                .expect("update"),
            Upsert::Updated
        );
        let rows = store.list_subdomains(target).expect("list");
        assert_eq!(rows.len(), 1);
        assert!(rows[0].alive);
        assert!(rows[0].tech.contains("nginx"));
        assert!(rows[0].tech.contains("react"));
        assert_eq!(rows[0].source, "httpx");
    }

    #[test]
    fn finds_and_deletes() {
        let store = Store::open_in_memory().expect("store");
        let target = store.insert_target("acme", "", "").expect("target");
        store
            .upsert_subdomain(target, "api.acme.test", "test", false, &[])
            .expect("insert");
        let id = store
            .find_subdomain(target, "api.acme.test")
            .expect("find")
            .expect("present");
        assert!(store.get_subdomain(id).expect("get").is_some());
        assert_eq!(store.delete_subdomain(id).expect("delete"), 1);
        assert!(store
            .find_subdomain(target, "api.acme.test")
            .expect("find")
            .is_none());
    }
}
