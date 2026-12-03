//! `push` with the Pool layout against the mock runner. A small simulated
//! remote carries what each push left (the shards, the marker) to the next.

use crate::harness::{Env, FixedMetadata, encryption, pool, zip};
use crate::support::MockRcloneRunner;
use rcloud::engine::marker::MARKER_FILE;
use rcloud::{HookConfig, HookExecType, Shards, ZipLayout};
use std::collections::{BTreeMap, BTreeSet};

const PUSH: HookExecType = HookExecType::Push;

fn files(count: usize) -> Vec<(String, String)> {
    (0..count)
        .map(|i| (format!("dir{}/f{i}.txt", i % 5), format!("content {i}")))
        .collect()
}

fn env(files: &[(String, String)]) -> Env {
    let refs: Vec<(&str, &str)> = files
        .iter()
        .map(|(n, c)| (n.as_str(), c.as_str()))
        .collect();

    Env::new(
        MockRcloneRunner::new(),
        FixedMetadata::new(&[]),
        Some(&refs),
    )
}

/// What one push did.
#[derive(Debug, Default)]
struct Pushed {
    /// Objects uploaded in the first transfer.
    uploaded: Vec<String>,
    /// Objects deleted.
    deleted: Vec<String>,
    /// The marker uploaded last.
    marker: BTreeMap<String, String>,
    /// Transfers the push made.
    transfers: usize,
}

/// The remote as pushes leave it.
#[derive(Default)]
struct Sim {
    objects: BTreeSet<String>,
}

impl Sim {
    fn push(&mut self, env: &Env, hooks: &[HookConfig], force: bool) -> anyhow::Result<Pushed> {
        let transfers_before = env.runner.transfers().len();
        let calls_before = env.runner.recorded().len();

        env.push(hooks, force, None)?;

        let transfers = env.runner.transfers();
        let new = &transfers[transfers_before..];
        let mut pushed = Pushed {
            transfers: new.len(),
            ..Pushed::default()
        };

        if let [payload, .., marker] = new {
            pushed.uploaded = payload
                .snapshot
                .keys()
                .filter(|name| *name != MARKER_FILE)
                .cloned()
                .collect();
            pushed.marker = serde_json::from_slice(&marker.snapshot[MARKER_FILE])?;
            env.runner.serve_file(serde_json::to_vec(&pushed.marker)?);
        }

        pushed.deleted = env.runner.recorded()[calls_before..]
            .iter()
            .filter(|call| call[0] == "delete_file")
            .filter_map(|call| call[1].rsplit('/').next().map(String::from))
            .collect();

        self.objects.extend(pushed.uploaded.iter().cloned());
        for name in &pushed.deleted {
            self.objects.remove(name);
        }
        env.runner
            .serve_list(self.objects.iter().cloned().collect());

        Ok(pushed)
    }
}

fn four() -> Vec<HookConfig> {
    vec![pool(PUSH, Shards::Count(4), &[])]
}

fn edit(env: &Env, name: &str, content: &str) {
    let path = env.local.join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, content).unwrap();
}

#[test]
fn the_first_push_uploads_every_shard_and_then_the_marker() {
    let env = env(&files(50));
    let pushed = Sim::default().push(&env, &four(), false).unwrap();

    assert_eq!(pushed.transfers, 2);
    assert_eq!(
        pushed.uploaded,
        [
            "shard-000.zip",
            "shard-001.zip",
            "shard-002.zip",
            "shard-003.zip"
        ]
    );
    assert_eq!(pushed.marker["rcloud-payload"], "zip-pool");
    assert_eq!(pushed.marker["rcloud-shards"], "4");
    assert_eq!(
        pushed
            .marker
            .keys()
            .filter(|key| key.starts_with("rcloud-shard-"))
            .count(),
        4
    );
    assert!(pushed.marker.contains_key("rcloud-hash"));
}

#[test]
fn one_changed_file_uploads_one_shard_and_the_marker() {
    let env = env(&files(50));
    let mut sim = Sim::default();
    sim.push(&env, &four(), false).unwrap();

    edit(&env, "dir3/f3.txt", "changed");
    let pushed = sim.push(&env, &four(), false).unwrap();

    assert_eq!(pushed.transfers, 2);
    assert_eq!(pushed.uploaded.len(), 1, "{:?}", pushed.uploaded);
    assert!(pushed.deleted.is_empty());
}

#[test]
fn nothing_changed_transfers_nothing() {
    let env = env(&files(50));
    let mut sim = Sim::default();
    sim.push(&env, &four(), false).unwrap();

    let pushed = sim.push(&env, &four(), false).unwrap();

    assert_eq!(pushed.transfers, 0);
}

