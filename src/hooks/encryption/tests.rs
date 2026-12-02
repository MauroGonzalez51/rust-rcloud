use super::crypto::{NONCE_SIZE, SALT_SIZE, VALIDATION_MARKER};
use crate::{config::prelude::HookExecType, hooks::prelude::EncryptionHook};

fn hook() -> EncryptionHook {
    // `hash` is only consulted by `verify`; encrypt/decrypt derive per-file
    // keys straight from the password, so a placeholder is fine.
    EncryptionHook {
        exec: HookExecType::Push,
        hash: String::new(),
    }
}

/// Builds a hook carrying a real Argon2 hash derived from `password`, so
/// `verify` can be exercised.
fn hook_with_password(password: &str) -> EncryptionHook {
    let hash = crate::hooks::prelude::EncryptionHookConfig::derive_hash(password).unwrap();
    EncryptionHook {
        exec: HookExecType::Push,
        hash,
    }
}

#[test]
fn verify_accepts_correct_password() -> anyhow::Result<()> {
    hook_with_password("s3cret").verify("s3cret")?;
    Ok(())
}

#[test]
fn verify_rejects_wrong_password() {
    assert!(hook_with_password("s3cret").verify("nope").is_err());
}

#[test]
fn verify_rejects_empty_hash() {
    // Strict: an unset/empty stored hash is malformed, never a pass.
    assert!(hook().verify("anything").is_err());
}

#[test]
fn encrypt_decrypt_round_trip() -> anyhow::Result<()> {
    let h = hook();
    let plaintext = b"the quick brown fox";
    let password = "correct horse battery staple";

    let encrypted = h.encrypt(plaintext, password)?;
    let decrypted = h.decrypt(&encrypted, password)?;

    assert_eq!(decrypted, plaintext);
    Ok(())
}

#[test]
fn header_layout_and_marker() -> anyhow::Result<()> {
    let encrypted = hook().encrypt(b"data", "pw")?;

    assert_eq!(&encrypted[..VALIDATION_MARKER.len()], VALIDATION_MARKER);
    // marker + salt + nonce + non-empty ciphertext (AES-GCM adds a tag).
    assert!(encrypted.len() > VALIDATION_MARKER.len() + SALT_SIZE + NONCE_SIZE);
    Ok(())
}

#[test]
fn random_salt_per_file() -> anyhow::Result<()> {
    let h = hook();
    let a = h.encrypt(b"same", "pw")?;
    let b = h.encrypt(b"same", "pw")?;

    let salt_a = &a[VALIDATION_MARKER.len()..VALIDATION_MARKER.len() + SALT_SIZE];
    let salt_b = &b[VALIDATION_MARKER.len()..VALIDATION_MARKER.len() + SALT_SIZE];

    // Same plaintext + password must not produce identical output: the
    // per-file random salt (and nonce) differ.
    assert_ne!(salt_a, salt_b);
    assert_ne!(a, b);
    Ok(())
}

#[test]
fn wrong_password_fails() -> anyhow::Result<()> {
    let h = hook();
    let encrypted = h.encrypt(b"secret", "right-password")?;

    assert!(h.decrypt(&encrypted, "wrong-password").is_err());
    Ok(())
}

#[test]
fn rejects_short_or_unmarked_data() {
    let h = hook();
    assert!(h.decrypt(b"too short", "pw").is_err());

    let mut bogus = vec![0u8; VALIDATION_MARKER.len() + SALT_SIZE + NONCE_SIZE + 8];
    bogus[..VALIDATION_MARKER.len()].copy_from_slice(b"WRONG_MARKER_XX!");
    assert!(h.decrypt(&bogus, "pw").is_err());
}
