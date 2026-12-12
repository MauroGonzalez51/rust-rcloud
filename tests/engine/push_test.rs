//! `push` against the mock runner.

use crate::harness::{Env, FixedMetadata, zip};
use crate::support::MockRcloneRunner;
use rcloud::engine::{HASH_METADATA_KEY, manifest};
use rcloud::ports::{HookExecutionProgress, ProgressIndicator, ProgressObserver};
use rcloud::{HookExecType, ZipLayout};
use std::sync::{Arc, Mutex};

const FILES: &[(&str, &str)] = &[("a.txt", "alpha"), ("sub/b.txt", "bravo")];

fn env() -> Env {
    Env::new(
        MockRcloneRunner::new(),
        FixedMetadata::new(&[]),
        Some(FILES),
    )
}

#[derive(Default)]
struct RecordingProgressObserver(Arc<Mutex<Vec<String>>>);

struct TestProgressIndicator;
struct TestHookProgress;

impl ProgressObserver for RecordingProgressObserver {
    fn spinner(&self, message: &str) -> Box<dyn ProgressIndicator> {
        self.0.lock().unwrap().push(message.to_string());
        Box::new(TestProgressIndicator)
    }

    fn hook_sequence(&self, _: u64) -> Box<dyn HookExecutionProgress> {
        Box::new(TestHookProgress)
    }
}

impl ProgressIndicator for TestProgressIndicator {}

impl HookExecutionProgress for TestHookProgress {
    fn set_hook(&self, _: u64, _: &str) {}
}

#[test]
fn first_push_uploads_and_records_hash_name_and_manifest() {
    let env = env();

    env.push(&[], false, None).unwrap();

    let transfers = env.runner.transfers();
    assert_eq!(transfers.len(), 1);
    assert_eq!(transfers[0].src, env.path.local_path);
    assert_eq!(transfers[0].dst, "drive:backups/docs");

    let hash = env.local_hash();
    let stored = env.stored();
    assert_eq!(stored.hash.as_deref(), Some(hash.as_str()));
    assert_eq!(stored.remote_filename.as_deref(), Some("docs"));

    let manifest = manifest::load(&env.storage, "p1").expect("manifest saved");
    assert_eq!(
        manifest.keys().map(String::as_str).collect::<Vec<_>>(),
        ["a.txt", "sub/b.txt"]
    );
}

#[test]
fn archive_push_uploads_the_zip_under_the_hook_adjusted_name() {
    let env = env();

    env.push(&[zip(HookExecType::Push, ZipLayout::Archive)], false, None)
        .unwrap();

    let transfers = env.runner.transfers();
    assert_eq!(transfers[0].dst, "drive:backups/docs.zip");
    assert!(
        transfers[0].src.ends_with("docs.zip"),
        "{}",
        transfers[0].src
    );
    assert_eq!(env.stored().remote_filename.as_deref(), Some("docs.zip"));
}

#[test]
fn unchanged_hash_skips_the_push_and_never_asks_for_metadata() {
    let env = env();
    let hash = env.local_hash();
    env.edit(|p| p.hash = Some(hash));

    env.push(&[], false, None).unwrap();

    assert!(env.runner.transfers().is_empty());
    assert_eq!(env.resolver.calls(), 0);
}

#[test]
fn force_pushes_again_and_overwrites_the_identical_destination() {
    let env = env();
    let hash = env.local_hash();
    env.edit(|p| p.hash = Some(hash));

    env.push(&[], true, None).unwrap();

    let transfers = env.runner.transfers();
    assert_eq!(transfers.len(), 1);
    assert!(transfers[0].overwrite);
}

#[test]
fn metadata_is_attached_to_the_object_and_the_request_reaches_the_resolver() {
    let mut env = Env::new(
        MockRcloneRunner::new(),
        FixedMetadata::new(&[("env", "prod")]),
        Some(FILES),
    );
    let progress = RecordingProgressObserver::default();
    let messages = Arc::clone(&progress.0);
    env.deps.progress = Some(Arc::new(progress));
    let requested = [("env".to_string(), "prod".to_string())];

    env.push(&[], false, Some(&requested)).unwrap();

    let metadata = &env.runner.transfers()[0].metadata;
    assert!(metadata.contains(&("rcloud-hash".into(), env.local_hash())));
    assert!(metadata.contains(&("rcloud-user-env".into(), "prod".into())));
    assert_eq!(env.resolver.calls(), 1);
    assert_eq!(
        *env.resolver.requested.lock().unwrap(),
        Some(Some(requested.to_vec()))
    );
    assert_eq!(
        *messages.lock().unwrap(),
        vec!["Reading remote metadata".to_string()]
    );
}

