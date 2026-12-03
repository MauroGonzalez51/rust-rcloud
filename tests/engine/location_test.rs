//! Push and pull must agree on where a payload lives, for every shape.

use crate::harness::{Env, FixedMetadata, encryption, zip};
use crate::support::MockRcloneRunner;
use rcloud::engine::{
    RemoteLocation,
    location::{pushed_shape, recorded_shape},
};
use rcloud::{HookConfig, HookExecType, ZipLayout};

const PUSH: HookExecType = HookExecType::Push;
const PULL: HookExecType = HookExecType::Pull;

type Hooks = (Vec<HookConfig>, Vec<HookConfig>);

/// (label, push hooks, pull hooks (declared order), expected name under the parent).
fn shapes() -> Vec<(&'static str, Hooks, &'static str)> {
    vec![
        ("plain", (vec![], vec![]), "docs"),
        (
            "archive",
            (
                vec![zip(PUSH, ZipLayout::Archive)],
                vec![zip(PULL, ZipLayout::Archive)],
            ),
            "docs.zip",
        ),
        (
            "files",
            (
                vec![zip(PUSH, ZipLayout::Files)],
                vec![zip(PULL, ZipLayout::Files)],
            ),
            "docs",
        ),
        (
            "archive + encryption",
            (
                vec![zip(PUSH, ZipLayout::Archive), encryption(PUSH)],
                vec![zip(PULL, ZipLayout::Archive), encryption(PULL)],
            ),
            "docs.zip.enc",
        ),
        (
            "files + encryption",
            (
                vec![zip(PUSH, ZipLayout::Files), encryption(PUSH)],
                vec![zip(PULL, ZipLayout::Files), encryption(PULL)],
            ),
            "docs.enc",
        ),
    ]
}

#[test]
fn push_and_pull_resolve_the_same_location_for_each_shape() {
    for remote_path in ["backups/docs", "docs"] {
        for (label, (push, pull), name) in shapes() {
            let mut env = Env::new(MockRcloneRunner::new(), FixedMetadata::new(&[]), None);
            env.path.remote_path = remote_path.into();

            let pushed =
                RemoteLocation::of(&env.remote, &env.path, &pushed_shape(&push, remote_path));
            let expected = match remote_path.rsplit_once('/') {
                Some((parent, _)) => format!("drive:{parent}/{name}"),
                None if label == "plain" => format!("drive:{remote_path}"),
                None => format!("drive:{name}"),
            };
            assert_eq!(pushed.location, expected, "push, {label}, {remote_path}");

            // Pull right after the push recorded its name, and on a path that never
            // recorded one (the name is computed from the hooks).
            for recorded in [Some(pushed_shape(&push, remote_path).name), None] {
                let mut path = env.path.clone();
                path.remote_filename = recorded.clone();

                let pulled = RemoteLocation::of(&env.remote, &path, &recorded_shape(&path, &pull));

                assert_eq!(
                    pulled.location, pushed.location,
                    "pull ({recorded:?}), {label}, {remote_path}"
                );
            }
        }
    }
}

#[test]
fn an_untouched_payload_keeps_its_remote_path_and_has_no_filename() {
    let env = Env::new(MockRcloneRunner::new(), FixedMetadata::new(&[]), None);

    let location = RemoteLocation::of(&env.remote, &env.path, &recorded_shape(&env.path, &[]));

    assert_eq!(location.location, "drive:backups/docs");
    assert_eq!(location.filename, None);
}
