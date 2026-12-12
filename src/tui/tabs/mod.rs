//! One renderer per tab, plus the shared table widget.

pub mod endpoints;
pub mod findings;
pub mod http_raw;
pub mod notes;
pub mod overview;
pub mod params;
pub mod screenshots;
pub mod subdomains;

use crate::tui::app::{App, Tab, TabData};
use crate::tui::styles;
use ratatui::layout::{Constraint, Rect};
use ratatui::widgets::{Block, Row, Table, TableState};
use ratatui::Frame;

/// Draw the active tab.
pub fn draw(frame: &mut Frame, area: Rect, app: &App) {
    match app.tab {
        Tab::Overview => overview::draw(frame, area, app),
        Tab::Subdomains => subdomains::draw(frame, area, app),
        Tab::Endpoints => endpoints::draw(frame, area, app),
        Tab::Params => params::draw(frame, area, app),
        Tab::Notes => notes::draw(frame, area, app),
        Tab::HttpRaw => http_raw::draw(frame, area, app),
        Tab::Screenshots => screenshots::draw(frame, area, app),
        Tab::Findings => findings::draw(frame, area, app),
    }
}

/// Draw a bordered, stateful table for one tab.
pub fn draw_table(frame: &mut Frame, area: Rect, title: &str, data: &TabData, selected: usize) {
    let header = Row::new(data.headers.clone()).style(styles::title());
    let rows: Vec<Row> = data
        .rows
        .iter()
        .map(|row| Row::new(row.cells.clone()))
        .collect();
    let mut widths = vec![Constraint::Length(26)];
    for _ in 1..data.headers.len() {
        widths.push(Constraint::Min(12));
    }
    let table = Table::new(rows, widths)
        .header(header)
        .block(
            Block::bordered()
                .title(title.to_string())
                .border_style(styles::muted()),
        )
        .column_spacing(1)
        .highlight_style(styles::selected());
    let mut state = TableState::default();
    if !data.rows.is_empty() {
        state.select(Some(selected.min(data.rows.len() - 1)));
    }
    frame.render_stateful_widget(table, area, &mut state);
}
