//! Keyboard handling for the terminal UI.

use crate::tui::app::{App, InputKind, Tab};
use anyhow::Result;
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

/// Block until one key press arrives, then update the app.
pub fn wait(app: &mut App) -> Result<()> {
    app.poll();
    match event::read()? {
        Event::Key(key) if key.kind == KeyEventKind::Press => handle_key(app, key)?,
        _ => {}
    }
    Ok(())
}

fn add_kind(tab: Tab) -> Option<InputKind> {
    match tab {
        Tab::Subdomains => Some(InputKind::AddSubdomain),
        Tab::Endpoints => Some(InputKind::AddEndpoint),
        Tab::Notes => Some(InputKind::AddNote),
        Tab::Findings => Some(InputKind::AddFinding),
        Tab::Overview | Tab::Params | Tab::HttpRaw | Tab::Screenshots => None,
    }
}

fn handle_key(app: &mut App, key: KeyEvent) -> Result<()> {
    if app.input.is_some() {
        return handle_input(app, key);
    }
    if app.help {
        match key.code {
            KeyCode::Esc | KeyCode::Char('?') | KeyCode::Char('q') => app.help = false,
            _ => {}
        }
        return Ok(());
    }
    if app.detail {
        match key.code {
            KeyCode::Esc | KeyCode::Char('v') | KeyCode::Char('q') => app.detail = false,
            _ => {}
        }
        return Ok(());
    }

    match key.code {
        KeyCode::Char('q') => app.quit = true,
        KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => app.quit = true,
        KeyCode::Char('?') => app.help = true,
        KeyCode::Char('j') | KeyCode::Down => app.move_selection(1),
        KeyCode::Char('k') | KeyCode::Up => app.move_selection(-1),
        KeyCode::Char('g') => app.select_first(),
        KeyCode::Char('G') => app.select_last(),
        KeyCode::Tab => app.cycle_tab(true),
        KeyCode::BackTab => app.cycle_tab(false),
        KeyCode::Char(digit @ '1'..='8') => {
            let index = digit as usize - '1' as usize;
            app.set_tab(Tab::from_index(index));
        }
        KeyCode::Left | KeyCode::Char('[') => app.cycle_target(false),
        KeyCode::Right | KeyCode::Char(']') => app.cycle_target(true),
        KeyCode::Enter if app.tab == Tab::Overview => app.open_selected_target(),
        KeyCode::Char('r') => {
            app.reload_targets();
            app.reload();
            app.status = "reloading".to_string();
        }
        KeyCode::Char('/') => app.open_input(InputKind::Filter),
        KeyCode::Char('a') => match add_kind(app.tab) {
            Some(kind) => app.open_input(kind),
            None => app.status = "add is not available on this tab".to_string(),
        },
        KeyCode::Char('d') => {
            if let Err(error) = app.delete_selected() {
                app.status = format!("delete failed: {error:#}");
            }
        }
        KeyCode::Char('v') => app.detail = true,
        KeyCode::Esc if !app.filter.is_empty() => {
            app.filter.clear();
            app.reload();
        }
        KeyCode::Esc => {}
        _ => {}
    }
    Ok(())
}

fn handle_input(app: &mut App, key: KeyEvent) -> Result<()> {
    match key.code {
        KeyCode::Esc => app.input = None,
        KeyCode::Enter => {
            if let Err(error) = app.commit_input() {
                app.status = format!("input failed: {error:#}");
            }
        }
        KeyCode::Backspace => {
            if let Some(state) = app.input.as_mut() {
                state.value.pop();
            }
        }
        KeyCode::Char(ch) => {
            if let Some(state) = app.input.as_mut() {
                state.value.push(ch);
            }
        }
        _ => {}
    }
    Ok(())
}
