use crate::{
    config::prelude::{HookConfig, HookExecType, Hooks},
    hooks::prelude::{ZipHookConfig, ZipLayout},
    log_info,
    prompts::{HookBuilderSharedConfigTrait, HookBuilderTrait},
};
use anyhow::Context;
use inquire::{CustomType, Select, Text, validator::Validation};

impl HookBuilderTrait for ZipHookConfig {
    fn build(exec: HookExecType) -> anyhow::Result<HookConfig> {
        log_info!("configuring {} for {}", Hooks::Zip, exec);

        match exec {
            HookExecType::Push => {
                let (level, exclude) = Self::push_options()?;
                let layout = Self::layout()?;

                Ok(HookConfig::Zip(Self::push(level, exclude, layout)))
            }
            HookExecType::Pull => Ok(HookConfig::Zip(Self::pull(Self::layout()?))),
        }
    }
}

impl HookBuilderSharedConfigTrait for ZipHookConfig {
    fn build_shared() -> anyhow::Result<(HookConfig, HookConfig)> {
        log_info!(
            "configuring {} for {}, {}",
            Hooks::Zip,
            HookExecType::Push,
            HookExecType::Pull
        );

        let (level, exclude) = Self::push_options()?;
        let layout = Self::layout()?;

        Ok((
            HookConfig::Zip(Self::push(level, exclude, layout)),
            HookConfig::Zip(Self::pull(layout)),
        ))
    }
}

impl ZipHookConfig {
    fn push(level: i64, exclude: Option<Vec<String>>, layout: ZipLayout) -> Self {
        Self {
            exec: HookExecType::Push,
            level: Some(level),
            exclude,
            layout,
            shards: Default::default(),
        }
    }

    fn pull(layout: ZipLayout) -> Self {
        Self {
            exec: HookExecType::Pull,
            level: None,
            exclude: None,
            layout,
            shards: Default::default(),
        }
    }

    fn push_options() -> anyhow::Result<(i64, Option<Vec<String>>)> {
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

        Ok((level, (!exclude.is_empty()).then_some(exclude)))
    }

    /// Must match on both directions: it describes the data on the remote.
    fn layout() -> anyhow::Result<ZipLayout> {
        Select::new(
            "Remote layout",
            vec![ZipLayout::Archive, ZipLayout::Files, ZipLayout::Pool],
        )
        .with_help_message(
            "Files and Pool need a directory; Pool groups the files into a few archives",
        )
        .prompt()
        .context("failed to get remote layout")
    }

    fn level() -> CustomType<'static, i64> {
        CustomType::new("Compression level")
            .with_default(9)
            .with_help_message(
                "0 uses Zstd's default; higher levels compress smaller but take longer (max 22)",
            )
            .with_error_message("Enter a whole number")
            .with_validator(|level: &i64| {
                Ok(match (0..=22).contains(level) {
                    true => Validation::Valid,
                    false => Validation::Invalid("Enter a number from 0 to 22".into()),
                })
            })
    }

    fn exclude() -> Text<'static, 'static> {
        Text::new("Exclude patterns (comma-separated globs, Enter to skip)")
    }
}
