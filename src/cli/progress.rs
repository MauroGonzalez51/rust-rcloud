//! Feedback while a command waits on `rclone` calls that show nothing by
//! themselves. Drawn on stderr, only when stderr is a terminal, so stdout and
//! pipes are never touched. Transfers do not use it: rclone shows its own
//! progress there.

use crate::ports::{TransferObserver, TransferProgress, TransferStats};
use indicatif::{ProgressBar, ProgressDrawTarget, ProgressStyle};
use std::{io::IsTerminal, time::Duration};

/// Whether an indicator is drawn: never with `-v` (the logs win), never while the
/// TUI has the terminal in raw mode, and only when stderr is a terminal.
pub fn enabled(verbose: u8, stderr_is_terminal: bool, raw_mode: bool) -> bool {
    verbose == 0 && stderr_is_terminal && !raw_mode
}

fn enabled_now(verbose: u8) -> bool {
    enabled(
        verbose,
        std::io::stderr().is_terminal(),
        crossterm::terminal::is_raw_mode_enabled().unwrap_or(true),
    )
}

/// A spinner or counter shown for as long as it is alive; dropping it clears its
/// line. Hidden (every call is a no-op) when [`enabled`] says no.
pub struct Progress(ProgressBar);

impl Progress {
    /// A spinner with a short text, for a wait of unknown length.
    pub fn spinner(verbose: u8, text: &str) -> Self {
        Self::build(
            verbose,
            ProgressBar::new_spinner(),
            "{spinner} {msg}",
            text.to_string(),
        )
    }

    /// A counter out of `total`, advanced with [`inc`](Self::inc).
    pub fn counter(verbose: u8, total: u64, text: &str) -> Self {
        Self::build(
            verbose,
            ProgressBar::new(total),
            "{spinner} {msg} {pos}/{len}",
            text.to_string(),
        )
    }

    fn build(verbose: u8, bar: ProgressBar, template: &str, text: String) -> Self {
        if !enabled_now(verbose) {
            return Self(ProgressBar::hidden());
        }

        bar.set_draw_target(ProgressDrawTarget::stderr());
        bar.set_style(
            ProgressStyle::with_template(template)
                .unwrap_or_else(|_| ProgressStyle::default_spinner()),
        );
        bar.set_message(text);
        bar.enable_steady_tick(Duration::from_millis(100));

        Self(bar)
    }

    /// One more step done. Safe to call from several threads.
    pub fn inc(&self) {
        self.0.inc(1);
    }
}

impl Drop for Progress {
    fn drop(&mut self) {
        self.0.finish_and_clear();
    }
}

const BYTES_TEMPLATE: &str =
    "{spinner} {bar:30} {bytes}/{total_bytes} {binary_bytes_per_sec} ETA {eta}";

/// The bar of one transfer: bytes done out of total, speed and time left. Until
/// the first report arrives it is a spinner, since there is no total to show yet.
struct BytesBar {
    progress: Progress,
    reported: bool,
}

impl TransferProgress for BytesBar {
    fn update(&mut self, stats: &TransferStats) {
        if !self.reported {
            self.reported = true;
            self.progress.0.set_style(
                ProgressStyle::with_template(BYTES_TEMPLATE)
                    .unwrap_or_else(|_| ProgressStyle::default_bar()),
            );
        }

        // The total can grow while rclone is still listing what to send.
        self.progress.0.set_length(stats.total_bytes);
        self.progress.0.set_position(stats.bytes);
    }
}

/// Gives each transfer a [`BytesBar`], drawn by the same rule as the other
/// indicators.
pub struct BarObserver {
    verbose: u8,
}

impl BarObserver {
    pub fn new(verbose: u8) -> Self {
        Self { verbose }
    }
}

impl TransferObserver for BarObserver {
    fn wants_bar(&self) -> bool {
        enabled_now(self.verbose)
    }

    fn begin(&self) -> Box<dyn TransferProgress> {
        Box::new(BytesBar {
            progress: Progress::build(
                self.verbose,
                ProgressBar::new(0),
                "{spinner} {msg}",
                "Starting transfer".to_string(),
            ),
            reported: false,
        })
    }
}
