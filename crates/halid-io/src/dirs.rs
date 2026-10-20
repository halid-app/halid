//! The app's per-user directories (FR-DATA-02, FR-DATA-06, §9.4).
//!
//! | Directory | Holds | macOS | Windows | Linux |
//! |---|---|---|---|---|
//! | data | `library.json`, read-only fallbacks | `~/Library/Application Support` | `%APPDATA%` | `$XDG_DATA_HOME` or `~/.local/share` |
//! | config | custom stocks, scan setups, preferences | `~/Library/Application Support` | `%APPDATA%` | `$XDG_CONFIG_HOME` or `~/.config` |
//! | cache | proxies and thumbnails | `~/Library/Caches` | `%LOCALAPPDATA%` | `$XDG_CACHE_HOME` or `~/.cache` |
//! | log | the log file ([`crate::log`]) | `~/Library/Logs` | `%LOCALAPPDATA%` (`halid\logs`) | `$XDG_STATE_HOME` or `~/.local/state` |
//!
//! Each is the base above plus `halid`, but the log, which is new in M4. Until M4 it was `film-converter`
//! (#155): [`move_from_old_name`], which the app runs once at start, moves
//! a directory only the old name has. Finding the directories never moves
//! anything: one only the old name has is used where it is.

use std::path::{Path, PathBuf};

const APP: &str = "halid";
/// The name the app's directories had until M4.
const OLD_APP: &str = "film-converter";

fn env(key: &str) -> Option<PathBuf> {
    std::env::var_os(key).filter(|v| !v.is_empty()).map(PathBuf::from)
}

fn home() -> Option<PathBuf> {
    env("HOME")
}

fn for_this_os(macos: Option<PathBuf>, windows: Option<PathBuf>, linux: Option<PathBuf>) -> Option<PathBuf> {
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
    for_this_os(home().map(|h| h.join("Library/Caches")), env("LOCALAPPDATA"), env("XDG_CACHE_HOME").or_else(|| home().map(|h| h.join(".cache"))))
}

/// `library.json` and the state of read-only scan folders.
pub fn data_dir() -> Option<PathBuf> {
    data_base().map(|b| named(&b))
}

/// Custom stocks, scan setups, key maps and preferences (FR-DATA-06).
pub fn config_dir() -> Option<PathBuf> {
    config_base().map(|b| named(&b))
}

/// Proxies and thumbnails (§9.4): safe to delete.
pub fn cache_dir() -> Option<PathBuf> {
    cache_base().map(|b| named(&b))
}

/// The log file (FR-HELP-04), where each system keeps apps' logs.
pub fn log_dir() -> Option<PathBuf> {
    for_this_os(
        home().map(|h| h.join("Library/Logs").join(APP)),
        env("LOCALAPPDATA").map(|b| b.join(APP).join("logs")),
        env("XDG_STATE_HOME").or_else(|| home().map(|h| h.join(".local/state"))).map(|b| b.join(APP)),
    )
}

/// `base`'s directory for the app: the new name's, or the old name's while
/// only that one is there.
fn named(base: &Path) -> PathBuf {
    let (new, old) = (base.join(APP), base.join(OLD_APP));
    if !new.exists() && old.is_dir() {
        old
    } else {
        new
    }
}

/// Move the app's directories that only have their old name to the new one
/// (#155): what the app does once at start, before it reads them. One that
/// can't be moved stays where it is, and is used there.
pub fn move_from_old_name() {
    for base in [data_base(), config_base(), cache_base()].into_iter().flatten() {
        move_in(&base);
    }
}

fn move_in(base: &Path) {
    let (new, old) = (base.join(APP), base.join(OLD_APP));
    if !new.exists() && old.is_dir() {
        let _ = std::fs::rename(&old, &new);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_old_names_directory_is_used_until_it_is_moved() {
        let base = tempfile::tempdir().unwrap();
        assert_eq!(named(base.path()), base.path().join("halid"), "neither there: the new name");
        let old = base.path().join("film-converter");
        std::fs::create_dir(&old).unwrap();
        std::fs::write(old.join("library.json"), b"{}").unwrap();
        assert_eq!(named(base.path()), old, "only the old one: used where it is, not moved");
        assert!(old.exists());
        move_in(base.path());
        assert_eq!(named(base.path()), base.path().join("halid"));
        assert_eq!(std::fs::read(base.path().join("halid/library.json")).unwrap(), b"{}");
        assert!(!old.exists());
        // Both there (an old build run since): the new one is kept, and nothing moves.
        std::fs::create_dir(&old).unwrap();
        move_in(base.path());
        assert_eq!(named(base.path()), base.path().join("halid"));
        assert!(old.exists());
    }
}
