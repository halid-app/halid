//! `halid-state` compiled to WebAssembly, for the UI's mock backend: the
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
//!   the scan can start over from those RAW files ("Start over"), as an
//!   `Outcome`: its folder, or why not.
//! * `importing_over(ptr, len)`: `{ "settings", "import" }`, a
//!   `FolderSettings` and the `FolderImport` of the folder without them; the
//!   result is whether an import may set them aside and import the folder as
//!   new, as an `Outcome`.
//! * `bringing_back(ptr, len)`: `{ "scan", "settings", "files" }`, a scan,
//!   its earlier `FolderSettings` and the RAW files in its folder; the
//!   result is whether they can come back, as an `Outcome`: its folder, or
//!   why not.
//! * `output_ptr()` and `output_len()`: the last result, valid until the
//!   next call.
//!
//! Every result is `{ "ok": ... }` or `{ "error": "..." }`.
//!
//! Build: `cargo build -p halid-wasm --target wasm32-unknown-unknown --profile wasm`.

use std::cell::RefCell;
use std::path::PathBuf;

use halid_core::model::CountingIds;
use halid_state::{Command, Core, DocRef, FolderImport, FolderSettings, Init, Input};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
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

fn parse<T: DeserializeOwned>(input: &[u8]) -> Result<T, String> {
    serde_json::from_slice(input).map_err(|e| e.to_string())
}

/// `input` as a `T`, handed to the core with `f`, and `f`'s result.
fn call<T: DeserializeOwned, R: Serialize>(
    input: &[u8],
    f: impl FnOnce(&mut Core, T) -> R,
) -> Vec<u8> {
    reply(parse(input).and_then(|t| {
        CORE.with(|c| match c.borrow_mut().as_mut() {
            Some(core) => serde_json::to_value(f(core, t)).map_err(|e| e.to_string()),
            None => Err("call init first".into()),
        })
    }))
}

/// A check's result as the UI's `Outcome` has it: `{ "status", "value" }`.
fn outcome<T: Serialize, E: Serialize>(result: Result<T, E>) -> Value {
    match result {
        Ok(value) => json!({ "status": "ok", "value": value }),
        Err(e) => json!({ "status": "error", "value": e }),
    }
}

/// Start (or restart) the core.
pub fn init_json(input: &[u8]) -> Vec<u8> {
    reply(parse::<Start>(input).map(|s| {
        CORE.with(|c| *c.borrow_mut() = Some(Core::new(s.init, Box::new(CountingIds(s.id_seed)))));
        Value::Null
    }))
}

pub fn handle_json(input: &[u8]) -> Vec<u8> {
    call(input, |core, i: Input| core.handle(i))
}

pub fn needs_json(input: &[u8]) -> Vec<u8> {
    call(input, |core, c: Command| core.needs(&c))
}

pub fn document_json(input: &[u8]) -> Vec<u8> {
    call(input, |core, d: DocRef| core.document(&d))
}

#[derive(Deserialize)]
struct Moved {
    scan: halid_core::model::ScanId,
    path: PathBuf,
}

/// Where the other offline scans would be if they moved with a scan ("Locate…").
pub fn relink_candidates_json(input: &[u8]) -> Vec<u8> {
    call(input, |core, m: Moved| {
        core.relink_candidates(&m.scan, &m.path)
            .into_iter()
            .map(|(scan, path)| json!({ "scan": scan, "path": path }))
            .collect::<Vec<_>>()
    })
}

#[derive(Deserialize)]
struct StartingOver {
    scan: halid_core::model::ScanId,
    files: Vec<halid_core::model::RawFile>,
}

pub fn starting_over_json(input: &[u8]) -> Vec<u8> {
    call(input, |core, s: StartingOver| {
        outcome(core.starting_over(&s.scan, &s.files))
    })
}

#[derive(Deserialize)]
struct ImportingOver {
    settings: FolderSettings,
    import: FolderImport,
}

pub fn importing_over_json(input: &[u8]) -> Vec<u8> {
    call(input, |core, s: ImportingOver| {
        outcome(core.importing_over(&s.settings, &s.import))
    })
}

#[derive(Deserialize)]
struct BringingBack {
    scan: halid_core::model::ScanId,
    settings: FolderSettings,
    files: Vec<String>,
}

pub fn bringing_back_json(input: &[u8]) -> Vec<u8> {
    call(input, |core, s: BringingBack| {
        outcome(core.bringing_back(&s.scan, &s.settings, &s.files))
    })
}

fn set_output(bytes: Vec<u8>) {
    OUTPUT.with(|o| *o.borrow_mut() = bytes);
}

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

/// The exports that take an input, each `name => name_json`: `name(ptr,
/// len)` runs `name_json` on the input, its result then in [`output_ptr`]
/// and [`output_len`].
macro_rules! exports {
    ($($name:ident => $json:ident,)*) => {$(
        /// # Safety
        /// `ptr` must point to `len` initialised bytes from [`alloc`].
        #[no_mangle]
        pub unsafe extern "C" fn $name(ptr: *const u8, len: usize) {
            set_output($json(unsafe { input(ptr, len) }));
        }
    )*};
}

exports! {
    init => init_json,
    handle => handle_json,
    needs => needs_json,
    document => document_json,
    relink_candidates => relink_candidates_json,
    starting_over => starting_over_json,
    importing_over => importing_over_json,
    bringing_back => bringing_back_json,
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
        assert_eq!(
            parse(handle_json(
                br#"{"kind":"command","input":{"type":"snapshot"}}"#
            ))["error"],
            "call init first"
        );
        assert_eq!(
            parse(init_json(br#"{"init": {}, "idSeed": 100}"#)),
            json!({ "ok": null })
        );
        let out = parse(handle_json(
            br#"{"kind":"command","input":{"type":"snapshot"}}"#,
        ));
        assert_eq!(out["ok"]["response"]["seq"], 1);
        assert_eq!(out["ok"]["response"]["outcome"]["status"], "ok");
        assert_eq!(out["ok"]["batch"]["events"][0]["type"], "library");
        let out = parse(handle_json(
            br#"{"kind":"command","input":{"type":"getCatalog"}}"#,
        ));
        assert_eq!(
            out["ok"]["response"]["outcome"]["value"]["formats"][0]["framesPerStrip"],
            6
        );
        assert!(parse(handle_json(b"not json"))["error"].is_string());
        assert_eq!(
            parse(needs_json(
                br#"{"type":"openScan","scan":"s-1","variant":"default"}"#
            )),
            json!({ "ok": { "lookFor": [], "scans": [], "writable": null } })
        );
        assert_eq!(
            parse(document_json(br#"{"type":"library"}"#))["ok"]["type"],
            "library"
        );
        assert_eq!(
            parse(document_json(br#"{"type":"scan","scan":"s-1"}"#)),
            json!({ "ok": null })
        );
        assert_eq!(
            parse(relink_candidates_json(br#"{"scan":"s-1","path":"/x"}"#)),
            json!({ "ok": [] })
        );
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
