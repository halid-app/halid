//! Data model (§9.6), schema v2.
//!
//! * A **roll** is the physical film: [`RollMeta`].
//! * A **scan** is one folder of RAW files, one frame per file: [`Scan`].
//! * A **variant** is one set of corrections on a scan: [`Variant`], with a
//!   [`FrameEdit`] per frame.
//! * The **library** indexes the rolls and their scans: [`LibraryFile`].
//!
//! [`files`] has the on-disk envelopes. Persistence itself (atomic writes,
//! migrations, the read-only fallback) lives in `halid-io`; this crate does no
//! I/O.

mod date;
mod exif;
mod export;
pub mod files;
mod format;
mod ids;
mod keymap;
mod library;
mod preferences;
mod recipe;
mod roll;
mod scan;
mod settings;
mod setup;
pub mod stock;
mod variant;

use serde::{Deserialize, Serialize};

use crate::image::Channels;

pub use date::{Date, DateError, DateTime};
pub use exif::{Fraction, ScanExif};
pub use export::{Destination, ExportFormat, ExportPreset, ExportSettings, ExportSize, IfExists, OutputSpec, TiffCompression, DEFAULT_TEMPLATE};
pub use files::{ExportPresetsFile, LibraryFile, RecipesFile, ScanFile, SetupsFile, StocksFile, VariantFile, CONFIG_SCHEMA_VERSION, KEYMAP_SCHEMA_VERSION, LIBRARY_SCHEMA_VERSION, PREFERENCES_SCHEMA_VERSION, SCHEMA_VERSION};
pub use format::{FilmSize, Format};
pub use ids::{CountingIds, FrameId, IdSource, RollId, ScanId, VariantId};
pub use keymap::{KeyMapFile, KeyOverride};
pub use library::{RollEntry, ScanEntry, ScanSummary, VariantSummary};
pub use recipe::Recipe;
pub use preferences::{BeforeShows, KeyPreset, Preferences, PreferencesFile, PreviewRendering, Theme, UiScale};
pub use roll::{Pick, RollMeta, ShotDates};
pub use scan::{FrameRemap, RawFile, RawIdentity, Reconciled, Scan, ScanFrame};
pub use settings::ConversionSettings;
pub use setup::ScanSetup;
pub use stock::{CatalogStock, Process, ProcessNotice, Stock};
pub use variant::{BaseMode, BaseSettings, FineTune, FrameEdit, LevelsMode, LevelsSettings, SkipBy, StateCounts, StripState, Variant, VariantLook, VariantMeta};

/// The RAW file types the app reads, by extension: FR-IMP-02's, plus NRW,
/// Nikon's compact-camera NEF.
pub const RAW_EXTENSIONS: &[&str] = &["cr2", "cr3", "nef", "nrw", "arw", "raf", "orf", "rw2", "pef", "dng"];

