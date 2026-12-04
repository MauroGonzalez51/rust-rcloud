/// The error to report when a prompt failed: when the cause is that there is no
/// terminal to ask on, a message that says what to pass instead; any other
/// error unchanged, so cancelling still reads as a cancel.
pub fn missing_terminal(err: inquire::InquireError, pass_instead: &str) -> anyhow::Error {
    match err {
        inquire::InquireError::NotTTY => {
            anyhow::anyhow!("there is no terminal to choose from: pass {pass_instead}")
        }
        other => other.into(),
    }
}
