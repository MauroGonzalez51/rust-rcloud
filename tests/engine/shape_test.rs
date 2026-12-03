//! The payload shape each hook combination produces: one row per line of the
//! table in the design.

use crate::harness::{encryption, zip};
use rcloud::{
    BackupHookConfig, BackupType, HookConfig, HookExecType, PayloadKind, PayloadShape,
    StateLocation, ZipLayout,
};

const PUSH: HookExecType = HookExecType::Push;

fn backup() -> HookConfig {
    HookConfig::Backup(BackupHookConfig {
        exec: PUSH,
        types: vec![BackupType::Local],
        local_path: None,
        remote_path: None,
        replicas: 1,
    })
}

fn tree(suffix: &str) -> PayloadKind {
    PayloadKind::Tree {
        object_suffix: suffix.into(),
        state: StateLocation::Marker,
    }
}

fn shape(hooks: &[HookConfig]) -> PayloadShape {
    PayloadShape::of(hooks, "docs")
}

#[test]
fn no_hooks_is_plain_with_state_in_object_metadata() {
    let shape = shape(&[]);

    assert_eq!(shape, PayloadShape::plain("docs"));
    assert!(!shape.is_tree());
    assert_eq!(shape.state(), StateLocation::ObjectMetadata);
    assert_eq!(shape.object_suffix(), "");
}

#[test]
fn zip_archive_is_one_zip_object() {
    let shape = shape(&[zip(PUSH, ZipLayout::Archive)]);

    assert_eq!(shape.name, "docs.zip");
    assert_eq!(shape.kind, PayloadKind::Object);
    assert_eq!(shape.state(), StateLocation::ObjectMetadata);
}

#[test]
fn zip_files_is_a_tree_of_zst_objects_with_a_marker() {
    let shape = shape(&[zip(PUSH, ZipLayout::Files)]);

    assert_eq!(shape.name, "docs");
    assert_eq!(shape.kind, tree(".zst"));
    assert!(shape.is_tree());
    assert_eq!(shape.state(), StateLocation::Marker);
    assert_eq!(shape.object_suffix(), ".zst");
}

#[test]
fn encryption_after_archive_is_one_encrypted_object() {
    let shape = shape(&[zip(PUSH, ZipLayout::Archive), encryption(PUSH)]);

    assert_eq!(shape.name, "docs.zip.enc");
    assert_eq!(shape.kind, PayloadKind::Object);
}

#[test]
fn encryption_after_files_is_a_tree_of_zst_enc_objects() {
    let shape = shape(&[zip(PUSH, ZipLayout::Files), encryption(PUSH)]);

    assert_eq!(shape.name, "docs.enc");
    assert_eq!(shape.kind, tree(".zst.enc"));
    assert_eq!(shape.object_suffix(), ".zst.enc");
}

#[test]
fn encryption_alone_is_one_encrypted_object() {
    let shape = shape(&[encryption(PUSH)]);

    assert_eq!(shape.name, "docs.enc");
    assert_eq!(shape.kind, PayloadKind::Object);
}

#[test]
fn backup_leaves_the_shape_alone_wherever_it_sits() {
    let around = shape(&[
        backup(),
        zip(PUSH, ZipLayout::Files),
        backup(),
        encryption(PUSH),
        backup(),
    ]);

    assert_eq!(around, shape_without_backup());
    assert_eq!(shape(&[backup()]), PayloadShape::plain("docs"));
}

fn shape_without_backup() -> PayloadShape {
    shape(&[zip(PUSH, ZipLayout::Files), encryption(PUSH)])
}

#[test]
fn a_tree_names_its_layout_for_the_marker() {
    assert_eq!(
        shape(&[zip(PUSH, ZipLayout::Files)]).payload,
        Some("zip-files")
    );
    assert_eq!(
        shape(&[zip(PUSH, ZipLayout::Files), encryption(PUSH)]).payload,
        Some("zip-files")
    );
}

#[test]
fn a_payload_without_a_marker_names_no_layout() {
    assert_eq!(shape(&[]).payload, None);
    assert_eq!(shape(&[zip(PUSH, ZipLayout::Archive)]).payload, None);
    assert_eq!(
        shape(&[zip(PUSH, ZipLayout::Archive), encryption(PUSH)]).payload,
        None
    );
}

#[test]
fn zip_pool_is_a_tree_of_zip_shards_with_a_marker() {
    let shape = shape(&[zip(PUSH, ZipLayout::Pool)]);

    assert_eq!(shape.name, "docs");
    assert_eq!(shape.kind, tree(".zip"));
    assert_eq!(shape.state(), StateLocation::Marker);
    assert_eq!(shape.object_suffix(), ".zip");
    assert_eq!(shape.payload, Some("zip-pool"));
}

#[test]
fn zip_pool_then_encryption_adds_enc_to_every_shard() {
    let shape = shape(&[zip(PUSH, ZipLayout::Pool), encryption(PUSH)]);

    assert_eq!(shape.name, "docs.enc");
    assert_eq!(shape.kind, tree(".zip.enc"));
    assert_eq!(shape.payload, Some("zip-pool"));
}

#[test]
fn a_pool_has_the_same_remote_name_on_push_and_pull() {
    let push = PayloadShape::of(&[zip(PUSH, ZipLayout::Pool)], "docs");
    let pull = PayloadShape::of(&[zip(HookExecType::Pull, ZipLayout::Pool)], "docs");

    assert_eq!(push, pull);
}
