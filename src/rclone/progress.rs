//! Reading the progress `rclone` reports as JSON: `--use-json-log --stats 1s
//! --stats-log-level NOTICE` prints one object per line on stderr, with a `stats`
//! object while transferring and `level`/`msg` for everything it logs.

use crate::ports::TransferStats;

/// What one line of rclone's JSON log is.
#[derive(Debug, PartialEq, Eq)]
pub enum Line {
    /// A stats line with numeric bytes done and bytes total.
    Stats(TransferStats),
    /// A log message: its level (`error`, `warning`, `notice`, ...) and text.
    Log { level: String, msg: String },
    /// Anything else, kept so it can be shown as it came.
    Other,
}

/// Classifies one stderr line of rclone's JSON log.
pub fn parse_line(line: &str) -> Line {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(line) else {
        return Line::Other;
    };

    if let Some(stats) = value.get("stats")
        && let (Some(bytes), Some(total_bytes)) = (
            stats.get("bytes").and_then(serde_json::Value::as_u64),
            stats.get("totalBytes").and_then(serde_json::Value::as_u64),
        )
    {
        return Line::Stats(TransferStats { bytes, total_bytes });
    }

    match (
        value.get("level").and_then(serde_json::Value::as_str),
        value.get("msg").and_then(serde_json::Value::as_str),
    ) {
        (Some(level), Some(msg)) => Line::Log {
            level: level.to_string(),
            msg: msg.to_string(),
        },
        _ => Line::Other,
    }
}
