//! Opt-in updates (NFR-DIST-02); a build without the updater's public key never looks.

use std::fmt::Display;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use halid_engine::Engine;
use serde::{Deserialize, Serialize};
use tauri::async_runtime::Mutex;
use tauri::{AppHandle, Manager, Runtime, State};
use tauri_plugin_updater::{Update, UpdaterExt};

const DAY: u64 = 24 * 60 * 60;
/// When the app last looked, in its data directory.
const FILE: &str = "updates.json";

pub struct Updates {
    file: PathBuf,
    // Async: an install waits for the download under way, then uses it.
    found: Mutex<Option<Found<Update>>>,
}

/// The update a check found, and its bundle once downloaded.
struct Found<U, B = Vec<u8>> {
    update: U,
    bytes: Option<B>,
}

impl Updates {
    pub fn new(data_dir: &Path) -> Self {
        Self {
            file: data_dir.join(FILE),
            found: Mutex::default(),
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

fn due(last: Option<u64>, now: u64) -> bool {
    last.is_none_or(|last| now.saturating_sub(last) >= DAY)
}

pub fn set_up<R: Runtime>(app: &AppHandle<R>) -> bool {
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

/// At start (`force` false, at most once a day), or now, from Help.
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
        // Windows' installer ends the app inside `install`, with no `RunEvent::Exit`.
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
            keep(&mut *updates.found.lock().await, update, |u| &u.version);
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

/// Quietly, once a check at start or while open found one, so it installs at once when asked.
#[tauri::command]
pub async fn download_update(updates: State<'_, Updates>) -> Result<(), String> {
    let mut found = updates.found.lock().await;
    let found = found.as_mut().ok_or(NOTHING_FOUND)?;
    let bytes = bundle(found, async |update: &Update| {
        update.download(|_, _| {}, || {}).await
    })
    .await?;
    found.bytes = Some(bytes);
    Ok(())
}

/// Everything is saved as the app ends (`RunEvent::Exit`), before the new version starts.
#[tauri::command]
pub async fn install_update<R: Runtime>(
    app: AppHandle<R>,
    updates: State<'_, Updates>,
) -> Result<(), String> {
    let exporting = || app.state::<Engine>().exporting();
    install(
        &updates.found,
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

/// A check that finds the release already downloaded keeps it, with the bundle its signature checked.
fn keep<U, B>(found: &mut Option<Found<U, B>>, update: U, version: impl Fn(&U) -> &str) {
    let downloaded = found
        .as_ref()
        .is_some_and(|f| f.bytes.is_some() && version(&f.update) == version(&update));
    if !downloaded {
        *found = Some(Found {
            update,
            bytes: None,
        });
    }
}

/// The bundle downloaded already, or now.
async fn bundle<U, B, E: Display>(
    found: &mut Found<U, B>,
    download: impl AsyncFnOnce(&U) -> Result<B, E>,
) -> Result<B, String> {
    match found.bytes.take() {
        Some(bytes) => Ok(bytes),
        None => download(&found.update).await.map_err(|e| {
            log::warn!("the update's download failed: {e}");
            e.to_string()
        }),
    }
}

/// Exports are checked after the download too: the dialog may close and one start meanwhile.
async fn install<U, B, E: Display>(
    found: &Mutex<Option<Found<U, B>>>,
    exporting: impl Fn() -> bool,
    download: impl AsyncFnOnce(&U) -> Result<B, E>,
    install: impl FnOnce(&U, B) -> Result<(), E>,
) -> Result<(), String> {
    if exporting() {
        return Err(EXPORTING.into());
    }
    let mut found = found.lock().await;
    let found = found.as_mut().ok_or(NOTHING_FOUND)?;
    let bytes = bundle(found, download).await?;
    if exporting() {
        found.bytes = Some(bytes);
        return Err(EXPORTING.into());
    }
    install(&found.update, bytes).map_err(|e| {
        log::error!("the update couldn't be installed: {e}");
        e.to_string()
    })
}

const NOTHING_FOUND: &str = "no update found";

/// Why an install was refused while an export runs: the UI says so in its words.
const EXPORTING: &str = "exporting";

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default, PartialEq)]
    struct Seen {
        downloads: u32,
        installed: Option<&'static str>,
    }

    fn found(update: &'static str) -> Mutex<Option<Found<&'static str, &'static str>>> {
        Mutex::new(Some(Found {
            update,
            bytes: None,
        }))
    }

    #[test]
    fn an_export_started_during_the_download_keeps_the_update_for_later() {
        let found = found("0.2.0");
        let exporting = std::cell::Cell::new(false);
        let seen = std::cell::RefCell::new(Seen::default());
        let done = tauri::async_runtime::block_on(install(
            &found,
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
        // The export written, the bundle kept is installed.
        exporting.set(false);
        let done = tauri::async_runtime::block_on(install(
            &found,
            || false,
            async |_: &&str| -> Result<&str, String> { unreachable!("downloaded already") },
            |&update, _| {
                seen.borrow_mut().installed = Some(update);
                Ok(())
            },
        ));
        assert_eq!(done, Ok(()));
        assert_eq!(seen.borrow().installed, Some("0.2.0"));
    }

    #[test]
    fn an_install_that_fails_or_meets_an_export_says_why() {
        let found = found("0.2.0");
        let done = tauri::async_runtime::block_on(install(
            &found,
            || false,
            async |_: &&str| Ok("bytes"),
            |_, _| Err("the app is on a read-only volume"),
        ));
        assert_eq!(done, Err("the app is on a read-only volume".into()));
        // And nothing installs with an export under way.
        let done = tauri::async_runtime::block_on(install(
            &found,
            || true,
            async |_: &&str| -> Result<&str, &str> { unreachable!("no download") },
            |_, _| unreachable!("no install"),
        ));
        assert_eq!(done, Err(EXPORTING.into()));
        let none = Mutex::new(None);
        let done = tauri::async_runtime::block_on(install(
            &none,
            || false,
            async |_: &&str| -> Result<&str, &str> { unreachable!("no download") },
            |_, _| unreachable!("no install"),
        ));
        assert_eq!(done, Err(NOTHING_FOUND.into()));
    }

    #[test]
    fn a_check_that_finds_the_release_downloaded_keeps_its_bundle() {
        // A release is its version and where its bundle is.
        fn version<'r>(u: &'r (&str, &str)) -> &'r str {
            u.0
        }
        let mut found = Some(Found {
            update: ("0.2.0", "a"),
            bytes: None,
        });
        keep(&mut found, ("0.2.0", "b"), version);
        assert_eq!(
            found.as_ref().map(|f| f.update),
            Some(("0.2.0", "b")),
            "not downloaded: the newer find"
        );
        found.as_mut().unwrap().bytes = Some("bytes");
        keep(&mut found, ("0.2.0", "c"), version);
        let kept = found.as_ref().map(|f| (f.update, f.bytes));
        assert_eq!(kept, Some((("0.2.0", "b"), Some("bytes"))));
        keep(&mut found, ("0.3.0", "d"), version);
        let newer = found.as_ref().map(|f| (f.update, f.bytes));
        assert_eq!(newer, Some((("0.3.0", "d"), None)));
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
