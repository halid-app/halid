//! `halid-state` compiled to WebAssembly, for the UI's mock backend (#12): the
//! browser build, its tests and the prototype comparison run the same rules
//! as the app.
//!
//! The interface is plain `wasm32-unknown-unknown` exports, JSON in and JSON
//! out, so no binding generator is needed:
//!
//! * `alloc(len) -> ptr` and `dealloc(ptr, len)`: a buffer for an input.
//! * `init(ptr, len)`: start a core from `{ "init": Init, "idSeed": n }`.
//!   IDs then count up from `idSeed`, so the mock's IDs are deterministic.
//! * `handle(ptr, len)`: one `Input`; the result is its `Output`.
//! * `needs(ptr, len)`: a `Command`; the result is what it needs first
//!   (`Needs`): the scans to load, and a destination to check.
//! * `document(ptr, len)`: a `DocRef`; the result is the `Doc` to write for
//!   a `write` effect, as the core has it now, or null once it's gone.
//! * `relink_candidates(ptr, len)`: `{ "scan", "path" }`; the result is where
//!   the other offline scans would be if they moved with it.
//! * `starting_over(ptr, len)`: `{ "scan", "files" }`; the result is whether
//!   the scan can start over from those RAW files ("Start over", #224), as an
//!   `Outcome`: its folder, or why not.
//! * `importing_over(ptr, len)`: a `FolderSettings`; the result is whether an
//!   import may set them aside and import the folder as new (#228), as an
//!   `Outcome`.
//! * `output_ptr()` and `output_len()`: the last result, valid until the
//!   next call.
//!
//! Every result is `{ "ok": ... }` or `{ "error": "..." }`.
//!
//! Build: `cargo build -p halid-wasm --target wasm32-unknown-unknown --profile wasm`.

use std::cell::RefCell;

use halid_core::model::CountingIds;
use halid_state::{Command, Core, DocRef, Init, Input};
use serde::Deserialize;
use std::path::PathBuf;
use serde_json::{json, Value};

