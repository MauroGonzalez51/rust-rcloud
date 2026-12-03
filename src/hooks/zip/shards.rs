//! How many shards the Pool layout splits a directory into.

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Fewest and most shards a fixed count may name.
pub const MIN_SHARDS: u32 = 1;
pub const MAX_SHARDS: u32 = 1024;

/// What `Auto` aims for per shard.
const TARGET_SHARD_BYTES: u64 = 32 * 1024 * 1024;
/// Range `Auto` and the recommendation stay inside.
const AUTO_MIN: u32 = 4;
const AUTO_MAX: u32 = 64;

/// The shard setting of a Pool path: a fixed count the user chose, or `Auto`,
/// which rcloud works out on every push.
///
/// Stored as `16` or `"auto"`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Shards {
    #[default]
    Auto,
    Count(u32),
}

impl Shards {
    /// A fixed count, checked against [`MIN_SHARDS`]..=[`MAX_SHARDS`].
    ///
    /// # Errors
    /// Returns an error naming the allowed range.
    pub fn count(count: u32) -> anyhow::Result<Self> {
        Self::Count(count).validated()
    }

    /// `self` when a fixed count is inside the allowed range. The registry can
    /// be edited by hand, so push checks again.
    ///
    /// # Errors
    /// Returns an error naming the allowed range.
    pub fn validated(self) -> anyhow::Result<Self> {
        match self {
            Self::Count(count) if !(MIN_SHARDS..=MAX_SHARDS).contains(&count) => {
                anyhow::bail!("shards must be between {MIN_SHARDS} and {MAX_SHARDS}, got {count}")
            }
            _ => Ok(self),
        }
    }
}

impl std::fmt::Display for Shards {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Auto => write!(f, "auto"),
            Self::Count(count) => write!(f, "{count}"),
        }
    }
}

impl Serialize for Shards {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Auto => serializer.serialize_str("auto"),
            Self::Count(count) => serializer.serialize_u32(*count),
        }
    }
}

impl<'de> Deserialize<'de> for Shards {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Stored {
            Count(u32),
            Text(String),
        }

        match Stored::deserialize(deserializer)? {
            Stored::Count(count) => Ok(Self::Count(count)),
            Stored::Text(text) if text.eq_ignore_ascii_case("auto") => Ok(Self::Auto),
            Stored::Text(text) => Err(serde::de::Error::custom(format!(
                "shards must be a number or \"auto\", got \"{text}\""
            ))),
        }
    }
}

/// The count to suggest for a source of `total_bytes`: about 32 MiB per shard,
/// a power of two, between 4 and 64. `Auto` starts from the same value.
pub fn recommended(total_bytes: u64) -> u32 {
    let wanted = total_bytes.div_ceil(TARGET_SHARD_BYTES).max(1);

    (wanted.next_power_of_two().min(u64::from(AUTO_MAX)) as u32).clamp(AUTO_MIN, AUTO_MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIB: u64 = 1024 * 1024;

    #[test]
    fn a_count_round_trips_as_a_number_and_auto_as_a_string() {
        assert_eq!(serde_json::to_string(&Shards::Count(16)).unwrap(), "16");
        assert_eq!(serde_json::to_string(&Shards::Auto).unwrap(), "\"auto\"");
        assert_eq!(
            serde_json::from_str::<Shards>("16").unwrap(),
            Shards::Count(16)
        );
        assert_eq!(
            serde_json::from_str::<Shards>("\"auto\"").unwrap(),
            Shards::Auto
        );
        assert_eq!(
            serde_json::from_str::<Shards>("\"Auto\"").unwrap(),
            Shards::Auto
        );
    }

    #[test]
    fn anything_else_is_rejected() {
        assert!(serde_json::from_str::<Shards>("\"many\"").is_err());
        assert!(serde_json::from_str::<Shards>("-1").is_err());
        assert!(serde_json::from_str::<Shards>("1.5").is_err());
    }

    #[test]
    fn a_count_outside_1_to_1024_is_rejected() {
        assert!(Shards::count(0).is_err());
        assert!(Shards::count(1025).is_err());
        assert_eq!(Shards::count(1).unwrap(), Shards::Count(1));
        assert_eq!(Shards::count(1024).unwrap(), Shards::Count(1024));
        assert!(Shards::Count(0).validated().is_err());
        assert!(Shards::Auto.validated().is_ok());
    }

    #[test]
    fn the_default_is_auto() {
        assert_eq!(Shards::default(), Shards::Auto);
    }

    #[test]
    fn the_recommendation_is_a_power_of_two_between_4_and_64() {
        assert_eq!(recommended(0), 4);
        assert_eq!(recommended(10 * MIB), 4);
        assert_eq!(recommended(130 * MIB), 8);
        assert_eq!(recommended(1004 * MIB), 32);
        assert_eq!(recommended(10_000 * MIB), 64);
        assert_eq!(recommended(u64::MAX), 64);
    }
}
