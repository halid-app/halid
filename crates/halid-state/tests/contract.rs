//! The UI's TypeScript contract, `ui/src/backend/contract.gen.ts`, is
//! generated from the Rust types (SPEC §9.3). This test fails when the file
//! is out of date; to regenerate it:
//!
//! ```sh
//! FC_UPDATE_CONTRACT=1 cargo test -p halid-state --features ts --test contract
//! ```
#![cfg(feature = "ts")]

use std::path::{Path, PathBuf};

use ts_rs::{Config, TS};

const HEADER: &str = "\
// The contract between the UI and the backend (SPEC §9.3), generated from the
// Rust types in crates/halid-state and crates/halid-core. Do not edit: run
//   FC_UPDATE_CONTRACT=1 cargo test -p halid-state --features ts --test contract
";

fn generate() -> String {
    let dir = tempfile::tempdir().unwrap();
    let cfg = Config::new()
        .with_out_dir(dir.path())
        .with_large_int("number");
    // What the UI sends: the core's commands and the shell's.
    halid_state::Request::export_all(&cfg).unwrap();
    halid_state::Input::export_all(&cfg).unwrap();
    halid_state::Output::export_all(&cfg).unwrap();
    halid_state::Init::export_all(&cfg).unwrap();
    // What the shell writes for a `write` effect: the mock's, too.
    halid_state::Doc::export_all(&cfg).unwrap();
    // What a command needs from the shell first: the mock's, too.
    halid_state::Needs::export_all(&cfg).unwrap();
    let mut files: Vec<PathBuf> = Vec::new();
    let mut stack = vec![dir.path().to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "ts") {
                files.push(p);
            }
        }
    }
    files.sort_by_key(|p| p.file_name().unwrap().to_owned());
    // One module: each type's declaration, without the per-file header and
    // imports.
    let decls: Vec<String> = files
        .iter()
        .map(|p| {
            let text = std::fs::read_to_string(p).unwrap();
            text.lines()
                .filter(|l| {
                    !l.starts_with("// This file was generated") && !l.starts_with("import type")
                })
                .collect::<Vec<_>>()
                .join("\n")
                .trim()
                .to_owned()
        })
        .collect();
    // The files' schema versions, so the mock writes what Rust does; and
    // what a library scan's start over sets its settings aside as, which
    // the UI says (an import's listing names its own).
    let versions = format!(
        "/** The schema version of a scan's `scan.json` and variant files (§9.6). */\nexport const SCHEMA_VERSION = {};\n\n/** `library.json`'s schema version. */\nexport const LIBRARY_SCHEMA_VERSION = {};\n\n/** What start over sets damaged settings aside as, `<.halid>.damaged`. */\nexport const ASIDE_DAMAGED = {:?};",
        halid_core::model::SCHEMA_VERSION,
        halid_core::model::LIBRARY_SCHEMA_VERSION,
        halid_state::ASIDE_DAMAGED,
    );
    format!("{HEADER}\n{}\n\n{versions}\n", decls.join("\n\n"))
}

#[test]
fn contract_is_up_to_date() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ui/src/backend/contract.gen.ts");
    let generated = generate();
    if std::env::var_os("FC_UPDATE_CONTRACT").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &generated).unwrap();
        return;
    }
    let current = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(current == generated, "{} is out of date: run FC_UPDATE_CONTRACT=1 cargo test -p halid-state --features ts --test contract", path.display());
}
