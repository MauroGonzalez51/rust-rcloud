//! What the engine reads and writes on the local side: the manifest of the last
//! sync, its diff against the files now, and the file moves of push and pull.

pub mod diff;
pub mod fs_operations;
pub mod manifest;

pub use fs_operations::{find_downloaded, rename_within, restore_to};
