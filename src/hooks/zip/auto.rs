//! The shard count `Auto` picks, worked out locally.
//!
//! Keeping the current count uploads only the shards a push dirties; changing
//! it uploads everything. So a better count is worth taking only when what it
//! saves on typical pushes repays that full upload within a few of them. The
//! changed files of this push stand for a typical one.

use super::{
    pool::shard_of,
    shards::{Shards, recommended},
};
use crate::utils::hash::Files;
use std::collections::{BTreeMap, BTreeSet};

/// A switch must repay its full re-upload within this many typical pushes.
const REPAY_WITHIN_PUSHES: u128 = 5;
/// Counts `Auto` considers.
const CANDIDATES: [u32; 5] = [4, 8, 16, 32, 64];

/// A change of count and why.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Switch {
    pub from: u32,
    pub to: u32,
    /// Bytes a typical push uploads less with the new count.
    pub saving: u64,
}

/// `bytes` in the largest unit that keeps it above 1.
fn human(bytes: u64) -> String {
    const KIB: f64 = 1024.0;

    match bytes as f64 {
        size if size >= KIB * KIB => format!("{:.1} MiB", size / (KIB * KIB)),
        size if size >= KIB => format!("{:.1} KiB", size / KIB),
        size => format!("{size} B"),
    }
}

impl std::fmt::Display for Switch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "shards {} -> {}: a typical push uploads about {} less",
            self.from,
            self.to,
            human(self.saving)
        )
    }
}

/// The count to use and whether it replaces the one on the remote.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Decision {
    pub count: u32,
    pub switch: Option<Switch>,
}

impl Decision {
    fn keep(count: u32) -> Self {
        Self {
            count,
            switch: None,
        }
    }
}

/// The files that differ from the last sync, `None` when there is no last
/// sync to compare with. Deleted files count: they dirty their shard too.
pub fn changed_since(current: &Files, previous: Option<&Files>) -> Option<BTreeSet<String>> {
    let previous = previous?;
    let mut changed: BTreeSet<String> = current
        .iter()
        .filter(|(path, hash)| previous.get(*path) != Some(*hash))
        .map(|(path, _)| path.clone())
        .collect();

    changed.extend(
        previous
            .keys()
            .filter(|path| !current.contains_key(*path))
            .cloned(),
    );

    Some(changed)
}

/// Bytes a push uploads with `count` shards when `changed` files changed: every
/// shard holding one of them, whole.
fn upload_bytes(sizes: &BTreeMap<String, u64>, changed: &BTreeSet<String>, count: u32) -> u64 {
    let dirty: BTreeSet<u32> = changed.iter().map(|path| shard_of(path, count)).collect();

    sizes
        .iter()
        .filter(|(path, _)| dirty.contains(&shard_of(path, count)))
        .map(|(_, size)| size)
        .sum()
}

