pub mod app;
pub mod hook_config;
pub mod prelude;
pub mod store;

// The entries live in `store`; their old paths keep working.
pub use store::{path_config, registry, remote};
