//! Colour palette and reusable styles for the terminal UI.

use ratatui::style::{Color, Modifier, Style};

/// Window background.
pub const BG: Color = Color::Rgb(0x0d, 0x11, 0x17);
/// Default text.
pub const TEXT: Color = Color::Rgb(0xc9, 0xd1, 0xd9);
/// Primary accent.
pub const ACCENT: Color = Color::Rgb(0x00, 0xff, 0x9f);
/// Warning accent.
pub const WARN: Color = Color::Rgb(0xff, 0x95, 0x00);
/// Danger accent.
pub const DANGER: Color = Color::Rgb(0xff, 0x00, 0x40);
/// Muted text.
pub const MUTED: Color = Color::Rgb(0x6e, 0x76, 0x81);

/// Base style applied to every widget.
pub fn base() -> Style {
    Style::default().bg(BG).fg(TEXT)
}

/// Accent style for highlights and markers.
pub fn accent() -> Style {
    Style::default().fg(ACCENT)
}

/// Bold accent style for titles.
pub fn title() -> Style {
    Style::default().fg(ACCENT).add_modifier(Modifier::BOLD)
}

/// Muted style for secondary information.
pub fn muted() -> Style {
    Style::default().fg(MUTED)
}

/// Selection style for list and table rows.
pub fn selected() -> Style {
    Style::default().bg(ACCENT).fg(Color::Black)
}

/// Danger style for destructive actions.
pub fn danger() -> Style {
    Style::default().fg(DANGER)
}

/// Key chip of the bottom control bar.
pub fn chip() -> Style {
    Style::default().fg(BG).bg(ACCENT)
}

/// Warning style.
pub fn warn() -> Style {
    Style::default().fg(WARN)
}
