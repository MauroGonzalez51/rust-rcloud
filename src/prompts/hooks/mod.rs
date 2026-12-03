//! Choosing hooks for a path and setting each one up.

mod builder;
mod configs;
mod declare;
mod shards;

pub use builder::{HookBuilder, HookBuilderSharedConfigTrait, HookBuilderTrait};
pub use declare::declare_hooks;
pub use shards::declare_shards;
