//! Every interaction that asks the user something on the terminal, as adapters
//! for the [`ports`](crate::ports) the engine needs, plus the interactive
//! pickers the commands share.

mod cancel;
mod hook_builder;
mod hook_configs;
pub mod hooks;
mod metadata;
mod password;
pub mod path;
pub mod remote;
pub mod select;
mod tags;

pub use cancel::is_cancelled;
pub use hook_builder::{HookBuilder, HookBuilderSharedConfigTrait, HookBuilderTrait};
pub use metadata::PromptMetadataResolver;
pub use password::InteractivePasswordProvider;
pub use tags::TagOption;
