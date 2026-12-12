//! Note queries.

use crate::model::Note;
use crate::store::Store;
use anyhow::Result;
use rusqlite::{params, OptionalExtension};

fn map_note(row: &rusqlite::Row<'_>) -> rusqlite::Result<Note> {
    Ok(Note {
        id: row.get(0)?,
        target_id: row.get(1)?,
        title: row.get(2)?,
        body_md: row.get(3)?,
        created_at: row.get(4)?,
        updated_at: row.get(5)?,
    })
}

impl Store {
    /// Insert a note and return its row id.
    pub fn insert_note(&self, target_id: i64, title: &str, body_md: &str) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO notes (target_id, title, body_md) VALUES (?1, ?2, ?3)",
            params![target_id, title, body_md],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Update a note's title and body. Returns the number of changed rows.
    pub fn update_note(&self, id: i64, title: &str, body_md: &str) -> Result<usize> {
        let changed = self.conn.execute(
            "UPDATE notes SET title = ?1, body_md = ?2, updated_at = datetime('now') WHERE id = ?3",
            params![title, body_md, id],
        )?;
        Ok(changed)
    }

    /// Fetch one note by id.
    pub fn get_note(&self, id: i64) -> Result<Option<Note>> {
        let note = self
            .conn
            .query_row(
                "SELECT id, target_id, title, body_md, created_at, updated_at
                 FROM notes WHERE id = ?1",
                params![id],
                map_note,
            )
            .optional()?;
        Ok(note)
    }

    /// List every note of a target, newest first.
    pub fn list_notes_by_target(&self, target_id: i64) -> Result<Vec<Note>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, target_id, title, body_md, created_at, updated_at
             FROM notes WHERE target_id = ?1 ORDER BY id DESC",
        )?;
        let rows = stmt.query_map(params![target_id], map_note)?;
        let mut notes = Vec::new();
        for row in rows {
            notes.push(row?);
        }
        Ok(notes)
    }

    /// Delete a note. Returns the number of deleted rows.
    pub fn delete_note(&self, id: i64) -> Result<usize> {
        let changed = self
            .conn
            .execute("DELETE FROM notes WHERE id = ?1", params![id])?;
        Ok(changed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insert_update_and_delete() {
        let store = Store::open_in_memory().expect("store");
        let target = store.insert_target("acme", "", "").expect("target");
        let id = store
            .insert_note(target, "login flow", "# login\n\nid=1")
            .expect("insert");
        let note = store.get_note(id).expect("get").expect("present");
        assert_eq!(note.title, "login flow");
        assert_eq!(
            store
                .update_note(id, "login flow v2", "body")
                .expect("update"),
            1
        );
        let note = store.get_note(id).expect("get").expect("present");
        assert_eq!(note.title, "login flow v2");
        assert_eq!(store.list_notes_by_target(target).expect("list").len(), 1);
        assert_eq!(store.delete_note(id).expect("delete"), 1);
        assert!(store.list_notes_by_target(target).expect("list").is_empty());
    }
}
