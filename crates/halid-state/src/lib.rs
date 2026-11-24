//! `halid-state`: Halid's rules as a pure state machine (SPEC §9.3).
//!
//! * [`Core`] holds the library, the loaded scans, the open scan, the undo
//!   histories and the library query. [`Core::handle`] takes one
//!   [`Input`] (a UI [`Command`] or a [`Fact`] from the shell) and returns
//!   an [`Output`]: the [`Response`], the [`Batch`] of events for the UI,
//!   and the [`Effect`]s for the shell to carry out.
//! * [`actions`]: what each Lab-mode action does to the frames (§5.3).
//! * [`controls`]: the settings registry: every setting besides the Lab
//!   steps, declared once, and the rules for changing them.
//! * [`history`]: per-frame undo and redo (FR-LAB-11).
//! * [`query`]: the library's filters, sorts and search (FR-LIB-09, -10).
//! * [`names`]: default roll names (FR-LIB-06).
//! * [`suggest`]: what a roll's camera and lens fields offer (FR-LIB-06).
//! * [`folder`]: a folder to import, summed up (FR-IMP-01, -02): its frame
//!   order, its camera and its flat-field candidate.
//! * [`export`]: what an export includes (the export guard, FR-LAB-12),
//!   and what stops it.
//! * [`jobs`]: the export queue (FR-EXP-05): one job at a time, cancel.
//! * [`template`]: file name templates (FR-EXP-04): the tokens, the name
//!   rule, and what a template gives a frame.
//!
//! No I/O happens here, so the crate also builds to WASM (`halid-wasm`), and
//! the UI's browser build runs these same rules. `halid-engine` runs it with
//! real files.

pub mod actions;
pub mod contract;
pub mod controls;
mod core;
pub mod export;
pub mod folder;
pub mod history;
pub mod jobs;
pub mod names;
pub mod preview;
pub mod query;
pub mod suggest;
pub mod template;

pub use contract::*;
pub use controls::{Control, ControlKind, ControlSpec, ControlValue, Op, PasteGroup, Scope, Unit};
pub use core::{Core, SampleJob};
pub use halid_core::model::{KeyPreset, Preferences};
