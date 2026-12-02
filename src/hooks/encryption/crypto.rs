//! The cryptography of the Encryption hook, free of any filesystem concern:
//! password verification, key derivation and the byte-level file format.

use crate::hooks::prelude::EncryptionHook;
use aes_gcm::{KeyInit, aead::Aead};
use anyhow::Context;
use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier};

pub(super) const NONCE_SIZE: usize = 12;
pub(super) const SALT_SIZE: usize = 16;
pub(super) const VALIDATION_MARKER: &[u8] = b"RCLOUD_ENCRYPTED";

impl EncryptionHook {
    /// Verifies `password` against the stored Argon2 hash.
    ///
    /// Pure: does no I/O and no prompting. Acquiring the password is the
    /// [`PasswordProvider`](crate::hooks::prelude::PasswordProvider)'s job; this
    /// only validates it.
    ///
    /// # Errors
    /// Fails if the stored hash is malformed or the password does not match.
    pub fn verify(&self, password: &str) -> anyhow::Result<()> {
        let parsed_hash = PasswordHash::new(&self.hash)
            .map_err(|e| anyhow::anyhow!("invalid argon2 hash format in `hash`: {}", e))?;

        Argon2::default()
            .verify_password(password.as_bytes(), &parsed_hash)
            .map_err(|_| anyhow::anyhow!("invalid password provided"))?;

        Ok(())
    }

    /// Derives a 32-byte AES-256 key from `password` and a per-file `salt`
    /// using Argon2.
    ///
    /// A fresh random salt is used for every encrypted file, so the same
    /// password yields a different key per file and there is no global salt to
    /// precompute against.
    fn derive_key_with_salt(&self, password: &str, salt: &[u8]) -> anyhow::Result<Vec<u8>> {
        let salt = argon2::password_hash::SaltString::encode_b64(salt)
            .map_err(|e| anyhow::anyhow!("failed to encode salt: {}", e))?;

        let output = Argon2::default()
            .hash_password(password.as_bytes(), &salt)
            .map_err(|e| anyhow::anyhow!("failed to derive key: {}", e))?;

        let hash_output = output
            .hash
            .ok_or_else(|| anyhow::anyhow!("crypto error: missing hash output"))?;

        let key = hash_output.as_bytes().to_vec();

        anyhow::ensure!(key.len() >= 32, "derived key too short");

        Ok(key[..32].to_vec())
    }

    /// Encrypts `data` under a key derived from `password` and a fresh random
    /// per-file salt.
    ///
    /// Output layout: `MARKER (16) | SALT (16) | NONCE (12) | CIPHERTEXT`.
    pub(super) fn encrypt(&self, data: &[u8], password: &str) -> anyhow::Result<Vec<u8>> {
        let salt_bytes: [u8; SALT_SIZE] = rand::random();
        let derived_key = self.derive_key_with_salt(password, &salt_bytes)?;

        let cipher = aes_gcm::Aes256Gcm::new_from_slice(&derived_key[..32])
            .context("failed to create cipher")?;

        let nonce_bytes: [u8; NONCE_SIZE] = rand::random();
        let nonce = aes_gcm::Nonce::from_slice(&nonce_bytes);

        let ciphertext = cipher
            .encrypt(nonce, data)
            .map_err(|e| anyhow::anyhow!("encryption failed: {}", e))?;

        let mut result =
            Vec::with_capacity(VALIDATION_MARKER.len() + SALT_SIZE + NONCE_SIZE + ciphertext.len());

        result.extend_from_slice(VALIDATION_MARKER);
        result.extend_from_slice(&salt_bytes);
        result.extend_from_slice(&nonce_bytes);
        result.extend_from_slice(&ciphertext);

        Ok(result)
    }

    /// Decrypts data produced by [`encrypt`](Self::encrypt).
    ///
    /// Reads the per-file salt from the header, derives the matching key from
    /// `password`, and authenticates/decrypts the ciphertext.
    pub(super) fn decrypt(&self, data: &[u8], password: &str) -> anyhow::Result<Vec<u8>> {
        anyhow::ensure!(
            data.len() > VALIDATION_MARKER.len() + SALT_SIZE + NONCE_SIZE,
            "encrypted data too short"
        );

        anyhow::ensure!(
            &data[..VALIDATION_MARKER.len()] == VALIDATION_MARKER,
            "data is not encrypted with expected marker"
        );

        let salt_start = VALIDATION_MARKER.len();
        let nonce_start = salt_start + SALT_SIZE;
        let cipher_start = nonce_start + NONCE_SIZE;

        let salt = &data[salt_start..nonce_start];
        let derived_key = self.derive_key_with_salt(password, salt)?;

        let nonce = aes_gcm::Nonce::from_slice(&data[nonce_start..cipher_start]);
        let ciphertext = &data[cipher_start..];

        let cipher = aes_gcm::Aes256Gcm::new_from_slice(&derived_key[..32])
            .context("failed to create cipher")?;

        cipher.decrypt(nonce, ciphertext).map_err(|e| {
            anyhow::anyhow!("decryption failed: wrong password or corrupt data: {}", e)
        })
    }
}
