//! Per-session logger: stderr (optional) plus one file per process under `logs/`.
//!
//! Files are named `session-YYYYMMDD-HHMMSS-<pid>-<command>.log` (UTC); `latest.log` links to the
//! newest one and only the newest [`KEEP_SESSIONS`] files are kept.

use std::fs::{self, File};
use std::io::Write;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use log::{Level, LevelFilter, Log, Metadata, Record};

/// Log target for records that must reach the session file but not stderr.
pub const FILE_ONLY: &str = "file-only";

/// Session files kept in the log directory.
const KEEP_SESSIONS: usize = 20;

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
        if self.stderr && record.target() != FILE_ONLY {
            eprintln!("[{}] {}", record.level(), record.args());
        }
        if let Ok(mut guard) = self.file.lock()
            && let Some(file) = guard.as_mut()
        {
            let (_, time) = utc_stamp(now_seconds());
            // Logging must never fail the program.
            let _ = writeln!(file, "{time} [{}] {}", record.level(), record.args());
        }
    }

    fn flush(&self) {}
}

fn now_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// `("YYYYMMDD-HHMMSS", "HH:MM:SSZ")` for a Unix timestamp, in UTC.
#[must_use]
pub fn utc_stamp(seconds: u64) -> (String, String) {
    let days = i64::try_from(seconds / 86_400).unwrap_or(0);
    let rest = seconds % 86_400;
    let (hour, minute, second) = (rest / 3600, rest % 3600 / 60, rest % 60);
    // Civil-from-days (Howard Hinnant's algorithm).
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let mp = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (
        format!("{year:04}{month:02}{day:02}-{hour:02}{minute:02}{second:02}"),
        format!("{hour:02}:{minute:02}:{second:02}Z"),
    )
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

/// Keep only the newest `keep` `session-*.log` files (names sort chronologically).
fn prune(dir: &Path, keep: usize) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut sessions: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| {
                    name.starts_with("session-")
                        && Path::new(name).extension().is_some_and(|ext| ext == "log")
                })
        })
        .collect();
    sessions.sort();
    let excess = sessions.len().saturating_sub(keep);
    for old in sessions.into_iter().take(excess) {
        let _ = fs::remove_file(old);
    }
}

fn open_session_file(dir: &Path, command: &str) -> Option<(File, PathBuf)> {
    fs::create_dir_all(dir).ok()?;
    let (stamp, _) = utc_stamp(now_seconds());
    let name = format!("session-{stamp}-{}-{command}.log", std::process::id());
    let path = dir.join(&name);
    let file = File::create(&path).ok()?;
    let latest = dir.join("latest.log");
    let _ = fs::remove_file(&latest);
    let _ = symlink(&name, &latest);
    prune(dir, KEEP_SESSIONS);
    Some((file, path))
}

/// Install the global logger and start a new session log named after `command`.
///
/// `stderr = false` logs to file only (used by `mcp`). Level comes from `RADIOSTRAP_LOG`.
/// Returns the session log path when it could be created.
pub fn init(logs_dir: &Path, stderr: bool, command: &str) -> Option<PathBuf> {
    let requested = std::env::var("RADIOSTRAP_LOG").ok();
    let parsed = requested.as_deref().and_then(parse_level);
    let session = open_session_file(logs_dir, command);
    let path = session.as_ref().map(|(_, path)| path.clone());
    let logger = Logger {
        level: parsed.unwrap_or(LevelFilter::Info),
        stderr,
        file: Mutex::new(session.map(|(file, _)| file)),
    };
    let max = logger.level;
    if log::set_boxed_logger(Box::new(logger)).is_err() {
        return path;
    }
    log::set_max_level(max);
    log::info!(
        "radiostrap {} session: {command}",
        env!("CARGO_PKG_VERSION")
    );
    if let (Some(value), None) = (requested, parsed) {
        log::log!(Level::Warn, "invalid RADIOSTRAP_LOG={value:?}; using info");
    }
    path
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_parse() {
        assert_eq!(parse_level("debug"), Some(LevelFilter::Debug));
        assert_eq!(parse_level("loud"), None);
    }

    #[test]
    fn stamps_known_dates() {
        assert_eq!(utc_stamp(0).0, "19700101-000000");
        assert_eq!(utc_stamp(951_782_400 + 86_399).0, "20000229-235959");
        assert_eq!(utc_stamp(1_797_287_300).1, "22:28:20Z");
    }

    #[test]
    fn prune_keeps_newest() {
        let dir = tempfile::tempdir().unwrap();
        for n in 1..=5 {
            fs::write(
                dir.path()
                    .join(format!("session-2026010{n}-000000-1-run.log")),
                "",
            )
            .unwrap();
        }
        fs::write(dir.path().join("other.txt"), "").unwrap();
        prune(dir.path(), 2);
        let mut left: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        left.sort();
        assert_eq!(
            left,
            [
                "other.txt",
                "session-20260104-000000-1-run.log",
                "session-20260105-000000-1-run.log"
            ]
        );
    }
}
