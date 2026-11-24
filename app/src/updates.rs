//! Opt-in updates (NFR-DIST-02), through the Tauri updater. The UI asks
//! for a check only when Preferences' Check for updates is on, or when Help
//! asks now, so off the app makes no requests (NFR-PRIV-01). A check at
//! start looks at most once a day. An update is installed only when the
//! user says so, never during an export: the app saves everything, installs
//! the new version, and starts again.
//!
//! The update's signature is checked against the public key in
//! `tauri.conf.json` (`plugins.updater.pubkey`). A build without one, as
//! from source, never looks.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use halid_engine::Engine;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, Runtime, State};
use tauri_plugin_updater::{Update, UpdaterExt};

/// How long a check at start lasts, in seconds: a day.
const DAY: u64 = 24 * 60 * 60;
/// When the app last looked, in its data directory.
const FILE: &str = "updates.json";

/// The update found, waiting to be installed, and when the app last looked.
pub struct Updates {
    file: PathBuf,
    pending: Mutex<Option<Update>>,
}

impl Updates {
    pub fn new(data_dir: &Path) -> Self {
        Self {
            file: data_dir.join(FILE),
            pending: Mutex::default(),
        }
    }

    fn last_checked(&self) -> Option<u64> {
        let text = std::fs::read_to_string(&self.file).ok()?;
        Some(serde_json::from_str::<Checked>(&text).ok()?.checked)
    }

    fn mark_checked(&self, now: u64) {
        // A new library has no data directory until it saves something.
        let written = self
            .file
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&self.file, format!("{{\"checked\": {now}}}\n")));
        if let Err(e) = written {
            log::warn!(
                "couldn't note the update check in {}: {e}",
                self.file.display()
            );
        }
    }
}

#[derive(Deserialize)]
struct Checked {
    checked: u64,
}

/// What a check found.
#[derive(Debug, PartialEq, Serialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum UpdateCheck {
    /// This build has no update key: it never looks.
    NotSetUp,
    /// It looked less than a day ago.
    NotDue,
    UpToDate,
    Available {
        version: String,
        notes: Option<String>,
        date: Option<String>,
    },
    Failed {
        reason: String,
    },
}

/// Whether a check at start is due: none yet, or the last a day or more ago.
fn due(last: Option<u64>, now: u64) -> bool {
    last.is_none_or(|last| now.saturating_sub(last) >= DAY)
}

/// Whether this build can check: it has the updater's public key.
fn set_up<R: Runtime>(app: &AppHandle<R>) -> bool {
    let updater = app.config().plugins.0.get("updater");
    updater
        .and_then(|u| u.get("pubkey"))
        .and_then(|k| k.as_str())
        .is_some_and(|k| !k.trim().is_empty())
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Look for a newer release: at start (`force` false, at most once a day),
/// or now, from Help.
#[tauri::command]
pub async fn check_update<R: Runtime>(
    app: AppHandle<R>,
    updates: State<'_, Updates>,
    force: bool,
) -> Result<UpdateCheck, ()> {
    if !set_up(&app) {
        return Ok(UpdateCheck::NotSetUp);
    }
    let now = now();
    if !force && !due(updates.last_checked(), now) {
        return Ok(UpdateCheck::NotDue);
    }
    updates.mark_checked(now);
    let found = match app.updater() {
        Ok(updater) => updater.check().await,
        Err(e) => Err(e),
    };
    Ok(match found {
        Ok(Some(update)) => {
            log::info!("Halid {} is out", update.version);
            let found = UpdateCheck::Available {
                version: update.version.clone(),
                notes: update.body.clone(),
                date: update.date.map(|d| d.to_string()),
            };
            *updates.pending.lock().expect("not poisoned") = Some(update);
            found
        }
        Ok(None) => UpdateCheck::UpToDate,
        Err(e) => {
            log::warn!("the update check failed: {e}");
            UpdateCheck::Failed {
                reason: e.to_string(),
            }
        }
    })
}

/// Install the update found, and start again: downloaded and its signature
/// checked first, then everything saved. Refused while an export runs.
#[tauri::command]
pub async fn install_update<R: Runtime>(
    app: AppHandle<R>,
    updates: State<'_, Updates>,
) -> Result<(), String> {
    if app.state::<Engine>().exporting() {
        return Err("exporting".into());
    }
    let Some(update) = updates.pending.lock().expect("not poisoned").take() else {
        return Err("no update found".into());
    };
    let bytes = match update.download(|_, _| {}, || {}).await {
        Ok(bytes) => bytes,
        Err(e) => {
            log::warn!("the update's download failed: {e}");
            *updates.pending.lock().expect("not poisoned") = Some(update);
            return Err(e.to_string());
        }
    };
    // Everything saved before the new version takes the app's place.
    app.state::<Engine>().shutdown();
    log::info!("installing Halid {}", update.version);
    // On Windows the installer takes over and the app ends here.
    if let Err(e) = update.install(bytes) {
        log::error!("the update couldn't be installed: {e}");
        return Err(e.to_string());
    }
    app.restart();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_check_at_start_is_due_once_a_day() {
        let now = 1_800_000_000;
        assert!(due(None, now), "never yet");
        assert!(!due(Some(now - 60), now), "a minute ago");
        assert!(!due(Some(now - DAY + 1), now));
        assert!(due(Some(now - DAY), now), "a day ago");
        assert!(!due(Some(now + 60), now), "a clock set back waits");
    }

    #[test]
    fn the_last_check_is_kept_in_the_data_directory() {
        let dir = tempfile::tempdir().unwrap();
        // A new library's: not made yet.
        let data = dir.path().join("data");
        let updates = Updates::new(&data);
        assert_eq!(updates.last_checked(), None);
        updates.mark_checked(1_800_000_000);
        assert_eq!(updates.last_checked(), Some(1_800_000_000));
        std::fs::write(data.join(FILE), b"{ not json").unwrap();
        assert_eq!(updates.last_checked(), None, "unreadable: due");
    }
}
