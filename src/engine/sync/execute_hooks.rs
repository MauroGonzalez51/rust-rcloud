use crate::{
    config::prelude::{AppConfig, HookConfig},
    hooks::prelude::HookContext,
    log_debug,
};
use anyhow::Context;

/// Executes a sequence of hooks over a given hook context, returning the final context.
///
/// # Parameters
/// - `context`: The initial `HookContext` to process.
/// - `hooks`: Slice of `HookConfig` representing the hooks to apply.
///
/// # Returns
/// An `anyhow::Result<HookContext>` containing the processed context after all hooks have been applied.
///
/// # Example
/// ```rust, ignore
/// let context = HookContext::new(some_path);
/// let hooks: Vec<HookConfig> = path_config.hooks.push.clone();
/// let result = execute_hooks(context, &hooks)?;
/// ```
pub fn execute_hooks(
    mut context: HookContext,
    hooks: &[HookConfig],
    config: &AppConfig,
) -> anyhow::Result<HookContext> {
    log_debug!("executing hooks: {:?}", hooks);

    let mut progress = None;
    if !hooks.is_empty()
        && let Some(observer) = &context.dependencies.progress
    {
        let total = u64::try_from(hooks.len()).context("too many hooks to show progress")?;
        progress = Some(observer.hook_sequence(total));
    }

    for (index, hook) in hooks.iter().enumerate() {
        log_debug!("executing hook: {}", hook.hook_type());

        if let Some(progress) = &progress {
            let position = u64::try_from(index + 1).context("too many hooks to show progress")?;
            progress.set_hook(position, &hook.hook_type().to_string());
        }

        context = hook.process(context, config)?;
    }

    Ok(context)
}