#[test]
fn a_change_outside_every_shard_builds_none() {
    let mut data = files(50);
    data.push(("cache/x.tmp".into(), "one".into()));
    let env = env(&data);
    let hooks = vec![pool(PUSH, Shards::Count(4), &["cache/**"])];
    let mut sim = Sim::default();
    let first = sim.push(&env, &hooks, false).unwrap();
    assert_eq!(first.uploaded.len(), 4);

    edit(&env, "cache/x.tmp", "two");
    let pushed = sim.push(&env, &hooks, false).unwrap();

    assert!(pushed.uploaded.is_empty(), "{:?}", pushed.uploaded);
    assert_eq!(pushed.transfers, 2);
}

#[test]
fn a_shard_missing_from_the_remote_is_rebuilt() {
    let mut data = files(50);
    data.push(("cache/x.tmp".into(), "one".into()));
    let env = env(&data);
    let hooks = vec![pool(PUSH, Shards::Count(4), &["cache/**"])];
    let mut sim = Sim::default();
    sim.push(&env, &hooks, false).unwrap();

    sim.objects.remove("shard-002.zip");
    env.runner.serve_list(sim.objects.iter().cloned().collect());
    edit(&env, "cache/x.tmp", "two");

    let pushed = sim.push(&env, &hooks, false).unwrap();

    assert_eq!(pushed.uploaded, ["shard-002.zip"]);
}

#[test]
fn force_rebuilds_every_shard() {
    let env = env(&files(50));
    let mut sim = Sim::default();
    sim.push(&env, &four(), false).unwrap();

    let pushed = sim.push(&env, &four(), true).unwrap();

    assert_eq!(pushed.uploaded.len(), 4);
}

#[test]
fn a_smaller_count_rebuilds_all_and_removes_the_old_partition() {
    let env = env(&files(80));
    let mut sim = Sim::default();
    let eight = vec![pool(PUSH, Shards::Count(8), &[])];
    sim.push(&env, &eight, false).unwrap();
    assert_eq!(sim.objects.len(), 8);

    let pushed = sim.push(&env, &four(), true).unwrap();

    assert_eq!(pushed.uploaded.len(), 4);
    assert_eq!(
        pushed.deleted,
        [
            "shard-004.zip",
            "shard-005.zip",
            "shard-006.zip",
            "shard-007.zip"
        ]
    );
    assert_eq!(pushed.marker["rcloud-shards"], "4");
    assert_eq!(sim.objects.len(), 4);
}

#[test]
fn a_shard_that_lost_its_last_file_is_removed() {
    let env = env(&files(12));
    let mut sim = Sim::default();
    let sixteen = vec![pool(PUSH, Shards::Count(16), &[])];
    let first = sim.push(&env, &sixteen, false).unwrap();
    let shards = first.uploaded.len();
    assert!(shards >= 2);

    // Remove every file of one shard.
    let victim = rcloud_shard_of("dir0/f0.txt", 16);
    for i in 0..12 {
        let name = format!("dir{}/f{i}.txt", i % 5);
        if rcloud_shard_of(&name, 16) == victim {
            std::fs::remove_file(env.local.join(&name)).unwrap();
        }
    }

    let pushed = sim.push(&env, &sixteen, false).unwrap();

    assert_eq!(pushed.deleted, [format!("shard-{victim:03}.zip")]);
    assert!(pushed.uploaded.is_empty(), "{:?}", pushed.uploaded);
    // The mirror of per-file layouts did not run: nothing named `.zst` went.
    assert!(pushed.deleted.iter().all(|name| !name.ends_with(".zst")));
}

fn rcloud_shard_of(path: &str, count: u32) -> u32 {
    rcloud::hooks::zip::pool::shard_of(path, count)
}

#[test]
fn a_file_source_is_rejected_before_anything_is_uploaded() {
    let env = Env::new(MockRcloneRunner::new(), FixedMetadata::new(&[]), None);
    std::fs::write(&env.local, "just a file").unwrap();

    let err = env.push(&four(), false, None).unwrap_err().to_string();

    assert!(err.contains("needs a directory"), "{err}");
    assert!(env.runner.transfers().is_empty());
}

#[test]
fn auto_starts_from_the_recommended_count() {
    let env = env(&files(50));
    let hooks = vec![pool(PUSH, Shards::Auto, &[])];

    let pushed = Sim::default().push(&env, &hooks, false).unwrap();

    assert_eq!(pushed.marker["rcloud-shards"], "4");
}

