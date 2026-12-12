//! `rl rekey`.

use crate::cli::prompt_passphrase;
use crate::error::RlError;
use crate::vault;
use anyhow::Result;
use std::path::Path;

/// Change the vault passphrase in place.
pub fn run(path: &Path) -> Result<()> {
    if !path.exists() {
        return Err(RlError::VaultNotFound(path.to_path_buf()).into());
    }
    println!("enter the current passphrase");
    let old = prompt_passphrase(false)?;
    println!("enter the new passphrase");
    let new = prompt_passphrase(true)?;
    vault::rekey(path, &old, &new)?;
    println!("vault rekeyed: {}", path.display());
    Ok(())
}
