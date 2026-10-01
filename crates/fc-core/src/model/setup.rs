//! Scan setups (FR-LENS-02).

use serde::{Deserialize, Serialize};

/// A reusable scanning setup, stored in the app config directory; scans
/// reference it by `id` (§9.6).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ScanSetup {
    pub id: String,
    pub name: String,
    /// Path to the flat-field RAW.
    pub flat_field: Option<String>,
    pub lens: Option<String>,
    pub magnification: Option<f32>,
}
