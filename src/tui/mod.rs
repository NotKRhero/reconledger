//! Terminal user interface and its event loop.

pub mod app;
pub mod events;
pub mod layout;
pub mod styles;
pub mod tabs;

use anyhow::Result;
use app::App;
use ratatui::DefaultTerminal;
use std::path::Path;

/// Open the terminal UI for a decrypted database and restore the terminal on
/// exit, including on errors.
pub fn run(db_path: &Path) -> Result<()> {
    let mut terminal = ratatui::init();
    let mut app = App::new(db_path.to_path_buf());
    let outcome = event_loop(&mut terminal, &mut app);
    ratatui::restore();
    outcome
}

fn event_loop(terminal: &mut DefaultTerminal, app: &mut App) -> Result<()> {
    while !app.quit {
        app.poll();
        terminal.draw(|frame| layout::draw(frame, app))?;
        events::wait(app)?;
    }
    Ok(())
}
