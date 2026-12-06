//! `ProcessRcloneRunner::transfer`: the bar when rclone's progress can be read,
//! rclone's own display otherwise. Uses a fake `rclone` shell script, plus the
//! real one when it is installed.

#![cfg(unix)]

use rcloud::ports::{TransferObserver, TransferProgress, TransferStats};
use rcloud::{ProcessRcloneRunner, RcloneRunner};
use std::path::Path;
use std::sync::{Arc, Mutex};

const STATS_HALF: &str = r#"{"level":"notice","msg":"s","stats":{"bytes":10,"totalBytes":100}}"#;
const STATS_FULL: &str = r#"{"level":"notice","msg":"s","stats":{"bytes":100,"totalBytes":100}}"#;
const ERROR: &str = r#"{"level":"error","msg":"boom"}"#;

/// Records what the runner reports.
struct Recorder {
    wants: bool,
    updates: Arc<Mutex<Vec<TransferStats>>>,
}

struct RecorderProgress(Arc<Mutex<Vec<TransferStats>>>);

impl TransferProgress for RecorderProgress {
    fn update(&mut self, stats: &TransferStats) {
        self.0.lock().unwrap().push(*stats);
    }
}

impl TransferObserver for Recorder {
    fn wants_bar(&self) -> bool {
        self.wants
    }

    fn begin(&self) -> Box<dyn TransferProgress> {
        Box::new(RecorderProgress(Arc::clone(&self.updates)))
    }
}

/// Writes `content` to `path` as an executable, from a child process.
///
/// Written from this process, the file would be open for writing while other
/// tests fork to spawn their own fake rclone: a child inherits that descriptor
/// until it execs, and executing the script meanwhile fails with "Text file
/// busy" (ETXTBSY). A child process holds the only writer and is gone before
/// the script runs.
fn write_executable(path: &Path, content: &str) {
    use std::io::Write;

    let mut child = std::process::Command::new("sh")
        .arg("-c")
        .arg(r#"cat > "$1" && chmod 755 "$1""#)
        .arg("sh")
        .arg(path)
        .stdin(std::process::Stdio::piped())
        .spawn()
        .unwrap();

    child
        .stdin
        .take()
        .unwrap()
        .write_all(content.as_bytes())
        .unwrap();

    assert!(child.wait().unwrap().success(), "could not write {path:?}");
}

struct Fixture {
    dir: tempfile::TempDir,
    updates: Arc<Mutex<Vec<TransferStats>>>,
}

impl Fixture {
    /// A fake rclone that appends its arguments to `args` and then runs `body`,
    /// where `{DIR}` is replaced by the fixture's directory.
    fn new(body: &str) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let body = body.replace("{DIR}", &dir.path().to_string_lossy());
        let script = dir.path().join("rclone");
        let args = dir.path().join("args");

        write_executable(
            &script,
            &format!(
                "#!/bin/sh\necho \"$@\" >> '{}'\n{body}\n",
                args.to_string_lossy()
            ),
        );

        std::fs::create_dir(dir.path().join("src")).unwrap();

        Self {
            dir,
            updates: Arc::new(Mutex::new(Vec::new())),
        }
    }

    fn runner(&self, wants: bool) -> ProcessRcloneRunner {
        ProcessRcloneRunner::new(self.dir.path().join("rclone").to_string_lossy().to_string())
            .with_observer(Arc::new(Recorder {
                wants,
                updates: Arc::clone(&self.updates),
            }))
    }

    fn transfer(&self, runner: &ProcessRcloneRunner) -> rcloud::TransferOutcome {
        runner
            .transfer(
                &self.dir.path().join("src").to_string_lossy(),
                &self.dir.path().join("dst").to_string_lossy(),
                &[],
                false,
            )
            .unwrap()
    }

    fn calls(&self) -> Vec<String> {
        std::fs::read_to_string(self.dir.path().join("args"))
            .unwrap_or_default()
            .lines()
            .map(String::from)
            .collect()
    }
}

