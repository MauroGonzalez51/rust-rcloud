//! Where a payload lives on the remote, its name, and the state kept there.

pub mod location;
pub mod lookup;
pub mod marker;
pub mod naming;
pub mod state;

pub use location::RemoteLocation;
pub use lookup::Utils;
#[allow(unused_imports)]
pub use naming::{compute_remote_filename, files_layout, resolve_remote_filename};
