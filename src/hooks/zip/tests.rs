use crate::{
    config::prelude::{AppConfig, HookExecType},
    hooks::prelude::{ZipHook, ZipLayout},
};
use std::{
    fs,
    path::{Path, PathBuf},
};

fn hook(level: Option<i64>, exclude: Option<Vec<String>>) -> ZipHook {
    ZipHook {
        exec: HookExecType::Push,
        level,
        exclude,
        layout: ZipLayout::Archive,
        shards: Default::default(),
    }
}

fn files_hook(exec: HookExecType, exclude: Option<Vec<String>>) -> ZipHook {
    ZipHook {
        exec,
        level: Some(6),
        exclude,
        layout: ZipLayout::Files,
        shards: Default::default(),
    }
}

fn tree(root: &Path) -> anyhow::Result<PathBuf> {
    let src = root.join("world");
    fs::create_dir_all(src.join("region"))?;
    fs::write(src.join("level.dat"), b"level")?;
    fs::write(src.join("region/r.0.0.mca"), vec![7u8; 4096])?;
    fs::write(src.join("debug.log"), b"noise")?;
    Ok(src)
}

#[test]
fn files_layout_round_trips_a_directory() -> anyhow::Result<()> {
    let cfg = AppConfig::default();
    let dir = tempfile::tempdir()?;
    let src = tree(dir.path())?;

    let packed = files_hook(HookExecType::Push, None).compress_files(&src, &cfg)?;
    assert!(packed.join("level.dat.zst").is_file());
    assert!(packed.join("region/r.0.0.mca.zst").is_file());

    let restored = files_hook(HookExecType::Pull, None).decompress_files(&packed, &cfg)?;
    assert_eq!(fs::read(restored.join("level.dat"))?, b"level");
    assert_eq!(
        fs::read(restored.join("region/r.0.0.mca"))?,
        vec![7u8; 4096]
    );
    Ok(())
}

#[test]
fn files_layout_output_is_deterministic() -> anyhow::Result<()> {
    let cfg = AppConfig::default();
    let dir = tempfile::tempdir()?;
    let src = tree(dir.path())?;
    let hook = files_hook(HookExecType::Push, None);

    let first = hook.compress_files(&src, &cfg)?;
    let second = hook.compress_files(&src, &cfg)?;

    for name in ["level.dat.zst", "region/r.0.0.mca.zst"] {
        assert_eq!(fs::read(first.join(name))?, fs::read(second.join(name))?);
    }
    Ok(())
}

#[test]
fn files_layout_respects_exclusions() -> anyhow::Result<()> {
    let cfg = AppConfig::default();
    let dir = tempfile::tempdir()?;
    let src = tree(dir.path())?;

    let hook = files_hook(HookExecType::Push, Some(vec!["*.log".into()]));
    let packed = hook.compress_files(&src, &cfg)?;

    assert!(packed.join("level.dat.zst").exists());
    assert!(!packed.join("debug.log.zst").exists());
    Ok(())
}

#[test]
fn files_layout_rejects_a_single_file() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("a.txt");
    fs::write(&file, b"a")?;

    let result = files_hook(HookExecType::Push, None).compress_files(&file, &AppConfig::default());
    assert!(result.is_err());
    Ok(())
}

#[test]
fn exclude_set_none_when_empty_or_unset() {
    assert!(hook(None, None).build_exclude_set().unwrap().is_none());
    assert!(
        hook(None, Some(vec![]))
            .build_exclude_set()
            .unwrap()
            .is_none()
    );
}

#[test]
fn exclude_set_built_for_valid_globs() {
    let set = hook(None, Some(vec!["*.log".into(), "tmp/**".into()]))
        .build_exclude_set()
        .unwrap();
    let set = set.expect("expected a glob set");
    assert!(set.is_match("error.log"));
    assert!(set.is_match("tmp/x/y.txt"));
    assert!(!set.is_match("keep.txt"));
}

#[test]
fn exclude_set_invalid_glob_errors() {
    // An unclosed character class is an invalid glob.
    let result = hook(None, Some(vec!["[".into()])).build_exclude_set();
    assert!(result.is_err());
}

#[test]
fn compress_then_decompress_round_trips_a_file() -> anyhow::Result<()> {
    let cfg = AppConfig::default();
    let dir = tempfile::tempdir()?;
    let src = dir.path().join("data.txt");
    fs::write(&src, b"zip me up")?;

    let h = hook(Some(6), None);
    let (archive, checksum) = h.compress(&src, &cfg)?;
    assert!(archive.exists());
    assert!(!checksum.is_empty());

    let extracted_dir = h.decompress(&archive, &cfg)?;
    let extracted = extracted_dir.join("data.txt");
    assert!(extracted.exists());
    assert_eq!(fs::read(&extracted)?, b"zip me up");
    Ok(())
}

#[test]
fn compress_respects_exclusions() -> anyhow::Result<()> {
    let cfg = AppConfig::default();
    let dir = tempfile::tempdir()?;
    let src = dir.path().join("payload");
    fs::create_dir(&src)?;
    fs::write(src.join("keep.txt"), b"keep")?;
    fs::write(src.join("drop.log"), b"drop")?;

    let h = hook(Some(6), Some(vec!["*.log".into()]));
    let (archive, _) = h.compress(&src, &cfg)?;

    let extracted = h.decompress(&archive, &cfg)?;
    assert!(extracted.join("keep.txt").exists());
    assert!(!extracted.join("drop.log").exists());
    Ok(())
}

#[test]
fn files_layout_pull_rejects_a_directory_without_zst_entries() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    fs::write(dir.path().join("world.zip"), b"an archive, not our layout")?;

    let result =
        files_hook(HookExecType::Pull, None).decompress_files(dir.path(), &AppConfig::default());

    assert!(result.is_err());
    Ok(())
}