#[test]
fn per_file_layout_writes_the_marker_and_sends_no_object_metadata() {
    let env = Env::new(
        MockRcloneRunner::new(),
        FixedMetadata::new(&[("env", "prod")]),
        Some(FILES),
    );

    env.push(&[zip(HookExecType::Push, ZipLayout::Files)], true, None)
        .unwrap();

    let transfer = &env.runner.transfers()[0];
    assert_eq!(transfer.dst, "drive:backups/docs");
    assert!(transfer.metadata.is_empty());
    assert!(
        !transfer.overwrite,
        "force must not rewrite identical files"
    );
    assert!(transfer.snapshot.contains_key("a.txt.zst"));
    assert!(transfer.snapshot.contains_key("sub/b.txt.zst"));

    let marker: std::collections::BTreeMap<String, String> =
        serde_json::from_slice(&transfer.snapshot[".rcloud.json"]).unwrap();
    assert_eq!(marker["rcloud-hash"], env.local_hash());
    assert_eq!(marker["rcloud-user-env"], "prod");
}

/// A world whose remote object carries `hash` as its rcloud hash.
fn env_with_remote_hash(hash: &str) -> Env {
    let mut runner = MockRcloneRunner::new();
    runner.metadata_result = Some(
        [(HASH_METADATA_KEY.to_string(), hash.to_string())]
            .into_iter()
            .collect(),
    );

    Env::new(runner, FixedMetadata::new(&[]), Some(FILES))
}

#[test]
fn diverged_push_is_refused_without_force() {
    let env = env_with_remote_hash("remote-newer");
    env.edit(|p| p.hash = Some("last-sync".into()));

    let err = env.push(&[], false, None).unwrap_err();

    assert!(err.to_string().contains("diverged"), "{err}");
    assert!(env.runner.transfers().is_empty());
    assert_eq!(env.resolver.calls(), 0);
    assert_eq!(env.stored().hash.as_deref(), Some("last-sync"));
}

#[test]
fn diverged_push_goes_ahead_with_force() {
    let env = env_with_remote_hash("remote-newer");
    env.edit(|p| p.hash = Some("last-sync".into()));

    env.push(&[], true, None).unwrap();

    assert_eq!(env.runner.transfers().len(), 1);
}

#[test]
fn push_over_a_remote_unchanged_since_the_last_sync_goes_ahead() {
    let env = env_with_remote_hash("last-sync");
    env.edit(|p| p.hash = Some("last-sync".into()));

    env.push(&[], false, None).unwrap();

    assert_eq!(env.runner.transfers().len(), 1);
}

#[test]
fn never_pulled_push_over_existing_remote_is_refused() {
    let env = env_with_remote_hash("from-another-machine");

    let err = env.push(&[], false, None).unwrap_err();

    assert!(err.to_string().contains("pull first"), "{err}");
    assert!(env.runner.transfers().is_empty());
}

#[test]
fn never_pulled_push_over_identical_remote_goes_ahead() {
    let env = env();
    let hash = env.local_hash();
    let env = env_with_remote_hash(&hash);

    env.push(&[], false, None).unwrap();

    assert_eq!(env.runner.transfers().len(), 1);
}

#[test]
fn remote_without_metadata_asks_and_a_no_cancels() {
    let mut env = env();
    env.remote.supported_features.clear();

    let err = env.push(&[], false, None).unwrap_err();

    assert!(err.to_string().contains("cancelled"), "{err}");
    assert_eq!(env.confirm.calls(), 1);
    assert!(env.runner.transfers().is_empty());
}

#[test]
fn remote_without_metadata_pushes_after_a_yes() {
    let mut env = env();
    env.remote.supported_features.clear();
    env.confirm.answer(true);

    env.push(&[], false, None).unwrap();

    assert_eq!(env.confirm.calls(), 1);
    assert_eq!(env.runner.transfers().len(), 1);
}

#[test]
fn remote_without_metadata_with_force_never_asks() {
    let mut env = env();
    env.remote.supported_features.clear();

    env.push(&[], true, None).unwrap();

    assert_eq!(env.confirm.calls(), 0);
    assert_eq!(env.runner.transfers().len(), 1);
}
