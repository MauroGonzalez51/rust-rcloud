//! Every interaction that asks the user something on the terminal, as adapters
//! for the [`ports`](crate::ports) the engine needs, plus the interactive
//! pickers the commands share.
//!
//! - `adapters`: the password prompt and the metadata resolver.
//! - `pickers`: path, remote, path selection and tags.
//! - [`hooks`]: choosing the hooks of a path and configuring each one.

mod adapters;
mod cancel;
pub mod hooks;
mod pickers;
mod terminal;

pub use adapters::{InteractivePasswordProvider, PromptConfirmer, PromptMetadataResolver};
pub use cancel::is_cancelled;
pub use hooks::{HookBuilder, HookBuilderSharedConfigTrait, HookBuilderTrait};
pub use pickers::{TagOption, path, remote, select};
pub use terminal::missing_terminal;
