//! A remote directory belongs to one path: the registry names the path that
//! already owns an overlapping one, and an old registry that breaks the rule
//! still loads.

use rcloud::{PathConfig, PathConfigHooks, Registry, Remote};

fn remote(id: &str) -> Remote {
    Remote {
        id: id.into(),
        remote_name: id.into(),
        provider: "drive".into(),
        supported_features: Default::default(),
    }
}

fn path(id: &str, remote_id: &str, remote_path: &str) -> PathConfig {
    PathConfig {
        id: id.into(),
        remote_id: remote_id.into(),
        local_path: format!("/home/u/{id}"),
        remote_path: remote_path.into(),
        hash: None,
        remote_filename: None,
        tags: vec![],
        hooks: PathConfigHooks {
            push: vec![],
            pull: vec![],
        },
    }
}

fn registry(paths: Vec<PathConfig>) -> (tempfile::TempDir, Registry) {
    let dir = tempfile::tempdir().unwrap();
    let mut registry = Registry::load(&dir.path().join("registry.json")).unwrap();
    registry.remotes = vec![remote("r1"), remote("r2")];
    registry.paths = paths;

    (dir, registry)
}

fn clash(registry: &Registry, remote_id: &str, remote_path: &str) -> Option<String> {
    registry
        .overlapping(remote_id, remote_path, None)
        .map(|p| p.id.clone())
}

#[test]
fn the_same_directory_overlaps() {
    let (_dir, registry) = registry(vec![path("a", "r1", "backups/world")]);

    assert_eq!(clash(&registry, "r1", "backups/world"), Some("a".into()));
    assert_eq!(clash(&registry, "r1", "/backups/world/"), Some("a".into()));
}

#[test]
fn a_parent_or_a_child_overlaps() {
    let (_dir, registry) = registry(vec![path("a", "r1", "backups/world")]);

    assert_eq!(clash(&registry, "r1", "backups"), Some("a".into()));
    assert_eq!(
        clash(&registry, "r1", "backups/world/region"),
        Some("a".into())
    );
}

#[test]
fn siblings_and_prefix_lookalikes_do_not_overlap() {
    let (_dir, registry) = registry(vec![path("a", "r1", "backups/world")]);

    assert_eq!(clash(&registry, "r1", "backups/world2"), None);
    assert_eq!(clash(&registry, "r1", "backups/other"), None);
}

#[test]
fn another_remote_never_overlaps() {
    let (_dir, registry) = registry(vec![path("a", "r1", "backups/world")]);

    assert_eq!(clash(&registry, "r2", "backups/world"), None);
}

#[test]
fn editing_a_path_does_not_clash_with_itself() {
    let (_dir, registry) = registry(vec![path("a", "r1", "backups/world")]);

    assert!(
        registry
            .ensure_free_remote_path("r1", "backups/world", Some("a"))
            .is_ok()
    );
}

#[test]
fn the_error_names_the_other_path() {
    let (_dir, registry) = registry(vec![path("a", "r1", "backups/world")]);

    let err = registry
        .ensure_free_remote_path("r1", "backups/world", None)
        .unwrap_err()
        .to_string();

    assert!(err.contains("a ") && err.contains("/home/u/a"), "{err}");
}

#[test]
fn an_old_registry_with_a_shared_directory_still_loads() {
    let (dir, registry) = registry(vec![
        path("a", "r1", "backups/world"),
        path("b", "r1", "backups/world"),
    ]);

    let file = dir.path().join("old.json");
    std::fs::write(&file, serde_json::to_vec(&registry).unwrap()).unwrap();

    let loaded = Registry::load(&file).unwrap();

    assert_eq!(loaded.paths.len(), 2);
    assert!(loaded.validate().is_ok());
}
