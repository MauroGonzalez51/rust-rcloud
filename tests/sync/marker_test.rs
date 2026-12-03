//! Mirror of `src/cli/commands/sync/utils/marker.rs`.
//!
//! The remote state of a per-file payload lives in a marker file, any other
//! payload in object metadata. `remote_metadata` hides that from callers.

use crate::support::MockRcloneRunner;
use rcloud::engine::marker::{self, MARKER_FILE};
use rcloud::{HookConfig, HookExecType, Remote, ZipHookConfig, ZipLayout};
use std::collections::BTreeMap;

fn remote(features: &[&str]) -> Remote {
    Remote {
        id: String::new(),
        remote_name: "drive".into(),
        provider: "drive".into(),
        supported_features: features.iter().map(|f| f.to_string()).collect(),
    }
}

fn zip(layout: ZipLayout) -> Vec<HookConfig> {
    vec![HookConfig::Zip(ZipHookConfig {
        exec: HookExecType::Pull,
        level: None,
        exclude: None,
        layout,
        shards: Default::default(),
    })]
}

fn map(entries: &[(&str, &str)]) -> BTreeMap<String, String> {
    entries
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

#[test]
fn per_file_payload_reads_the_marker_not_object_metadata() -> anyhow::Result<()> {
    let mut rclone = MockRcloneRunner::new();
    rclone.file_result = Some(serde_json::to_vec(&map(&[("rcloud-hash", "H2")]))?);

    let got = marker::remote_metadata(&rclone, &remote(&[]), "drive:w", &zip(ZipLayout::Files))?;

    assert_eq!(got, Some(map(&[("rcloud-hash", "H2")])));
    assert_eq!(
        rclone.recorded(),
        vec![vec![
            "read_file".to_string(),
            format!("drive:w/{MARKER_FILE}")
        ]]
    );
    Ok(())
}

#[test]
fn single_object_reads_its_metadata() -> anyhow::Result<()> {
    let mut rclone = MockRcloneRunner::new();
    rclone.metadata_result = Some(map(&[("rcloud-hash", "H1")]));

    let supported = remote(&["WriteMetadata", "ReadMetadata", "UserMetadata"]);
    let got =
        marker::remote_metadata(&rclone, &supported, "drive:w.zip", &zip(ZipLayout::Archive))?;

    assert_eq!(got, Some(map(&[("rcloud-hash", "H1")])));
    Ok(())
}

#[test]
fn single_object_on_a_backend_without_metadata_is_unknown() -> anyhow::Result<()> {
    let rclone = MockRcloneRunner::new();

    let got = marker::remote_metadata(
        &rclone,
        &remote(&[]),
        "drive:w.zip",
        &zip(ZipLayout::Archive),
    )?;

    assert_eq!(got, None);
    assert!(rclone.recorded().is_empty());
    Ok(())
}

#[test]
fn missing_or_corrupt_marker_is_unknown() -> anyhow::Result<()> {
    let hooks = zip(ZipLayout::Files);

    let missing = MockRcloneRunner::new();
    assert_eq!(
        marker::remote_metadata(&missing, &remote(&[]), "drive:w", &hooks)?,
        None
    );

    let mut corrupt = MockRcloneRunner::new();
    corrupt.file_result = Some(b"not json".to_vec());
    assert_eq!(
        marker::remote_metadata(&corrupt, &remote(&[]), "drive:w", &hooks)?,
        None
    );
    Ok(())
}

#[test]
fn per_file_payload_stores_metadata_on_any_backend() {
    assert!(marker::stores_metadata(
        &remote(&[]),
        &zip(ZipLayout::Files)
    ));
    assert!(!marker::stores_metadata(
        &remote(&[]),
        &zip(ZipLayout::Archive)
    ));
}

#[test]
fn write_then_read_round_trips() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let metadata = map(&[("rcloud-hash", "H3"), ("rcloud-user-note", "hi")]);

    marker::write(dir.path(), &metadata)?;

    let mut rclone = MockRcloneRunner::new();
    rclone.file_result = Some(std::fs::read(dir.path().join(MARKER_FILE))?);

    let got = marker::remote_metadata(&rclone, &remote(&[]), "drive:w", &zip(ZipLayout::Files))?;
    assert_eq!(got, Some(metadata));
    Ok(())
}