#[test]
fn readable_progress_draws_the_bar() {
    let fake = Fixture::new(&format!("echo '{STATS_HALF}' >&2\necho '{STATS_FULL}' >&2"));

    let status = fake.transfer(&fake.runner(true));

    assert!(status.success());

    let updates = fake.updates.lock().unwrap();
    assert_eq!(updates.len(), 2);
    assert_eq!(updates[0].bytes, 10);
    assert_eq!(
        updates[1],
        TransferStats {
            bytes: 100,
            total_bytes: 100
        }
    );

    let last = fake.calls().pop().unwrap();
    assert!(last.contains("--use-json-log") && last.contains("--stats-log-level NOTICE"));
    assert!(!last.contains("--progress"), "{last}");
}

#[test]
fn unreadable_progress_keeps_rclones_own_display() {
    let fake = Fixture::new("exit 0");

    let status = fake.transfer(&fake.runner(true));

    assert!(status.success());
    assert!(fake.updates.lock().unwrap().is_empty());

    let last = fake.calls().pop().unwrap();
    assert!(last.contains("--progress"), "{last}");
    assert!(!last.contains("--use-json-log"), "{last}");
}

#[test]
fn no_bar_wanted_never_checks_and_keeps_rclones_own_display() {
    let fake = Fixture::new(&format!("echo '{STATS_FULL}' >&2"));

    let status = fake.transfer(&fake.runner(false));

    assert!(status.success());
    assert!(fake.updates.lock().unwrap().is_empty());
    assert_eq!(fake.calls().len(), 1, "no check should have run");
    assert!(fake.calls()[0].contains("--progress"));
}

#[test]
fn the_check_runs_once_for_many_transfers() {
    let fake = Fixture::new(&format!("echo '{STATS_FULL}' >&2"));
    let runner = fake.runner(true);

    fake.transfer(&runner);
    fake.transfer(&runner);

    // One check plus two transfers.
    assert_eq!(fake.calls().len(), 3);
}

#[test]
fn a_failing_transfer_still_fails_with_the_bar() {
    // The check (a copy elsewhere) passes; the real transfer reports an error.
    let fake = Fixture::new(&format!(
        "case \"$*\" in *\"{{DIR}}/src\"*) echo '{STATS_HALF}' >&2; echo '{ERROR}' >&2; exit 1;; esac\necho '{STATS_FULL}' >&2"
    ));

    let status = fake.transfer(&fake.runner(true));

    assert!(!status.success());
    assert_eq!(fake.updates.lock().unwrap().len(), 1, "the bar was used");
    assert!(fake.calls().pop().unwrap().contains("--use-json-log"));
}

#[test]
fn rclone_output_that_is_not_json_does_not_stall_the_transfer() {
    // Lots of unreadable stderr must be drained, not left to fill the pipe.
    let fake = Fixture::new(&format!(
        "echo '{STATS_FULL}' >&2\nif echo \"$@\" | grep -q -- '--use-json-log'; then i=0; while [ $i -lt 3000 ]; do echo 'plain text line that is not json' >&2; i=$((i+1)); done; fi"
    ));

    let status = fake.transfer(&fake.runner(true));

    assert!(status.success());
}

fn real_rclone_installed() -> bool {
    std::process::Command::new("rclone")
        .arg("version")
        .output()
        .is_ok_and(|out| out.status.success())
}

#[test]
fn the_real_rclone_reports_progress() {
    if !real_rclone_installed() {
        return;
    }

    let dir = tempfile::tempdir().unwrap();
    let src: &Path = &dir.path().join("src");
    std::fs::create_dir(src).unwrap();
    std::fs::write(src.join("a.bin"), vec![7u8; 1 << 20]).unwrap();

    let updates = Arc::new(Mutex::new(Vec::new()));
    let runner = ProcessRcloneRunner::new("rclone").with_observer(Arc::new(Recorder {
        wants: true,
        updates: Arc::clone(&updates),
    }));

    let status = runner
        .transfer(
            &src.to_string_lossy(),
            &dir.path().join("dst").to_string_lossy(),
            &[],
            false,
        )
        .unwrap();

    assert!(status.success());
    assert!(dir.path().join("dst/a.bin").exists());
    assert!(updates.lock().unwrap().last().is_some_and(|s| s.bytes > 0));
}
