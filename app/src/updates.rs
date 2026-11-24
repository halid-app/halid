//! Opt-in updates (NFR-DIST-02), through the Tauri updater. The UI asks
//! for a check only when Preferences' Check for updates is on, or when Help
//! asks now, so off the app makes no requests (NFR-PRIV-01). A check at
//! start looks at most once a day. An update is installed only when the
//! user says so, never during an export: the app installs the new version,
//! saves everything, and starts again.
//!
//! The update's signature is checked against the public key in
//! `tauri.conf.json` (`plugins.updater.pubkey`). A build without one, as
//! from source, never looks.

use std::fmt::Display;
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
    let handle = app.clone();
    let updater = app
        .updater_builder()
        // On Windows the installer ends the app inside `install`, with no
        // `RunEvent::Exit`: everything is saved first, here.
        .on_before_exit(move || {
            if let Some(engine) = handle.try_state::<Engine>() {
                engine.shutdown();
            }
            handle.cleanup_before_exit();
        })
        .build();
    let found = match updater {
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
/// checked first. Refused while an export runs. Everything is saved as the
/// app ends (`RunEvent::Exit`), before the new version starts.
#[tauri::command]
pub async fn install_update<R: Runtime>(
    app: AppHandle<R>,
    updates: State<'_, Updates>,
) -> Result<(), String> {
    let exporting = || app.state::<Engine>().exporting();
    install(
        &updates.pending,
        exporting,
        async |update: &Update| update.download(|_, _| {}, || {}).await,
        |update, bytes| {
            log::info!("installing Halid {}", update.version);
            // On Windows the installer takes over and the app ends here.
            update.install(bytes)
        },
    )
    .await?;
    app.restart();
}

/// The update in `pending`, downloaded and installed. Refused while an
/// export runs: before the download, and after it, as the dialog can be
/// closed meanwhile and an export started. The app goes on as it was until
/// the restart, so an install that fails leaves it working.
async fn install<U, B, E: Display>(
    pending: &Mutex<Option<U>>,
    exporting: impl Fn() -> bool,
    download: impl AsyncFnOnce(&U) -> Result<B, E>,
    install: impl FnOnce(&U, B) -> Result<(), E>,
) -> Result<(), String> {
    if exporting() {
        return Err(EXPORTING.into());
    }
    let Some(update) = pending.lock().expect("not poisoned").take() else {
        return Err("no update found".into());
    };
    let keep = |update| *pending.lock().expect("not poisoned") = Some(update);
    let bytes = match download(&update).await {
        Ok(bytes) => bytes,
        Err(e) => {
            log::warn!("the update's download failed: {e}");
            keep(update);
            return Err(e.to_string());
        }
    };
    if exporting() {
        keep(update);
        return Err(EXPORTING.into());
    }
    install(&update, bytes).map_err(|e| {
        log::error!("the update couldn't be installed: {e}");
        e.to_string()
    })
}

/// Why an install was refused while an export runs: the UI says so in its words.
const EXPORTING: &str = "exporting";

#[cfg(test)]
mod tests {
    use super::*;

    /// What a fake update's steps saw.
    #[derive(Debug, Default, PartialEq)]
    struct Seen {
        downloads: u32,
        installed: Option<&'static str>,
    }

    #[test]
    fn an_export_started_during_the_download_keeps_the_update_for_later() {
        let pending = Mutex::new(Some("0.2.0"));
        let exporting = std::cell::Cell::new(false);
        let seen = std::cell::RefCell::new(Seen::default());
        let done = tauri::async_runtime::block_on(install(
            &pending,
            || exporting.get(),
            async |_: &&str| {
                seen.borrow_mut().downloads += 1;
                // The dialog closed, and an export started.
                exporting.set(true);
                Ok::<_, String>("bytes")
            },
            |&update, _| {
                seen.borrow_mut().installed = Some(update);
                Ok(())
            },
        ));
        assert_eq!(done, Err(EXPORTING.into()));
        assert_eq!(
            *seen.borrow(),
            Seen {
                downloads: 1,
                installed: None
            }
        );
        assert_eq!(*pending.lock().unwrap(), Some("0.2.0"), "kept");
    }

    #[test]
    fn an_install_that_fails_or_meets_an_export_says_why() {
        let pending = Mutex::new(Some("0.2.0"));
        let done = tauri::async_runtime::block_on(install(
            &pending,
            || false,
            async |_: &&str| Ok("bytes"),
            |_, _| Err("the app is on a read-only volume"),
        ));
        assert_eq!(done, Err("the app is on a read-only volume".into()));
        // And nothing installs with an export under way.
        *pending.lock().unwrap() = Some("0.2.0");
        let done = tauri::async_runtime::block_on(install(
            &pending,
            || true,
            async |_: &&str| -> Result<&str, &str> { unreachable!("no download") },
            |_, _| unreachable!("no install"),
        ));
        assert_eq!(done, Err(EXPORTING.into()));
    }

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
