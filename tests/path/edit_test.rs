//! Mirror of `src/cli/commands/path/handlers/edit.rs`.
//!
//! `edited` decides what an edit stores. Once the paths or the hooks differ,
//! what was last synced no longer describes the setup, so the hash and remote
//! filename are cleared.

use rcloud::cli::commands::path::handlers::edit::edited;
use rcloud::{
    HookConfig, HookExecType, PathConfig, PathConfigHooks, Shards, ZipHookConfig, ZipLayout,
};

fn zip(layout: ZipLayout) -> PathConfigHooks {
    PathConfigHooks {
        push: vec![HookConfig::Zip(ZipHookConfig {
            exec: HookExecType::Push,
            level: Some(9),
            exclude: None,
            layout,
            shards: Default::default(),
        })],
        pull: vec![HookConfig::Zip(ZipHookConfig {
            exec: HookExecType::Pull,
            level: None,
            exclude: None,
            layout,
            shards: Default::default(),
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

fn pool(shards: Shards) -> PathConfigHooks {
    let mut hooks = zip(ZipLayout::Pool);

    for hook in hooks.push.iter_mut().chain(hooks.pull.iter_mut()) {
        if let HookConfig::Zip(config) = hook {
            config.shards = shards;
        }
    }

    hooks
}

#[test]
fn the_summary_names_the_layout_and_the_shards_of_a_pool() {
    use rcloud::cli::commands::path::handlers::edit::describe;

    assert_eq!(
        describe(&zip(ZipLayout::Files).push),
        "Zip(level: Some(9), layout: Files)"
    );
    assert_eq!(
        describe(&pool(Shards::Count(16)).push),
        "Zip(level: Some(9), layout: Pool, shards: 16)"
    );
    assert_eq!(
        describe(&pool(Shards::Auto).push),
        "Zip(level: Some(9), layout: Pool, shards: auto)"
    );
    assert_eq!(describe(&[]), "none");
}

#[test]
fn changing_the_shard_count_warns_about_the_full_reupload() {
    use rcloud::cli::commands::path::handlers::edit::layout_warning;

    let warning = layout_warning(&pool(Shards::Count(16)), &pool(Shards::Count(8))).unwrap();

    assert!(warning.contains("shard count"), "{warning}");
    assert!(warning.contains("every shard"), "{warning}");
}

#[test]
fn changing_the_layout_warns_that_the_old_one_stays() {
    use rcloud::cli::commands::path::handlers::edit::layout_warning;

    let warning = layout_warning(&zip(ZipLayout::Files), &pool(Shards::Auto)).unwrap();

    assert!(
        warning.contains("Files") && warning.contains("Pool"),
        "{warning}"
    );
    assert!(warning.contains("--force"), "{warning}");
}

#[test]
fn an_unchanged_layout_and_count_do_not_warn() {
    use rcloud::cli::commands::path::handlers::edit::layout_warning;

    assert!(layout_warning(&pool(Shards::Auto), &pool(Shards::Auto)).is_none());
    assert!(layout_warning(&zip(ZipLayout::Files), &zip(ZipLayout::Files)).is_none());
}
