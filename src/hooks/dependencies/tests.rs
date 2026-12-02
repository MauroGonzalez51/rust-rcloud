use super::rclone::{parse_features, parse_remotes};

#[test]
fn parses_remotes_with_providers() {
    let parsed = parse_remotes("drive: drive \nbackup:   s3\n");

    assert_eq!(
        parsed,
        vec![
            ("drive".to_string(), "drive".to_string()),
            ("backup".to_string(), "s3".to_string())
        ]
    );
}

#[test]
fn keeps_only_enabled_features() {
    let json = br#"{"Name":"drive","Features":{"Copy":true,"Move":false,"UserMetadata":true}}"#;
    let features = parse_features(json).unwrap();

    assert!(features.contains("Copy"));
    assert!(features.contains("UserMetadata"));
    assert!(!features.contains("Move"));
}

#[test]
fn rejects_output_without_features() {
    assert!(parse_features(br#"{"Name":"drive"}"#).is_err());
    assert!(parse_features(b"not json").is_err());
}
