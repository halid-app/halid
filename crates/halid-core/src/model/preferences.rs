//! The user's preferences (FR-DATA-06).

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
    Uncorrected,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum Theme {
    /// High contrast when the system asks for more contrast, else standard.
    #[default]
    Auto,
    Standard,
    HighContrast,
}

/// Percent, 100 to 200 (NFR-ACC-01).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(transparent)]
pub struct UiScale(pub u32);

impl Default for UiScale {
    fn default() -> Self {
        Self(100)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase", default)]
pub struct Preferences {
    /// What a step is worth in the render (FR-LAB-04).
    pub lab: LabConfig,
    /// Shift's multiplier and the sign conventions (FR-LAB-04, -05).
    pub steps: StepConvention,
    pub keys: KeyPreset,
    pub preview: PreviewRendering,
    pub before: BeforeShows,
    pub theme: Theme,
    pub ui_scale: UiScale,
    /// The roll as film under Edit's picture (FR-LAB-01).
    pub edit_filmstrip: bool,
    pub export: ExportSettings,
    /// Chosen last, by name (FR-EXP-08); the settings may have changed since.
    pub export_preset: Option<String>,
    pub welcome_seen: bool,
    /// Blank frames and fogged leader start as skipped (FR-LAB-19).
    pub skip_blanks: bool,
    /// Corners placed by hand teach their run of the roll (FR-GEO-11).
    pub teach_from_placed: bool,
    /// Off by default: off, the app makes no requests (NFR-PRIV-01).
    pub check_updates: bool,
    /// A newer version shows what's new in it, once (NFR-DIST-02).
    pub last_version: Option<String>,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            lab: LabConfig::default(),
            steps: StepConvention::default(),
            keys: KeyPreset::default(),
            preview: PreviewRendering::default(),
            before: BeforeShows::default(),
            theme: Theme::default(),
            ui_scale: UiScale::default(),
            edit_filmstrip: true,
            export: ExportSettings::default(),
            export_preset: None,
            welcome_seen: false,
            skip_blanks: true,
            teach_from_placed: false,
            check_updates: false,
            last_version: None,
        }
    }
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
