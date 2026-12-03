//! The shard setting as the registry stores it.

use rcloud::{HookConfig, Shards, ZipHookConfig, ZipLayout};

fn load(json: &str) -> ZipHookConfig {
    match serde_json::from_str::<HookConfig>(json).unwrap() {
        HookConfig::Zip(config) => config,
        other => panic!("not a zip hook: {other:?}"),
    }
}

#[test]
fn a_registry_without_the_field_loads_with_auto() {
    let config = load(r#"{"type":"zip","exec":"Push","level":3,"exclude":null,"layout":"Files"}"#);

    assert_eq!(config.shards, Shards::Auto);
}

#[test]
fn a_count_and_auto_are_read_from_the_registry() {
    let json = |shards: &str| {
        format!(
            r#"{{"type":"zip","exec":"Push","level":3,"exclude":null,"layout":"Pool","shards":{shards}}}"#
        )
    };

    assert_eq!(load(&json("16")).shards, Shards::Count(16));
    assert_eq!(load(&json("\"auto\"")).shards, Shards::Auto);
    assert_eq!(load(&json("16")).layout, ZipLayout::Pool);
}

#[test]
fn a_pool_hook_round_trips() {
    let config =
        load(r#"{"type":"zip","exec":"Push","level":3,"exclude":null,"layout":"Pool","shards":8}"#);
    let again = serde_json::to_string(&HookConfig::Zip(config.clone())).unwrap();

    assert_eq!(load(&again).shards, Shards::Count(8));
    assert!(again.contains("\"shards\":8"), "{again}");
}
