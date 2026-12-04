//! Mirror of `src/config/store/ids.rs`: a full id or a unique prefix resolves.

use rcloud::config::store::ids::IdError;
use rcloud::{PathConfig, PathConfigHooks, Registry, Remote};

fn registry(path_ids: &[&str], remote_ids: &[&str]) -> Registry {
    Registry {
        paths: path_ids
            .iter()
            .map(|id| PathConfig {
                id: (*id).into(),
                remote_id: "r".into(),
                local_path: "/l".into(),
                remote_path: "p".into(),
                hash: None,
                remote_filename: None,
                tags: vec![],
                hooks: PathConfigHooks {
                    push: vec![],
                    pull: vec![],
                },
            })
            .collect(),
        remotes: remote_ids
            .iter()
            .map(|id| Remote {
                id: (*id).into(),
                remote_name: "drive".into(),
                provider: "drive".into(),
                supported_features: Default::default(),
            })
            .collect(),
        ..Default::default()
    }
}

const A: &str = "42e3839a-3711-4bfc-81fa-3ba0f0e2c979";
const B: &str = "ab12cd34-0000-4000-8000-000000000001";
const C: &str = "ab12ef56-0000-4000-8000-000000000002";

#[test]
fn full_id_resolves() {
    assert_eq!(registry(&[A], &[]).resolve_path_id(A).unwrap(), A);
}

#[test]
fn unique_prefix_resolves() {
    let rgx = registry(&[A, B], &[]);
    assert_eq!(rgx.resolve_path_id("42e3839a").unwrap(), A);
    assert_eq!(rgx.resolve_path_id("42e3").unwrap(), A);
}

#[test]
fn ambiguous_prefix_lists_candidates() {
    let err = registry(&[A, B, C], &[])
        .resolve_path_id("ab12")
        .unwrap_err();

    assert_eq!(
        err,
        IdError::Ambiguous {
            kind: "path",
            input: "ab12".into(),
            matches: vec![B.into(), C.into()],
        }
    );
    assert!(err.to_string().contains(B) && err.to_string().contains(C));
}

#[test]
fn unknown_prefix_is_not_found() {
    let err = registry(&[A], &[]).resolve_path_id("ffff").unwrap_err();
    assert!(matches!(err, IdError::NotFound { .. }));
}

#[test]
fn short_prefix_is_rejected() {
    let err = registry(&[A], &[]).resolve_path_id("42e").unwrap_err();
    assert!(matches!(err, IdError::TooShort { .. }));
}

#[test]
fn exact_match_wins_over_longer_ids_it_prefixes() {
    // `abcd` is a whole id and also a prefix of `abcd-longer`.
    let rgx = registry(&["abcd", "abcd-longer"], &[]);
    assert_eq!(rgx.resolve_path_id("abcd").unwrap(), "abcd");
}

#[test]
fn short_exact_id_still_resolves() {
    assert_eq!(
        registry(&["id-1"], &[]).resolve_path_id("id-1").unwrap(),
        "id-1"
    );
    assert_eq!(registry(&["ab"], &[]).resolve_path_id("ab").unwrap(), "ab");
}

#[test]
fn remotes_resolve_the_same_way() {
    let rgx = registry(&[], &[A, B]);
    assert_eq!(rgx.resolve_remote_id("42e3").unwrap(), A);
    assert!(matches!(
        rgx.resolve_remote_id("ffff").unwrap_err(),
        IdError::NotFound { kind: "remote", .. }
    ));
}
