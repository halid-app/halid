//! The app's per-user directories (docs/guide/files.md); finding one never moves it.

use std::fs::{File, OpenOptions, TryLockError};
use std::path::{Path, PathBuf};

use crate::StoreError;

const APP: &str = "halid";
/// In the data directory, locked by the copy of Halid that writes it.
const LOCK_FILE: &str = "halid.lock";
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

/// Two copies of Halid would write over each other; where locking fails (some shares), it isn't.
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

pub fn log_dir() -> Option<PathBuf> {
    for_this_os(
        home().map(|h| h.join("Library/Logs").join(APP)),
        env("LOCALAPPDATA").map(|b| b.join(APP).join("logs")),
        env("XDG_STATE_HOME")
            .or_else(|| home().map(|h| h.join(".local/state")))
            .map(|b| b.join(APP)),
    )
}

fn renamed(base: &Path) -> Renamed {
    Renamed::new(base, APP, OLD_APP)
}

/// Run once at start; a directory that can't be moved stays, and is used there.
pub fn move_from_old_name() {
    for base in [data_base(), config_base(), cache_base()]
        .into_iter()
        .flatten()
    {
        renamed(&base).settle();
    }
}

/// Renamed in M4; only the app's start and a scan's save move it ([`Renamed::settle`]).
pub(crate) struct Renamed {
    pub new: PathBuf,
    pub old: PathBuf,
}

impl Renamed {
    pub fn new(parent: &Path, name: &str, old_name: &str) -> Self {
        Self {
            new: parent.join(name),
            old: parent.join(old_name),
        }
    }

    fn only_old(&self) -> bool {
        !self.new.exists() && self.old.is_dir()
    }

    /// Nothing moves: the old one while only that is there.
    pub fn current(self) -> PathBuf {
        if self.only_old() {
            self.old
        } else {
            self.new
        }
    }

    /// Moved to the new name when only the old is there; true when this moved it.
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
