//! Three pane layout, status line and overlays.

use crate::tui::app::{App, InputState, Tab};
use crate::tui::{styles, tabs};
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::text::{Line, Span, Text};
use ratatui::widgets::{Block, Clear, List, ListItem, ListState, Paragraph, Wrap};
use ratatui::Frame;

/// Draw the whole screen.
pub fn draw(frame: &mut Frame, app: &App) {
    let area = frame.area();
    frame.render_widget(Block::default().style(styles::base()), area);

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(3),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .split(area);
    let body = rows[0];
    let status = rows[1];
    let keys = rows[2];

    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Length(30),
            Constraint::Min(0),
            Constraint::Length(25),
        ])
        .split(body);

    draw_sidebar(frame, cols[0], app);
    tabs::draw(frame, cols[1], app);
    draw_detail(frame, cols[2], app);
    draw_status(frame, status, app);
    draw_keys(frame, keys, app);

    if app.help {
        draw_help(frame, area);
    }
    if app.detail {
        draw_record(frame, area, app);
    }
    if let Some(input) = &app.input {
        draw_input(frame, area, input);
    }
}

fn draw_sidebar(frame: &mut Frame, area: Rect, app: &App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(10), Constraint::Min(0)])
        .split(area);

    let items: Vec<ListItem> = Tab::ALL
        .iter()
        .enumerate()
        .map(|(index, tab)| {
            let marker = if *tab == app.tab { "▸" } else { " " };
            let style = if *tab == app.tab {
                styles::accent()
            } else {
                styles::muted()
            };
            ListItem::new(Line::from(Span::styled(
                format!("{marker} {} {}", index + 1, tab.label()),
                style,
            )))
        })
        .collect();
    let tab_list = List::new(items).block(
        Block::bordered()
            .title("Tabs")
            .border_style(styles::muted()),
    );
    frame.render_widget(tab_list, chunks[0]);

    let target_items: Vec<ListItem> = app
        .targets
        .iter()
        .map(|target| {
            let style = if Some(target.id) == app.target_id() {
                styles::accent()
            } else {
                styles::base()
            };
            ListItem::new(Line::from(Span::styled(
                format!("{} ({})", target.name, target.subdomains),
                style,
            )))
        })
        .collect();
    let mut state = ListState::default();
    if !app.targets.is_empty() {
        state.select(Some(app.target_index.min(app.targets.len() - 1)));
    }
    let targets = List::new(target_items)
        .block(
            Block::bordered()
                .title(format!("Targets — {}  ←/→", app.targets.len()))
                .border_style(styles::muted()),
        )
        .highlight_style(styles::selected())
        .highlight_symbol("› ");
    frame.render_stateful_widget(targets, chunks[1], &mut state);
}

fn draw_detail(frame: &mut Frame, area: Rect, app: &App) {
    let mut lines: Vec<Line> = Vec::new();
    match app.selected_row() {
        Some(row) => {
            for (index, header) in app.data.headers.iter().enumerate() {
                let value = row.cells.get(index).cloned().unwrap_or_default();
                lines.push(Line::from(vec![
                    Span::styled(format!("{header}: "), styles::muted()),
                    Span::styled(value, styles::base()),
                ]));
            }
            lines.push(Line::from(""));
            lines.push(Line::from(Span::styled(
                "v: full value  d: delete",
                styles::muted(),
            )));
        }
        None => lines.push(Line::from(Span::styled("no row selected", styles::muted()))),
    }
    let paragraph = Paragraph::new(Text::from(lines))
        .block(
            Block::bordered()
                .title("Detail")
                .border_style(styles::muted()),
        )
        .wrap(Wrap { trim: false });
    frame.render_widget(paragraph, area);
}

fn draw_status(frame: &mut Frame, area: Rect, app: &App) {
    let spinner = ["⠋", "⠙", "⠹", "⠸"];
    let indicator = if app.loading {
        spinner[app.spinner % spinner.len()]
    } else {
        "•"
    };
    let target = if app.targets.is_empty() {
        "no target".to_string()
    } else {
        app.target_name()
    };
    let filter = if app.filter.is_empty() {
        String::new()
    } else {
        format!("  filter: {}", app.filter)
    };
    let line = Line::from(vec![
        Span::styled(format!(" {indicator} "), styles::accent()),
        Span::styled(format!("{}  ", app.tab.label()), styles::title()),
        Span::styled(format!("target: {target}{filter}  "), styles::muted()),
        Span::styled(app.status.clone(), styles::base()),
    ]);
    frame.render_widget(Paragraph::new(line).style(styles::base()), area);
}

