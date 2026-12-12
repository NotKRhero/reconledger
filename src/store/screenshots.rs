//! Screenshot queries.

use crate::model::Screenshot;
use crate::store::Store;
use anyhow::Result;
use rusqlite::{params, OptionalExtension};

fn map_screenshot(row: &rusqlite::Row<'_>) -> rusqlite::Result<Screenshot> {
    Ok(Screenshot {
        id: row.get(0)?,
        target_id: row.get(1)?,
        url: row.get(2)?,
        image_png: row.get(3)?,
        captured_at: row.get(4)?,
    })
}

impl Store {
    /// Store a PNG screenshot and return its row id.
    pub fn insert_screenshot(&self, target_id: i64, url: &str, image_png: &[u8]) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO screenshots (target_id, url, image_png) VALUES (?1, ?2, ?3)",
            params![target_id, url, image_png],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Fetch one screenshot by id.
    pub fn get_screenshot(&self, id: i64) -> Result<Option<Screenshot>> {
        let screenshot = self
            .conn
            .query_row(
                "SELECT id, target_id, url, image_png, captured_at
                 FROM screenshots WHERE id = ?1",
                params![id],
                map_screenshot,
            )
            .optional()?;
        Ok(screenshot)
    }

    /// List screenshots of a target, newest first.
    pub fn list_screenshots_by_target(&self, target_id: i64) -> Result<Vec<Screenshot>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, target_id, url, image_png, captured_at
             FROM screenshots WHERE target_id = ?1 ORDER BY id DESC",
        )?;
        let rows = stmt.query_map(params![target_id], map_screenshot)?;
        let mut screenshots = Vec::new();
        for row in rows {
            screenshots.push(row?);
        }
        Ok(screenshots)
    }

    /// Delete a screenshot. Returns the number of deleted rows.
    pub fn delete_screenshot(&self, id: i64) -> Result<usize> {
        let changed = self
            .conn
            .execute("DELETE FROM screenshots WHERE id = ?1", params![id])?;
        Ok(changed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stores_png_bytes() {
        let store = Store::open_in_memory().expect("store");
        let target = store.insert_target("acme", "", "").expect("target");
        let png = vec![0x89u8, 0x50, 0x4e, 0x47, 0x00, 0x01];
        let id = store
            .insert_screenshot(target, "https://acme.test/", &png)
            .expect("insert");
        let shot = store.get_screenshot(id).expect("get").expect("present");
        assert_eq!(shot.image_png, png);
        assert_eq!(
            store
                .list_screenshots_by_target(target)
                .expect("list")
                .len(),
            1
        );
        assert_eq!(store.delete_screenshot(id).expect("delete"), 1);
    }
}
