use crate::{
    cli::context::CommandContext, config::prelude::Registry, log_error, log_info, log_success,
    log_warn, utils::edit_file,
};
use anyhow::Context;
use std::path::Path;

enum Outcome {
    /// The edited registry is valid and ready to replace the original.
    Valid(Registry),
    /// The file was saved without changes.
    Unchanged,
    /// The user gave up after a validation error.
    Discarded,
}

/// What to do after the edited file failed validation.
enum OnError {
    EditAgain,
    Discard,
}

impl std::fmt::Display for OnError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OnError::EditAgain => write!(f, "Edit again"),
            OnError::Discard => write!(f, "Discard changes"),
        }
    }
}

/// Opens the registry in the user's editor and replaces it only with a valid
/// result.
///
/// The edit happens on a copy next to the registry. When the editor exits the
/// copy must parse as a registry and keep its references intact; otherwise the
/// user chooses to edit again or discard, and the original is never touched.
/// A valid result replaces the registry atomically, keeping the previous
/// contents as `<registry>.bak`, and the in-memory registry is reloaded so the
/// rest of the session sees the change.
pub fn registry_edit(context: CommandContext) -> anyhow::Result<()> {
    let registry_path = context.with_registry()?.registry_path.clone();

    let original = std::fs::read_to_string(&registry_path)
        .with_context(|| format!("failed to read {}", registry_path.display()))?;

    let work_path = registry_path.with_extension("edit.json");

    std::fs::write(&work_path, &original)
        .with_context(|| format!("failed to create {}", work_path.display()))?;

    let outcome = edit_until_valid(&work_path, &original);

    let registry = match outcome {
        Ok(Outcome::Valid(registry)) => registry,
        Ok(Outcome::Unchanged) => {
            let _ = std::fs::remove_file(&work_path);
            log_info!("registry unchanged");
            return Ok(());
        }
        Ok(Outcome::Discarded) => {
            let _ = std::fs::remove_file(&work_path);
            log_warn!("changes discarded. registry unchanged");
            return Ok(());
        }
        Err(err) => {
            let _ = std::fs::remove_file(&work_path);
            return Err(err);
        }
    };

    let backup_path = registry_path.with_extension("json.bak");

    std::fs::write(&backup_path, &original)
        .with_context(|| format!("failed to write {}", backup_path.display()))?;

    std::fs::rename(&work_path, &registry_path)
        .with_context(|| format!("failed to replace {}", registry_path.display()))?;

    *context.with_registry()? = Registry {
        registry_path: registry_path.clone(),
        ..registry
    };

    log_success!(
        "registry updated (previous version kept at {})",
        backup_path.display()
    );

    Ok(())
}

fn edit_until_valid(work_path: &Path, original: &str) -> anyhow::Result<Outcome> {
    loop {
        let started = std::time::Instant::now();

        edit_file(work_path)?;

        let edited = std::fs::read_to_string(work_path)
            .with_context(|| format!("failed to read {}", work_path.display()))?;

        if edited == original {
            if started.elapsed() < std::time::Duration::from_millis(500) {
                log_warn!(
                    "the editor exited right away. a graphical editor needs a command that waits, e.g. VISUAL='code --wait'"
                );
            }

            return Ok(Outcome::Unchanged);
        }

        let checked = serde_json::from_str::<Registry>(&edited)
            .context("not a valid registry")
            .and_then(|registry| {
                registry.validate()?;
                Ok(registry)
            });

        match checked {
            Ok(registry) => return Ok(Outcome::Valid(registry)),
            Err(err) => {
                log_error!("registry not saved: {:#}", err);

                let choice = inquire::Select::new(
                    "Invalid registry",
                    vec![OnError::EditAgain, OnError::Discard],
                )
                .prompt()
                .context("failed to choose what to do")?;

                if matches!(choice, OnError::Discard) {
                    return Ok(Outcome::Discarded);
                }
            }
        }
    }
}
