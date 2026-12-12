//! Findings tab.

use crate::tui::app::App;
use crate::tui::tabs::draw_table;
use ratatui::layout::Rect;
use ratatui::Frame;

/// Draw the findings tab.
pub fn draw(frame: &mut Frame, area: Rect, app: &App) {
    draw_table(frame, area, "Findings", &app.data, app.selected);
}
