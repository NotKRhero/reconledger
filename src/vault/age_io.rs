//! Passphrase encryption and decryption with `age` (scrypt recipient).

use anyhow::Result;
use secrecy::{ExposeSecret, SecretString};
use std::io::{Read, Write};

/// Encrypt `plaintext` with `passphrase` and return the age ciphertext.
pub fn encrypt_bytes(passphrase: &SecretString, plaintext: &[u8]) -> Result<Vec<u8>> {
    let encryptor = age::Encryptor::with_user_passphrase(SecretString::new(
        passphrase.expose_secret().to_owned().into(),
    ));
    let mut ciphertext = Vec::new();
    let mut writer = encryptor.wrap_output(&mut ciphertext)?;
    writer.write_all(plaintext)?;
    let _ = writer.finish()?;
    Ok(ciphertext)
}

/// Decrypt age `ciphertext` with `passphrase`.
pub fn decrypt_bytes(passphrase: &SecretString, ciphertext: &[u8]) -> Result<Vec<u8>> {
    let decryptor = age::Decryptor::new(ciphertext)?;
    let identity = age::scrypt::Identity::new(SecretString::new(
        passphrase.expose_secret().to_owned().into(),
    ));
    let mut reader = decryptor.decrypt(std::iter::once(&identity as &dyn age::Identity))?;
    let mut plaintext = Vec::new();
    reader.read_to_end(&mut plaintext)?;
    Ok(plaintext)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_bytes() {
        let passphrase = SecretString::new("correct horse battery staple".to_string().into());
        let plaintext = b"targets and findings live here";
        let ciphertext = encrypt_bytes(&passphrase, plaintext).expect("encrypt");
        assert_ne!(ciphertext, plaintext);
        let decrypted = decrypt_bytes(&passphrase, &ciphertext).expect("decrypt");
        assert_eq!(decrypted, plaintext);
    }

    #[test]
    fn wrong_passphrase_fails() {
        let passphrase = SecretString::new("one".to_string().into());
        let wrong = SecretString::new("two".to_string().into());
        let ciphertext = encrypt_bytes(&passphrase, b"secret").expect("encrypt");
        assert!(decrypt_bytes(&wrong, &ciphertext).is_err());
    }
}
