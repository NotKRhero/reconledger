//! Endpoint queries.

use crate::model::Endpoint;
use crate::store::{Store, Upsert};
use anyhow::Result;
use rusqlite::{params, OptionalExtension};

fn map_endpoint(row: &rusqlite::Row<'_>) -> rusqlite::Result<Endpoint> {
    Ok(Endpoint {
        id: row.get(0)?,
        target_id: row.get(1)?,
        subdomain_id: row.get(2)?,
        url: row.get(3)?,
        method: row.get(4)?,
        status: row.get(5)?,
        content_length: row.get(6)?,
        first_seen: row.get(7)?,
    })
}

impl Store {
    /// Insert or update an endpoint. Returns whether the row was new.
    pub fn upsert_endpoint(
        &self,
        target_id: i64,
        subdomain_id: Option<i64>,
        url: &str,
        method: &str,
        status: Option<i64>,
        content_length: Option<i64>,
    ) -> Result<Upsert> {
        let existing: Option<i64> = self
            .conn
            .query_row(
                "SELECT id FROM endpoints WHERE target_id = ?1 AND url = ?2 AND method = ?3",
                params![target_id, url, method],
                |row| row.get::<_, i64>(0),
            )
            .optional()?;
        match existing {
            Some(id) => {
                self.conn.execute(
                    "UPDATE endpoints
                     SET status = COALESCE(?1, status),
                         content_length = COALESCE(?2, content_length),
                         subdomain_id = COALESCE(?3, subdomain_id)
                     WHERE id = ?4",
                    params![status, content_length, subdomain_id, id],
                )?;
                Ok(Upsert::Updated)
            }
            None => {
                self.conn.execute(
                    "INSERT INTO endpoints (target_id, subdomain_id, url, method, status, content_length)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![target_id, subdomain_id, url, method, status, content_length],
                )?;
                Ok(Upsert::Inserted)
            }
        }
    }

    /// Fetch one endpoint by id.
    pub fn get_endpoint(&self, id: i64) -> Result<Option<Endpoint>> {
        let endpoint = self
            .conn
            .query_row(
                "SELECT id, target_id, subdomain_id, url, method, status, content_length, first_seen
                 FROM endpoints WHERE id = ?1",
                params![id],
                map_endpoint,
            )
            .optional()?;
        Ok(endpoint)
    }

    /// List every endpoint of a target.
    pub fn list_endpoints(&self, target_id: i64) -> Result<Vec<Endpoint>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, target_id, subdomain_id, url, method, status, content_length, first_seen
             FROM endpoints WHERE target_id = ?1 ORDER BY url, method",
        )?;
        let rows = stmt.query_map(params![target_id], map_endpoint)?;
        let mut endpoints = Vec::new();
        for row in rows {
            endpoints.push(row?);
        }
        Ok(endpoints)
    }

    /// Delete an endpoint. Returns the number of deleted rows.
    pub fn delete_endpoint(&self, id: i64) -> Result<usize> {
        let changed = self
            .conn
            .execute("DELETE FROM endpoints WHERE id = ?1", params![id])?;
        Ok(changed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upsert_keeps_status_and_length() {
        let store = Store::open_in_memory().expect("store");
        let target = store.insert_target("acme", "", "").expect("target");
        assert_eq!(
            store
                .upsert_endpoint(
                    target,
                    None,
                    "https://acme.test/",
                    "GET",
                    Some(200),
                    Some(42)
                )
                .expect("insert"),
            Upsert::Inserted
        );
        assert_eq!(
            store
                .upsert_endpoint(target, None, "https://acme.test/", "GET", None, None)
                .expect("update"),
            Upsert::Updated
        );
        let rows = store.list_endpoints(target).expect("list");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].status, Some(200));
        assert_eq!(rows[0].content_length, Some(42));
    }

    #[test]
    fn delete_removes_endpoint() {
        let store = Store::open_in_memory().expect("store");
        let target = store.insert_target("acme", "", "").expect("target");
        store
            .upsert_endpoint(target, None, "https://acme.test/a", "GET", None, None)
            .expect("insert");
        let rows = store.list_endpoints(target).expect("list");
        assert_eq!(store.delete_endpoint(rows[0].id).expect("delete"), 1);
        assert!(store.list_endpoints(target).expect("list").is_empty());
    }
}
