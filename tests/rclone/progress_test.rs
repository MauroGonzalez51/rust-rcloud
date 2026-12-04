//! Mirror of `src/rclone/progress.rs`, with lines captured from rclone v1.76.0.

use rcloud::ports::TransferStats;
use rcloud::rclone::progress::{Line, parse_line};

#[test]
fn a_stats_line_gives_bytes_done_and_total() {
    let line = r#"{"time":"2026-12-03T23:13:26.27-05:00","level":"notice","msg":"\nTransferred: 16.992 MiB / 60 MiB, 28%","stats":{"bytes":17817600,"totalBytes":62914560,"speed":0,"eta":null,"transfers":0,"totalTransfers":2,"checks":0,"totalChecks":0,"errors":0},"source":"accounting/stats.go:554"}"#;

    assert_eq!(
        parse_line(line),
        Line::Stats(TransferStats {
            bytes: 17_817_600,
            total_bytes: 62_914_560
        })
    );
}

#[test]
fn an_error_line_is_a_log_message() {
    let line = r#"{"time":"2026-12-03T23:13:48.96-05:00","level":"error","msg":"error reading source root directory: directory not found","object":"Local file system at nope","source":"march/march.go:568"}"#;

    assert_eq!(
        parse_line(line),
        Line::Log {
            level: "error".into(),
            msg: "error reading source root directory: directory not found".into()
        }
    );
}

#[test]
fn stats_without_numeric_totals_are_not_stats() {
    let missing = r#"{"level":"notice","msg":"x","stats":{"bytes":10}}"#;
    let text = r#"{"level":"notice","msg":"x","stats":{"bytes":"10","totalBytes":"20"}}"#;

    assert!(matches!(parse_line(missing), Line::Log { .. }));
    assert!(matches!(parse_line(text), Line::Log { .. }));
}

#[test]
fn anything_else_is_other() {
    assert_eq!(parse_line("Transferred: 1 MiB / 2 MiB"), Line::Other);
    assert_eq!(parse_line(r#"{"unrelated":true}"#), Line::Other);
    assert_eq!(parse_line(""), Line::Other);
}
