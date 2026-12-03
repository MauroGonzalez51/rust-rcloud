//! The sync engine: push, pull, state on the remote, and everything they need,
//! with no knowledge of how the user is asked or shown anything.
//!
//! It depends on `hooks`, `config` and `ports`, never on `cli`, `prompts` or a
//! UI crate (an architecture test enforces it). Collaborators arrive as
//! [`EngineDeps`], built once in `cli::run`.

pub mod check_hooks;
pub mod compute_remote_filename;
pub mod deps;
pub mod diff;
pub mod execute_hooks;
pub mod fs_operations;
pub mod location;
pub mod manifest;
pub mod marker;
pub mod metadata;
pub mod options;
pub mod pull;
pub mod push;
pub mod remote;
pub mod state;
pub mod status;

pub use check_hooks::check_hooks;
#[allow(unused_imports)]
pub use compute_remote_filename::{compute_remote_filename, files_layout, resolve_remote_filename};
pub use deps::EngineDeps;
pub use execute_hooks::execute_hooks;
pub use fs_operations::{find_downloaded, rename_within, restore_to};
pub use location::RemoteLocation;
pub use metadata::{USER_METADATA_PREFIX, ensure_unique, parse_entry, user_metadata};
pub use options::{ForceResult, HASH_METADATA_KEY, clean, force};
pub use pull::pull;
pub use push::push;
