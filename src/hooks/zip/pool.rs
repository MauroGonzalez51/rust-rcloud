//! [`ZipLayout::Pool`](crate::hooks::prelude::ZipLayout::Pool): the files of a
//! directory grouped into a few archives (shards), so only the shards that
//! changed upload.
//!
//! This module holds the pure parts: which shard a file belongs to, which
//! shards a push has to build, and how a shard archive is written.

use super::{auto, zip_hook::EXTRACT_PREFIX};
use crate::{
    config::prelude::AppConfig,
    hooks::prelude::{HookContext, PayloadOutcome, SourceFiles, ZipHook},
    log_info,
    utils::hash::Files,
};
use anyhow::Context;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Write,
    path::{Path, PathBuf},
};

/// What a `Pool` directory calls itself in its marker.
pub const PAYLOAD_ID: &str = "zip-pool";
/// Extension of each shard archive.
pub const SHARD_SUFFIX: &str = ".zip";

/// Marker key holding the shard count.
pub const SHARDS_KEY: &str = "rcloud-shards";
/// Marker key prefix of the digest of each shard.
pub const SHARD_KEY_PREFIX: &str = "rcloud-shard-";

/// Part of every digest: bump it when the way shards are built changes on
/// purpose, so every shard is rebuilt once.
const FORMAT_VERSION: u32 = 1;

/// The shard a file belongs to: a hash of its relative path, modulo the count.
///
/// Depends on nothing else, so every machine agrees. `\` counts as `/`.
pub fn shard_of(path: &str, count: u32) -> u32 {
    let normalized = path.replace('\\', "/");
    let digest = Sha256::digest(normalized.as_bytes());
    let head = u64::from_be_bytes(digest[..8].try_into().expect("a digest has 32 bytes"));

    (head % u64::from(count.max(1))) as u32
}

/// The shard number as it appears in names: padded to at least three digits,
/// and to as many as the highest shard number needs.
pub fn shard_label(index: u32, count: u32) -> String {
    let width = (count.saturating_sub(1).to_string().len()).max(3);

    format!("{index:0width$}")
}

/// Name of the object holding shard `label`, with the shape's object suffix
/// (`.zip`, or `.zip.enc` after Encryption).
pub fn shard_object(label: &str, suffix: &str) -> String {
    format!("shard-{label}{suffix}")
}

const POOL_PREFIX: &str = "rcloud-pool-";

impl ZipHook {
    /// Restores the shards of a downloaded pool directory into a fresh one.
    /// Entries that are not shard archives are not ours and are skipped, but a
    /// directory holding entries and no shard at all is not this layout, so it
    /// fails instead of restoring an empty result.
    pub(super) fn decompress_pool(&self, path: &Path, cfg: &AppConfig) -> anyhow::Result<PathBuf> {
        let output = Self::scratch_dir(EXTRACT_PREFIX, cfg)?;
        let (mut shards, mut skipped) = (0usize, 0usize);

        for entry in fs::read_dir(path).with_context(|| format!("failed to read: {path:?}"))? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();

            if !entry.file_type()?.is_file()
                || !name.starts_with("shard-")
                || !name.ends_with(SHARD_SUFFIX)
            {
                log_info!("skipping non-shard entry: {name}");
                skipped += 1;
                continue;
            }

            let mut archive = zip::ZipArchive::new(fs::File::open(entry.path())?)
                .with_context(|| format!("failed to read shard: {name}"))?;

            for index in 0..archive.len() {
                let mut file = archive
                    .by_index(index)
                    .with_context(|| format!("failed to read an entry of {name}"))?;
                let Some(relative) = file.enclosed_name() else {
                    anyhow::bail!(
                        "{name} holds an entry that leaves the directory: {}",
                        file.name()
                    );
                };
                let target = output.join(relative);

                if let Some(parent) = target.parent() {
                    fs::create_dir_all(parent).context("failed to create dirs")?;
                }

                let mut out = fs::File::create(&target)
                    .with_context(|| format!("failed to create: {target:?}"))?;
                std::io::copy(&mut file, &mut out)
                    .with_context(|| format!("failed to restore: {target:?}"))?;
            }

            shards += 1;
        }

