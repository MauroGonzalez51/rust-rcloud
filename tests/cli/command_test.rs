//! The `rcloud` binary end to end for the commands that print data: the
//! output contract (stdout is data, `--output`, short ids, id prefixes).

use std::path::Path;
use std::process::{Command, Output};

const REMOTE: &str = "42e3839a-3711-4bfc-81fa-3ba0f0e2c979";
const PATH_A: &str = "ab12cd34-0000-4000-8000-000000000001";
const PATH_B: &str = "ab12ef56-0000-4000-8000-000000000002";

fn hook_lists() -> serde_json::Value {
    serde_json::json!({ "push": [], "pull": [] })
}

fn entry(id: &str, local: &str) -> serde_json::Value {
    serde_json::json!({
        "id": id,
        "remote_id": REMOTE,
        "local_path": local,
        "remote_path": "docs",
        "tags": ["work"],
        "hooks": hook_lists(),
    })
}

/// A registry file and an isolated config home, so the test never touches the
/// user's own files.
struct Env {
    dir: tempfile::TempDir,
}

impl Env {
    fn new(paths: &[(&str, &Path)], remotes: bool) -> Self {
        let dir = tempfile::tempdir().unwrap();

        let registry = serde_json::json!({
            "remotes": if remotes {
                vec![serde_json::json!({
                    "id": REMOTE,
                    "remote_name": "drive",
                    "provider": "drive",
                    "supported_features": ["UserMetadata", "ReadMetadata", "WriteMetadata"],
                })]
            } else {
                vec![]
            },
            "paths": paths.iter().map(|(id, local)| entry(id, &local.to_string_lossy())).collect::<Vec<_>>(),
        });

        std::fs::write(dir.path().join("registry.json"), registry.to_string()).unwrap();

        Self { dir }
    }

    fn run(&self, args: &[&str]) -> Output {
        self.run_with_stdin(args, "")
    }

