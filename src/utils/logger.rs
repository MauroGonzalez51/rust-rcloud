use anyhow::Context;
use console::Style;
use crossterm::terminal;
use std::{
    io::Write,
    sync::{Mutex, OnceLock, RwLock},
};

const LOG_ROTATE_BYTES: u64 = 5 * 1024 * 1024;

static LOG_FILE: OnceLock<(Mutex<std::fs::File>, std::path::PathBuf)> = OnceLock::new();

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LogLevel {
    Trace = 0,
    Debug = 1,
    Info = 2,
    Success = 3,
    Warn = 4,
    Error = 5,
}

impl LogLevel {
    /// Maps the count of `-v` flags to the terminal level: none shows only
    /// results and problems, `-v` adds info, `-vv` debug, `-vvv` trace.
    pub fn from_verbosity(count: u8) -> Self {
        match count {
            0 => Self::Success,
            1 => Self::Info,
            2 => Self::Debug,
            _ => Self::Trace,
        }
    }

    fn prefix(self) -> &'static str {
        match self {
            Self::Trace => "[ TRACE ]",
            Self::Debug => "[ DEBUG ]",
            Self::Info => "[ INFO ]",
            Self::Success => "[ SUCCESS ]",
            Self::Warn => "[ WARN ]",
            Self::Error => "[ ERROR ]",
        }
    }

    fn style(self) -> Style {
        match self {
            Self::Trace | Self::Debug => Style::new().dim(),
            Self::Info => Style::new().cyan(),
            Self::Success => Style::new().green().bold(),
            Self::Warn => Style::new().yellow().bold(),
            Self::Error => Style::new().red().bold(),
        }
    }
}

/// Lowest level written to `rcloud.log`, regardless of terminal verbosity.
/// Trace is terminal-only: it is too noisy to keep on disk.
const FILE_LEVEL: LogLevel = LogLevel::Debug;

pub struct Logger {
    level: RwLock<LogLevel>,
}

impl Default for Logger {
    fn default() -> Self {
        Self {
            level: RwLock::new(LogLevel::Success),
        }
    }
}

impl Logger {
    pub fn setup(path: impl AsRef<std::path::Path>) -> anyhow::Result<()> {
        let path = path.as_ref().to_path_buf();

        let file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .context("failed to setup logger")?;

        let _ = LOG_FILE.set((Mutex::new(file), path));

        Ok(())
    }

    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_level(&self, level: LogLevel) {
        if let Ok(mut current_level) = self.level.write() {
            *current_level = level;
        }
    }

    pub fn get_level(&self) -> LogLevel {
        self.level.read().map(|l| *l).unwrap_or(LogLevel::Success)
    }

    fn rotate(&self, mutex: &std::sync::Mutex<std::fs::File>, path: &std::path::Path) {
        if let Ok(meta) = mutex.lock().unwrap().metadata()
            && meta.len() <= LOG_ROTATE_BYTES
        {
            return;
        }

        drop(mutex.lock().unwrap());

        let rotated = path.with_extension(format!(
            "{}.{}",
            path.extension().and_then(|e| e.to_str()).unwrap_or("log"),
            chrono::Utc::now().format("%Y%m%dT%H%M%SZ")
        ));

        let _ = std::fs::rename(path, &rotated);

        if let Ok(file) = std::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(path)
            && let Ok(mut guard) = mutex.lock()
        {
            *guard = file;
        }
    }

    fn write_file(&self, line: &str) {
        if let Some((mutex, path)) = LOG_FILE.get() {
            self.rotate(mutex, path);
            let _ = writeln!(mutex.lock().unwrap(), "{} / {}", chrono::Utc::now(), line);
        }
    }

    fn should_print(&self) -> bool {
        !terminal::is_raw_mode_enabled().unwrap_or(true)
    }

    pub fn with_context(&self, error: &anyhow::Error) {
        self.log(LogLevel::Error, error);

        for (i, cause) in error.chain().skip(1).enumerate() {
            eprintln!(
                "  {} {}: {}",
                LogLevel::Debug.style().for_stderr().apply_to("│"),
                LogLevel::Debug
                    .style()
                    .for_stderr()
                    .apply_to(format!("Caused by ({})", i + 1)),
                cause
            );
        }
    }

    pub fn log(&self, level: LogLevel, msg: impl std::fmt::Display) {
        let to_file = level >= FILE_LEVEL;
        let to_terminal = level >= self.get_level();

        if !to_file && !to_terminal {
            return;
        }

        let plain = format!("{} {}", level.prefix(), msg);

        if to_file {
            self.write_file(&plain);
        }

        if to_terminal && self.should_print() {
            let style = level.style().for_stderr();

            // stdout is for the data of the command, so every level goes to stderr.
            eprintln!("{}", style.apply_to(&plain));
        }
    }
}

pub fn logger() -> &'static Logger {
    static LOG: std::sync::OnceLock<Logger> = std::sync::OnceLock::new();
    LOG.get_or_init(Logger::new)
}

#[macro_export]
macro_rules! log_error {
    ($($arg:tt)*) => {
        $crate::utils::logger::logger().log($crate::utils::logger::LogLevel::Error, format!($($arg)*))
    };
}

#[macro_export]
macro_rules! log_warn {
    ($($arg:tt)*) => {
        $crate::utils::logger::logger().log($crate::utils::logger::LogLevel::Warn, format!($($arg)*))
    };
}

#[macro_export]
macro_rules! log_info {
    ($($arg:tt)*) => {
        $crate::utils::logger::logger().log($crate::utils::logger::LogLevel::Info, format!($($arg)*))
    };
}

#[macro_export]
macro_rules! log_success {
    ($($arg:tt)*) => {
        $crate::utils::logger::logger().log($crate::utils::logger::LogLevel::Success, format!($($arg)*))
    };
}

#[macro_export]
macro_rules! log_debug {
    ($($arg:tt)*) => {
        $crate::utils::logger::logger().log($crate::utils::logger::LogLevel::Debug, format!($($arg)*))
    };
}

#[macro_export]
macro_rules! log_trace {
    ($($arg:tt)*) => {
        $crate::utils::logger::logger().log($crate::utils::logger::LogLevel::Trace, format!($($arg)*))
    };
}

#[cfg(test)]
mod tests {
    use super::LogLevel;

    #[test]
    fn verbosity_maps_to_levels() {
        assert_eq!(LogLevel::from_verbosity(0), LogLevel::Success);
        assert_eq!(LogLevel::from_verbosity(1), LogLevel::Info);
        assert_eq!(LogLevel::from_verbosity(2), LogLevel::Debug);
        assert_eq!(LogLevel::from_verbosity(3), LogLevel::Trace);
        assert_eq!(LogLevel::from_verbosity(9), LogLevel::Trace);
    }
}
