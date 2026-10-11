//! The user's preferences (FR-DATA-06): `preferences.json` in the app
//! config directory.

use serde::{Deserialize, Serialize};

use crate::lab::{LabConfig, StepConvention};

use super::ExportSettings;

/// The built-in key presets (FR-KEY-02, §7.2, §7.3).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum KeyPreset {
    #[default]
    Letters,
    Numpad,
}

/// How previews are rendered (FR-VIEW-05).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum PreviewRendering {
    /// The GPU when its self-test passed, else the CPU.
    #[default]
    Auto,
    Gpu,
    Cpu,
}

/// What holding `\` shows (FR-VIEW-01).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum BeforeShows {
    /// The auto result: every correction off, the geometry kept.
    #[default]
    Auto,
    /// The uncorrected inversion.
    Uncorrected,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase", default)]
pub struct Preferences {
    /// What a step is worth in the render (FR-LAB-04).
    pub lab: LabConfig,
    /// How keys and readouts express steps: Shift's multiplier and the
    /// sign conventions (FR-LAB-04, -05).
    pub steps: StepConvention,
    pub keys: KeyPreset,
    pub preview: PreviewRendering,
    pub before: BeforeShows,
    /// The export settings (§6.9).
    pub export: ExportSettings,
}

/// `preferences.json`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct PreferencesFile {
    pub schema_version: u32,
    #[serde(default)]
    pub preferences: Preferences,
}