fn draw_keys(frame: &mut Frame, area: Rect, app: &App) {
    let mut spans: Vec<Span> = Vec::new();
    let open = if app.tab == Tab::Overview {
        "open target"
    } else {
        ""
    };
    let entries: [(&str, &str); 10] = [
        ("?", "help"),
        ("1-8", "tabs"),
        ("←/→", "target"),
        ("↵", open),
        ("j/k", "move"),
        ("a", "add"),
        ("d", "delete"),
        ("/", "filter"),
        ("v", "view"),
        ("q", "quit"),
    ];
    for (key, label) in entries {
        if label.is_empty() {
            continue;
        }
        spans.push(Span::styled(format!(" {key} "), styles::chip()));
        spans.push(Span::styled(format!(" {label} "), styles::muted()));
    }
    frame.render_widget(Paragraph::new(Line::from(spans)), area);
}

fn draw_help(frame: &mut Frame, area: Rect) {
    let popup = centered_rect(70, 70, area);
    frame.render_widget(Clear, popup);
    let entries = [
        ("1..8", "switch tab"),
        ("Tab / Shift+Tab", "next / previous tab"),
        ("j / k, ↓ / ↑", "move selection"),
        ("g / G", "first / last row"),
        ("← / → or [ / ]", "previous / next target"),
        ("Enter", "open the selected target (Overview tab)"),
        ("/", "filter the current tab"),
        ("Esc", "clear filter or close overlay"),
        ("a", "add a row on this tab"),
        ("d", "delete the selected row"),
        ("v", "show the full record"),
        ("r", "reload rows"),
        ("?", "toggle this help"),
        ("q / Ctrl+C", "quit and seal the vault"),
    ];
    let mut lines = Vec::new();
    for (key, description) in entries {
        lines.push(Line::from(vec![
            Span::styled(format!("{key:<16}"), styles::accent()),
            Span::styled(description, styles::base()),
        ]));
    }
    let paragraph = Paragraph::new(Text::from(lines))
        .block(
            Block::bordered()
                .title("Keys")
                .border_style(styles::accent()),
        )
        .style(styles::base())
        .wrap(Wrap { trim: false });
    frame.render_widget(paragraph, popup);
}

fn draw_record(frame: &mut Frame, area: Rect, app: &App) {
    let popup = centered_rect(80, 60, area);
    frame.render_widget(Clear, popup);
    let mut lines = Vec::new();
    if let Some(row) = app.selected_row() {
        for (index, header) in app.data.headers.iter().enumerate() {
            lines.push(Line::from(Span::styled(
                (*header).to_string(),
                styles::muted(),
            )));
            lines.push(Line::from(Span::styled(
                row.cells.get(index).cloned().unwrap_or_default(),
                styles::base(),
            )));
            lines.push(Line::from(""));
        }
    }
    let paragraph = Paragraph::new(Text::from(lines))
        .block(
            Block::bordered()
                .title("Record")
                .border_style(styles::accent()),
        )
        .style(styles::base())
        .wrap(Wrap { trim: false });
    frame.render_widget(paragraph, popup);
}

fn draw_input(frame: &mut Frame, area: Rect, input: &InputState) {
    let popup = centered_rect(60, 20, area);
    frame.render_widget(Clear, popup);
    let lines = vec![
        Line::from(Span::styled(input.prompt.clone(), styles::muted())),
        Line::from(vec![
            Span::styled("> ", styles::accent()),
            Span::styled(input.value.clone(), styles::base()),
        ]),
        Line::from(Span::styled(
            "Enter to apply, Esc to cancel",
            styles::muted(),
        )),
    ];
    let paragraph = Paragraph::new(Text::from(lines))
        .block(
            Block::bordered()
                .title("Input")
                .border_style(styles::accent()),
        )
        .style(styles::base())
        .wrap(Wrap { trim: false });
    frame.render_widget(paragraph, popup);
}

fn centered_rect(percent_x: u16, percent_y: u16, area: Rect) -> Rect {
    let vertical = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(area);
    let horizontal = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(vertical[1]);
    horizontal[1]
}
