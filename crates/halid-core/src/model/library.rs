//! The library index (FR-LIB-02, §9.6).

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
use crate::neutral::NeutralAxis;

/// Its metadata is the working copy, written back to an offline scan when it returns (§9.6).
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

impl RollEntry {
    /// Scan 1 is the oldest, so a scan's number is its place: by scan date, the undated last, then as added.
    pub fn order_scans(&mut self) {
        self.scans.sort_by_key(|s| {
            let date = s.summary.as_ref().and_then(|s| s.scan_date);
            (date.is_none(), date)
        });
    }
}

/// Where a scan's folder was last seen, and what it held then.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ScanEntry {
    pub id: ScanId,
    pub path: PathBuf,
    /// A cache, so offline scans still show their progress (FR-LIB-11); the folder stays the truth.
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
    /// The scan's own copy (FR-LENS-02), shown offline too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub setup: Option<ScanSetup>,
    pub frames: Vec<FrameId>,
    pub variants: Vec<VariantSummary>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct VariantSummary {
    pub id: VariantId,
    pub name: String,
    pub film_type: FilmType,
    /// In frame order, for the strips of rolls that aren't open.
    pub states: Vec<FrameState>,
    /// Each frame's [`super::variant::VariantLook::digest`]: its thumbnail's name, offline too.
    #[serde(default)]
    pub looks: Vec<String>,
    /// Its roll's own neutral axis, for its stock's other rolls to learn from (FR-LVL-07).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub neutral_axis: Option<NeutralAxis>,
}

impl VariantSummary {
    pub fn counts(&self) -> StateCounts {
        StateCounts::of(self.states.iter().copied())
    }
}

impl ScanSummary {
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
                        neutral_axis: v.neutral_axis,
                    }
                })
                .collect(),
        }
    }
}
