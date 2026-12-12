//! Parameter queries.

use crate::model::{Param, ParamView};
use crate::store::{Store, Upsert};
use anyhow::Result;
use rusqlite::{params, OptionalExtension};

fn map_param(row: &rusqlite::Row<'_>) -> rusqlite::Result<Param> {
    Ok(Param {
        id: row.get(0)?,
        endpoint_id: row.get(1)?,
        name: row.get(2)?,
        kind: row.get(3)?,
        sample: row.get(4)?,
    })
}

impl Store {
    /// Insert or update a parameter. Returns whether the row was new.
    pub fn upsert_param(
        &self,
        endpoint_id: i64,
        name: &str,
        kind: &str,
        sample: &str,
    ) -> Result<Upsert> {
        let existing: Option<i64> = self
            .conn
            .query_row(
                "SELECT id FROM params WHERE endpoint_id = ?1 AND name = ?2 AND kind = ?3",
                params![endpoint_id, name, kind],
                |row| row.get::<_, i64>(0),
            )
            .optional()?;
        match existing {
            Some(id) => {
                if !sample.is_empty() {
                    self.conn.execute(
                        "UPDATE params SET sample = ?1 WHERE id = ?2",
                        params![sample, id],
                    )?;
                }
                Ok(Upsert::Updated)
            }
            None => {
                self.conn.execute(
                    "INSERT INTO params (endpoint_id, name, kind, sample) VALUES (?1, ?2, ?3, ?4)",
                    params![endpoint_id, name, kind, sample],
                )?;
                Ok(Upsert::Inserted)
            }
        }
    }

    /// List the parameters of one endpoint.
    pub fn list_params_by_endpoint(&self, endpoint_id: i64) -> Result<Vec<Param>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, endpoint_id, name, kind, sample FROM params
             WHERE endpoint_id = ?1 ORDER BY name",
        )?;
        let rows = stmt.query_map(params![endpoint_id], map_param)?;
        let mut params_out = Vec::new();
        for row in rows {
            params_out.push(row?);
        }
        Ok(params_out)
    }

    /// List the parameters of every endpoint of a target, joined with URLs.
    pub fn list_params_by_target(&self, target_id: i64) -> Result<Vec<ParamView>> {
        let mut stmt = self.conn.prepare(
            "SELECT p.id, e.url, p.name, p.kind, p.sample
             FROM params p
             JOIN endpoints e ON e.id = p.endpoint_id
             WHERE e.target_id = ?1
             ORDER BY e.url, p.name",
        )?;
        let rows = stmt.query_map(params![target_id], |row| {
            Ok(ParamView {
                id: row.get(0)?,
                endpoint_url: row.get(1)?,
                name: row.get(2)?,
                kind: row.get(3)?,
                sample: row.get(4)?,
            })
        })?;
        let mut views = Vec::new();
        for row in rows {
            views.push(row?);
        }
        Ok(views)
    }

    /// Delete a parameter. Returns the number of deleted rows.
    pub fn delete_param(&self, id: i64) -> Result<usize> {
        let changed = self
            .conn
            .execute("DELETE FROM params WHERE id = ?1", params![id])?;
        Ok(changed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upsert_and_join() {
        let store = Store::open_in_memory().expect("store");
        let target = store.insert_target("acme", "", "").expect("target");
        store
            .upsert_endpoint(
                target,
                None,
                "https://acme.test/search?q=1",
                "GET",
                Some(200),
                Some(10),
            )
            .expect("endpoint");
        let endpoint = store.list_endpoints(target).expect("list")[0].id;
        assert_eq!(
            store
                .upsert_param(endpoint, "q", "query", "1")
                .expect("insert"),
            Upsert::Inserted
        );
        assert_eq!(
            store
                .upsert_param(endpoint, "q", "query", "2")
                .expect("update"),
            Upsert::Updated
        );
        let views = store.list_params_by_target(target).expect("views");
        assert_eq!(views.len(), 1);
        assert_eq!(views[0].sample, "2");
        assert_eq!(views[0].endpoint_url, "https://acme.test/search?q=1");
    }

    #[test]
    fn delete_param() {
        let store = Store::open_in_memory().expect("store");
        let target = store.insert_target("acme", "", "").expect("target");
        store
            .upsert_endpoint(target, None, "https://acme.test/", "GET", None, None)
            .expect("endpoint");
        let endpoint = store.list_endpoints(target).expect("list")[0].id;
        store
            .upsert_param(endpoint, "id", "query", "7")
            .expect("insert");
        let params = store.list_params_by_endpoint(endpoint).expect("list");
        assert_eq!(store.delete_param(params[0].id).expect("delete"), 1);
        assert!(store
            .list_params_by_endpoint(endpoint)
            .expect("list")
            .is_empty());
    }
}
