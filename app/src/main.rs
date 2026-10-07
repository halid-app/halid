//! film-converter, the desktop app (SPEC §9.1, §9.2): the Tauri shell around
//! the React UI in `ui/`, on the engine (`fc-engine`). The UI sends every
//! command to `dispatch`, and gets every batch of events, in order, over the
//! channel it gives `subscribe` (§9.3); frames come over `fc://` (§9.4).

// Release builds on Windows are GUI apps, without a console window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod menu;
mod protocol;

use std::sync::{Arc, Mutex};

use fc_engine::{Dirs, Engine};
use fc_state::{Batch, Command, Response};
use tauri::ipc::Channel;
use tauri::{Manager, RunEvent};

/// Where the engine's batches go: the UI's channel, once it has subscribed.
/// Batches before that (the engine's start) are covered by the UI's first
/// command, `snapshot`.
#[derive(Clone, Default)]
struct Events(Arc<Mutex<Option<Channel<Batch>>>>);

#[tauri::command]
fn subscribe(events: tauri::State<'_, Events>, on_batch: Channel<Batch>) {
    *events.0.lock().expect("not poisoned") = Some(on_batch);
}

/// One command; resolves once the engine has handled it.
#[tauri::command(async)]
fn dispatch(engine: tauri::State<'_, Engine>, command: Command) -> Result<Response, String> {
    engine.dispatch(command).map_err(|e| e.to_string())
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
fn e2e_parity(engine: tauri::State<'_, Engine>, request: tauri::ipc::Request<'_>) -> Result<[f32; 2], String> {
    let tauri::ipc::InvokeBody::Raw(pixels) = request.body() else { return Err("the pixels, as a raw body".into()) };
    let header = |name: &str| request.headers().get(name).and_then(|v| v.to_str().ok()).ok_or(format!("no {name} header"));
    let key = (header("fc-scan")?.into(), header("fc-variant")?.into(), header("fc-frame")?.into());
    let previews = engine.previews();
    if previews.rev(&key).map(|r| r.to_string()).as_deref() != Some(header("fc-rev")?) {
        return Err("stale".into());
    }
    let p = previews.parity(&key, pixels).ok_or("no detail render of that size")?;
    Ok([p.mean, p.max])
}

#[cfg(not(feature = "e2e"))]
fn handlers() -> impl Fn(tauri::ipc::Invoke) -> bool + Send + Sync + 'static {
    tauri::generate_handler![subscribe, dispatch]
}

#[cfg(feature = "e2e")]
fn handlers() -> impl Fn(tauri::ipc::Invoke) -> bool + Send + Sync + 'static {
    tauri::generate_handler![subscribe, dispatch, e2e_crash, e2e_parity]
}

fn main() {
    let events = Events::default();
    let sink = events.clone();
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .register_asynchronous_uri_scheme_protocol("fc", |ctx, request, responder| {
            let previews = ctx.app_handle().state::<Engine>().previews();
            // A tile waits for its render: off the protocol's thread.
            std::thread::spawn(move || responder.respond(protocol::serve(&previews, &request)));
        })
        .manage(events)
        .setup(move |app| {
            let dirs = Dirs::user().ok_or("no home directory for the library")?;
            let engine = Engine::start(dirs, move |batch| {
                if let Some(channel) = sink.0.lock().expect("not poisoned").as_ref() {
                    // A closed window can't receive it; the next snapshot will.
                    let _ = channel.send(batch);
                }
            })?;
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
    let app = app.build(tauri::generate_context!()).expect("film-converter failed to start");
    app.run(|handle, event| {
        // Everything is saved on quit (FR-DATA-03).
        if let RunEvent::Exit = event {
            handle.state::<Engine>().shutdown();
        }
    });
}
