//! What a hook hands to the next one, and to the engine, survives `with_path`.

use rcloud::{HookContext, PathConfig, PathConfigHooks, PayloadOutcome, Remote, SourceFiles};
use std::sync::Arc;

fn context() -> HookContext {
    HookContext::new(
        "/src".into(),
        crate::support::default_test_dependencies(),
        &Remote {
            id: String::new(),
            remote_name: "drive".into(),
            provider: "drive".into(),
            supported_features: Default::default(),
        },
        &PathConfig {
            id: String::new(),
            remote_id: String::new(),
            local_path: String::new(),
            remote_path: String::new(),
            hash: None,
            remote_filename: None,
            tags: vec![],
            hooks: PathConfigHooks {
                push: vec![],
                pull: vec![],
            },
        },
    )
}

#[test]
fn a_new_context_carries_neither_source_files_nor_an_outcome() {
    let ctx = context();

    assert!(ctx.source.is_none());
    assert!(ctx.outcome.is_none());
}

#[test]
fn with_path_keeps_the_source_files_and_the_outcome() {
    let outcome = PayloadOutcome {
        state: [("rcloud-shards".to_string(), "4".to_string())].into(),
        remove: vec!["shard-003.zip".into()],
    };

    let ctx = context()
        .with_source(SourceFiles {
            current: [("a.txt".to_string(), "h1".to_string())].into(),
            previous: Some([("a.txt".to_string(), "h0".to_string())].into()),
        })
        .with_outcome(outcome.clone());

    let moved = ctx.with_path("/out");

    assert_eq!(moved.path, std::path::PathBuf::from("/out"));
    assert_eq!(moved.outcome, Some(outcome));
    assert!(Arc::ptr_eq(
        moved.source.as_ref().unwrap(),
        ctx.source.as_ref().unwrap()
    ));
}
