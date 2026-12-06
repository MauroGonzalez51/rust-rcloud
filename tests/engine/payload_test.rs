//! The marker declares what the remote directory holds, and push and pull
//! compare it with the configured layout before moving any data.

use crate::harness::{Env, FixedMetadata, zip};
use crate::support::MockRcloneRunner;
use rcloud::engine::marker::{self, MARKER_FILE, PAYLOAD_KEY};
use rcloud::{HookExecType, ZipLayout};
use std::collections::BTreeMap;

const FILES: &[(&str, &str)] = &[("a.txt", "alpha")];

fn marker_bytes(entries: &[(&str, &str)]) -> Vec<u8> {
    serde_json::to_vec(
        &entries
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect::<BTreeMap<_, _>>(),
    )
    .unwrap()
}

fn env_with_marker(entries: Option<&[(&str, &str)]>, files: bool) -> Env {
    let mut runner = MockRcloneRunner::new();
    runner.file_result = entries.map(marker_bytes);

    Env::new(runner, FixedMetadata::new(&[]), files.then_some(FILES))
}

#[test]
fn files_push_writes_its_payload_id_in_the_marker() {
    let env = env_with_marker(None, true);

    env.push(&[zip(HookExecType::Push, ZipLayout::Files)], false, None)
        .unwrap();

    let marker: BTreeMap<String, String> =
        serde_json::from_slice(&env.runner.transfers()[0].snapshot[MARKER_FILE]).unwrap();

    assert_eq!(marker[PAYLOAD_KEY], "zip-files");
}

#[test]
fn a_marker_without_the_key_declares_nothing() {
    let legacy: BTreeMap<String, String> = [("rcloud-hash".to_string(), "h".to_string())].into();
    let pool: BTreeMap<String, String> = [(PAYLOAD_KEY.to_string(), "zip-pool".to_string())].into();

    assert_eq!(marker::declared(&legacy), None);
    assert_eq!(marker::declared(&pool), Some("zip-pool"));
}

#[test]
fn push_over_another_layout_fails_before_uploading_anything() {
    let env = env_with_marker(Some(&[(PAYLOAD_KEY, "zip-pool")]), true);

    let err = env
        .push(&[zip(HookExecType::Push, ZipLayout::Files)], false, None)
        .unwrap_err()
        .to_string();

    assert!(
        err.contains("zip-pool") && err.contains("zip-files"),
        "{err}"
    );
    assert!(err.contains("--force"), "{err}");
    assert!(env.runner.transfers().is_empty());
}

#[test]
fn push_over_another_layout_goes_on_with_force() {
    let env = env_with_marker(Some(&[(PAYLOAD_KEY, "zip-pool")]), true);

    env.push(&[zip(HookExecType::Push, ZipLayout::Files)], true, None)
        .unwrap();

    let marker: BTreeMap<String, String> =
        serde_json::from_slice(&env.runner.transfers()[0].snapshot[MARKER_FILE]).unwrap();

    assert_eq!(marker[PAYLOAD_KEY], "zip-files");
}

#[test]
fn a_marker_without_the_key_does_not_block_and_gains_it() {
    let env = env_with_marker(Some(&[("rcloud-hash", "old")]), true);
    // The last sync left that hash, so the overwrite guard lets the push go.
    env.edit(|p| p.hash = Some("old".into()));

    env.push(&[zip(HookExecType::Push, ZipLayout::Files)], false, None)
        .unwrap();

    let marker: BTreeMap<String, String> =
        serde_json::from_slice(&env.runner.transfers()[0].snapshot[MARKER_FILE]).unwrap();

    assert_eq!(marker[PAYLOAD_KEY], "zip-files");
}

#[test]
fn pull_with_another_layout_fails_before_downloading_anything() {
    let env = env_with_marker(Some(&[(PAYLOAD_KEY, "zip-pool")]), false);

    let err = env
        .pull(&[zip(HookExecType::Pull, ZipLayout::Files)], false, true)
        .unwrap_err()
        .to_string();

    assert!(
        err.contains("zip-pool") && err.contains("zip-files"),
        "{err}"
    );
    assert!(env.runner.transfers().is_empty());
    assert!(!env.local.exists());
}

#[test]
fn pull_of_a_marker_without_the_key_restores() {
    let mut runner = MockRcloneRunner::new().with_download(vec![(
        "a.txt.zst",
        zstd::encode_all(&b"alpha"[..], 3).unwrap(),
    )]);
    runner.file_result = Some(marker_bytes(&[("rcloud-hash", "old")]));
    let env = Env::new(runner, FixedMetadata::new(&[]), None);

    env.pull(&[zip(HookExecType::Pull, ZipLayout::Files)], false, false)
        .unwrap();

    assert_eq!(env.local_tree()["a.txt"], "alpha");
}

#[test]
fn push_still_works_when_another_path_shares_the_directory() {
    let env = env_with_marker(None, true);
    let mut other = env.stored();
    other.id = "p2".into();
    env.registry.lock().unwrap().paths.push(other);

    env.push(&[zip(HookExecType::Push, ZipLayout::Files)], false, None)
        .unwrap();

    assert_eq!(env.runner.transfers().len(), 1);
}
