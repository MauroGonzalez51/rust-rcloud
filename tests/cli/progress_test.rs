//! Mirror of `src/cli/progress.rs`: when the indicator is drawn.

use rcloud::cli::progress::{Progress, enabled};

#[test]
fn drawn_only_on_a_terminal_without_verbosity() {
    assert!(enabled(0, true, false));
}

#[test]
fn hidden_with_verbosity() {
    assert!(!enabled(1, true, false));
    assert!(!enabled(3, true, false));
}

#[test]
fn hidden_without_a_terminal() {
    assert!(!enabled(0, false, false));
}

#[test]
fn hidden_in_raw_mode() {
    assert!(!enabled(0, true, true));
}

#[test]
fn a_hidden_indicator_is_safe_to_use() {
    // Tests run without a terminal, so these are hidden: every call is a no-op.
    let counter = Progress::counter(0, 3, "Checking");
    counter.inc();
    counter.inc();
    drop(counter);

    drop(Progress::spinner(0, "Waiting"));
}
