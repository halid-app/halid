//! The app's per-user directories (FR-DATA-02, FR-DATA-06, §9.4).
//!
//! | Directory | Holds | macOS | Windows | Linux |
//! |---|---|---|---|---|
//! | data | `library.json`, read-only fallbacks | `~/Library/Application Support` | `%APPDATA%` | `$XDG_DATA_HOME` or `~/.local/share` |
//! | config | custom stocks, scan setups, preferences | `~/Library/Application Support` | `%APPDATA%` | `$XDG_CONFIG_HOME` or `~/.config` |
//! | cache | proxies and thumbnails | `~/Library/Caches` | `%LOCALAPPDATA%` | `$XDG_CACHE_HOME` or `~/.cache` |
//! | log | the log file ([`crate::log`]) | `~/Library/Logs` | `%LOCALAPPDATA%` (`halid\logs`) | `$XDG_STATE_HOME` or `~/.local/state` |
//!
//! Each is the base above plus `halid`, but the log, which is new in M4. Until M4 it was `film-converter`:
//! [`move_from_old_name`], which the app runs once at start, moves
//! a directory only the old name has. Finding the directories never moves
//! anything: one only the old name has is used where it is.

use std::fs::{File, OpenOptions, TryLockError};
use std::path::{Path, PathBuf};

use crate::StoreError;

const APP: &str = "halid";
/// In the data directory, locked by the copy of Halid that writes it.
const LOCK_FILE: &str = "halid.lock";
/// The name the app's directories had until M4.
const OLD_APP: &str = "film-converter";

fn env(key: &str) -> Option<PathBuf> {
    std::env::var_os(key)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

fn home() -> Option<PathBuf> {
    env("HOME")
}

fn for_this_os(
    macos: Option<PathBuf>,
    windows: Option<PathBuf>,
    linux: Option<PathBuf>,
) -> Option<PathBuf> {
    if cfg!(target_os = "macos") {
        macos
    } else if cfg!(windows) {
        windows
    } else {
        linux
    }
}

fn data_base() -> Option<PathBuf> {
    for_this_os(
        home().map(|h| h.join("Library/Application Support")),
        env("APPDATA"),
        env("XDG_DATA_HOME").or_else(|| home().map(|h| h.join(".local/share"))),
    )
}

fn config_base() -> Option<PathBuf> {
    for_this_os(
        home().map(|h| h.join("Library/Application Support")),
        env("APPDATA"),
        env("XDG_CONFIG_HOME").or_else(|| home().map(|h| h.join(".config"))),
    )
}

fn cache_base() -> Option<PathBuf> {
    for_this_os(
        home().map(|h| h.join("Library/Caches")),
        env("LOCALAPPDATA"),
        env("XDG_CACHE_HOME").or_else(|| home().map(|h| h.join(".cache"))),
    )
}

/// `library.json` and the state of read-only scan folders.
pub fn data_dir() -> Option<PathBuf> {
    data_base().map(|b| renamed(&b).current())
}

/// Custom stocks, scan setups, key maps and preferences (FR-DATA-06).
pub fn config_dir() -> Option<PathBuf> {
    config_base().map(|b| renamed(&b).current())
}

/// Hold the data directory `data` for this process until the returned
/// file is dropped: two copies of Halid each write the whole library over
/// the other's changes. Fails with [`StoreError::InUse`] while another
/// process holds it. Where the file system can't lock at all (some network
/// shares), it isn't held, and the log says so: refusing to start there
/// would leave Halid unusable.
pub fn hold(data: &Path) -> Result<File, StoreError> {
    std::fs::create_dir_all(data).map_err(|e| StoreError::io(data, e))?;
    let path = data.join(LOCK_FILE);
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&path)
        .map_err(|e| StoreError::io(&path, e))?;
    match file.try_lock() {
        Ok(()) => {}
        Err(TryLockError::WouldBlock) => {
            return Err(StoreError::InUse {
                path: data.to_owned(),
            })
        }
        Err(TryLockError::Error(e)) => log::warn!(
            "couldn't lock {}: {e}; a second copy of Halid wouldn't be noticed",
            path.display()
        ),
    }
    Ok(file)
}

