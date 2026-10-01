//! film-converter, the desktop app (SPEC §9.1, §9.2).
//!
//! For now this is the Tauri shell around the React UI in `ui/`, which runs
//! on its mock backend: `fc-state` compiled to WebAssembly, on sample data
//! (the CSP allows it `'wasm-unsafe-eval'`). The engine, the backend commands
//! and the preview protocol arrive in later M1 pieces (#7, #13).

// Release builds on Windows are GUI apps, without a console window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod menu;

fn main() {
    let app = tauri::Builder::default();
    #[cfg(target_os = "macos")]
    let app = app.menu(menu::build);
    app.run(tauri::generate_context!()).expect("film-converter failed to start");
}
