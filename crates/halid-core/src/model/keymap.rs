//! The user's key map changes (FR-KEY-06), kept apart from the presets
//! they change, so a preset's later changes still reach the rest. What an
//! override means (its scope, its command, its keys' notation) is the UI's:
//! `ui/src/keys`, where the key map is.

use serde::{Deserialize, Serialize};

use super::KeyPreset;

/// One action of a preset bound to other keys: an action is a command, its
/// arguments, and the scope its keys work in.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct KeyOverride {
    pub preset: KeyPreset,
    pub scope: String,
    pub command: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub args: Option<serde_json::Value>,
    /// The keys, in the key map's notation (`"Ctrl+Shift+E"`, `"g g"`).
    pub keys: Vec<String>,
}

/// `keymap.json`: the user's overrides, in the config directory
/// (FR-DATA-06), and a key map exported or imported.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct KeyMapFile {
    pub schema_version: u32,
    #[serde(default)]
    pub overrides: Vec<KeyOverride>,
}
