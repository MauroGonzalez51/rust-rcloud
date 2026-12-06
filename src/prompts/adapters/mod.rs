//! Terminal adapters for the [`ports`](crate::ports) the engine needs.

mod confirm;
mod metadata;
mod password;

pub use confirm::PromptConfirmer;
pub use metadata::PromptMetadataResolver;
pub use password::InteractivePasswordProvider;
