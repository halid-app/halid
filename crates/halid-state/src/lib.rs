//! Halid's rules as a pure state machine (§9.3): no I/O, so the browser build runs them too.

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
pub mod verdict;

pub use contract::*;
pub use controls::{Control, ControlKind, ControlSpec, ControlValue, Op, PasteGroup, Scope, Unit};
pub use core::Core;
pub use halid_core::model::{KeyPreset, Preferences};
