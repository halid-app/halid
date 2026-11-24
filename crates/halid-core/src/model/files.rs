//! The on-disk envelopes (FR-DATA-02, §9.6), each with a `schemaVersion`.
//! Reading, writing and migrating them is `halid-io`'s job.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::export::ExportPreset;
use super::ids::{ScanId, VariantId};
use super::library::{RollEntry, ScanEntry};
use super::recipe::Recipe;
use super::roll::RollMeta;
use super::scan::Scan;
use super::setup::ScanSetup;
use super::stock::Stock;
use super::variant::Variant;

/// Schema version of a scan folder's files, `scan.json` and
/// `variants/<id>.json`.
pub const SCHEMA_VERSION: u32 = 4;

/// Schema version of `library.json`.
pub const LIBRARY_SCHEMA_VERSION: u32 = 1;

/// Schema version of the config directory's `stocks.json` and `setups.json`.
pub const CONFIG_SCHEMA_VERSION: u32 = 1;

/// Schema version of `preferences.json`.
pub const PREFERENCES_SCHEMA_VERSION: u32 = 2;

/// Schema version of `keymap.json` (FR-KEY-06).
pub const KEYMAP_SCHEMA_VERSION: u32 = 1;

/// `<scan>/.halid/scan.json`: the scan, and a copy of its roll's
/// metadata, so the folder describes itself (FR-LIB-12).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ScanFile {
    pub schema_version: u32,
    pub scan: Scan,
    pub roll: RollMeta,
}

impl ScanFile {
    pub fn new(scan: Scan, roll: RollMeta) -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            scan,
            roll,
        }
    }
}

/// `<scan>/.halid/variants/<id>.json`: one variant's full state.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct VariantFile {
    pub schema_version: u32,
    #[serde(flatten)]
    pub variant: Variant,
}

impl VariantFile {
    pub fn new(variant: Variant) -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            variant,
        }
    }
}

/// `library.json` in the app data directory (FR-LIB-02).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct LibraryFile {
    pub schema_version: u32,
    #[serde(default)]
    pub rolls: Vec<RollEntry>,
    /// Flat-field files "Locate…" found elsewhere on this computer: the
    /// path a setup names, and where the file is. A scan read later that
    /// names one takes its new place (FR-LIB-11).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub located_flats: BTreeMap<String, String>,
}

impl LibraryFile {
    pub fn new(rolls: Vec<RollEntry>) -> Self {
        Self {
            schema_version: LIBRARY_SCHEMA_VERSION,
            rolls,
            located_flats: BTreeMap::new(),
        }
    }

    /// The roll a scan belongs to, and the scan's entry.
    pub fn find_scan(&self, id: &ScanId) -> Option<(&RollEntry, &ScanEntry)> {
        self.rolls
            .iter()
            .find_map(|r| r.scans.iter().find(|s| &s.id == id).map(|s| (r, s)))
    }

    /// The variant of a scan that is its roll's pick, if the scan is in the
    /// library and is the pick's scan (FR-VER-03).
    pub fn picked_variant(&self, scan: &ScanId) -> Option<&VariantId> {
        let (roll, _) = self.find_scan(scan)?;
        roll.pick
            .as_ref()
            .filter(|p| &p.scan == scan)
            .map(|p| &p.variant)
    }
}

/// `stocks.json` in the app config directory: custom stocks, saved for
/// reuse (FR-LIB-03).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct StocksFile {
    pub schema_version: u32,
    #[serde(default)]
    pub stocks: Vec<Stock>,
}

/// `setups.json` in the app config directory (FR-LENS-02).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SetupsFile {
    pub schema_version: u32,
    #[serde(default)]
    pub setups: Vec<ScanSetup>,
}

/// `export-presets.json` in the app config directory (FR-EXP-08).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ExportPresetsFile {
    pub schema_version: u32,
    #[serde(default)]
    pub presets: Vec<ExportPreset>,
}

/// `recipes.json` in the app config directory (FR-ADJ-06).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct RecipesFile {
    pub schema_version: u32,
    #[serde(default)]
    pub recipes: Vec<Recipe>,
    /// The recipe last used with each stock, by the stock's ID: what an
    /// import of that stock starts with.
    #[serde(default)]
    pub by_stock: BTreeMap<String, String>,
}