thread_local! {
    static CORE: RefCell<Option<Core>> = const { RefCell::new(None) };
    static OUTPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Start {
    init: Init,
    #[serde(default)]
    id_seed: u64,
}

fn reply(result: Result<Value, String>) -> Vec<u8> {
    let value = match result {
        Ok(v) => json!({ "ok": v }),
        Err(e) => json!({ "error": e }),
    };
    serde_json::to_vec(&value).expect("a JSON value serialises")
}

fn with_core<T>(f: impl FnOnce(&mut Core) -> Result<T, String>) -> Result<T, String> {
    CORE.with(|c| match c.borrow_mut().as_mut() {
        Some(core) => f(core),
        None => Err("call init first".into()),
    })
}

/// Start (or restart) the core.
pub fn init_json(input: &[u8]) -> Vec<u8> {
    reply(serde_json::from_slice::<Start>(input).map_err(|e| e.to_string()).map(|s| {
        CORE.with(|c| *c.borrow_mut() = Some(Core::new(s.init, Box::new(CountingIds(s.id_seed)))));
        Value::Null
    }))
}

/// One input to the core.
pub fn handle_json(input: &[u8]) -> Vec<u8> {
    reply(serde_json::from_slice::<Input>(input).map_err(|e| e.to_string()).and_then(|i| {
        with_core(|core| serde_json::to_value(core.handle(i)).map_err(|e| e.to_string()))
    }))
}

/// What a command needs first: the scans to load, a destination to check.
pub fn needs_json(input: &[u8]) -> Vec<u8> {
    reply(serde_json::from_slice::<Command>(input).map_err(|e| e.to_string()).and_then(|c| {
        with_core(|core| {
            serde_json::to_value(core.needs(&c)).map_err(|e| e.to_string())
        })
    }))
}

/// A document to write, as the core has it now.
pub fn document_json(input: &[u8]) -> Vec<u8> {
    reply(serde_json::from_slice::<DocRef>(input).map_err(|e| e.to_string()).and_then(|d| {
        with_core(|core| serde_json::to_value(core.document(&d)).map_err(|e| e.to_string()))
    }))
}

#[derive(Deserialize)]
struct Moved {
    scan: halid_core::model::ScanId,
    path: PathBuf,
}

/// Where the other offline scans would be if they moved with a scan ("Locate…").
pub fn relink_candidates_json(input: &[u8]) -> Vec<u8> {
    reply(serde_json::from_slice::<Moved>(input).map_err(|e| e.to_string()).and_then(|m| {
        with_core(|core| {
            let found: Vec<Value> = core.relink_candidates(&m.scan, &m.path).into_iter().map(|(scan, path)| json!({ "scan": scan, "path": path })).collect();
            Ok(Value::Array(found))
        })
    }))
}

#[derive(Deserialize)]
struct StartingOver {
    scan: halid_core::model::ScanId,
    files: Vec<halid_core::model::RawFile>,
}

/// Whether a scan can start over from its folder's RAW files, and its folder.
pub fn starting_over_json(input: &[u8]) -> Vec<u8> {
    reply(serde_json::from_slice::<StartingOver>(input).map_err(|e| e.to_string()).and_then(|s| {
        with_core(|core| {
            Ok(match core.starting_over(&s.scan, &s.files) {
                Ok(folder) => json!({ "status": "ok", "value": folder }),
                Err(e) => json!({ "status": "error", "value": e }),
            })
        })
    }))
}

/// Whether an import may set a folder's settings aside (#228).
pub fn importing_over_json(input: &[u8]) -> Vec<u8> {
    reply(serde_json::from_slice::<halid_state::FolderSettings>(input).map_err(|e| e.to_string()).and_then(|s| {
        with_core(|core| {
            Ok(match core.importing_over(&s) {
                Ok(()) => json!({ "status": "ok", "value": null }),
                Err(e) => json!({ "status": "error", "value": e }),
            })
        })
    }))
}

fn set_output(bytes: Vec<u8>) {
    OUTPUT.with(|o| *o.borrow_mut() = bytes);
}

/// # Safety
/// Returns a buffer of `len` bytes, to be freed with [`dealloc`].
#[no_mangle]
pub extern "C" fn alloc(len: usize) -> *mut u8 {
    let mut buf = Vec::<u8>::with_capacity(len);
    let ptr = buf.as_mut_ptr();
    std::mem::forget(buf);
    ptr
}

/// # Safety
/// `ptr` and `len` must come from one call to [`alloc`].
#[no_mangle]
pub unsafe extern "C" fn dealloc(ptr: *mut u8, len: usize) {
    // SAFETY: the caller passes back exactly what `alloc` returned.
    drop(unsafe { Vec::from_raw_parts(ptr, 0, len) });
}

/// # Safety
/// `ptr` must point to `len` initialised bytes from [`alloc`].
unsafe fn input<'a>(ptr: *const u8, len: usize) -> &'a [u8] {
    // SAFETY: guaranteed by the callers' contract.
    unsafe { std::slice::from_raw_parts(ptr, len) }
}

/// # Safety
/// `ptr` must point to `len` initialised bytes from [`alloc`].
#[no_mangle]
pub unsafe extern "C" fn init(ptr: *const u8, len: usize) {
    set_output(init_json(unsafe { input(ptr, len) }));
}

/// # Safety
/// `ptr` must point to `len` initialised bytes from [`alloc`].
#[no_mangle]
pub unsafe extern "C" fn handle(ptr: *const u8, len: usize) {
    set_output(handle_json(unsafe { input(ptr, len) }));
}

/// # Safety
/// `ptr` must point to `len` initialised bytes from [`alloc`].
#[no_mangle]
pub unsafe extern "C" fn needs(ptr: *const u8, len: usize) {
    set_output(needs_json(unsafe { input(ptr, len) }));
}

/// # Safety
/// `ptr` must point to `len` initialised bytes from [`alloc`].
#[no_mangle]
pub unsafe extern "C" fn document(ptr: *const u8, len: usize) {
    set_output(document_json(unsafe { input(ptr, len) }));
}

/// # Safety
/// `ptr` must point to `len` initialised bytes from [`alloc`].
#[no_mangle]
pub unsafe extern "C" fn relink_candidates(ptr: *const u8, len: usize) {
    set_output(relink_candidates_json(unsafe { input(ptr, len) }));
}

/// # Safety
/// `ptr` must point to `len` initialised bytes from [`alloc`].
#[no_mangle]
pub unsafe extern "C" fn starting_over(ptr: *const u8, len: usize) {
    set_output(starting_over_json(unsafe { input(ptr, len) }));
}

/// # Safety
/// `ptr` must point to `len` initialised bytes from [`alloc`].
#[no_mangle]
pub unsafe extern "C" fn importing_over(ptr: *const u8, len: usize) {
    set_output(importing_over_json(unsafe { input(ptr, len) }));
}

#[no_mangle]
pub extern "C" fn output_ptr() -> *const u8 {
    OUTPUT.with(|o| o.borrow().as_ptr())
}

#[no_mangle]
pub extern "C" fn output_len() -> usize {
    OUTPUT.with(|o| o.borrow().len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(bytes: Vec<u8>) -> Value {
        serde_json::from_slice(&bytes).unwrap()
    }

    #[test]
    fn json_round_trip_through_the_core() {
        assert_eq!(parse(handle_json(br#"{"kind":"command","input":{"type":"snapshot"}}"#))["error"], "call init first");
        assert_eq!(parse(init_json(br#"{"init": {}, "idSeed": 100}"#)), json!({ "ok": null }));
        let out = parse(handle_json(br#"{"kind":"command","input":{"type":"snapshot"}}"#));
        assert_eq!(out["ok"]["response"]["seq"], 1);
        assert_eq!(out["ok"]["response"]["outcome"]["status"], "ok");
        assert_eq!(out["ok"]["batch"]["events"][0]["type"], "library");
        let out = parse(handle_json(br#"{"kind":"command","input":{"type":"getCatalog"}}"#));
        assert_eq!(out["ok"]["response"]["outcome"]["value"]["formats"][0]["framesPerStrip"], 6);
        assert!(parse(handle_json(b"not json"))["error"].is_string());
        assert_eq!(parse(needs_json(br#"{"type":"openScan","scan":"s-1","variant":"default"}"#)), json!({ "ok": { "scans": [], "writable": null } }));
        assert_eq!(parse(document_json(br#"{"type":"library"}"#))["ok"]["type"], "library");
        assert_eq!(parse(document_json(br#"{"type":"scan","scan":"s-1"}"#)), json!({ "ok": null }));
        assert_eq!(parse(relink_candidates_json(br#"{"scan":"s-1","path":"/x"}"#)), json!({ "ok": [] }));
    }

    #[test]
    fn the_ffi_buffers_round_trip() {
        let input = br#"{"init": {}}"#;
        let ptr = alloc(input.len());
        unsafe {
            std::ptr::copy_nonoverlapping(input.as_ptr(), ptr, input.len());
            init(ptr, input.len());
            dealloc(ptr, input.len());
        }
        let out = unsafe { std::slice::from_raw_parts(output_ptr(), output_len()) };
        assert_eq!(out, br#"{"ok":null}"#);
    }
}
