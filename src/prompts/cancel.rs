/// Whether `err` comes from the user cancelling or interrupting a prompt
/// (Esc or Ctrl+C), which is a normal way to leave, not a failure.
pub fn is_cancelled(err: &anyhow::Error) -> bool {
    err.chain().any(|cause| {
        matches!(
            cause.downcast_ref::<inquire::InquireError>(),
            Some(
                inquire::InquireError::OperationCanceled
                    | inquire::InquireError::OperationInterrupted
            )
        )
    })
}
