//! `rl tui`.

use anyhow::Result;
use std::path::Path;

/// Run the terminal user interface against a decrypted database file.
pub fn run(db_path: &Path) -> Result<()> {
    crate::tui::run(db_path)
}
