//! Asking how many shards a Pool path uses.
//!
//! Kept apart from the hook builder because the recommendation needs the size
//! of the source, which only `path add` and `path edit` know.

use crate::{
    config::prelude::HookConfig,
    hooks::prelude::{Shards, ZipLayout},
    hooks::zip::shards::{MAX_SHARDS, MIN_SHARDS, recommended},
};
use anyhow::Context;
use inquire::{CustomType, Select, validator::Validation};
use std::path::Path;

/// What the user can pick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Choice {
    Auto,
    Recommended(u32),
    Custom,
}

impl std::fmt::Display for Choice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Choice::Auto => write!(f, "Auto (rcloud picks the count on every push)"),
            Choice::Recommended(count) => write!(f, "{count} shards (recommended for this size)"),
            Choice::Custom => write!(f, "Another count"),
        }
    }
}

/// The setting a choice stands for. `custom` is the number typed for
/// [`Choice::Custom`].
fn setting(choice: Choice, custom: Option<u32>) -> anyhow::Result<Shards> {
    match (choice, custom) {
        (Choice::Auto, _) => Ok(Shards::Auto),
        (Choice::Recommended(count), _) => Shards::count(count),
        (Choice::Custom, Some(count)) => Shards::count(count),
        (Choice::Custom, None) => anyhow::bail!("no shard count given"),
    }
}

/// Total size of the files under `path`, 0 when it cannot be read.
fn size_of(path: &Path) -> u64 {
    walkdir::WalkDir::new(path)
        .into_iter()
        .filter_map(Result::ok)
        .filter_map(|entry| entry.metadata().ok())
        .filter(|meta| meta.is_file())
        .map(|meta| meta.len())
        .sum()
}

/// Asks for the shard setting of every Pool hook in `push`, showing the count
/// recommended for `source`.
///
/// # Errors
/// Returns an error if a prompt fails.
pub fn declare_shards(push: &mut [HookConfig], source: &Path) -> anyhow::Result<()> {
    let size = size_of(source);

    for hook in push.iter_mut() {
        let HookConfig::Zip(zip) = hook else { continue };

        if zip.layout != ZipLayout::Pool {
            continue;
        }

        let suggested = recommended(size);

        let choice = Select::new(
            "Shards",
            vec![Choice::Recommended(suggested), Choice::Auto, Choice::Custom],
        )
        .with_help_message(
            "fewer shards means fewer remote objects, more shards means less to upload per change",
        )
        .prompt()
        .context("failed to get the shard setting")?;

        let custom = match choice {
            Choice::Custom => Some(
                CustomType::<u32>::new("Shard count")
                    .with_default(suggested)
                    .with_error_message("Enter a whole number")
                    .with_validator(|count: &u32| {
                        Ok(match (MIN_SHARDS..=MAX_SHARDS).contains(count) {
                            true => Validation::Valid,
                            false => Validation::Invalid(
                                format!("Enter a number from {MIN_SHARDS} to {MAX_SHARDS}").into(),
                            ),
                        })
                    })
                    .prompt()
                    .context("failed to get the shard count")?,
            ),
            _ => None,
        };

        zip.shards = setting(choice, custom)?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_answer_maps_to_its_setting() {
        assert_eq!(setting(Choice::Auto, None).unwrap(), Shards::Auto);
        assert_eq!(
            setting(Choice::Recommended(32), None).unwrap(),
            Shards::Count(32)
        );
        assert_eq!(setting(Choice::Custom, Some(7)).unwrap(), Shards::Count(7));
    }

    #[test]
    fn an_out_of_range_or_missing_count_is_rejected() {
        assert!(setting(Choice::Custom, Some(0)).is_err());
        assert!(setting(Choice::Custom, Some(1025)).is_err());
        assert!(setting(Choice::Custom, None).is_err());
    }

    #[test]
    fn the_size_counts_every_file_under_the_source() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("sub")).unwrap();
        std::fs::write(dir.path().join("a"), [0u8; 10]).unwrap();
        std::fs::write(dir.path().join("sub/b"), [0u8; 5]).unwrap();

        assert_eq!(size_of(dir.path()), 15);
        assert_eq!(size_of(&dir.path().join("missing")), 0);
    }
}