        if shards == 0 && skipped > 0 {
            let _ = fs::remove_dir_all(&output);
            anyhow::bail!(
                "no shard archives found, the remote does not hold the Pool layout. \
                 was the path pushed with another layout?"
            );
        }

        Ok(output)
    }

    /// The objects in the remote directory a pool push is about to update.
    fn remote_objects(&self, ctx: &HookContext) -> anyhow::Result<BTreeSet<String>> {
        let Some(target) = &ctx.target else {
            return Ok(BTreeSet::new());
        };

        Ok(ctx
            .dependencies
            .rclone
            .list(&target.location)?
            .into_iter()
            .filter(|entry| !entry.ends_with('/'))
            .collect())
    }

    /// Plans the push and builds only the shards that changed into a fresh
    /// directory, reporting what the marker should record and what to remove.
    pub(super) fn push_pool(
        &self,
        ctx: HookContext,
        cfg: &AppConfig,
    ) -> anyhow::Result<HookContext> {
        anyhow::ensure!(
            ctx.path.is_dir(),
            "layout Pool needs a directory, got: {:?}",
            ctx.path
        );

        let target = ctx
            .target
            .clone()
            .context("the Pool layout needs to know where the push is going")?;

        let source = match &ctx.source {
            Some(source) => source.clone(),
            None => std::sync::Arc::new(SourceFiles {
                current: crate::utils::Hash::scan(&ctx.path)
                    .context("failed to hash the source")?
                    .files,
                previous: None,
            }),
        };

        let exclude = self
            .build_exclude_set()
            .context("failed to build exclude set")?;
        let excluded = |path: &str| {
            exclude
                .as_ref()
                .is_some_and(|set| set.is_match(Path::new(path)))
        };

        let mut sizes = BTreeMap::new();
        for path in source.current.keys().filter(|path| !excluded(path)) {
            let size = fs::metadata(ctx.path.join(path))
                .with_context(|| format!("failed to read file: {path}"))?
                .len();
            sizes.insert(path.clone(), size);
        }

        let previous = target.state.clone().unwrap_or_default();
        let changed = auto::changed_since(&source.current, source.previous.as_ref())
            .map(|set| set.into_iter().filter(|path| !excluded(path)).collect());
        let recorded = previous
            .get(SHARDS_KEY)
            .and_then(|count| count.parse::<u32>().ok());

        let decision = auto::resolve(self.shards, &sizes, recorded, changed.as_ref())?;

        match decision.switch {
            Some(switch) => log_info!("auto: {switch}"),
            None if recorded != Some(decision.count) => {
                log_info!("using {} shards", decision.count)
            }
            None => {}
        }

        let present = self.remote_objects(&ctx)?;

        let plan = plan(&PlanInput {
            files: &source.current,
            exclude: exclude.as_ref(),
            count: decision.count,
            previous: &previous,
            present: &present,
            suffix: target.shape.object_suffix(),
            force: target.force,
        });

        let output = Self::scratch_dir(POOL_PREFIX, cfg)?;

        for (label, shard) in plan.shards.iter().filter(|(_, shard)| shard.changed) {
            let archive = output.join(shard_object(label, SHARD_SUFFIX));

            build_shard(&ctx.path, &shard.files, self.level, &archive)?;

            log_info!(
                "shard {label}: {} files, {} bytes",
                shard.files.len(),
                fs::metadata(&archive).map_or(0, |meta| meta.len())
            );
        }

        Ok(ctx.with_path(output).with_outcome(PayloadOutcome {
            state: plan.state,
            remove: plan.remove,
        }))
    }
}

/// What a push needs to know to plan.
pub struct PlanInput<'a> {
    /// Every file of the source and its SHA-256.
    pub files: &'a Files,
    /// Files a push leaves out.
    pub exclude: Option<&'a globset::GlobSet>,
    /// Number of shards.
    pub count: u32,
    /// State the last push left in the marker; empty when there is none.
    pub previous: &'a BTreeMap<String, String>,
    /// Objects in the remote directory right now.
    pub present: &'a BTreeSet<String>,
    /// What every shard object name ends with.
    pub suffix: &'a str,
    /// Rebuild everything.
    pub force: bool,
}