/// The count for this push.
///
/// - A fixed count is used as is (it must be valid).
/// - `Auto` with no count on the remote starts from the recommendation.
/// - `Auto` with one keeps it, unless another candidate saves enough per
///   typical push to repay a full re-upload within a few pushes. With nothing
///   changed there is nothing to learn from, so it keeps it.
///
/// `sizes` are the included files and their sizes, `current` the count the
/// remote marker records, `changed` what differs from the last sync.
///
/// # Errors
/// Returns an error if a fixed count is outside the allowed range.
pub fn resolve(
    setting: Shards,
    sizes: &BTreeMap<String, u64>,
    current: Option<u32>,
    changed: Option<&BTreeSet<String>>,
) -> anyhow::Result<Decision> {
    if let Shards::Count(count) = setting.validated()? {
        return Ok(Decision::keep(count));
    }

    let total: u64 = sizes.values().sum();

    let Some(current) = current else {
        return Ok(Decision::keep(recommended(total)));
    };

    let Some(changed) = changed.filter(|changed| !changed.is_empty()) else {
        return Ok(Decision::keep(current));
    };

    let now = upload_bytes(sizes, changed, current);

    let best = CANDIDATES
        .into_iter()
        .filter(|candidate| *candidate != current)
        .map(|candidate| {
            (
                candidate,
                now.saturating_sub(upload_bytes(sizes, changed, candidate)),
            )
        })
        .max_by_key(|(candidate, saving)| (*saving, std::cmp::Reverse(*candidate)));

    Ok(match best {
        Some((to, saving)) if u128::from(saving) * REPAY_WITHIN_PUSHES > u128::from(total) => {
            Decision {
                count: to,
                switch: Some(Switch {
                    from: current,
                    to,
                    saving,
                }),
            }
        }
        _ => Decision::keep(current),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIB: u64 = 1024 * 1024;

    fn world(files: usize, size: u64) -> BTreeMap<String, u64> {
        (0..files)
            .map(|i| (format!("region/r.{i}.mca"), size))
            .collect()
    }

    fn changed(paths: &[&str]) -> BTreeSet<String> {
        paths.iter().map(|p| p.to_string()).collect()
    }

    #[test]
    fn a_first_push_uses_the_recommendation() {
        let sizes = world(640, MIB);

        let decision = resolve(Shards::Auto, &sizes, None, None).unwrap();

        assert_eq!(decision, Decision::keep(recommended(640 * MIB)));
        assert_eq!(decision.count, 32);
    }

    #[test]
    fn no_change_keeps_the_recorded_count() {
        let sizes = world(640, MIB);

        assert_eq!(
            resolve(Shards::Auto, &sizes, Some(4), None).unwrap(),
            Decision::keep(4)
        );
        assert_eq!(
            resolve(Shards::Auto, &sizes, Some(4), Some(&BTreeSet::new())).unwrap(),
            Decision::keep(4)
        );
    }

    #[test]
    fn one_push_that_would_not_repay_the_reupload_does_not_switch() {
        // 640 MiB in 16 shards of 40: one dirty shard is 40 MiB. Even at 64
        // shards (10 MiB) the 30 MiB saved, five times over, is below the 640
        // MiB a re-partition uploads.
        let sizes = world(640, MIB);

        let decision = resolve(
            Shards::Auto,
            &sizes,
            Some(16),
            Some(&changed(&["region/r.3.mca"])),
        )
        .unwrap();

        assert_eq!(decision, Decision::keep(16));
    }

    #[test]
    fn a_count_that_repays_itself_is_taken_and_explained() {
        // The same world in 4 shards of 160: a one-file change uploads 160 MiB,
        // and 64 shards would upload about 10, so 150 MiB * 5 beats 640 MiB.
        let sizes = world(640, MIB);

        let decision = resolve(
            Shards::Auto,
            &sizes,
            Some(4),
            Some(&changed(&["region/r.3.mca"])),
        )
        .unwrap();

        let switch = decision.switch.expect("a switch");
        assert_eq!((switch.from, switch.to), (4, decision.count));
        assert!(decision.count > 4);
        assert!(switch.saving > 100 * MIB);
        assert!(switch.to_string().contains("4 -> "), "{switch}");
    }

    #[test]
    fn sizes_are_shown_in_a_unit_that_is_not_zero() {
        assert_eq!(human(10), "10 B");
        assert_eq!(human(1536), "1.5 KiB");
        assert_eq!(human(3 * MIB), "3.0 MiB");
    }

    #[test]
    fn a_fixed_count_never_switches() {
        let sizes = world(640, MIB);

        let decision = resolve(
            Shards::Count(4),
            &sizes,
            Some(4),
            Some(&changed(&["region/r.3.mca"])),
        )
        .unwrap();

        assert_eq!(decision, Decision::keep(4));
    }

    #[test]
    fn a_fixed_count_outside_the_range_is_an_error() {
        assert!(resolve(Shards::Count(0), &BTreeMap::new(), None, None).is_err());
        assert!(resolve(Shards::Count(2000), &BTreeMap::new(), None, None).is_err());
    }

    #[test]
    fn the_changed_files_are_those_that_differ_from_the_last_sync() {
        let files = |entries: &[(&str, &str)]| -> Files {
            entries
                .iter()
                .map(|(p, h)| (p.to_string(), h.to_string()))
                .collect()
        };
        let previous = files(&[("a", "1"), ("b", "2"), ("gone", "3")]);
        let current = files(&[("a", "1"), ("b", "changed"), ("new", "4")]);

        assert_eq!(
            changed_since(&current, Some(&previous)),
            Some(changed(&["b", "gone", "new"]))
        );
        assert_eq!(changed_since(&current, None), None);
    }
}
