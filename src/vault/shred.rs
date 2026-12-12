//! Best effort overwrite-and-remove for decrypted database files.

use anyhow::Result;
use rand::RngCore;
use std::fs;
use std::io::{Seek, SeekFrom, Write};
use std::path::Path;
use zeroize::Zeroize;

const PASSES: usize = 3;
const CHUNK: usize = 64 * 1024;

/// Overwrite a file three times with random bytes, sync it and remove it.
///
/// Failures are logged and never panic: the vault must stay usable even when
/// a filesystem refuses to cooperate.
pub fn shred(path: &Path) {
    if let Err(error) = shred_inner(path) {
        tracing::warn!("shred failed for {}: {error}", path.display());
    }
}

fn shred_inner(path: &Path) -> Result<()> {
    let len = fs::metadata(path)?.len();
    let mut file = fs::OpenOptions::new().write(true).open(path)?;
    let mut buffer = vec![0u8; CHUNK];
    for _ in 0..PASSES {
        file.seek(SeekFrom::Start(0))?;
        let mut written = 0u64;
        while written < len {
            rand::thread_rng().fill_bytes(&mut buffer);
            let remaining = (len - written) as usize;
            let take = remaining.min(buffer.len());
            file.write_all(&buffer[..take])?;
            written += take as u64;
        }
        file.sync_all()?;
    }
    buffer.zeroize();
    drop(file);
    fs::remove_file(path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removes_the_file() {
        let dir = tempfile::TempDir::new().expect("temp dir");
        let path = dir.path().join("secret.db");
        fs::write(&path, b"plaintext database bytes").expect("write file");
        shred(&path);
        assert!(!path.exists());
    }

    #[test]
    fn missing_file_does_not_panic() {
        let dir = tempfile::TempDir::new().expect("temp dir");
        shred(&dir.path().join("nope.db"));
    }
}
