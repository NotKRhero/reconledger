//! Vault lifecycle: create, open, seal and rekey the encrypted ledger.
//!
//! A vault is a single `age` encrypted SQLite database. Opening a vault
//! decrypts it into a private temporary directory; the returned
//! [`OpenedVault`] re-encrypts the database and shreds the plaintext copy when
//! it is dropped.

pub mod age_io;
pub mod shred;

use crate::error::RlError;
use crate::store::Store;
use anyhow::{Context, Result};
use rand::RngCore;
use secrecy::SecretString;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use zeroize::Zeroize;

struct TempWorkDir {
    path: PathBuf,
}

impl TempWorkDir {
    fn new() -> Result<Self> {
        let mut raw = [0u8; 8];
        rand::thread_rng().fill_bytes(&mut raw);
        let suffix = hex(&raw);
        raw.zeroize();
        let path =
            std::env::temp_dir().join(format!("reconledger-{}-{}", std::process::id(), suffix));
        fs::create_dir_all(&path)?;
        set_mode(&path, 0o700)?;
        Ok(Self { path })
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempWorkDir {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.path) {
            tracing::debug!(
                "temp dir cleanup failed for {}: {error}",
                self.path.display()
            );
        }
    }
}

/// An opened vault: the decrypted database lives in a temporary directory
/// that is removed when the guard is dropped.
pub struct OpenedVault {
    /// Path of the decrypted SQLite database.
    pub db_path: PathBuf,
    /// Path of the encrypted vault file.
    pub vault_path: PathBuf,
    passphrase: SecretString,
    _dir: TempWorkDir,
    sealed: bool,
}

impl OpenedVault {
    /// Re-encrypt the database into the vault file and shred the plaintext.
    pub fn seal(&mut self) -> Result<()> {
        if self.sealed {
            return Ok(());
        }
        let plaintext = fs::read(&self.db_path)
            .with_context(|| format!("read database {}", self.db_path.display()))?;
        let ciphertext = age_io::encrypt_bytes(&self.passphrase, &plaintext)?;
        write_atomic(&self.vault_path, &ciphertext)?;
        shred::shred(&self.db_path);
        self.sealed = true;
        Ok(())
    }
}

impl Drop for OpenedVault {
    fn drop(&mut self) {
        if let Err(error) = self.seal() {
            tracing::error!(
                "failed to seal vault {}: {error:#}",
                self.vault_path.display()
            );
        }
    }
}

/// Create a new empty vault at `path`, encrypted with `passphrase`.
pub fn init(path: &Path, passphrase: &SecretString) -> Result<()> {
    if path.exists() {
        return Err(RlError::VaultExists(path.to_path_buf()).into());
    }
    let dir = TempWorkDir::new()?;
    let db_path = dir.path().join("ledger.db");
    {
        let store = Store::open(&db_path)?;
        drop(store);
    }
    let plaintext = fs::read(&db_path)?;
    let ciphertext = age_io::encrypt_bytes(passphrase, &plaintext)?;
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        let existed = parent.exists();
        fs::create_dir_all(parent)
            .with_context(|| format!("create vault directory {}", parent.display()))?;
        if !existed {
            set_mode(parent, 0o700)?;
        }
    }
    write_atomic(path, &ciphertext)?;
    Ok(())
}

/// Decrypt a vault into a temporary directory.
pub fn open(path: &Path, passphrase: &SecretString) -> Result<OpenedVault> {
    if !path.exists() {
        return Err(RlError::VaultNotFound(path.to_path_buf()).into());
    }
    let ciphertext = fs::read(path).with_context(|| format!("read vault {}", path.display()))?;
    let mut plaintext = age_io::decrypt_bytes(passphrase, &ciphertext).map_err(|error| {
        tracing::debug!("decrypt failed: {error:#}");
        RlError::Decrypt
    })?;
    let dir = TempWorkDir::new()?;
    let db_path = dir.path().join("ledger.db");
    write_private(&db_path, &plaintext)?;
    plaintext.zeroize();
    Ok(OpenedVault {
        db_path,
        vault_path: path.to_path_buf(),
        passphrase: passphrase.clone(),
        _dir: dir,
        sealed: false,
    })
}

/// Re-encrypt an existing vault with a new passphrase.
pub fn rekey(path: &Path, old: &SecretString, new: &SecretString) -> Result<()> {
    if !path.exists() {
        return Err(RlError::VaultNotFound(path.to_path_buf()).into());
    }
    let ciphertext = fs::read(path)?;
    let mut plaintext = age_io::decrypt_bytes(old, &ciphertext).map_err(|_| RlError::Decrypt)?;
    let ciphertext = age_io::encrypt_bytes(new, &plaintext)?;
    plaintext.zeroize();
    write_atomic(path, &ciphertext)?;
    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

fn random_suffix() -> String {
    let mut raw = [0u8; 8];
    rand::thread_rng().fill_bytes(&mut raw);
    let suffix = hex(&raw);
    raw.zeroize();
    suffix
}

fn write_private(path: &Path, data: &[u8]) -> Result<()> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options
        .open(path)
        .with_context(|| format!("create {}", path.display()))?;
    file.write_all(data)?;
    file.sync_all()?;
    set_mode(path, 0o600)?;
    Ok(())
}

fn write_atomic(path: &Path, data: &[u8]) -> Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    let tmp = parent.join(format!(".reconledger-tmp-{}", random_suffix()));
    write_private(&tmp, data)?;
    fs::rename(&tmp, path).with_context(|| format!("replace {}", path.display()))?;
    Ok(())
}

fn set_mode(path: &Path, mode: u32) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(mode))?;
    }
    #[cfg(not(unix))]
    {
        let _ = (path, mode);
    }
    Ok(())
}
