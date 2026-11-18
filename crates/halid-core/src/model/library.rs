//! The library index (FR-LIB-02, §9.6): every roll, the scans of each with
//! their last known folders, and each roll's pick.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::date::Date;
use super::ids::{FrameId, ScanId, VariantId};
use super::roll::{Pick, RollMeta};
use super::scan::Scan;
use super::setup::ScanSetup;
use super::variant::{StateCounts, Variant};
use super::{FilmType, FrameState};
use crate::geometry::ScanOptics;
use crate::lab::LabConfig;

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

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ScanSummary {
    pub scan_date: Option<Date>,
    pub scan_setup_id: Option<String>,
    /// The scan's own copy of its setup (FR-LENS-02): what the roll page
    /// shows, offline too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub setup: Option<ScanSetup>,
    /// The scan's frames, in order.
    pub frames: Vec<FrameId>,
    pub variants: Vec<VariantSummary>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct VariantSummary {
    pub id: VariantId,
    pub name: String,
    pub film_type: FilmType,
    /// Each frame's state, in frame order: the library and roll page show
    /// them on strips of rolls that aren't open.
    pub states: Vec<FrameState>,
    /// Each frame's rendered look ([`VariantLook::digest`]), in frame
    /// order: what names its cached thumbnail, offline too (FR-LIB-11).
    #[serde(default)]
    pub looks: Vec<String>,
}

impl VariantSummary {
    pub fn counts(&self) -> StateCounts {
        StateCounts::of(self.states.iter().copied())
    }
}

impl ScanSummary {
    /// What a scan's files hold now. A frame's look depends on the
    /// preferences and the scan's flat-field too.
    pub fn of(
        scan: &Scan,
        variants: &[Variant],
        lab_config: &LabConfig,
        flat: Option<&Path>,
        optics: &ScanOptics,
    ) -> Self {
        Self {
            scan_date: scan.scan_date,
            scan_setup_id: scan.scan_setup_id.clone(),
            setup: scan.setup.clone(),
            frames: scan.frame_ids().cloned().collect(),
            variants: variants
                .iter()
                .map(|v| {
                    let look = v.look();
                    VariantSummary {
                        id: v.meta.id.clone(),
                        name: v.meta.name.clone(),
                        film_type: v.meta.film_type,
                        states: scan
                            .frame_ids()
                            .map(|id| v.frame(id).map_or(FrameState::Auto, |f| f.state))
                            .collect(),
                        looks: scan
                            .frame_ids()
                            .map(|id| {
                                v.frame(id)
                                    .map(|f| look.digest(f, lab_config, flat, optics))
                                    .unwrap_or_default()
                            })
                            .collect(),
                    }
                })
                .collect(),
        }
    }
}