#[test]
fn a_pool_with_encryption_encrypts_and_uploads_only_the_changed_shard() {
    let env = env(&files(50));
    let hooks = vec![pool(PUSH, Shards::Count(4), &[]), encryption(PUSH)];
    let mut sim = Sim::default();

    let first = sim.push(&env, &hooks, false).unwrap();
    assert_eq!(first.uploaded.len(), 4);
    assert!(first.uploaded.iter().all(|name| name.ends_with(".zip.enc")));

    edit(&env, "dir3/f3.txt", "changed");
    let pushed = sim.push(&env, &hooks, false).unwrap();

    assert_eq!(pushed.uploaded.len(), 1, "{:?}", pushed.uploaded);
    assert!(pushed.uploaded[0].ends_with(".zip.enc"));
}

#[test]
fn files_layout_still_works_next_to_pool() {
    let env = env(&files(5));

    env.push(&[zip(PUSH, ZipLayout::Files)], false, None)
        .unwrap();

    assert_eq!(env.runner.transfers().len(), 1);
}

#[test]
fn auto_changes_the_count_when_it_repays_the_reupload() {
    // 128 small files in 4 shards: a one-file change uploads a quarter of the
    // world, and many more shards would upload a sliver of it.
    let env = env(&files(128));
    let mut sim = Sim::default();
    sim.push(&env, &four(), false).unwrap();

    let auto = vec![pool(PUSH, Shards::Auto, &[])];
    edit(&env, "dir3/f3.txt", "changed");
    let pushed = sim.push(&env, &auto, false).unwrap();

    let count: usize = pushed.marker["rcloud-shards"].parse().unwrap();
    assert!(count > 4, "{count}");
    assert_eq!(
        pushed.uploaded.len(),
        pushed
            .marker
            .keys()
            .filter(|k| k.starts_with("rcloud-shard-"))
            .count()
    );
}

#[test]
fn auto_keeps_the_count_when_one_change_would_not_repay() {
    let env = env(&files(128));
    let mut sim = Sim::default();
    let sixty_four = vec![pool(PUSH, Shards::Count(64), &[])];
    sim.push(&env, &sixty_four, false).unwrap();

    let auto = vec![pool(PUSH, Shards::Auto, &[])];
    edit(&env, "dir3/f3.txt", "changed");
    let pushed = sim.push(&env, &auto, false).unwrap();

    assert_eq!(pushed.marker["rcloud-shards"], "64");
    assert_eq!(pushed.uploaded.len(), 1, "{:?}", pushed.uploaded);
}

const PULL: HookExecType = HookExecType::Pull;

/// Everything a push put on the remote, shards and marker, as a download of it.
fn remote_of(env: &Env) -> Vec<(String, Vec<u8>)> {
    let mut objects = BTreeMap::new();

    for transfer in env.runner.transfers() {
        objects.extend(transfer.snapshot);
    }

    objects.into_iter().collect()
}

fn downloaded(objects: &[(String, Vec<u8>)]) -> Env {
    let refs: Vec<(&str, Vec<u8>)> = objects
        .iter()
        .map(|(name, bytes)| (name.as_str(), bytes.clone()))
        .collect();

    Env::new(
        MockRcloneRunner::new().with_download(refs),
        FixedMetadata::new(&[]),
        None,
    )
}

#[test]
fn a_pool_round_trips_with_nested_directories_empty_files_and_odd_names() {
    let mut data = files(30);
    data.push(("deep/er/名前 ñ.txt".into(), "hola".into()));
    data.push(("empty.bin".into(), String::new()));
    data.push(("with space/a b.txt".into(), "x".into()));
    let source = env(&data);
    Sim::default().push(&source, &four(), false).unwrap();

    let restored = downloaded(&remote_of(&source));
    restored
        .pull(&[pool(PULL, Shards::Auto, &[])], false, false)
        .unwrap();

    assert_eq!(restored.local_tree(), source.local_tree());
    assert!(!restored.local_tree().contains_key(MARKER_FILE));
}

#[test]
fn an_encrypted_pool_round_trips() {
    let data = files(30);
    let source = env(&data);
    let hooks = vec![pool(PUSH, Shards::Count(4), &[]), encryption(PUSH)];
    Sim::default().push(&source, &hooks, false).unwrap();

    let restored = downloaded(&remote_of(&source));
    restored
        .pull(
            &[pool(PULL, Shards::Auto, &[]), encryption(PULL)],
            false,
            false,
        )
        .unwrap();

    assert_eq!(restored.local_tree(), source.local_tree());
}

#[test]
fn a_directory_without_shards_fails_and_clean_keeps_the_local_data() {
    let runner = MockRcloneRunner::new().with_download(vec![("a.txt.zst", vec![1, 2, 3])]);
    let env = Env::new(
        runner,
        FixedMetadata::new(&[]),
        Some(&[("keep.txt", "mine")]),
    );

    let err = env
        .pull(&[pool(PULL, Shards::Auto, &[])], false, true)
        .unwrap_err()
        .to_string();

    assert!(err.contains("another layout"), "{err}");
    assert_eq!(env.local_tree()["keep.txt"], "mine");
}
