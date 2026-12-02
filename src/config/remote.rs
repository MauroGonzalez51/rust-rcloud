use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// rclone feature flags that together mean a backend can store, and give
/// back, the custom key/value metadata rcloud attaches to remote objects.
pub const METADATA_FEATURES: [&str; 3] = ["UserMetadata", "ReadMetadata", "WriteMetadata"];

/// A configured rclone remote.
///
/// `remote_name` must match the name of a remote already configured in
/// `rclone` itself; rcloud only records the reference.
#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct Remote {
    /// Stable unique id (UUID v4).
    pub id: String,
    /// Name of the rclone remote (as known to `rclone`).
    pub remote_name: String,
    /// Provider label (e.g. "drive", "s3"), informational.
    pub provider: String,
    /// Names of the rclone features the backend reports as supported
    /// (`rclone backend features`). Empty means never detected.
    #[serde(default)]
    pub supported_features: BTreeSet<String>,
}

impl Remote {
    /// Whether the backend stores custom object metadata. A remote whose
    /// features were never detected counts as unsupported.
    pub fn supports_metadata(&self) -> bool {
        METADATA_FEATURES
            .iter()
            .all(|feature| self.supported_features.contains(*feature))
    }
}
