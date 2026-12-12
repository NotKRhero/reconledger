//! Default values and path helpers for the configuration file.

use std::path::PathBuf;

/// Default screenshot viewport width.
pub const SCREENSHOT_WIDTH: u32 = 1280;

/// Default screenshot viewport height.
pub const SCREENSHOT_HEIGHT: u32 = 800;

/// File name of the encrypted vault inside its directory.
pub const VAULT_FILE: &str = "vault.age";

/// Return the current user's home directory when the platform tells us.
pub fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("USERPROFILE").map(PathBuf::from))
}

/// Default vault location: `~/.reconledger/vault.age`.
pub fn default_vault_path() -> PathBuf {
    home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".reconledger")
        .join(VAULT_FILE)
}

/// Default editor: `$EDITOR`, or `vi`.
pub fn default_editor() -> String {
    env_or("EDITOR", "vi")
}

/// Default pager: `$PAGER`, or `less`.
pub fn default_pager() -> String {
    env_or("PAGER", "less")
}

/// Default URL viewer for the current platform.
pub fn default_viewer() -> String {
    if cfg!(target_os = "macos") {
        "open".to_string()
    } else if cfg!(target_os = "windows") {
        "explorer".to_string()
    } else {
        env_or("BROWSER", "xdg-open")
    }
}

/// Default screenshot width, used by serde defaults.
pub fn default_screenshot_width() -> u32 {
    SCREENSHOT_WIDTH
}

/// Default screenshot height, used by serde defaults.
pub fn default_screenshot_height() -> u32 {
    SCREENSHOT_HEIGHT
}

fn env_or(key: &str, fallback: &str) -> String {
    std::env::var(key)
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| fallback.to_string())
}

/// Expand a leading `~` in a path string.
pub fn expand_tilde(input: &str) -> PathBuf {
    if input == "~" {
        return home_dir().unwrap_or_else(|| PathBuf::from("~"));
    }
    if let Some(rest) = input.strip_prefix("~/") {
        if let Some(home) = home_dir() {
            return home.join(rest);
        }
    }
    PathBuf::from(input)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_sane() {
        assert_eq!(SCREENSHOT_WIDTH, 1280);
        assert_eq!(SCREENSHOT_HEIGHT, 800);
        assert!(default_vault_path().ends_with(VAULT_FILE));
        assert!(!default_editor().is_empty());
        assert!(!default_viewer().is_empty());
    }

    #[test]
    fn expands_tilde_only_at_the_front() {
        let plain = expand_tilde("/tmp/ledger.age");
        assert_eq!(plain, PathBuf::from("/tmp/ledger.age"));
        let nested = expand_tilde("~/.reconledger/vault.age");
        if let Some(home) = home_dir() {
            assert_eq!(nested, home.join(".reconledger/vault.age"));
        }
    }
}
