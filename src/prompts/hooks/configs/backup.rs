use crate::{
    config::prelude::{HookConfig, HookExecType, Hooks},
    hooks::prelude::{BackupHookConfig, BackupType},
    log_info,
    prompts::HookBuilderTrait,
    utils,
};
use anyhow::Context;

impl HookBuilderTrait for BackupHookConfig {
    fn build(exec: HookExecType) -> anyhow::Result<HookConfig> {
        log_info!("configuring {} for {}", Hooks::Backup, exec);

        let types = inquire::MultiSelect::new(
            "Backup type(s)",
            vec![BackupType::Local, BackupType::Remote],
        )
        .prompt()
        .context("failed to select backup types")?;

        let local_path = Self::prompt_if(&types, BackupType::Local, "Local backup path")
            .context("failed to get local path")?;

        let local_path = match local_path {
            Some(value) => Some(utils::expand_path(&value)?.to_string_lossy().to_string()),
            None => None,
        };

        let remote_path = Self::prompt_if(&types, BackupType::Remote, "Remote backup path")
            .context("failed to get remote path")?;

        let replicas = inquire::CustomType::<u32>::new("Max replicas")
            .with_default(1)
            .with_help_message("older replicas are rotated out")
            .with_error_message("Enter a whole number")
            .prompt()
            .context("failed to get max replicas")?;

        Ok(HookConfig::Backup(Self {
            exec,
            types,
            local_path,
            remote_path,
            replicas,
        }))
    }
}

impl BackupHookConfig {
    fn prompt_if(
        types: &[BackupType],
        variant: BackupType,
        prompt: &str,
    ) -> anyhow::Result<Option<String>> {
        if types.contains(&variant) {
            return Ok(Some(
                inquire::Text::new(prompt)
                    .with_validator(inquire::validator::MinLengthValidator::new(1))
                    .prompt()
                    .with_context(|| format!("failed to get path for {}", variant))?,
            ));
        }

        Ok(None)
    }
}
