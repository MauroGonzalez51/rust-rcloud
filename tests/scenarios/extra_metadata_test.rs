//! Tests for the `--metadata KEY=VALUE` command-line parsing.

use rcloud::cli::commands::sync::utils::{ensure_unique, parse_entry};

#[test]
fn parses_key_and_value() {
    assert_eq!(parse_entry("env=prod"), Ok(("env".into(), "prod".into())));
}

#[test]
fn splits_on_first_equals_only() {
    assert_eq!(parse_entry("note=a=b"), Ok(("note".into(), "a=b".into())));
}

#[test]
fn allows_empty_value() {
    assert_eq!(parse_entry("flag="), Ok(("flag".into(), String::new())));
}

#[test]
fn rejects_missing_equals_empty_key_and_reserved_prefix() {
    assert!(parse_entry("novalue").is_err());
    assert!(parse_entry("=x").is_err());
    assert!(parse_entry("rcloud-hash=1").is_err());
}

#[test]
fn rejects_duplicate_keys() {
    let ok = [
        ("a".to_string(), "1".to_string()),
        ("b".to_string(), "2".to_string()),
    ];
    let dup = [
        ("a".to_string(), "1".to_string()),
        ("a".to_string(), "2".to_string()),
    ];

    assert!(ensure_unique(&ok).is_ok());
    assert!(ensure_unique(&dup).is_err());
}
