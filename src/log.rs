//! Minimal logger: stderr (optional) plus an append-only file under the state dir.

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::Mutex;

use log::{Level, LevelFilter, Log, Metadata, Record};

struct Logger {
    level: LevelFilter,
    stderr: bool,
    file: Mutex<Option<File>>,
}

impl Log for Logger {
    fn enabled(&self, metadata: &Metadata) -> bool {
        metadata.level() <= self.level
    }

    fn log(&self, record: &Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let line = format!("[{}] {}", record.level(), record.args());
        if self.stderr {
            eprintln!("{line}");
        }
        if let Ok(mut guard) = self.file.lock()
            && let Some(file) = guard.as_mut()
        {
            // Logging must never fail the program.
            let _ = writeln!(file, "{line}");
        }
    }

    fn flush(&self) {}
}

fn parse_level(text: &str) -> Option<LevelFilter> {
    match text {
        "error" => Some(LevelFilter::Error),
        "warn" => Some(LevelFilter::Warn),
        "info" => Some(LevelFilter::Info),
        "debug" => Some(LevelFilter::Debug),
        _ => None,
    }
}

fn open_log_file(dir: &Path) -> Option<File> {
    fs::create_dir_all(dir).ok()?;
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("radiostrap.log"))
        .ok()
}

/// Install the global logger. `stderr = false` logs to file only (used by `mcp`).
/// Level comes from `RADIOSTRAP_LOG`.
pub fn init(logs_dir: &Path, stderr: bool) {
    let requested = std::env::var("RADIOSTRAP_LOG").ok();
    let parsed = requested.as_deref().and_then(parse_level);
    let logger = Logger {
        level: parsed.unwrap_or(LevelFilter::Info),
        stderr,
        file: Mutex::new(open_log_file(logs_dir)),
    };
    let max = logger.level;
    if log::set_boxed_logger(Box::new(logger)).is_err() {
        return;
    }
    log::set_max_level(max);
    if let (Some(value), None) = (requested, parsed) {
        log::log!(Level::Warn, "invalid RADIOSTRAP_LOG={value:?}; using info");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_parse() {
        assert_eq!(parse_level("debug"), Some(LevelFilter::Debug));
        assert_eq!(parse_level("loud"), None);
    }
}
