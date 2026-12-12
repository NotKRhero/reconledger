//! `rl init`.

use crate::cli::prompt_passphrase;
use crate::error::RlError;
use crate::vault;
use anyhow::Result;
use std::path::Path;

/// Create a new encrypted vault. With `force`, replace an existing one.
pub fn run(path: &Path, force: bool) -> Result<()> {
    if path.exists() {
        if !force {
            return Err(RlError::VaultExists(path.to_path_buf()).into());
        }
        vault::shred::shred(path);
    }
    let passphrase = prompt_passphrase(true)?;
    vault::init(path, &passphrase)?;
    println!("vault created: {}", path.display());
    Ok(())
}
