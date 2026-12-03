//! Terminal adapters for the [`ports`](crate::ports) the engine needs.

mod metadata;
mod password;

pub use metadata::PromptMetadataResolver;
pub use password::InteractivePasswordProvider;
