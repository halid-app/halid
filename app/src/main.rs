//! Halid, the desktop app (SPEC §9.1, §9.2): the Tauri shell around
//! the React UI in `ui/`, on the engine (`halid-engine`). The UI sends every
//! command to `dispatch`, and gets every batch of events, in order, over the
//! channel it gives `subscribe` (§9.3); frames come over `fc://` (§9.4).

// Release builds on Windows are GUI apps, without a console window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod menu;
#[cfg(target_os = "macos")]
mod nap;
mod protocol;
mod updates;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use halid_engine::{Dirs, Engine};
use halid_state::{Batch, Command, Response};
use tauri::ipc::Channel;
use tauri::{AppHandle, Emitter, Manager, RunEvent, Runtime, WindowEvent};

/// Where the engine's batches go: the UI's channel, once it has subscribed.
/// Batches before that (the engine's start) are covered by the UI's first
/// command, `snapshot`.
#[derive(Clone, Default)]
struct Events(Arc<Mutex<Option<Channel<Batch>>>>);

#[tauri::command]
fn subscribe(events: tauri::State<'_, Events>, on_batch: Channel<Batch>) {
    *events.0.lock().expect("not poisoned") = Some(on_batch);
}

/// One command; resolves once the engine has handled it. It fails with
/// `"stopped"` once the engine has stopped (after a panic, NFR-REL-03).
#[tauri::command(async)]
fn dispatch(engine: tauri::State<'_, Engine>, command: Command) -> Result<Response, &'static str> {
    engine.dispatch(command).map_err(|_| "stopped")
}

/// Where the log is (FR-HELP-04): none when it couldn't be started.
struct LogFile(Option<PathBuf>);

/// What the UI caught going wrong, for the log (NFR-REL-03).
#[tauri::command]
fn log_ui(message: String) {
    log::error!(target: "halid::ui", "{message}");
}

/// The app, for Copy diagnostics (FR-HELP-05).
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct AppInfo {
    version: String,
    os: String,
    log_path: Option<PathBuf>,
}

/// The app's version as its bundle and the updater know it (NFR-DIST-02): the
/// workspace's, unless the build's config says another.
#[tauri::command]
fn app_info<R: Runtime>(app: AppHandle<R>, log: tauri::State<'_, LogFile>) -> AppInfo {
    let version = app.package_info().version.to_string();
    AppInfo {
        version,
        os: format!("{} {}", std::env::consts::OS, std::env::consts::ARCH),
        log_path: log.0.clone(),
    }
}

/// The third-party notices the bundle carries, for Help's licences
/// (FR-HELP-03); none in a build without them (development, e2e).
#[tauri::command]
fn third_party_notices<R: Runtime>(app: AppHandle<R>) -> Option<String> {
    std::fs::read_to_string(
        app.path()
            .resource_dir()
            .ok()?
            .join("THIRD-PARTY-NOTICES.md"),
    )
    .ok()
}

/// The changelog the bundle carries, for Help's What's new and the first
/// start after an update (NFR-DIST-02); none in a build without it.
#[tauri::command]
fn changelog<R: Runtime>(app: AppHandle<R>) -> Option<String> {
    std::fs::read_to_string(app.path().resource_dir().ok()?.join("CHANGELOG.md")).ok()
}

/// What the UI hears when quitting would stop an export: it asks first
/// (§10.6), and quits with `quit`.
const QUIT_REQUESTED: &str = "quit-requested";

/// Whether quitting asks the UI first: while an export runs, it's told
/// so, and the app quits once the UI says (`quit`).
fn asks_first<R: Runtime>(app: &AppHandle<R>) -> bool {
    let exporting = app.state::<Engine>().exporting();
    if exporting {
        let _ = app.emit(QUIT_REQUESTED, ());
    }
    exporting
}

fn quit_or_ask<R: Runtime>(app: &AppHandle<R>) {
    if !asks_first(app) {
        app.exit(0);
    }
}

/// Quit: what the UI does once it has cancelled the exports, or was asked to.
#[tauri::command]
fn quit(app: AppHandle) {
    app.exit(0);
}

/// End the process at once, with no chance to save: the real-app tests'
/// crash (SPEC §12). Only in `e2e` builds.
#[cfg(feature = "e2e")]
#[tauri::command]
fn e2e_crash() {
    std::process::abort();
}

/// The GPU parity tests' judge (SPEC §12): the ΔE2000 mean and max
/// between the renderer's read-back of a frame (the raw body: 8-bit RGBA,
/// rows top first) and the CPU's lossless render of it. The headers name
/// the frame and the revision drawn: "stale" while the frame is at a later
/// one. Only in `e2e` builds.
#[cfg(feature = "e2e")]
#[tauri::command(async)]
fn e2e_parity(
    engine: tauri::State<'_, Engine>,
    request: tauri::ipc::Request<'_>,
) -> Result<[f32; 2], String> {
    let tauri::ipc::InvokeBody::Raw(pixels) = request.body() else {
        return Err("the pixels, as a raw body".into());
    };
    let header = |name: &str| {
        request
            .headers()
            .get(name)
            .and_then(|v| v.to_str().ok())
            .ok_or(format!("no {name} header"))
    };
    let key = (
        header("fc-scan")?.into(),
        header("fc-variant")?.into(),
        header("fc-frame")?.into(),
    );
    let previews = engine.previews();
    if previews.rev(&key).map(|r| r.to_string()).as_deref() != Some(header("fc-rev")?) {
        return Err("stale".into());
    }
    let p = previews
        .parity(&key, pixels)
        .ok_or("no detail render of that size")?;
    Ok([p.mean, p.max])
}

fn handlers() -> impl Fn(tauri::ipc::Invoke) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        subscribe,
        dispatch,
        quit,
        log_ui,
        app_info,
        third_party_notices,
        changelog,
        updates::check_update,
        updates::install_update,
        #[cfg(feature = "e2e")]
        e2e_crash,
        #[cfg(feature = "e2e")]
        e2e_parity
    ]
}

