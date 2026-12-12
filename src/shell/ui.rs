//! Colour output for the interactive console.
//!
//! Every write goes through `crossterm` commands instead of raw escape codes,
//! so the colours also show up in a plain Windows console and not only in
//! Windows Terminal.

use crossterm::execute;
use crossterm::style::{Attribute, Color, Print, ResetColor, SetAttribute, SetForegroundColor};
use std::io::{self, Write};

/// Main accent, a mint green.
pub const ACCENT: Color = Color::Rgb {
    r: 0,
    g: 255,
    b: 159,
};
/// Second accent, a light blue.
pub const CYAN: Color = Color::Rgb {
    r: 86,
    g: 207,
    b: 255,
};
/// Normal text.
pub const TEXT: Color = Color::Rgb {
    r: 201,
    g: 209,
    b: 217,
};
/// Secondary text.
pub const DIM: Color = Color::Rgb {
    r: 120,
    g: 130,
    b: 145,
};
/// A warning.
pub const WARN: Color = Color::Rgb {
    r: 255,
    g: 176,
    b: 64,
};
/// An error.
pub const ERR: Color = Color::Rgb {
    r: 255,
    g: 85,
    b: 120,
};
/// A high severity row.
pub const HIGH: Color = Color::Rgb {
    r: 255,
    g: 92,
    b: 92,
};
/// A medium severity row.
pub const MEDIUM: Color = Color::Rgb {
    r: 255,
    g: 176,
    b: 64,
};
/// A low severity row.
pub const LOW: Color = Color::Rgb {
    r: 110,
    g: 210,
    b: 140,
};

/// Write coloured pieces without a line break.
pub fn part(parts: &[(&str, Color)]) {
    let mut out = io::stdout();
    for (text, color) in parts {
        let _ = execute!(out, SetForegroundColor(*color), Print(*text), ResetColor);
    }
    let _ = out.flush();
}

/// Write coloured pieces and end the line.
pub fn line(parts: &[(&str, Color)]) {
    part(parts);
    let _ = execute!(io::stdout(), Print("\n"));
}

/// A plain line.
pub fn say(text: &str) {
    line(&[(text, TEXT)]);
}

/// A line with the mint marker, used for a result.
pub fn ok(text: &str) {
    line(&[("[+] ", ACCENT), (text, TEXT)]);
}

/// A line with a dim marker, used for a hint.
pub fn note(text: &str) {
    line(&[("[*] ", DIM), (text, DIM)]);
}

/// A line with the warning marker.
pub fn warn(text: &str) {
    line(&[("[!] ", WARN), (text, WARN)]);
}

/// A line with the error marker.
pub fn fail(text: &str) {
    line(&[("[x] ", ERR), (text, ERR)]);
}

/// A line for work in progress.
pub fn step(text: &str) {
    line(&[("[>] ", CYAN), (text, CYAN)]);
}

/// A bold, coloured title.
pub fn title(text: &str) {
    let mut out = io::stdout();
    let _ = execute!(
        out,
        SetForegroundColor(CYAN),
        SetAttribute(Attribute::Bold),
        Print(text),
        SetAttribute(Attribute::Reset),
        ResetColor,
        Print("\n")
    );
    let _ = out.flush();
}

/// Print an aligned table with a coloured header.
pub fn table(headers: &[&str], rows: &[Vec<String>]) {
    let mut widths: Vec<usize> = headers.iter().map(|head| width(head)).collect();
    for row in rows {
        for (index, cell) in row.iter().enumerate() {
            if index < widths.len() {
                widths[index] = widths[index].max(width(cell).min(64));
            }
        }
    }
    let mut header = String::new();
    for (index, head) in headers.iter().enumerate() {
        header.push_str(&fit(head, widths[index]));
        header.push_str("  ");
    }
    title(header.trim_end());
    for row in rows {
        let mut line_text = String::new();
        for (index, cell) in row.iter().enumerate() {
            let width = widths.get(index).copied().unwrap_or(0);
            line_text.push_str(&fit(cell, width));
            line_text.push_str("  ");
        }
        say(line_text.trim_end());
    }
}

/// Colour for a severity label.
pub fn severity_color(severity: &str) -> Color {
    match severity.to_lowercase().as_str() {
        "critical" | "high" => HIGH,
        "medium" => MEDIUM,
        "low" | "info" => LOW,
        _ => TEXT,
    }
}

fn width(text: &str) -> usize {
    text.chars().count()
}

fn fit(text: &str, width: usize) -> String {
    let mut text = text.replace(['\n', '\r'], " ");
    if text.chars().count() > width {
        text = text
            .chars()
            .take(width.saturating_sub(2))
            .collect::<String>()
            + "..";
    }
    let padding = width.saturating_sub(text.chars().count());
    format!("{text}{}", " ".repeat(padding))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_pads_and_clips() {
        assert_eq!(fit("ab", 4), "ab  ");
        assert_eq!(fit("abcdef", 4), "ab..");
        assert_eq!(fit("a\nb", 3), "a b");
    }

    #[test]
    fn severity_has_a_colour() {
        assert_eq!(severity_color("high"), HIGH);
        assert_eq!(severity_color("MEDIUM"), MEDIUM);
        assert_eq!(severity_color("other"), TEXT);
    }
}