/// One non-empty shard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShardPlan {
    /// Its files, relative to the source, sorted.
    pub files: Vec<String>,
    /// What decides whether it changed.
    pub digest: String,
    /// Whether this push has to build and upload it.
    pub changed: bool,
}

/// What a push does with the shards.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    /// Every non-empty shard, by label.
    pub shards: BTreeMap<String, ShardPlan>,
    /// Objects of the last push that no longer have members.
    pub remove: Vec<String>,
    /// What the marker records afterwards: the count and each shard's digest.
    pub state: BTreeMap<String, String>,
}

fn digest(count: u32, files: &[(&String, &String)]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(format!("shard-v{FORMAT_VERSION}\n{count}\n").as_bytes());

    for (path, hash) in files {
        hasher.update(format!("{path}\0{hash}\n").as_bytes());
    }

    format!("{:x}", hasher.finalize())
}

/// Decides which shards to build and which objects to remove.
///
/// A shard changed when its digest differs from the marker's, when the count
/// differs from the marker's, when its object is missing from the remote, or
/// when `force` is set. An object is removed when the marker names a shard the
/// new partition no longer has.
pub fn plan(input: &PlanInput<'_>) -> Plan {
    let count = input.count;
    let mut members: BTreeMap<u32, Vec<(&String, &String)>> = BTreeMap::new();

    for (path, hash) in input.files {
        if input
            .exclude
            .is_some_and(|set| set.is_match(Path::new(path)))
        {
            continue;
        }

        members
            .entry(shard_of(path, count))
            .or_default()
            .push((path, hash));
    }

    let same_count = input.previous.get(SHARDS_KEY).map(String::as_str) == Some(&count.to_string());
    let mut shards = BTreeMap::new();
    let mut state = BTreeMap::from([(SHARDS_KEY.to_string(), count.to_string())]);

    for (index, files) in members {
        let label = shard_label(index, count);
        let key = format!("{SHARD_KEY_PREFIX}{label}");
        let digest = digest(count, &files);
        let present = input.present.contains(&shard_object(&label, input.suffix));
        let changed =
            input.force || !same_count || !present || input.previous.get(&key) != Some(&digest);

        state.insert(key, digest.clone());
        shards.insert(
            label,
            ShardPlan {
                files: files.into_iter().map(|(path, _)| path.clone()).collect(),
                digest,
                changed,
            },
        );
    }

    let remove = input
        .previous
        .keys()
        .filter_map(|key| key.strip_prefix(SHARD_KEY_PREFIX))
        .filter(|label| !shards.contains_key(*label))
        .map(|label| shard_object(label, input.suffix))
        .collect();

    Plan {
        shards,
        remove,
        state,
    }
}