fn main() {
    // The log first, before a plugin can take the logger (FR-HELP-04); the
    // app goes on without one it can't write.
    let context = tauri::generate_context!();
    let version = context.package_info().version.to_string();
    let dirs = Dirs::user_at_start();
    let log = dirs
        .as_ref()
        .and_then(|dirs| match halid_io::log::start(&dirs.log) {
            Ok(path) => {
                log::info!(
                    "Halid {version} on {} {}, logging to {}",
                    std::env::consts::OS,
                    std::env::consts::ARCH,
                    path.display()
                );
                Some(path)
            }
            Err(e) => {
                eprintln!("halid: no log in {}: {e}", dirs.log.display());
                None
            }
        });
    let events = Events::default();
    let sink = events.clone();
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        // "Show in Finder" for an export's folder.
        .plugin(tauri_plugin_opener::init())
        // Opt-in updates (NFR-DIST-02): only through `updates`' commands.
        .plugin(tauri_plugin_updater::Builder::new().build())
        .on_menu_event(|app, event| {
            if event.id() == menu::QUIT {
                quit_or_ask(app);
            } else if menu::is_ui(event.id().as_ref()) {
                let _ = app.emit(menu::UI, event.id().as_ref());
            }
        })
        .on_window_event(|window, event| {
            // Closing the window quits: while an export runs, the UI asks first.
            if let WindowEvent::CloseRequested { api, .. } = event {
                if asks_first(window.app_handle()) {
                    api.prevent_close();
                }
            }
        })
        .register_asynchronous_uri_scheme_protocol("fc", |ctx, request, responder| {
            let previews = ctx.app_handle().state::<Engine>().previews();
            // Off the protocol's thread: a tile waits for its render.
            protocol::answer(previews, request, move |response| {
                responder.respond(response)
            });
        })
        .manage(events)
        .manage(LogFile(log))
        .setup(move |app| {
            let dirs = dirs.ok_or("no home directory for the library")?;
            app.manage(updates::Updates::new(&dirs.data));
            let engine = Engine::start(dirs, move |batch| {
                if let Some(channel) = sink.0.lock().expect("not poisoned").as_ref() {
                    // A closed window can't receive it; the next snapshot will.
                    let _ = channel.send(batch);
                }
            })?;
            // Not napped while the engine works.
            #[cfg(target_os = "macos")]
            {
                let handle = app.handle().clone();
                engine.on_busy(move |busy| {
                    let _ = handle.run_on_main_thread(move || nap::hold(busy));
                });
            }
            app.manage(engine);
            Ok(())
        })
        .invoke_handler(handlers());
    #[cfg(feature = "e2e")]
    let app = app.plugin(tauri_plugin_wdio::init());
    #[cfg(all(feature = "e2e", not(windows)))]
    let app = app.plugin(tauri_plugin_wdio_webdriver::init());
    #[cfg(target_os = "macos")]
    let app = app.menu(menu::build);
    let app = app.build(context).expect("Halid failed to start");
    app.run(|handle, event| {
        // Everything is saved on quit (FR-DATA-03).
        if let RunEvent::Exit = event {
            handle.state::<Engine>().shutdown();
        }
    });
}

#[cfg(test)]
mod tests {
    /// One version: the bundles take the workspace's, and the UI's
    /// package says the same.
    #[test]
    fn the_ui_has_the_apps_version() {
        let ui: serde_json::Value =
            serde_json::from_str(include_str!("../../ui/package.json")).unwrap();
        assert_eq!(
            ui["version"].as_str(),
            Some(env!("CARGO_PKG_VERSION")),
            "ui/package.json's version"
        );
    }
}
