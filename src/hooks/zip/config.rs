use crate::{
    config::prelude::{HookConfig, HookExecType, Hooks},
    hooks::prelude::{HookBuilderTrait, ZipHookConfig},
    log_info,
};
use anyhow::Context;
use inquire::{CustomType, Text, validator::Validation};

impl HookBuilderTrait for ZipHookConfig {
    fn build(exec: HookExecType) -> anyhow::Result<HookConfig> {
        log_info!("configuring {} for {}", Hooks::Zip, exec);

        match exec {
            HookExecType::Push => {
                let level = Self::level()
                    .prompt()
                    .context("failed to get compression level")?;

                let exclude: Vec<String> = Self::exclude()
                    .prompt()
                    .context("failed to get exclude patterns")?
                    .split(',')
                    .map(|p| p.trim().to_string())
                    .filter(|p| !p.is_empty())
                    .collect();

                let exclude = (!exclude.is_empty()).then_some(exclude);

                Ok(HookConfig::Zip(Self {
                    exec: HookExecType::Push,
                    level: Some(level),
                    exclude,
                }))
            }
            HookExecType::Pull => Ok(HookConfig::Zip(Self {
                exec: HookExecType::Pull,
                level: None,
                exclude: None,
            })),
        }
    }
}

impl ZipHookConfig {
    fn level() -> CustomType<'static, i64> {
        CustomType::new("Compression level")
            .with_default(9)
            .with_help_message("0 is fastest, 9 is smallest")
            .with_error_message("Enter a whole number")
            .with_validator(|level: &i64| {
                Ok(match (0..=9).contains(level) {
                    true => Validation::Valid,
                    false => Validation::Invalid("Enter a number from 0 to 9".into()),
                })
            })
    }

    fn exclude() -> Text<'static, 'static> {
        Text::new("Exclude patterns (comma-separated globs, Enter to skip)")
    }
}
