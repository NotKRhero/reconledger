//! Typed errors for user facing failure modes.

use std::path::PathBuf;
use thiserror::Error;

/// Errors that carry a message meant for the person running `rl`.
#[derive(Debug, Error)]
pub enum RlError {
    /// The vault file already exists and `--force` was not given.
    #[error("vault already exists: {0}")]
    VaultExists(PathBuf),

    /// No vault file exists at the given path.
    #[error("vault not found: {0}")]
    VaultNotFound(PathBuf),

    /// The passphrase is wrong or the ciphertext is damaged.
    #[error("wrong passphrase or corrupt vault")]
    Decrypt,

    /// A target name does not exist in the ledger.
    #[error("target not found: {0}")]
    TargetNotFound(String),

    /// A record id does not exist in the ledger.
    #[error("record not found: {0}")]
    NotFound(String),

    /// No Chrome or Chromium binary is installed.
    #[error(
        "no Chrome/Chromium binary found (tried google-chrome, google-chrome-stable, chromium, chromium-browser)"
    )]
    MissingChrome,

    /// The supplied input is not valid for the operation.
    #[error("invalid input: {0}")]
    Invalid(String),

    /// Report template rendering failed.
    #[error("template error: {0}")]
    Template(String),

    /// Filesystem failure.
    #[error(transparent)]
    Io(#[from] std::io::Error),

    /// SQLite failure.
    #[error(transparent)]
    Sql(#[from] rusqlite::Error),

    /// JSON parsing failure.
    #[error(transparent)]
    Json(#[from] serde_json::Error),

    /// TOML parsing failure.
    #[error(transparent)]
    Toml(#[from] toml::de::Error),
}

/// Convenience alias for results produced by reconledger.
pub type RlResult<T> = std::result::Result<T, RlError>;
