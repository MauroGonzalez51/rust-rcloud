//! The sync engine: push, pull, state on the remote, and everything they need,
//! with no knowledge of how the user is asked or shown anything.
//!
//! It depends on `hooks`, `config` and `ports`, never on `cli`, `prompts` or a
//! UI crate (an architecture test enforces it). Collaborators arrive as
//! [`EngineDeps`], built once in `cli::run`.
//!
//! - [`sync`]: push, pull and what gates them (hash, force, hooks).
//! - [`remote`]: where a payload lives, its name, and the state kept there.
//! - [`local`]: the manifest, its diff and the file moves.
//!
//! The names below are re-exported here, so callers say `engine::push`,
//! `engine::marker`, `engine::manifest`, whichever folder holds them.

pub mod deps;
pub mod local;
pub mod metadata;
pub mod remote;
pub mod status;
pub mod sync;

pub use deps::EngineDeps;
// Re-exported for the library API and its tests; the binary uses only some.
#[allow(unused_imports)]
pub use local::{diff, find_downloaded, fs_operations, manifest, rename_within, restore_to};
pub use metadata::{USER_METADATA_PREFIX, ensure_unique, parse_entry, user_metadata};
#[allow(unused_imports)]
pub use remote::{
    RemoteLocation, compute_remote_filename, files_layout, location, marker,
    resolve_remote_filename, state,
};
#[allow(unused_imports)]
pub use sync::{
    ForceResult, HASH_METADATA_KEY, check_hooks, clean, execute_hooks, force, options, pull, push,
    upload, upload_in_phases,
};
