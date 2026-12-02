//! Mirror of `src/config/registry.rs`.
//!
//! Exercises the public `Registry` API: `load` (missing/empty/valid/corrupt)
//! and `tx` (persist + in-memory rollback on save failure).

use rcloud::Registry;
use std::fs;

#[test]
fn load_missing_file_creates_empty_registry() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("registry.json");

    let registry = Registry::load(&path)?;

    assert!(registry.remotes.is_empty());
    assert!(registry.paths.is_empty());
    // The file is created on load.
    assert!(path.exists());
    Ok(())
}

#[test]
fn load_empty_file_creates_empty_registry() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("registry.json");
    fs::write(&path, "   \n")?;

    let registry = Registry::load(&path)?;
    assert!(registry.remotes.is_empty());
    assert!(registry.paths.is_empty());
    Ok(())
}

#[test]
fn load_corrupt_file_errors() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("registry.json");
    fs::write(&path, "{ this is not valid json ")?;

    assert!(Registry::load(&path).is_err());
    Ok(())
}

#[test]
fn tx_persists_changes_and_reloads() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("registry.json");

    let mut registry = Registry::load(&path)?;
    registry.tx(|rgx| {
        rgx.remotes.push(rcloud::Remote {
            id: "id-1".into(),
            remote_name: "drive".into(),
            provider: "drive".into(),
            supported_features: Default::default(),
        });
    })?;

    // Re-load from disk to confirm it was written.
    let reloaded = Registry::load(&path)?;
    assert_eq!(reloaded.remotes.len(), 1);
    assert_eq!(reloaded.remotes[0].id, "id-1");
    Ok(())
}

#[test]
fn tx_rolls_back_in_memory_when_save_fails() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("registry.json");
    let mut registry = Registry::load(&path)?;

    // Point the registry at a path that cannot be written (a directory), so
    // save() fails and tx() restores the prior in-memory state.
    let unwritable = dir.path().join("as-dir");
    fs::create_dir(&unwritable)?;
    registry.registry_path = unwritable;

    registry.tx(|rgx| {
        rgx.remotes.push(rcloud::Remote {
            id: "ghost".into(),
            remote_name: "x".into(),
            provider: "x".into(),
            supported_features: Default::default(),
        });
    })?;

    // Save failed, so the push must have been rolled back.
    assert!(
        registry.remotes.is_empty(),
        "expected rollback to discard the failed mutation"
    );
    Ok(())
}

fn registry_from(json: &str) -> Registry {
    serde_json::from_str(json).expect("test registry json")
}

#[test]
fn validate_accepts_consistent_registry() {
    let registry = registry_from(
        r#"{"remotes":[{"id":"r1","remote_name":"drive","provider":"drive"}],
            "paths":[{"id":"p1","remote_id":"r1","local_path":"/a","remote_path":"a","hooks":{}}]}"#,
    );

    assert!(registry.validate().is_ok());
}

#[test]
fn validate_rejects_path_pointing_at_missing_remote() {
    let registry = registry_from(
        r#"{"remotes":[],
            "paths":[{"id":"p1","remote_id":"gone","local_path":"/a","remote_path":"a","hooks":{}}]}"#,
    );

    let err = registry.validate().unwrap_err().to_string();
    assert!(err.contains("gone"), "unexpected message: {err}");
}

#[test]
fn validate_rejects_duplicate_ids() {
    let duplicate_remotes = registry_from(
        r#"{"remotes":[{"id":"r1","remote_name":"a","provider":"x"},
                       {"id":"r1","remote_name":"b","provider":"x"}]}"#,
    );
    assert!(duplicate_remotes.validate().is_err());

    let duplicate_paths = registry_from(
        r#"{"remotes":[{"id":"r1","remote_name":"a","provider":"x"}],
            "paths":[{"id":"p1","remote_id":"r1","local_path":"/a","remote_path":"a","hooks":{}},
                     {"id":"p1","remote_id":"r1","local_path":"/b","remote_path":"b","hooks":{}}]}"#,
    );
    assert!(duplicate_paths.validate().is_err());
}
