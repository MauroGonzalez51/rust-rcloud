use crate::{
    config::prelude::{HookConfig, HookExecType, Hooks},
    hooks::prelude::HookBuilder,
};
use anyhow::Context;
use inquire::Select;

/// An entry of the hook list: a hook to add, or the way out of the loop.
enum HookChoice {
    Stop(&'static str),
    Hook(Hooks),
}

impl std::fmt::Display for HookChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HookChoice::Stop(label) => write!(f, "{}", label),
            HookChoice::Hook(hook) => write!(f, "{}", hook),
        }
    }
}

/// Where a hook runs.
#[derive(Clone, Copy, PartialEq)]
enum RunOn {
    Both,
    One(HookExecType),
}

struct RunOnOption {
    run_on: RunOn,
    label: String,
}

impl std::fmt::Display for RunOnOption {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.label)
    }
}

fn run_on_options(hook: Hooks) -> Vec<RunOnOption> {
    let one = |exec: HookExecType, name: &str| RunOnOption {
        run_on: RunOn::One(exec),
        label: format!("{} only - {}", name, hook.describe(exec)),
    };

    vec![
        RunOnOption {
            run_on: RunOn::Both,
            label: "Push and pull".to_string(),
        },
        one(HookExecType::Push, "Push"),
        one(HookExecType::Pull, "Pull"),
    ]
}

/// Asks which hooks the path runs on push and pull, in the order they are
/// added (the order is the pipeline order).
///
/// Each round is a single choice with the way out ("None" at first, then
/// "Done") already highlighted, so pressing Enter moves on.
pub fn declare_hooks() -> anyhow::Result<(Vec<HookConfig>, Vec<HookConfig>)> {
    let mut push_hooks = Vec::<HookConfig>::new();
    let mut pull_hooks = Vec::<HookConfig>::new();

    loop {
        let (message, stop_label) = match push_hooks.is_empty() && pull_hooks.is_empty() {
            true => ("Hook (Enter to skip)", "None"),
            false => ("Another hook (Enter to finish)", "Done"),
        };

        let mut options = vec![HookChoice::Stop(stop_label)];
        options.extend(Hooks::ALL.into_iter().map(HookChoice::Hook));

        let hook_type = match Select::new(message, options)
            .with_vim_mode(true)
            .prompt()
            .context("failed to select hook")?
        {
            HookChoice::Stop(_) => break,
            HookChoice::Hook(hook) => hook,
        };

        let run_on = Select::new("Run on", run_on_options(hook_type))
            .with_vim_mode(true)
            .prompt()
            .context("failed to select where the hook runs")?
            .run_on;

        match run_on {
            RunOn::Both if hook_type.share_config() => {
                let (push_config, pull_config): (HookConfig, HookConfig) =
                    HookBuilder::new(hook_type, None).try_into()?;

                push_hooks.push(push_config);
                pull_hooks.push(pull_config);
            }
            RunOn::Both => {
                for exec in [HookExecType::Push, HookExecType::Pull] {
                    let config: HookConfig = HookBuilder::new(hook_type, Some(exec)).try_into()?;

                    match exec {
                        HookExecType::Push => push_hooks.push(config),
                        HookExecType::Pull => pull_hooks.push(config),
                    }
                }
            }
            RunOn::One(exec) => {
                let config: HookConfig = HookBuilder::new(hook_type, Some(exec)).try_into()?;

                match exec {
                    HookExecType::Push => push_hooks.push(config),
                    HookExecType::Pull => pull_hooks.push(config),
                }
            }
        }
    }

    Ok((push_hooks, pull_hooks))
}
