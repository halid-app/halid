//! Scan setups (FR-LENS-02).

use serde::{Deserialize, Serialize};

use super::IdSource;

/// A reusable scanning setup, stored in the app config directory; scans
/// reference it by `id` (§9.6), which is random, as a scan's is: it travels
/// with their folders.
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
    /// The lens's radial distortion (FR-LENS-05). 0 is none.
    #[serde(default)]
    pub k1: f32,
    /// Its captures are mirror images of the film: film loaded emulsion side
    /// to the camera. Every frame is flipped back (FR-GEO-03).
    #[serde(default)]
    pub mirrored: bool,
    /// How many times its flat-field, k1 or mirror was corrected (FR-LENS-02):
    /// the film side an import picks counts, the new flat-field it brings
    /// doesn't. A scan's copy has the count of the setup it took, or last
    /// chose to keep its own over.
    #[serde(default)]
    pub edits: u32,
}

impl ScanSetup {
    /// A new setup, with a new ID: `setup-` and 12 hex digits.
    pub fn new(name: &str, flat_field: Option<String>, ids: &mut dyn IdSource) -> Self {
        Self {
            id: format!("setup-{}", ids.hex(12)),
            name: super::tidy_name(name),
            flat_field,
            lens: None,
            magnification: None,
            k1: 0.0,
            mirrored: false,
            edits: 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_setup_is_named_and_given_a_new_id() {
        let ids = &mut crate::model::CountingIds::default();
        let a = ScanSetup::new("  Copy stand ·  LED panel ", None, ids);
        assert_eq!(
            (a.id.as_str(), a.name.as_str()),
            ("setup-000000000001", "Copy stand · LED panel")
        );
        assert_ne!(ScanSetup::new("Copy stand · LED panel", None, ids).id, a.id);
    }
}
