//! Mirror deletion: files the previous push knew and this one no longer
//! uploads are removed from the remote, and only those.

use crate::harness::{Env, FixedMetadata, encryption, zip};
use crate::support::MockRcloneRunner;
use rcloud::{HookConfig, HookExecType, ZipLayout};

const FILES: &[(&str, &str)] = &[
    ("a.txt", "alpha"),
    ("sub/b.txt", "bravo"),
    ("c.txt", "charlie"),
];

fn deleted(env: &Env) -> Vec<String> {
    env.runner
        .recorded()
        .into_iter()
        .filter(|call| call[0] == "delete_file")
        .map(|call| call[1].clone())
        .collect()
}

/// Pushes, removes `c.txt` locally, pushes again.
fn push_then_remove_c(hooks: &[HookConfig]) -> Env {
    let env = Env::new(
        MockRcloneRunner::new(),
        FixedMetadata::new(&[]),
        Some(FILES),
    );

    env.push(hooks, false, None).unwrap();
    assert!(
        deleted(&env).is_empty(),
        "nothing to delete on a first push"
    );

    std::fs::remove_file(env.local.join("c.txt")).unwrap();
    env.push(hooks, false, None).unwrap();
    env
}

#[test]
fn plain_directory_deletes_the_removed_file() {
    let env = push_then_remove_c(&[]);

    assert_eq!(deleted(&env), ["drive:backups/docs/c.txt"]);
}

#[test]
fn files_layout_deletes_the_removed_object() {
    let env = push_then_remove_c(&[zip(HookExecType::Push, ZipLayout::Files)]);

    assert_eq!(deleted(&env), ["drive:backups/docs/c.txt.zst"]);
}

#[test]
fn files_layout_with_encryption_deletes_the_removed_object() {
    let env = push_then_remove_c(&[
        zip(HookExecType::Push, ZipLayout::Files),
        encryption(HookExecType::Push),
    ]);

    assert_eq!(deleted(&env), ["drive:backups/docs.enc/c.txt.zst.enc"]);
}
