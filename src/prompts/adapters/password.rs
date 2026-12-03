//! The production [`PasswordProvider`]: prompts on the terminal.

use crate::ports::PasswordProvider;
use anyhow::Context;

/// Prompts for the encryption password on the terminal.
#[derive(Clone, Default)]
pub struct InteractivePasswordProvider;

impl PasswordProvider for InteractivePasswordProvider {
    fn get(&self) -> anyhow::Result<String> {
        inquire::Password::new("Encryption password")
            .without_confirmation()
            .with_display_mode(inquire::PasswordDisplayMode::Masked)
            .prompt()
            .context("failed to read password input")
    }
}
