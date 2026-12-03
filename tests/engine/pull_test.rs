//! `pull` against the mock runner.

use crate::harness::{Env, FixedMetadata, PASSWORD, encryption, zip};
use crate::support::MockRcloneRunner;
use rcloud::{HookExecType, ZipLayout};
use std::path::Path;

const FILES: &[(&str, &str)] = &[("a.txt", "alpha"), ("sub/b.txt", "bravo")];

fn zst(content: &str) -> Vec<u8> {
    zstd::encode_all(content.as_bytes(), 3).unwrap()
}

fn marker(entries: &[(&str, &str)]) -> Vec<u8> {
    serde_json::to_vec(
        &entries
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect::<std::collections::BTreeMap<_, _>>(),
    )
    .unwrap()
}

#[test]
fn plain_pull_downloads_the_remote_path_and_restores_it_locally() {
    let runner = MockRcloneRunner::new().with_download(vec![
        ("a.txt", b"alpha".to_vec()),
        ("sub/b.txt", b"bravo".to_vec()),
    ]);
    let env = Env::new(runner, FixedMetadata::new(&[]), None);

    env.pull(&[], false, false).unwrap();

    let transfers = env.runner.transfers();
    assert_eq!(transfers.len(), 1);
    assert_eq!(transfers[0].src, "drive:backups/docs");
    assert_eq!(env.local_tree().len(), 2);
    assert_eq!(env.local_tree()["sub/b.txt"], "bravo");
    // Not compared with the local hash: the directory hash follows walk order,
    // which differs between the download directory and the restored one.
    assert!(env.stored().hash.is_some());
}

#[test]
fn files_layout_downloads_into_a_directory_named_after_the_remote_one() {
    let runner = MockRcloneRunner::new().with_download(vec![
        ("a.txt.zst", zst("alpha")),
        ("sub/b.txt.zst", zst("bravo")),
        (".rcloud.json", marker(&[("rcloud-hash", "h")])),
    ]);
    let env = Env::new(runner, FixedMetadata::new(&[]), None);

    env.pull(&[zip(HookExecType::Pull, ZipLayout::Files)], false, false)
        .unwrap();

    let download = env.runner.transfers()[0].dst.clone();
    assert_eq!(Path::new(&download).file_name().unwrap(), "docs");
    assert_eq!(
        env.local_tree().keys().collect::<Vec<_>>(),
        ["a.txt", "sub/b.txt"]
    );
}

#[test]
fn the_marker_never_reaches_the_hooks() {
    // Push produces real encrypted objects plus the marker; pull decrypts them.
    // A marker left in the directory would fail the decryption.
    let push_hooks = [
        zip(HookExecType::Push, ZipLayout::Files),
        encryption(HookExecType::Push),
    ];
    let source = Env::new(
        MockRcloneRunner::new(),
        FixedMetadata::new(&[]),
        Some(FILES),
    );
    source.push(&push_hooks, false, None).unwrap();
    let uploaded = source.runner.transfers()[0].snapshot.clone();
    assert!(uploaded.contains_key(".rcloud.json"));
    assert!(uploaded.contains_key("a.txt.zst.enc"));

    let download = uploaded
        .iter()
        .map(|(name, bytes)| (name.as_str(), bytes.clone()))
        .collect();
    let target = Env::new(
        MockRcloneRunner::new().with_download(download),
        FixedMetadata::new(&[]),
        None,
    );

    target
        .pull(
            &[
                zip(HookExecType::Pull, ZipLayout::Files),
                encryption(HookExecType::Pull),
            ],
            false,
            false,
        )
        .unwrap();

    assert_eq!(target.local_tree().len(), 2);
    assert_eq!(target.local_tree()["a.txt"], "alpha");
    let _ = PASSWORD;
}

#[test]
fn matching_remote_hash_in_the_marker_skips_the_download() {
    let mut runner = MockRcloneRunner::new();
    let env_probe = Env::new(
        MockRcloneRunner::new(),
        FixedMetadata::new(&[]),
        Some(FILES),
    );
    let hash = env_probe.local_hash();
    runner.file_result = Some(marker(&[("rcloud-hash", &hash)]));

    let env = Env::new(runner, FixedMetadata::new(&[]), Some(FILES));
    let hash = env.local_hash();
    env.edit(|p| p.hash = Some(hash));

    env.pull(&[zip(HookExecType::Pull, ZipLayout::Files)], false, false)
        .unwrap();

    assert!(env.runner.transfers().is_empty());
    assert!(
        env.runner
            .recorded()
            .iter()
            .any(|c| c[0] == "read_file" && c[1] == "drive:backups/docs/.rcloud.json")
    );
}

#[test]
fn archive_hook_on_a_directory_remote_fails_with_a_layout_hint() {
    let runner = MockRcloneRunner::new().with_download(vec![
        ("a.txt.zst", zst("alpha")),
        ("b.txt.zst", zst("bravo")),
    ]);
    let env = Env::new(runner, FixedMetadata::new(&[]), None);

    let err = env
        .pull(&[zip(HookExecType::Pull, ZipLayout::Archive)], false, false)
        .unwrap_err();

    assert!(
        format!("{err:#}").contains("expected a .zip archive but the remote holds a directory"),
        "{err:#}"
    );
    assert!(!env.local.exists());
}

#[test]
fn files_hook_on_an_archive_remote_fails_with_a_layout_hint() {
    let runner = MockRcloneRunner::new().with_download(vec![("docs.zip", vec![1, 2, 3])]);
    let env = Env::new(runner, FixedMetadata::new(&[]), None);

    let err = env
        .pull(&[zip(HookExecType::Pull, ZipLayout::Files)], false, false)
        .unwrap_err();

    assert!(
        format!("{err:#}")
            .contains("no .zst files found, the remote does not hold the Files layout"),
        "{err:#}"
    );
    assert!(!env.local.exists());
}
