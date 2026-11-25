//! The on-disk envelopes (FR-DATA-02, §9.6).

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

/// `scan.json` and `variants/<id>.json`.
pub const SCHEMA_VERSION: u32 = 4;

pub const LIBRARY_SCHEMA_VERSION: u32 = 1;

/// `stocks.json` and `setups.json`.
pub const CONFIG_SCHEMA_VERSION: u32 = 1;

pub const PREFERENCES_SCHEMA_VERSION: u32 = 2;

pub const KEYMAP_SCHEMA_VERSION: u32 = 1;

/// `<scan>/.halid/scan.json`, with its roll's metadata so the folder describes itself (FR-LIB-12).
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

/// `<scan>/.halid/variants/<id>.json`.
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

/// `library.json` (FR-LIB-02).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct LibraryFile {
    pub schema_version: u32,
    #[serde(default)]
    pub rolls: Vec<RollEntry>,
    /// Flats "Locate…" found elsewhere: the path a setup names → where the file is (FR-LIB-11).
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

    pub fn find_scan(&self, id: &ScanId) -> Option<(&RollEntry, &ScanEntry)> {
        self.rolls
            .iter()
            .find_map(|r| r.scans.iter().find(|s| &s.id == id).map(|s| (r, s)))
    }

    pub fn picked_variant(&self, scan: &ScanId) -> Option<&VariantId> {
        let (roll, _) = self.find_scan(scan)?;
        roll.pick
            .as_ref()
            .filter(|p| &p.scan == scan)
            .map(|p| &p.variant)
    }
}

/// `stocks.json`: custom stocks (FR-LIB-03).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct StocksFile {
    pub schema_version: u32,
    #[serde(default)]
    pub stocks: Vec<Stock>,
}

/// `setups.json` (FR-LENS-02).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SetupsFile {
    pub schema_version: u32,
    #[serde(default)]
    pub setups: Vec<ScanSetup>,
}

/// `export-presets.json` (FR-EXP-08).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ExportPresetsFile {
    pub schema_version: u32,
    #[serde(default)]
    pub presets: Vec<ExportPreset>,
}

/// `recipes.json` (FR-ADJ-06).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct RecipesFile {
    pub schema_version: u32,
    #[serde(default)]
    pub recipes: Vec<Recipe>,
    /// Stock ID → the recipe last used with it, which an import of that stock starts with.
    #[serde(default)]
    pub by_stock: BTreeMap<String, String>,
}
