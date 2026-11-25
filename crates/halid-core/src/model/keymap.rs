//! Kept apart from the presets (FR-KEY-06), so a preset's later changes still reach the rest.

use serde::{Deserialize, Serialize};

use super::KeyPreset;

/// One of a preset's actions (command, arguments, scope) bound to other keys.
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

/// `keymap.json` (FR-DATA-06), and the format of a key map exported or imported.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct KeyMapFile {
    pub schema_version: u32,
    #[serde(default)]
    pub overrides: Vec<KeyOverride>,
}
