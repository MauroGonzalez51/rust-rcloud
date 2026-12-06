//! The terminal [`Confirmer`]: a yes/no prompt that defaults to no.

use crate::ports::Confirmer;

/// Asks on the terminal. Without one it fails, naming `--force`.
pub struct PromptConfirmer;

impl Confirmer for PromptConfirmer {
    fn confirm(&self, message: &str) -> anyhow::Result<bool> {
        inquire::Confirm::new(message)
            .with_default(false)
            .prompt()
            .map_err(|err| crate::prompts::missing_terminal(err, "--force"))
    }
}
