//! Binary entry point for `rl-tui`, the full screen terminal interface.
//!
//! It is the same program as `rl tui`, but it starts the terminal interface
//! straight away, so a double click on the file goes right to the panes.

use anyhow::Result;
use reconledger::cli;
use reconledger::vault;

fn main() -> Result<()> {
    // A double click gives a plain console window. Open a real terminal first.
    #[cfg(windows)]
    if reconledger::launcher::open_terminal_window() {
        return Ok(());
    }

    let path = cli::resolve_vault(None)?;
    cli::ensure_vault(&path)?;
    let passphrase = cli::prompt_passphrase(false)?;
    let mut opened = vault::open(&path, &passphrase)?;
    let outcome = cli::tui::run(&opened.db_path);
    opened.seal()?;
    outcome
}
