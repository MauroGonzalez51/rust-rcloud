//! Mirror of `src/cli/commands/path/handlers/edit.rs`.
//!
//! `edited` decides what an edit stores. Once the paths or the hooks differ,
//! what was last synced no longer describes the setup, so the hash and remote
//! filename are cleared.

use rcloud::cli::commands::path::handlers::edit::edited;
use rcloud::{HookConfig, HookExecType, PathConfig, PathConfigHooks, ZipHookConfig, ZipLayout};

fn zip(layout: ZipLayout) -> PathConfigHooks {
    PathConfigHooks {
        push: vec![HookConfig::Zip(ZipHookConfig {
            exec: HookExecType::Push,
            level: Some(9),
            exclude: None,
            layout,
        })],
        pull: vec![HookConfig::Zip(ZipHookConfig {
            exec: HookExecType::Pull,
            level: None,
            exclude: None,
            layout,
        })],
    }
}

fn synced() -> PathConfig {
    PathConfig {
        id: "p1".into(),
        remote_id: "r1".into(),
        local_path: "/home/u/world".into(),
        remote_path: "saves/world".into(),
        hash: Some("H1".into()),
        remote_filename: Some("world.zip".into()),
        tags: vec!["mc".into()],
        hooks: zip(ZipLayout::Archive),
    }
}

#[test]
fn nothing_changed_stores_nothing() {
    let current = synced();

    let got = edited(
        &current,
        current.local_path.clone(),
        current.remote_path.clone(),
        zip(ZipLayout::Archive),
    );

    assert!(got.is_none());
}

#[test]
fn switching_the_layout_clears_what_was_synced_and_keeps_the_rest() {
    let current = synced();

    let got = edited(
        &current,
        current.local_path.clone(),
        current.remote_path.clone(),
        zip(ZipLayout::Files),
    )
    .expect("the hooks changed");

    assert_eq!(got.hash, None);
    assert_eq!(got.remote_filename, None);
    assert_eq!(got.id, "p1");
    assert_eq!(got.remote_id, "r1");
    assert_eq!(got.tags, ["mc"]);
    assert!(matches!(&got.hooks.push[0], HookConfig::Zip(z) if z.layout == ZipLayout::Files));
}

#[test]
fn changing_either_path_clears_what_was_synced() {
    let current = synced();

    let local = edited(
        &current,
        "/home/u/other".into(),
        current.remote_path.clone(),
        zip(ZipLayout::Archive),
    )
    .expect("the local path changed");
    assert_eq!(
        (local.local_path.as_str(), local.hash),
        ("/home/u/other", None)
    );

    let remote = edited(
        &current,
        current.local_path.clone(),
        "saves/other".into(),
        zip(ZipLayout::Archive),
    )
    .expect("the remote path changed");
    assert_eq!(
        (remote.remote_path.as_str(), remote.remote_filename),
        ("saves/other", None)
    );
}
