//! Parameters tab.

use crate::tui::app::App;
use crate::tui::tabs::draw_table;
use ratatui::layout::Rect;
use ratatui::Frame;

/// Draw the parameters tab.
pub fn draw(frame: &mut Frame, area: Rect, app: &App) {
    draw_table(frame, area, "Params", &app.data, app.selected);
}
