//! Start the tool in its own terminal window on Windows.
//!
//! A double click on `rl.exe` starts the binary in a plain console window. This
//! module re-launches it in Windows Terminal when that program is available, so
//! the window gets its tabs, colours, transparency and font settings.
//!
//! Every other start keeps the current window: `rl tui`, `rl serve` and any
//! other command with an argument run inline. The child process gets
//! `RL_TERMINAL=1` so it never opens a second window.

use std::process::Command;

/// Environment markers set by terminals that are not a bare Windows console.
const TERMINAL_MARKERS: [&str; 5] = [
    "WT_SESSION",
    "WT_PROFILE_ID",
    "TERM_PROGRAM",
    "ConEmuANSI",
    "ALACRITTY_LOG",
];

/// True when the tool is already inside a modern terminal.
fn inside_terminal() -> bool {
    TERMINAL_MARKERS
        .iter()
        .any(|name| std::env::var_os(name).is_some())
}

/// Open the tool in a new Windows Terminal window.
///
/// Returns true when the window was opened, so the caller can exit. Returns
/// false when Windows Terminal is missing or refuses to start; the caller then
/// keeps the current console window.
pub fn open_terminal_window() -> bool {
    if std::env::var_os("RL_TERMINAL").is_some() || inside_terminal() {
        return false;
    }
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let cwd = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
    Command::new("wt.exe")
        .args(["-w", "-1", "new-tab", "--title", "reconledger", "-d"])
        .arg(&cwd)
        .arg(&exe)
        .env("RL_TERMINAL", "1")
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marker_names_are_not_empty() {
        assert!(TERMINAL_MARKERS.iter().all(|name| !name.is_empty()));
    }
}
