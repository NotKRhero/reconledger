//! Raw HTTP capture tab.

use crate::tui::app::App;
use crate::tui::tabs::draw_table;
use ratatui::layout::Rect;
use ratatui::Frame;

/// Draw the raw HTTP tab.
pub fn draw(frame: &mut Frame, area: Rect, app: &App) {
    draw_table(frame, area, "HTTP raw", &app.data, app.selected);
}
