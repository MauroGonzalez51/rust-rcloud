use crate::{
    cli::context::CommandContext, config::prelude::Registry, log_info, log_success, log_warn,
};
use anyhow::Context;

#[cfg(feature = "embedded")]
fn check_rclone(_path: &str) {
    match crate::rclone::LibRcloneRunner::version() {
        Ok(version) => log_success!("using the embedded rclone {}", version),
        Err(error) => log_warn!("the embedded rclone does not answer: {error}"),
    }
}

#[cfg(not(feature = "embedded"))]
fn check_rclone(path: &str) {
    match std::process::Command::new(path).arg("version").output() {
        Ok(output) if output.status.success() => {
            let version = String::from_utf8_lossy(&output.stdout);
            let first_line = version.lines().next().unwrap_or("unknown");
            log_success!("rclone found: {}", first_line);
        }
        _ => {
            log_warn!(
                "rclone not found at '{}'. Make sure it's installed and accessible.",
                path
            );

            println!("you can download it from: https://rclone.org/downloads/");
        }
    }
}

pub fn configure_setup(context: CommandContext) -> anyhow::Result<()> {
    log_info!("checking rclone availability...");
    check_rclone(&context.global.rclone);

    let registry_path = context
        .global
        .registry
        .clone()
        .ok_or_else(|| anyhow::anyhow!("registry file not specified"))?;

    log_info!("registry path: {}", registry_path.display());

    if registry_path.exists() {
        log_warn!("registry file already exists. configuration may already be initialized.");

        let should_continue = inquire::Confirm::new("Registry already exists. Continue setup?")
            .with_default(false)
            .prompt()
            .context("failed to prompt confirmation")?;

        if !should_continue {
            println!("setup canceled");
            return Ok(());
        }
    }

    let registry = Registry::load(&registry_path).context("failed to load or create registry")?;

    log_success!("registry loaded successfully");
    log_info!(
        "remotes: ({}). paths: ({}).",
        registry.remotes.len(),
        registry.paths.len()
    );

    Ok(())
}