/// A name as typed, its runs of whitespace made single spaces.
pub(crate) fn tidy_name(name: &str) -> String {
    name.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The readable part of an ID made from a name: "Copy stand · LED panel"
/// is `copy-stand-led-panel`.
pub(crate) fn slug(name: &str) -> String {
    let s: String = name.to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect();
    s.split('-').filter(|s| !s.is_empty()).collect::<Vec<_>>().join("-")
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum FilmType {
    #[default]
    C41,
    Bw,
}

impl FilmType {
    /// The channels its density has, and its exports: B&W is greyscale
    /// (FR-EXP-01).
    pub fn channels(self) -> Channels {
        match self {
            FilmType::C41 => Channels::Rgb,
            FilmType::Bw => Channels::Grey,
        }
    }
}

impl std::str::FromStr for FilmType {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_ascii_lowercase().as_str() {
            "c41" | "c-41" => Ok(FilmType::C41),
            "bw" | "b&w" => Ok(FilmType::Bw),
            other => Err(format!("unknown film type '{other}' (expected c41 or bw)")),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum FrameState {
    #[default]
    Auto,
    Corrected,
    Accepted,
    Skipped,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lab::LabCorrection;

    // The three examples in SPEC §9.6, verbatim.
    const LIBRARY_EXAMPLE: &str = r#"{
      "schemaVersion": 1,
      "rolls": [
        {
          "id": "r-81d0e4",
          "name": "Portra 400 · Aug 2026",
          "stock": { "id": "kodak-portra-400", "name": "Kodak Portra 400", "process": "c41", "iso": 400 },
          "format": "35mm",
          "shot": { "start": "2026-08-12", "end": "2026-08-19" },
          "camera": "Nikon FM2",
          "lens": "50mm f/1.8",
          "notes": "",
          "scans": [
            { "id": "s-3f9c2a", "path": "/Volumes/Film/2026/portra-aug/scan-1" },
            { "id": "s-a41b77", "path": "/Volumes/Film/2026/portra-aug/scan-2" }
          ],
          "pick": { "scan": "s-a41b77", "variant": "v-neutral" }
        }
      ]
    }"#;

    const SCAN_EXAMPLE: &str = r#"{
      "schemaVersion": 4,
      "scan": {
        "id": "s-a41b77",
        "scanDate": "2026-09-02",
        "scanSetupId": "macro100-1to1-panel",
        "setup": {
          "id": "macro100-1to1-panel",
          "name": "Macro 100 · 1:1 · panel",
          "flatField": "/Volumes/Film/flats/flat-2026-09.NEF",
          "lens": "100mm f/2.8 Macro",
          "magnification": 1.0,
          "k1": 0.0,
          "mirrored": false
        },
        "frames": [{ "id": "f012", "file": "DSC_0012.NEF", "index": 12 }]
      },
      "roll": {
        "id": "r-81d0e4",
        "name": "Portra 400 · Aug 2026",
        "stock": { "id": "kodak-portra-400", "name": "Kodak Portra 400", "process": "c41", "iso": 400 },
        "format": "35mm",
        "shot": { "start": "2026-08-12", "end": "2026-08-19" }
      }
    }"#;

    const VARIANT_EXAMPLE: &str = r#"{
      "schemaVersion": 4,
      "variant": { "id": "v-neutral", "name": "neutral", "filmType": "c41", "bwSource": "luminance" },
      "base": { "mode": "auto", "rgb": [0.842, 0.463, 0.271] },
      "levels": {
        "mode": "roll",
        "clipLow": 0.001,
        "clipHigh": 0.001,
        "roll": { "lo": [0.02, 0.03, 0.05], "hi": [1.21, 1.38, 1.52] }
      },
      "strip": { "activeFrame": 14 },
      "frames": {
        "f012": {
          "state": "accepted",
          "lab": { "d": 2, "c": 0, "m": -1, "y": 1, "k": 0, "s": 3 },
          "levels": null,
          "fineTune": { "black": [0.0, 0.0, 0.0], "white": [0.0, 0.0, 0.0], "linked": true },
          "geometry": {
            "corners": { "points": [[112, 96], [5890, 101], [5886, 3930], [108, 3925]], "origin": "detected" },
            "perspective": "auto",
            "straighten": -0.4,
            "crop": null,
            "rotate90": 0,
            "flip": false
          }
        }
      }
    }"#;

    fn round_trips<T: Serialize + serde::de::DeserializeOwned + PartialEq + std::fmt::Debug>(json: &str) -> (T, String) {
        let value: T = serde_json::from_str(json).unwrap();
        let out = serde_json::to_string_pretty(&value).unwrap();
        assert_eq!(serde_json::from_str::<T>(&out).unwrap(), value);
        (value, out)
    }

    #[test]
    fn library_example() {
        let (lib, json): (LibraryFile, _) = round_trips(LIBRARY_EXAMPLE);
        let roll = &lib.rolls[0];
        assert_eq!(roll.meta.stock.as_ref().unwrap().iso, Some(400));
        assert_eq!(roll.meta.format, Format::Mm35);
        assert_eq!(roll.meta.shot.end.unwrap().to_string(), "2026-08-19");
        assert_eq!(roll.scans[1].path.to_str(), Some("/Volumes/Film/2026/portra-aug/scan-2"));
        assert_eq!(roll.pick, Some(Pick { scan: "s-a41b77".into(), variant: "v-neutral".into() }));
        for key in ["schemaVersion", "\"shot\"", "\"pick\""] {
            assert!(json.contains(key), "missing {key} in\n{json}");
        }
    }

    #[test]
    fn scan_example() {
        let (file, _): (ScanFile, _) = round_trips(SCAN_EXAMPLE);
        assert_eq!(file.schema_version, 4);
        assert_eq!(file.scan.frames[0].id, FrameId::for_index(12));
        let setup = file.scan.setup.as_ref().unwrap();
        assert_eq!((setup.id.as_str(), setup.magnification, setup.k1), ("macro100-1to1-panel", Some(1.0), 0.0));
        assert_eq!(file.scan.scan_date.unwrap().to_string(), "2026-09-02");
        assert_eq!(file.roll.id.as_str(), "r-81d0e4");
        assert_eq!(file.roll.camera, "", "fields the example leaves out default");
    }

    #[test]
    fn variant_example() {
        let (file, json): (VariantFile, _) = round_trips(VARIANT_EXAMPLE);
        let v = &file.variant;
        assert_eq!((v.meta.id.as_str(), v.meta.name.as_str(), v.meta.film_type), ("v-neutral", "neutral", FilmType::C41));
        assert_eq!(v.base.rgb, Some([0.842, 0.463, 0.271]));
        assert_eq!(v.levels.roll.unwrap().hi[2], 1.52);
        assert_eq!(v.strip.active_frame, 14);
        let f = v.frame(&FrameId::for_index(12)).unwrap();
        assert_eq!(f.state, FrameState::Accepted);
        assert_eq!(f.lab, LabCorrection { d: 2, c: 0, m: -1, y: 1, k: 0, s: 3 });
        assert_eq!(f.geometry.straighten, -0.4);
        assert_eq!(f.geometry.corners.unwrap().origin, crate::geometry::CornerOrigin::Detected);
        assert!(f.fine_tune.is_zero() && f.fine_tune.linked);
        // Key names on disk match the spec.
        for key in [
            "\"schemaVersion\": 4",
            "\"variant\": {",
            "\"filmType\"",
            "\"bwSource\"",
            "\"clipLow\"",
            "\"activeFrame\"",
            "\"fineTune\"",
            "\"straighten\"",
            "\"origin\": \"detected\"",
            "\"levels\": null",
        ] {
            assert!(json.contains(key), "missing {key} in\n{json}");
        }
    }
}