/// Writes the shard archive of `files` (relative to `source`, already sorted)
/// to `output`, streaming one source file at a time.
///
/// The same files give the same bytes: entries come in the order given, with
/// the zip epoch as modification time and fixed permissions.
///
/// # Errors
/// Returns an error if a file cannot be read or the archive cannot be written.
pub fn build_shard(
    source: &Path,
    files: &[String],
    level: Option<i64>,
    output: &Path,
) -> anyhow::Result<()> {
    let file = fs::File::create(output)
        .with_context(|| format!("failed to create shard archive: {output:?}"))?;
    let mut zip = zip::ZipWriter::new(std::io::BufWriter::new(file));

    let options: zip::write::FileOptions<'_, ()> = zip::write::FileOptions::default()
        .compression_level(level)
        .compression_method(zip::CompressionMethod::Zstd)
        .last_modified_time(zip::DateTime::default())
        .unix_permissions(0o644);

    for relative in files {
        let path = source.join(relative);
        let mut input =
            fs::File::open(&path).with_context(|| format!("failed to read file: {path:?}"))?;

        zip.start_file(relative.replace('\\', "/"), options)
            .with_context(|| format!("failed to add file to shard: {relative}"))?;
        std::io::copy(&mut input, &mut zip)
            .with_context(|| format!("failed to write file to shard: {relative}"))?;
    }

    zip.finish()
        .context("failed to finish shard archive")?
        .flush()
        .context("failed to write shard archive")?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    fn files(entries: &[(&str, &str)]) -> Files {
        entries
            .iter()
            .map(|(path, hash)| (path.to_string(), hash.to_string()))
            .collect()
    }

    fn names(count: usize) -> Files {
        (0..count)
            .map(|i| (format!("region/r.{i}.mca"), format!("hash-{i}")))
            .collect()
    }

    struct Remote {
        previous: BTreeMap<String, String>,
        present: BTreeSet<String>,
    }

    impl Remote {
        fn empty() -> Self {
            Self {
                previous: BTreeMap::new(),
                present: BTreeSet::new(),
            }
        }

        /// What a push of `plan` leaves behind.
        fn after(plan: &Plan) -> Self {
            Self {
                previous: plan.state.clone(),
                present: plan
                    .shards
                    .keys()
                    .map(|label| shard_object(label, SHARD_SUFFIX))
                    .collect(),
            }
        }
    }

    fn plan_of(
        files: &Files,
        count: u32,
        remote: &Remote,
        exclude: Option<&globset::GlobSet>,
        force: bool,
    ) -> Plan {
        plan(&PlanInput {
            files,
            exclude,
            count,
            previous: &remote.previous,
            present: &remote.present,
            suffix: SHARD_SUFFIX,
            force,
        })
    }

    fn changed(plan: &Plan) -> Vec<&str> {
        plan.shards
            .iter()
            .filter(|(_, shard)| shard.changed)
            .map(|(label, _)| label.as_str())
            .collect()
    }

    // Assignment

    #[test]
    fn assignment_is_stable_and_inside_the_count() {
        assert_eq!(
            shard_of("region/r.0.0.mca", 16),
            shard_of("region/r.0.0.mca", 16)
        );
        assert!((0..100).all(|i| shard_of(&format!("f{i}"), 16) < 16));
    }

    #[test]
    fn a_backslash_gives_the_same_shard_as_a_slash() {
        assert_eq!(
            shard_of(r"region\r.0.0.mca", 16),
            shard_of("region/r.0.0.mca", 16)
        );
    }

    #[test]
    fn one_shard_holds_everything() {
        assert!((0..100).all(|i| shard_of(&format!("f{i}"), 1) == 0));
    }

    #[test]
    fn ten_thousand_paths_spread_over_sixteen_shards() {
        let mut sizes = [0u32; 16];

        for i in 0..10_000 {
            sizes[shard_of(&format!("region/r.{i}.mca"), 16) as usize] += 1;
        }

        // 625 each on average, a standard deviation of about 24.
        assert!(sizes.iter().all(|&n| (500..=750).contains(&n)), "{sizes:?}");
    }

    #[test]
    fn labels_are_padded_to_three_digits_or_what_the_count_needs() {
        assert_eq!(shard_label(7, 16), "007");
        assert_eq!(shard_label(7, 1000), "007");
        assert_eq!(shard_label(7, 1024), "0007");
        assert_eq!(shard_object("007", ".zip.enc"), "shard-007.zip.enc");
    }

    // Planning

    #[test]
    fn a_first_push_builds_every_non_empty_shard() {
        let files = names(40);
        let plan = plan_of(&files, 16, &Remote::empty(), None, false);

        assert_eq!(changed(&plan).len(), plan.shards.len());
        assert!(plan.shards.len() > 1 && plan.shards.len() <= 16);
        assert_eq!(plan.state[SHARDS_KEY], "16");
        assert!(plan.remove.is_empty());
    }

    #[test]
    fn nothing_changed_builds_nothing() {
        let files = names(40);
        let remote = Remote::after(&plan_of(&files, 16, &Remote::empty(), None, false));

        assert!(changed(&plan_of(&files, 16, &remote, None, false)).is_empty());
    }

    #[test]
    fn one_changed_file_builds_one_shard() {
        let mut files = names(40);
        let remote = Remote::after(&plan_of(&files, 16, &Remote::empty(), None, false));

        files.insert("region/r.3.mca".into(), "changed".into());

        let plan = plan_of(&files, 16, &remote, None, false);

        assert_eq!(
            changed(&plan),
            [shard_label(shard_of("region/r.3.mca", 16), 16)]
        );
    }

    #[test]
    fn an_added_file_builds_one_shard() {
        let mut files = names(40);
        let remote = Remote::after(&plan_of(&files, 16, &Remote::empty(), None, false));

        files.insert("new.dat".into(), "n".into());

        assert_eq!(changed(&plan_of(&files, 16, &remote, None, false)).len(), 1);
    }

    #[test]
    fn a_missing_object_is_rebuilt_even_when_its_digest_matches() {
        let files = names(40);
        let mut remote = Remote::after(&plan_of(&files, 16, &Remote::empty(), None, false));
        let gone = remote.present.iter().next().unwrap().clone();
        remote.present.remove(&gone);

        let plan = plan_of(&files, 16, &remote, None, false);

        assert_eq!(changed(&plan).len(), 1);
        assert!(gone.contains(changed(&plan)[0]));
    }

    #[test]
    fn force_rebuilds_everything() {
        let files = names(40);
        let remote = Remote::after(&plan_of(&files, 16, &Remote::empty(), None, false));
        let plan = plan_of(&files, 16, &remote, None, true);

        assert_eq!(changed(&plan).len(), plan.shards.len());
    }

    #[test]
    fn a_new_count_rebuilds_all_and_removes_the_old_partition() {
        let files = names(200);
        let remote = Remote::after(&plan_of(&files, 16, &Remote::empty(), None, false));
        let plan = plan_of(&files, 8, &remote, None, false);

        assert_eq!(changed(&plan).len(), plan.shards.len());
        assert_eq!(plan.state[SHARDS_KEY], "8");
        assert!(plan.remove.contains(&"shard-008.zip".to_string()));
        assert!(plan.remove.contains(&"shard-015.zip".to_string()));
        assert!(plan.remove.iter().all(|object| {
            let label = object.trim_start_matches("shard-").trim_end_matches(".zip");
            !plan.shards.contains_key(label)
        }));
    }

    #[test]
    fn a_wider_label_makes_the_old_names_obsolete() {
        let files = names(2000);
        let remote = Remote::after(&plan_of(&files, 1024, &Remote::empty(), None, false));
        let plan = plan_of(&files, 8, &remote, None, false);

        assert!(plan.remove.iter().any(|object| object == "shard-0000.zip"));
    }

    #[test]
    fn an_excluded_file_leaves_every_shard_and_only_its_own_is_rebuilt() {
        let files = names(40);
        let remote = Remote::after(&plan_of(&files, 16, &Remote::empty(), None, false));
        let exclude = globset::GlobSetBuilder::new()
            .add(globset::Glob::new("region/r.3.mca").unwrap())
            .build()
            .unwrap();

        let plan = plan_of(&files, 16, &remote, Some(&exclude), false);

        assert!(
            plan.shards
                .values()
                .all(|shard| !shard.files.contains(&"region/r.3.mca".to_string()))
        );
        assert_eq!(
            changed(&plan),
            [shard_label(shard_of("region/r.3.mca", 16), 16)]
        );
    }

    #[test]
    fn a_shard_that_lost_its_last_file_is_removed_and_the_rest_untouched() {
        let mut files = names(40);
        let remote = Remote::after(&plan_of(&files, 16, &Remote::empty(), None, false));
        let emptied = shard_of("region/r.0.mca", 16);
        files.retain(|path, _| shard_of(path, 16) != emptied);

        let plan = plan_of(&files, 16, &remote, None, false);

        assert_eq!(
            plan.remove,
            [shard_object(&shard_label(emptied, 16), SHARD_SUFFIX)]
        );
        assert!(changed(&plan).is_empty());
    }

    #[test]
    fn the_encryption_suffix_names_the_objects() {
        let files = files(&[("a", "1")]);
        let plan = plan(&PlanInput {
            files: &files,
            exclude: None,
            count: 4,
            previous: &BTreeMap::new(),
            present: &BTreeSet::new(),
            suffix: ".zip.enc",
            force: false,
        });
        let label = shard_label(shard_of("a", 4), 4);
        let stale = BTreeMap::from([(format!("{SHARD_KEY_PREFIX}999"), "d".to_string())]);
        let again = super::plan(&PlanInput {
            files: &files,
            exclude: None,
            count: 4,
            previous: &stale,
            present: &BTreeSet::from([shard_object(&label, ".zip.enc")]),
            suffix: ".zip.enc",
            force: false,
        });

        assert!(plan.shards.contains_key(&label));
        assert_eq!(again.remove, ["shard-999.zip.enc"]);
    }

    // Building

    fn source() -> (tempfile::TempDir, Vec<String>) {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("region")).unwrap();
        fs::write(dir.path().join("level.dat"), b"level").unwrap();
        fs::write(dir.path().join("region/r.0.0.mca"), vec![7u8; 4096]).unwrap();
        fs::write(dir.path().join("empty"), b"").unwrap();
        fs::write(dir.path().join("with space ñ.txt"), b"hola").unwrap();

        let mut files = vec![
            "empty".to_string(),
            "level.dat".to_string(),
            "region/r.0.0.mca".to_string(),
            "with space ñ.txt".to_string(),
        ];
        files.sort();

        (dir, files)
    }

    #[test]
    fn building_twice_gives_the_same_bytes() {
        let (dir, files) = source();
        let out = tempfile::tempdir().unwrap();

        build_shard(dir.path(), &files, Some(3), &out.path().join("a.zip")).unwrap();
        // A later modification time must not leak into the archive.
        std::thread::sleep(std::time::Duration::from_millis(1100));
        fs::write(dir.path().join("level.dat"), b"level").unwrap();
        build_shard(dir.path(), &files, Some(3), &out.path().join("b.zip")).unwrap();

        assert_eq!(
            fs::read(out.path().join("a.zip")).unwrap(),
            fs::read(out.path().join("b.zip")).unwrap()
        );
    }

    #[test]
    fn a_shard_round_trips() {
        let (dir, files) = source();
        let out = tempfile::tempdir().unwrap();
        let archive = out.path().join("s.zip");

        build_shard(dir.path(), &files, None, &archive).unwrap();

        let mut zip = zip::ZipArchive::new(fs::File::open(&archive).unwrap()).unwrap();
        let mut restored = BTreeMap::new();

        for i in 0..zip.len() {
            let mut entry = zip.by_index(i).unwrap();
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).unwrap();
            restored.insert(entry.name().to_string(), bytes);
        }

        assert_eq!(restored.keys().cloned().collect::<Vec<_>>(), files);
        assert_eq!(restored["level.dat"], b"level");
        assert_eq!(restored["region/r.0.0.mca"], vec![7u8; 4096]);
        assert!(restored["empty"].is_empty());
        assert_eq!(restored["with space ñ.txt"], b"hola");
    }

    /// Peak resident memory of this process in KiB (Linux).
    fn peak_kib() -> u64 {
        fs::read_to_string("/proc/self/status")
            .unwrap()
            .lines()
            .find_map(|line| line.strip_prefix("VmHWM:"))
            .and_then(|rest| rest.split_whitespace().next())
            .and_then(|kib| kib.parse().ok())
            .unwrap()
    }

    /// Run alone: `cargo test --bin rcloud peak_memory -- --ignored --nocapture`.
    #[test]
    #[ignore = "measures the whole process, run it on its own"]
    fn building_a_200_mib_shard_stays_far_below_its_size() {
        let dir = tempfile::tempdir().unwrap();
        let mut files = Vec::new();
        let mut state = 0x9E37_79B9_7F4A_7C15u64;
        let mut chunk = vec![0u8; 1024 * 1024];

        for i in 0..200 {
            for byte in chunk.iter_mut() {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                *byte = state as u8;
            }

            let name = format!("f{i:03}.bin");
            fs::write(dir.path().join(&name), &chunk).unwrap();
            files.push(name);
        }

        drop(chunk);
        let before = peak_kib();
        let out = dir.path().join("shard.zip");

        build_shard(dir.path(), &files, Some(3), &out).unwrap();

        let after = peak_kib();
        println!(
            "peak before: {} MiB, after: {} MiB, shard: {} MiB",
            before / 1024,
            after / 1024,
            fs::metadata(&out).unwrap().len() / (1024 * 1024)
        );

        assert!(
            after - before < 64 * 1024,
            "the build grew the peak by {} MiB",
            (after - before) / 1024
        );
    }
}
