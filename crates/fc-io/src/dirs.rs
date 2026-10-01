//! The app's per-user directories (FR-DATA-02, FR-DATA-06, §9.4).
//!
//! | Directory | Holds | macOS | Windows | Linux |
//! |---|---|---|---|---|
//! | data | `library.json`, read-only fallbacks | `~/Library/Application Support` | `%APPDATA%` | `$XDG_DATA_HOME` or `~/.local/share` |
//! | config | custom stocks, scan setups, preferences | `~/Library/Application Support` | `%APPDATA%` | `$XDG_CONFIG_HOME` or `~/.config` |
//! | cache | proxies and thumbnails | `~/Library/Caches` | `%LOCALAPPDATA%` | `$XDG_CACHE_HOME` or `~/.cache` |
//!
//! Each is the base above plus `film-converter`.

use std::path::PathBuf;

const APP: &str = "film-converter";

fn env(key: &str) -> Option<PathBuf> {
    std::env::var_os(key).filter(|v| !v.is_empty()).map(PathBuf::from)
}

fn home() -> Option<PathBuf> {
    env("HOME")
}

fn app_dir(macos: Option<PathBuf>, windows: Option<PathBuf>, linux: Option<PathBuf>) -> Option<PathBuf> {
    let base = if cfg!(target_os = "macos") {
        macos
    } else if cfg!(windows) {
        windows
    } else {
        linux
    }?;
    Some(base.join(APP))
}

/// `library.json` and the state of read-only scan folders.
pub fn data_dir() -> Option<PathBuf> {
    app_dir(
        home().map(|h| h.join("Library/Application Support")),
        env("APPDATA"),
        env("XDG_DATA_HOME").or_else(|| home().map(|h| h.join(".local/share"))),
    )
}

/// Custom stocks, scan setups, key maps and preferences (FR-DATA-06).
pub fn config_dir() -> Option<PathBuf> {
    app_dir(
        home().map(|h| h.join("Library/Application Support")),
        env("APPDATA"),
        env("XDG_CONFIG_HOME").or_else(|| home().map(|h| h.join(".config"))),
    )
}

/// Proxies and thumbnails (§9.4): safe to delete.
pub fn cache_dir() -> Option<PathBuf> {
    app_dir(
        home().map(|h| h.join("Library/Caches")),
        env("LOCALAPPDATA"),
        env("XDG_CACHE_HOME").or_else(|| home().map(|h| h.join(".cache"))),
    )
}
