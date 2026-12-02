use anyhow::Context;
use std::path::Path;

/// Picks the editor command: `VISUAL`, then `EDITOR`, then `vi`. Blank values
/// are ignored.
pub fn resolve_editor(visual: Option<String>, editor: Option<String>) -> String {
    [visual, editor]
        .into_iter()
        .flatten()
        .find(|value| !value.trim().is_empty())
        .unwrap_or_else(|| "vi".to_string())
}

/// Opens `path` in the user's editor and waits for it to exit.
///
/// The command may carry arguments and quoting (`code --wait`), and runs
/// through the shell on Unix, as `git` and `crontab` do.
///
/// # Errors
/// Fails if the editor cannot be started or exits with a failure status.
pub fn edit_file(path: &Path) -> anyhow::Result<()> {
    let editor = resolve_editor(std::env::var("VISUAL").ok(), std::env::var("EDITOR").ok());

    crate::log_debug!("opening {} with '{}'", path.display(), editor);

    #[cfg(unix)]
    let mut command = {
        let mut command = std::process::Command::new("sh");
        command
            .arg("-c")
            .arg(format!("{} \"$@\"", editor))
            .arg("sh")
            .arg(path);
        command
    };

    #[cfg(not(unix))]
    let mut command = {
        let mut parts = editor.split_whitespace();
        let mut command = std::process::Command::new(parts.next().unwrap_or("notepad"));
        command.args(parts).arg(path);
        command
    };

    let status = command
        .status()
        .with_context(|| format!("failed to start editor '{}'", editor))?;

    if !status.success() {
        anyhow::bail!("editor '{}' exited with {}", editor, status);
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::resolve_editor;

    #[test]
    fn visual_wins_over_editor() {
        assert_eq!(
            resolve_editor(Some("nvim".into()), Some("nano".into())),
            "nvim"
        );
    }

    #[test]
    fn editor_is_used_without_visual() {
        assert_eq!(resolve_editor(None, Some("nano".into())), "nano");
    }

    #[test]
    fn blank_values_fall_through_to_vi() {
        assert_eq!(resolve_editor(Some("  ".into()), Some("".into())), "vi");
        assert_eq!(resolve_editor(None, None), "vi");
    }
}
