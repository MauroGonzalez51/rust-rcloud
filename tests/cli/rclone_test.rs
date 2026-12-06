//! `rcloud rclone ...`: the embedded rclone's command line, only in the
//! `embedded` build.

use std::process::{Command, Output};

/// Runs the binary with a config home of its own, so nothing of the user's is
/// read or written.
fn rcloud(args: &[&str]) -> Output {
    let home = tempfile::tempdir().unwrap();

    Command::new(env!("CARGO_BIN_EXE_rcloud"))
        .args(args)
        .env("HOME", home.path())
        .env("XDG_CONFIG_HOME", home.path().join(".config"))
        .env("RCLONE_CONFIG", home.path().join("rclone.conf"))
        .output()
        .unwrap()
}

#[cfg(feature = "embedded")]
#[test]
fn runs_the_embedded_rclone_and_keeps_its_exit_code() {
    let output = rcloud(&["rclone", "version"]);

    assert!(output.status.success(), "{output:?}");
    assert!(
        String::from_utf8_lossy(&output.stdout).starts_with("rclone v"),
        "{output:?}"
    );
}

#[cfg(feature = "embedded")]
#[test]
fn hands_rclone_the_options_rcloud_also_has() {
    // `-vv` and `--config` are rcloud globals too; they must reach rclone.
    let output = rcloud(&[
        "rclone",
        "-vv",
        "--config",
        "/nonexistent.conf",
        "listremotes",
    ]);

    assert!(output.status.success(), "{output:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("/nonexistent.conf"), "{stderr}");
    assert!(stderr.contains("DEBUG"), "{stderr}");
}

#[cfg(feature = "embedded")]
#[test]
fn an_unknown_rclone_command_fails_with_rclones_usage_code() {
    let output = rcloud(&["rclone", "no-such-command"]);

    assert_eq!(output.status.code(), Some(2), "{output:?}");
}

#[cfg(not(feature = "embedded"))]
#[test]
fn the_subcommand_does_not_exist_without_embedded() {
    let output = rcloud(&["rclone", "version"]);

    assert!(!output.status.success(), "{output:?}");
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("unrecognized subcommand"),
        "{output:?}"
    );
}
