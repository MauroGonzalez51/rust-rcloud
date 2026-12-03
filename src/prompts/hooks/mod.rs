//! Choosing hooks for a path and setting each one up.

mod builder;
mod configs;
mod declare;

pub use builder::{HookBuilder, HookBuilderSharedConfigTrait, HookBuilderTrait};
pub use declare::declare_hooks;
