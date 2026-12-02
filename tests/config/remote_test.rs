//! Tests for the remote model: backward-compatible loading and metadata
//! capability detection from the stored rclone features.

use rcloud::Remote;

fn remote_with(features: &[&str]) -> Remote {
    Remote {
        id: "id".into(),
        remote_name: "drive".into(),
        provider: "drive".into(),
        supported_features: features.iter().map(|f| f.to_string()).collect(),
    }
}

#[test]
fn registry_entry_without_features_still_loads() -> anyhow::Result<()> {
    let remote: Remote =
        serde_json::from_str(r#"{"id":"1","remote_name":"drive","provider":"drive"}"#)?;

    assert!(remote.supported_features.is_empty());
    assert!(!remote.supports_metadata());

    Ok(())
}

#[test]
fn metadata_needs_user_read_and_write_support() {
    assert!(
        remote_with(&["UserMetadata", "ReadMetadata", "WriteMetadata", "Copy"]).supports_metadata()
    );

    assert!(!remote_with(&["ReadMetadata", "WriteMetadata"]).supports_metadata());
    assert!(!remote_with(&["UserMetadata", "ReadMetadata"]).supports_metadata());
    assert!(!remote_with(&["Copy", "Move"]).supports_metadata());
    assert!(!remote_with(&[]).supports_metadata());
}

#[test]
fn features_round_trip_through_json() -> anyhow::Result<()> {
    let remote = remote_with(&["UserMetadata", "Copy"]);
    let reloaded: Remote = serde_json::from_str(&serde_json::to_string(&remote)?)?;

    assert_eq!(reloaded.supported_features, remote.supported_features);

    Ok(())
}
