//! Configuration file loading with sensible defaults.

pub mod defaults;

use crate::error::RlError;
use anyhow::{Context, Result};
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// User configuration, stored as `config.toml` in the platform config dir.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    /// Path to the encrypted vault file.
    #[serde(default = "defaults::default_vault_path")]
    pub vault_path: PathBuf,
    /// Editor used for long notes.
    #[serde(default = "defaults::default_editor")]
    pub editor: String,
    /// Pager used for long output.
    #[serde(default = "defaults::default_pager")]
    pub pager: String,
    /// Program that opens URLs and image files.
    #[serde(default = "defaults::default_viewer")]
    pub viewer: String,
    /// Screenshot viewport width in pixels.
    #[serde(default = "defaults::default_screenshot_width")]
    pub screenshot_width: u32,
    /// Screenshot viewport height in pixels.
    #[serde(default = "defaults::default_screenshot_height")]
    pub screenshot_height: u32,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            vault_path: defaults::default_vault_path(),
            editor: defaults::default_editor(),
            pager: defaults::default_pager(),
            viewer: defaults::default_viewer(),
            screenshot_width: defaults::default_screenshot_width(),
            screenshot_height: defaults::default_screenshot_height(),
        }
    }
}

impl Config {
    /// Load the configuration from the platform config directory.
    pub fn load() -> Result<Self> {
        Self::load_from(&Self::config_path()?)
    }

    /// Load a configuration file, falling back to defaults when it is absent.
    pub fn load_from(path: &Path) -> Result<Self> {
        let config = if path.exists() {
            let text = std::fs::read_to_string(path)
                .with_context(|| format!("read config {}", path.display()))?;
            toml::from_str::<Config>(&text).map_err(|error| {
                RlError::Invalid(format!(
                    "config {} is not valid TOML: {error}",
                    path.display()
                ))
            })?
        } else {
            Config::default()
        };
        Ok(config.normalized())
    }

    /// Write the settings to the configuration file.
    pub fn save(&self) -> Result<()> {
        let path = Self::config_path()?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("create config directory {}", parent.display()))?;
        }
        let text = toml::to_string(self)
            .map_err(|error| RlError::Invalid(format!("cannot write the config: {error}")))?;
        std::fs::write(&path, text).with_context(|| format!("write config {}", path.display()))?;
        Ok(())
    }

    /// Absolute path of the configuration file.
    pub fn config_path() -> Result<PathBuf> {
        let dirs = ProjectDirs::from("dev", "reconledger", "reconledger").ok_or_else(|| {
            RlError::Invalid("cannot determine the platform config directory".to_string())
        })?;
        Ok(dirs.config_dir().join("config.toml"))
    }

    /// Expand a leading `~` in the vault path.
    pub fn normalized(mut self) -> Self {
        self.vault_path = defaults::expand_tilde(&self.vault_path.to_string_lossy());
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_file_falls_back_to_defaults() {
        let dir = tempfile::TempDir::new().expect("temp dir");
        let path = dir.path().join("missing.toml");
        let config = Config::load_from(&path).expect("load defaults");
        assert_eq!(config.screenshot_width, 1280);
        assert_eq!(config.screenshot_height, 800);
        assert!(config.vault_path.ends_with(defaults::VAULT_FILE));
        assert!(!config.viewer.is_empty());
    }

    #[test]
    fn partial_file_keeps_other_defaults() {
        let dir = tempfile::TempDir::new().expect("temp dir");
        let path = dir.path().join("config.toml");
        std::fs::write(&path, "screenshot_width = 640\n").expect("write config");
        let config = Config::load_from(&path).expect("load config");
        assert_eq!(config.screenshot_width, 640);
        assert_eq!(config.screenshot_height, 800);
    }
}
