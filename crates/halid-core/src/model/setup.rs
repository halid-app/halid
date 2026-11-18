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
    /// A new setup, its ID made from its name and unlike any in `existing`.
    pub fn new(name: &str, flat_field: Option<String>, existing: &[ScanSetup]) -> Self {
        let name = super::tidy_name(name);
        let base = match super::slug(&name) {
            s if s.is_empty() => "setup".to_owned(),
            s => s,
        };
        let id = (1..)
            .map(|n| {
                if n == 1 {
                    base.clone()
                } else {
                    format!("{base}-{n}")
                }
            })
            .find(|id| !existing.iter().any(|s| &s.id == id))
            .expect("unbounded");
        Self {
            id,
            name,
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
    fn a_new_setup_is_named_and_given_a_free_id() {
        let a = ScanSetup::new(
            "  Copy stand ·  LED panel ",
            Some("/flats/a.NEF".into()),
            &[],
        );
        assert_eq!(
            (a.id.as_str(), a.name.as_str()),
            ("copy-stand-led-panel", "Copy stand · LED panel")
        );
        let b = ScanSetup::new("Copy stand · LED panel", None, std::slice::from_ref(&a));
        assert_eq!(b.id, "copy-stand-led-panel-2");
        assert_eq!(ScanSetup::new("··", None, &[]).id, "setup");
    }
}
