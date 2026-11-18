//! The app's log file (FR-HELP-04): what happened, kept on this machine
//! (NFR-PRIV-01). Records go through the `log` facade, the app's own and
//! its libraries' warnings, to `halid.log` in the log directory
//! ([`crate::dirs::log_dir`]) and to stderr. Past 4 MiB the file is kept as
//! `halid.1.log` and a new one begun, so two files at most are kept.
//! Panics are logged too, with their backtrace.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use halid_core::model::Date;
use log::{Level, LevelFilter, Log, Metadata, Record};

const FILE: &str = "halid.log";
const OLD: &str = "halid.1.log";
/// The size a file may grow to before it is kept and a new one begun.
const LIMIT: u64 = 4 << 20;

/// Log to `dir` from now on, panics too; returns the log file's path. Only
/// the first logger set takes records: a later call, or one after another
/// logger was set, is an error.
pub fn start(dir: &Path) -> io::Result<PathBuf> {
    let logger = FileLog::open(dir, LIMIT)?;
    let path = logger.dir.join(FILE);
    log::set_boxed_logger(Box::new(logger))
        .map_err(|_| io::Error::other("another logger was set first"))?;
    log::set_max_level(LevelFilter::Info);
    std::panic::set_hook(Box::new(|info| {
        let thread = std::thread::current();
        let backtrace = std::backtrace::Backtrace::force_capture();
        log::error!(target: "halid::panic", "thread {} panicked: {info}\n{backtrace}", thread.name().unwrap_or("unnamed"));
    }));
    Ok(path)
}

/// The app's records from Info up; its libraries', warnings and errors.
fn wanted(m: &Metadata) -> bool {
    let ours = m.target().starts_with("halid");
    m.level() <= if ours { Level::Info } else { Level::Warn }
}

struct FileLog {
    dir: PathBuf,
    limit: u64,
    out: Mutex<Out>,
}

struct Out {
    /// None once the file couldn't be written: stderr still gets the records.
    file: Option<File>,
    size: u64,
}

impl FileLog {
    fn open(dir: &Path, limit: u64) -> io::Result<Self> {
        fs::create_dir_all(dir)?;
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(dir.join(FILE))?;
        let size = file.metadata()?.len();
        Ok(Self {
            dir: dir.to_owned(),
            limit,
            out: Mutex::new(Out {
                file: Some(file),
                size,
            }),
        })
    }

    fn rotate(&self, out: &mut Out) {
        out.file = None;
        let _ = fs::rename(self.dir.join(FILE), self.dir.join(OLD));
        out.file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.dir.join(FILE))
            .ok();
        out.size = 0;
    }
}

impl Log for FileLog {
    fn enabled(&self, m: &Metadata) -> bool {
        wanted(m)
    }

    fn log(&self, r: &Record) {
        if !self.enabled(r.metadata()) {
            return;
        }
        let line = format!(
            "{} {:<5} {}: {}\n",
            timestamp(SystemTime::now()),
            r.level(),
            r.target(),
            r.args()
        );
        let _ = io::stderr().write_all(line.as_bytes());
        // A record logged while another panicked mid-write still goes in.
        let mut out = self.out.lock().unwrap_or_else(|e| e.into_inner());
        if out.size + line.len() as u64 > self.limit {
            self.rotate(&mut out);
        }
        if let Some(file) = &mut out.file {
            if file.write_all(line.as_bytes()).is_ok() {
                out.size += line.len() as u64;
            }
        }
    }

    fn flush(&self) {
        if let Some(file) = &mut self.out.lock().unwrap_or_else(|e| e.into_inner()).file {
            let _ = file.flush();
        }
    }
}

/// A moment as UTC to the millisecond: `2026-10-20T21:04:05.123Z`. A
/// clock past the year 9999 has no date.
fn timestamp(at: SystemTime) -> String {
    let since = at.duration_since(UNIX_EPOCH).unwrap_or_default();
    let secs = since.as_secs();
    let (days, rest) = (secs / 86_400, secs % 86_400);
    let date = Date::from_unix_days(days as i64)
        .map(|d| d.to_string())
        .unwrap_or_default();
    format!(
        "{date}T{:02}:{:02}:{:02}.{:03}Z",
        rest / 3600,
        rest / 60 % 60,
        rest % 60,
        since.subsec_millis()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn record(logger: &FileLog, level: Level, target: &str, message: &str) {
        logger.log(
            &Record::builder()
                .level(level)
                .target(target)
                .args(format_args!("{message}"))
                .build(),
        );
    }

    #[test]
    fn a_moment_is_written_as_utc() {
        assert_eq!(timestamp(UNIX_EPOCH), "1970-01-01T00:00:00.000Z");
        assert_eq!(
            timestamp(UNIX_EPOCH + Duration::from_millis(1_792_530_245_123)),
            "2026-10-20T21:04:05.123Z"
        );
        // A leap day.
        assert_eq!(
            timestamp(UNIX_EPOCH + Duration::from_secs(951_782_400)),
            "2000-02-29T00:00:00.000Z"
        );
    }

    #[test]
    fn the_apps_records_and_its_libraries_warnings_go_in() {
        let dir = tempfile::tempdir().unwrap();
        let logger = FileLog::open(dir.path(), LIMIT).unwrap();
        record(&logger, Level::Info, "halid_engine::shell", "a scan opened");
        record(&logger, Level::Info, "wry::webview", "chatter");
        record(&logger, Level::Warn, "wry::webview", "a library's warning");
        logger.flush();
        let text = fs::read_to_string(dir.path().join(FILE)).unwrap();
        assert!(
            text.contains(" INFO  halid_engine::shell: a scan opened\n"),
            "{text}"
        );
        assert!(text.contains(" WARN  wry::webview: a library's warning\n"));
        assert!(!text.contains("chatter"));
    }

    #[test]
    fn a_full_file_is_kept_and_a_new_one_begun() {
        let dir = tempfile::tempdir().unwrap();
        let logger = FileLog::open(dir.path(), 200).unwrap();
        for i in 0..6 {
            record(
                &logger,
                Level::Error,
                "halid",
                &format!("record {i} {}", "x".repeat(30)),
            );
        }
        logger.flush();
        // Two records fit in 200 bytes: the third and the fifth begin new files.
        let new = fs::read_to_string(dir.path().join(FILE)).unwrap();
        let old = fs::read_to_string(dir.path().join(OLD)).unwrap();
        assert!(
            new.contains("record 4") && new.contains("record 5") && !new.contains("record 3"),
            "{new}"
        );
        assert!(
            old.contains("record 2") && old.contains("record 3") && !old.contains("record 1"),
            "{old}"
        );
        // Two files at most.
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
    }
}