    /// Like [`run`](Self::run), with `input` piped to stdin.
    fn run_with_stdin(&self, args: &[&str], input: &str) -> Output {
        use std::io::Write;
        use std::process::Stdio;

        let mut child = Command::new(env!("CARGO_BIN_EXE_rcloud"))
            .args(["--registry"])
            .arg(self.dir.path().join("registry.json"))
            .args(["--config"])
            .arg(self.dir.path().join("rcloud.toml"))
            .args(args)
            .env("XDG_CONFIG_HOME", self.dir.path())
            .env("XDG_DATA_HOME", self.dir.path())
            .env("XDG_STATE_HOME", self.dir.path())
            .env("XDG_CACHE_HOME", self.dir.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();

        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();

        child.wait_with_output().unwrap()
    }
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

#[test]
fn path_list_json_has_the_fixed_fields_and_the_full_id() {
    let local = tempfile::tempdir().unwrap();
    let env = Env::new(&[(PATH_A, local.path())], true);

    let out = env.run(&["path", "list", "--output", "json"]);
    let value: serde_json::Value = serde_json::from_str(&stdout(&out)).unwrap();

    assert!(out.status.success());
    assert_eq!(value[0]["id"], PATH_A);
    assert_eq!(value[0]["remote_id"], REMOTE);
    assert_eq!(value[0]["remote_path"], "docs");
    assert_eq!(value[0]["hooks"], 0);
    assert_eq!(value[0]["tags"][0], "work");
    assert!(value[0].get("local_path").is_some());
}

#[test]
fn path_list_text_starts_with_the_short_id_and_has_no_ansi() {
    let local = tempfile::tempdir().unwrap();
    let env = Env::new(&[(PATH_A, local.path())], true);

    let out = stdout(&env.run(&["path", "list"]));

    assert!(out.starts_with("ab12cd34  "), "{out}");
    assert!(!out.contains('\u{1b}'), "{out:?}");
}

#[test]
fn remote_list_json_has_the_fixed_fields() {
    let env = Env::new(&[], true);

    let out = env.run(&["remote", "list", "--output", "json"]);
    let value: serde_json::Value = serde_json::from_str(&stdout(&out)).unwrap();

    assert_eq!(value[0]["id"], REMOTE);
    assert_eq!(value[0]["name"], "drive");
    assert_eq!(value[0]["provider"], "drive");
    assert_eq!(value[0]["metadata"], "yes");
}

#[test]
fn empty_remote_list_warns_on_stderr_and_leaves_stdout_empty() {
    let env = Env::new(&[], false);

    let out = env.run(&["remote", "list"]);

    assert_eq!(stdout(&out), "");
    assert!(stderr(&out).contains("no remotes"), "{}", stderr(&out));
}

#[test]
fn empty_json_list_is_an_empty_array_with_the_notice_on_stderr() {
    let env = Env::new(&[], false);

    let out = env.run(&["path", "list", "--output", "json"]);

    assert_eq!(stdout(&out).trim(), "[]");
    assert!(stderr(&out).contains("no paths"), "{}", stderr(&out));
}

#[test]
fn invalid_output_value_is_a_usage_error() {
    let env = Env::new(&[], false);

    let out = env.run(&["path", "list", "--output", "yaml"]);

    assert!(!out.status.success());
    assert_eq!(stdout(&out), "");
}

#[test]
fn sync_diff_json_reports_a_path_without_baseline() {
    let local = tempfile::tempdir().unwrap();
    std::fs::write(local.path().join("a.txt"), "a").unwrap();
    let env = Env::new(&[(PATH_A, local.path())], true);

    let out = env.run(&["sync", "diff", "--path-id", PATH_A, "--output", "json"]);
    let value: serde_json::Value = serde_json::from_str(&stdout(&out)).unwrap();

    assert_eq!(value[0]["id"], PATH_A);
    assert_eq!(value[0]["baseline"], false);
    assert_eq!(value[0]["error"], serde_json::Value::Null);
    assert_eq!(value[0]["changes"], serde_json::json!([]));
}

#[test]
fn id_options_accept_a_unique_prefix() {
    let local = tempfile::tempdir().unwrap();
    let env = Env::new(&[(PATH_A, local.path())], true);

    let out = env.run(&["sync", "diff", "--path-id", "ab12", "--output", "json"]);
    let value: serde_json::Value = serde_json::from_str(&stdout(&out)).unwrap();

    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(value[0]["id"], PATH_A);
}

#[test]
fn ambiguous_prefix_fails_and_lists_the_candidates() {
    let local = tempfile::tempdir().unwrap();
    let env = Env::new(&[(PATH_A, local.path()), (PATH_B, local.path())], true);

    let out = env.run(&["sync", "diff", "--path-id", "ab12"]);

    assert!(!out.status.success());
    assert_eq!(stdout(&out), "");
    assert!(stderr(&out).contains(PATH_A) && stderr(&out).contains(PATH_B));
}

#[test]
fn unknown_and_too_short_prefixes_fail() {
    let local = tempfile::tempdir().unwrap();
    let env = Env::new(&[(PATH_A, local.path())], true);

    let unknown = env.run(&["sync", "diff", "--path-id", "ffff"]);
    assert!(!unknown.status.success());
    assert!(stderr(&unknown).contains("does not exist"));

    let short = env.run(&["sync", "diff", "--path-id", "ab1"]);
    assert!(!short.status.success());
    assert!(stderr(&short).contains("at least 4"));
}

#[test]
fn sync_status_json_has_the_fixed_fields_for_every_path() {
    let local = tempfile::tempdir().unwrap();
    // rclone is unavailable or does not know the `drive` remote here, so the
    // path may report `error`; the shape is the same whatever the status.
    let env = Env::new(&[(PATH_A, local.path())], true);

    let out = env.run(&["sync", "status", "--path-id", PATH_A, "--output", "json"]);
    let value: serde_json::Value = serde_json::from_str(&stdout(&out)).unwrap();
    let record = &value[0];

    assert_eq!(record["id"], PATH_A);
    assert_eq!(record["remote_path"], "docs");
    assert!(record["status"].is_string());
    assert!(record.get("action").is_some() && record.get("error").is_some());
}

#[test]
fn verbose_logs_never_reach_stdout() {
    let local = tempfile::tempdir().unwrap();
    let env = Env::new(&[(PATH_A, local.path())], true);

    for args in [
        vec!["path", "list"],
        vec!["remote", "list"],
        vec!["sync", "diff", "--path-id", PATH_A],
        vec!["sync", "status", "--path-id", PATH_A],
    ] {
        let mut full = vec!["-vvv"];
        full.extend(args.iter().copied());
        full.extend(["--output", "json"]);

        let out = env.run(&full);

        assert!(
            serde_json::from_str::<serde_json::Value>(&stdout(&out)).is_ok(),
            "{args:?} printed non-JSON on stdout: {}",
            stdout(&out)
        );
        assert!(stderr(&out).contains("DEBUG"), "{args:?}: {}", stderr(&out));
    }
}

#[test]
fn selection_without_a_terminal_says_what_to_pass() {
    let local = tempfile::tempdir().unwrap();
    let env = Env::new(&[(PATH_A, local.path())], true);

    for (args, hint) in [
        (vec!["sync", "status"], "--path-id or --tags"),
        (vec!["sync", "diff"], "--path-id or --tags"),
        (vec!["path", "metadata"], "--id"),
        (vec!["remote", "ls"], "--path-config"),
    ] {
        let out = env.run(&args);
        let err = stderr(&out);

        assert!(!out.status.success(), "{args:?}");
        assert!(err.contains("no terminal"), "{args:?}: {err}");
        assert!(err.contains(hint), "{args:?}: {err}");
        assert!(
            !err.contains("not a TTY") || err.contains("pass"),
            "{args:?}: {err}"
        );
    }
}

#[test]
fn no_indicator_is_drawn_without_a_terminal() {
    let local = tempfile::tempdir().unwrap();
    let env = Env::new(&[(PATH_A, local.path())], true);

    let out = env.run(&["sync", "diff", "--path-id", PATH_A, "--output", "json"]);

    assert!(!stderr(&out).contains('\u{1b}'), "{:?}", stderr(&out));
    assert!(!stderr(&out).contains("Checking"), "{}", stderr(&out));
}

#[test]
fn ids_piped_to_sync_status_and_diff_resolve_prefix_and_full_id() {
    let local = tempfile::tempdir().unwrap();
    let env = Env::new(&[(PATH_A, local.path()), (PATH_B, local.path())], true);

    for sub in ["status", "diff"] {
        let out = env.run_with_stdin(
            &["sync", sub, "--path-id", "-", "--output", "json"],
            &format!("{PATH_A}\nab12ef56\n"),
        );
        let value: serde_json::Value = serde_json::from_str(&stdout(&out)).unwrap();

        assert_eq!(value.as_array().unwrap().len(), 2, "{sub}: {value}");
        assert_eq!(value[0]["id"], PATH_A, "{sub}");
        assert_eq!(value[1]["id"], PATH_B, "{sub}");
    }
}

#[test]
fn stdin_ids_mix_with_a_literal_id() {
    let local = tempfile::tempdir().unwrap();
    let env = Env::new(&[(PATH_A, local.path()), (PATH_B, local.path())], true);

    let out = env.run_with_stdin(
        &[
            "sync",
            "diff",
            "--path-id",
            "ab12cd34",
            "--path-id",
            "-",
            "--output",
            "json",
        ],
        "ab12ef56",
    );
    let value: serde_json::Value = serde_json::from_str(&stdout(&out)).unwrap();

    assert_eq!(value.as_array().unwrap().len(), 2, "{value}");
}

#[test]
fn empty_stdin_is_a_successful_no_op_with_a_notice() {
    let local = tempfile::tempdir().unwrap();
    let env = Env::new(&[(PATH_A, local.path())], true);

    for args in [
        vec!["sync", "--path-id", "-"],
        vec!["sync", "status", "--path-id", "-"],
        vec!["sync", "diff", "--path-id", "-"],
    ] {
        let out = env.run_with_stdin(&args, "");

        assert!(out.status.success(), "{args:?}: {}", stderr(&out));
        assert_eq!(stdout(&out), "", "{args:?}");
        assert!(
            stderr(&out).contains("no path ids on stdin"),
            "{args:?}: {}",
            stderr(&out)
        );
        assert!(!stderr(&out).contains("no terminal"), "{args:?}");
    }
}

#[test]
fn an_unknown_id_from_stdin_fails_before_anything_runs() {
    let local = tempfile::tempdir().unwrap();
    let env = Env::new(&[(PATH_A, local.path())], true);

    let out = env.run_with_stdin(&["sync", "diff", "--path-id", "-"], "ab12cd34 ffff");

    assert!(!out.status.success());
    assert_eq!(stdout(&out), "");
    assert!(stderr(&out).contains("does not exist"), "{}", stderr(&out));
}

#[test]
fn batch_sync_without_a_terminal_fails_with_the_unattended_hint() {
    let local = tempfile::tempdir().unwrap();
    let env = Env::new(&[(PATH_A, local.path())], true);

    let out = env.run(&["sync", "--path-id", PATH_A]);
    let err = stderr(&out);

    assert!(!out.status.success());
    assert!(err.contains("sync path <ID> --direction"), "{err}");
    assert!(!err.contains("Sync path:"), "{err}");
}
