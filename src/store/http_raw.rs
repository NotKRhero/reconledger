//! Raw HTTP capture queries.

use crate::model::HttpRaw;
use crate::store::Store;
use anyhow::Result;
use rusqlite::{params, OptionalExtension};

fn map_http_raw(row: &rusqlite::Row<'_>) -> rusqlite::Result<HttpRaw> {
    Ok(HttpRaw {
        id: row.get(0)?,
        target_id: row.get(1)?,
        endpoint_id: row.get(2)?,
        request: row.get(3)?,
        response: row.get(4)?,
        captured_at: row.get(5)?,
    })
}

impl Store {
    /// Store a raw request/response pair and return its row id.
    pub fn insert_http_raw(
        &self,
        target_id: i64,
        endpoint_id: Option<i64>,
        request: &[u8],
        response: &[u8],
    ) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO http_raw (target_id, endpoint_id, request, response)
             VALUES (?1, ?2, ?3, ?4)",
            params![target_id, endpoint_id, request, response],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Fetch one raw capture by id.
    pub fn get_http_raw(&self, id: i64) -> Result<Option<HttpRaw>> {
        let raw = self
            .conn
            .query_row(
                "SELECT id, target_id, endpoint_id, request, response, captured_at
                 FROM http_raw WHERE id = ?1",
                params![id],
                map_http_raw,
            )
            .optional()?;
        Ok(raw)
    }

    /// List raw captures of a target, newest first.
    pub fn list_http_raw_by_target(&self, target_id: i64) -> Result<Vec<HttpRaw>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, target_id, endpoint_id, request, response, captured_at
             FROM http_raw WHERE target_id = ?1 ORDER BY id DESC",
        )?;
        let rows = stmt.query_map(params![target_id], map_http_raw)?;
        let mut captures = Vec::new();
        for row in rows {
            captures.push(row?);
        }
        Ok(captures)
    }

    /// Delete a raw capture. Returns the number of deleted rows.
    pub fn delete_http_raw(&self, id: i64) -> Result<usize> {
        let changed = self
            .conn
            .execute("DELETE FROM http_raw WHERE id = ?1", params![id])?;
        Ok(changed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stores_binary_payloads() {
        let store = Store::open_in_memory().expect("store");
        let target = store.insert_target("acme", "", "").expect("target");
        let id = store
            .insert_http_raw(
                target,
                None,
                b"GET / HTTP/1.1\r\n\r\n",
                &[0u8, 159, 146, 150],
            )
            .expect("insert");
        let raw = store.get_http_raw(id).expect("get").expect("present");
        assert_eq!(raw.request, b"GET / HTTP/1.1\r\n\r\n");
        assert_eq!(raw.response.len(), 4);
        assert_eq!(
            store.list_http_raw_by_target(target).expect("list").len(),
            1
        );
        assert_eq!(store.delete_http_raw(id).expect("delete"), 1);
        assert!(store.get_http_raw(id).expect("get").is_none());
    }
}
