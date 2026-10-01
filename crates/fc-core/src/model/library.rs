//! The library index (FR-LIB-02, §9.6): every roll, the scans of each with
//! their last known folders, and each roll's pick.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use super::date::Date;
use super::ids::{ScanId, VariantId};
use super::roll::{Pick, RollMeta};
use super::scan::Scan;
use super::variant::{StateCounts, Variant};
use super::FilmType;

/// A roll in the library. Its metadata here is the working copy: when it
/// changes while a scan is offline, it is written back to the scan's
/// `scan.json` when the folder returns (§9.6).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct RollEntry {
    #[serde(flatten)]
    pub meta: RollMeta,
    #[serde(default)]
    pub scans: Vec<ScanEntry>,
    #[serde(default)]
    pub pick: Option<Pick>,
}

/// A scan of a roll: where its folder was last seen, and what it held then.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ScanEntry {
    pub id: ScanId,
    pub path: PathBuf,
    /// A cache of the scan folder's files, so the library opens without
    /// reading every folder and offline scans still show their progress
    /// (FR-LIB-11). The folder stays the source of truth: the summary is
    /// rebuilt whenever its files are read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub summary: Option<ScanSummary>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ScanSummary {
    pub scan_date: Option<Date>,
    pub scan_setup_id: Option<String>,
    pub frame_count: u32,
    pub variants: Vec<VariantSummary>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct VariantSummary {
    pub id: VariantId,
    pub name: String,
    pub film_type: FilmType,
    pub counts: StateCounts,
}

impl ScanSummary {
    /// What a scan's files hold now.
    pub fn of(scan: &Scan, variants: &[Variant]) -> Self {
        Self {
            scan_date: scan.scan_date,
            scan_setup_id: scan.scan_setup_id.clone(),
            frame_count: scan.frames.len() as u32,
            variants: variants
                .iter()
                .map(|v| VariantSummary { id: v.meta.id.clone(), name: v.meta.name.clone(), film_type: v.meta.film_type, counts: v.counts() })
                .collect(),
        }
    }
}