/// Proxies and thumbnails (§9.4): safe to delete.
pub fn cache_dir() -> Option<PathBuf> {
    cache_base().map(|b| renamed(&b).current())
}

/// The log file (FR-HELP-04), where each system keeps apps' logs.
pub fn log_dir() -> Option<PathBuf> {
    for_this_os(
        home().map(|h| h.join("Library/Logs").join(APP)),
        env("LOCALAPPDATA").map(|b| b.join(APP).join("logs")),
        env("XDG_STATE_HOME")
            .or_else(|| home().map(|h| h.join(".local/state")))
            .map(|b| b.join(APP)),
    )
}

/// `base`'s directory for the app.
fn renamed(base: &Path) -> Renamed {
    Renamed::new(base, APP, OLD_APP)
}

/// Move the app's directories that only have their old name to the new one:
/// what the app does once at start, before it reads them. One that
/// can't be moved stays where it is, and is used there.
pub fn move_from_old_name() {
    for base in [data_base(), config_base(), cache_base()]
        .into_iter()
        .flatten()
    {
        renamed(&base).settle();
    }
}

/// A directory renamed in M4: the app's own, and a scan's state
/// folder. Finding it never moves it: [`Renamed::current`] is the old one
/// while only that is there. Only the app's start and a scan's save move
/// it ([`Renamed::settle`]).
pub(crate) struct Renamed {
    pub new: PathBuf,
    pub old: PathBuf,
}

impl Renamed {
    /// `parent`'s directory `name`, which was `old_name`.
    pub fn new(parent: &Path, name: &str, old_name: &str) -> Self {
        Self {
            new: parent.join(name),
            old: parent.join(old_name),
        }
    }

    /// Whether only the old name is there: what's to be moved.
    fn only_old(&self) -> bool {
        !self.new.exists() && self.old.is_dir()
    }

    /// The directory as it is: the old one while only that is there, the new
    /// one otherwise. Nothing moves.
    pub fn current(self) -> PathBuf {
        if self.only_old() {
            self.old
        } else {
            self.new
        }
    }

    /// The directory, moved to the new name when only the old one is there,
    /// and whether this moved it. One that can't be moved stays where it is.
    pub fn settle(self) -> (PathBuf, bool) {
        if !self.only_old() {
            return (self.new, false);
        }
        match std::fs::rename(&self.old, &self.new) {
            Ok(()) => (self.new, true),
            Err(_) => (self.old, false),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_old_names_directory_is_used_until_it_is_moved() {
        let base = tempfile::tempdir().unwrap();
        assert_eq!(
            renamed(base.path()).current(),
            base.path().join("halid"),
            "neither there: the new name"
        );
        let old = base.path().join("film-converter");
        std::fs::create_dir(&old).unwrap();
        std::fs::write(old.join("library.json"), b"{}").unwrap();
        assert_eq!(
            renamed(base.path()).current(),
            old,
            "only the old one: used where it is, not moved"
        );
        assert!(old.exists());
        assert_eq!(
            renamed(base.path()).settle(),
            (base.path().join("halid"), true)
        );
        assert_eq!(renamed(base.path()).current(), base.path().join("halid"));
        assert_eq!(
            std::fs::read(base.path().join("halid/library.json")).unwrap(),
            b"{}"
        );
        assert!(!old.exists());
        // Both there (an old build run since): the new one is kept, and nothing moves.
        std::fs::create_dir(&old).unwrap();
        assert_eq!(
            renamed(base.path()).settle(),
            (base.path().join("halid"), false)
        );
        assert_eq!(renamed(base.path()).current(), base.path().join("halid"));
        assert!(old.exists());
    }
}
