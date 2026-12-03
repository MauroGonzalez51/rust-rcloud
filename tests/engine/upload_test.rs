//! The phased upload: objects, deletions, then the marker.

use crate::harness::zip;
use crate::support::MockRcloneRunner;
use rcloud::engine::marker::MARKER_FILE;
use rcloud::engine::upload_in_phases;
use rcloud::{HookExecType, PayloadOutcome, PayloadShape, ZipLayout};
use std::collections::BTreeMap;

fn shape() -> PayloadShape {
    PayloadShape::of(&[zip(HookExecType::Push, ZipLayout::Files)], "docs")
}

fn outcome() -> PayloadOutcome {
    PayloadOutcome {
        state: [("rcloud-shards".to_string(), "4".to_string())].into(),
        remove: vec!["shard-003.zip".into()],
    }
}

fn payload() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("shard-000.zip"), b"zip").unwrap();
    dir
}

fn run(runner: &MockRcloneRunner, payload: &std::path::Path) -> anyhow::Result<()> {
    upload_in_phases(
        runner,
        payload,
        "drive:backups/docs",
        &shape(),
        &[("rcloud-hash", "H")],
        &outcome(),
    )
}

fn order(runner: &MockRcloneRunner) -> Vec<String> {
    runner
        .recorded()
        .into_iter()
        .map(|call| call[0].clone())
        .collect()
}

#[test]
fn objects_go_first_then_the_deletions_then_the_marker() {
    let runner = MockRcloneRunner::new();
    let payload = payload();

    run(&runner, payload.path()).unwrap();

    assert_eq!(order(&runner), ["transfer", "delete_file", "transfer"]);
    assert!(runner.recorded()[1][1].ends_with("docs/shard-003.zip"));

    let transfers = runner.transfers();
    assert!(transfers[0].snapshot.contains_key("shard-000.zip"));
    assert!(!transfers[0].snapshot.contains_key(MARKER_FILE));
    assert_eq!(
        transfers[1].snapshot.keys().collect::<Vec<_>>(),
        [MARKER_FILE]
    );
}

#[test]
fn the_marker_holds_the_entries_the_payload_id_and_the_outcome_state() {
    let runner = MockRcloneRunner::new();

    run(&runner, payload().path()).unwrap();

    let marker: BTreeMap<String, String> =
        serde_json::from_slice(&runner.transfers()[1].snapshot[MARKER_FILE]).unwrap();

    assert_eq!(marker["rcloud-hash"], "H");
    assert_eq!(marker["rcloud-payload"], "zip-files");
    assert_eq!(marker["rcloud-shards"], "4");
}

#[test]
fn a_failing_upload_never_deletes_nor_writes_the_marker() {
    let runner = MockRcloneRunner::new().with_failing_transfer(1);

    assert!(run(&runner, payload().path()).is_err());

    assert_eq!(order(&runner), ["transfer"]);
}

#[test]
fn a_failing_marker_upload_can_be_repeated() {
    let runner = MockRcloneRunner::new().with_failing_transfer(2);
    let payload = payload();

    assert!(run(&runner, payload.path()).is_err());
    run(&runner, payload.path()).unwrap();

    assert_eq!(
        order(&runner),
        [
            "transfer",
            "delete_file",
            "transfer",
            "transfer",
            "delete_file",
            "transfer"
        ]
    );
}
