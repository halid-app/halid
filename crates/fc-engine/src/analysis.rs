//! A roll's analysis (§8, FR-CONV-02, FR-LVL-01), shared by the app and
//! `fc-cli` so both convert the same way:
//!
//! ```text
//! 1. decode each frame at proxy resolution; flat-field it
//! 2. sample its film base (outside its crop) at the detail proxy's size; keep
//!    a ~1024 px image (the tile proxy)
//! 3. the roll's base: the median of the samples of the frames not skipped
//! 4. stages 3–5 on the small images → each frame's statistics → roll levels
//! ```

use std::path::Path;

use fc_core::base::AutoBaseOptions;
use fc_core::color::Mat3;
use fc_core::levels::{OutlierRejection, RollLevels};
use fc_core::pipeline::roll_levels_detailed;
use fc_core::geometry::Stage3;
use fc_core::{BwSource, ClipFractions, FilmType, FlatField, FlatFieldParams, FrameStats, Geometry, LinearFrame, PrepareParams, SourceInfo};
use fc_raw::{DecodeOptions, RawInfo};
use serde::{Deserialize, Serialize};

/// Long edge of a tile proxy, which the roll's statistics are taken from too
/// (§9.4).
pub const TILE_LONG_EDGE: usize = 1024;
/// Long edge of a detail proxy, for Edit (§9.4). Proxies shrink by whole
/// factors, so a detail proxy is between half this and this.
pub const DETAIL_LONG_EDGE: usize = 2560;
/// Long edge of a thumbnail (§9.4).
pub const THUMB_LONG_EDGE: usize = 256;

#[derive(Debug, thiserror::Error)]
pub enum AnalysisError {
    #[error(transparent)]
    Raw(#[from] fc_raw::RawError),
    #[error("flat-field {path}: {error}")]
    Flat { path: String, error: fc_core::flatfield::FlatFieldError },
}

/// What rendering a frame needs to know about its RAW file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FrameMeta {
    pub make: String,
    pub model: String,
    /// Full-resolution size.
    pub width: usize,
    pub height: usize,
    /// Stage 9's `M_cam→2020`.
    pub cam_to_2020: Mat3,
    /// Camera-RGB luminance weights, for B&W.
    pub luma: [f32; 3],
    /// What the decoder had to say (a missing colour matrix, say).
    pub notes: Vec<String>,
}

impl FrameMeta {
    pub fn of(info: &RawInfo) -> Self {
        Self {
            make: info.make.clone(),
            model: info.model.clone(),
            width: info.width,
            height: info.height,
            cam_to_2020: info.cam_to_rec2020(),
            luma: info.luma_weights(),
            notes: info.notes.clone(),
        }
    }

    pub fn source_info(&self) -> SourceInfo {
        SourceInfo { make: self.make.clone(), model: self.model.clone(), width: self.width, height: self.height }
    }
}

/// A flat-field frame (FR-IMP-06), decoded and low-passed.
pub struct Flat {
    pub field: FlatField,
    pub meta: FrameMeta,
}

pub fn load_flat(path: &Path) -> Result<Flat, AnalysisError> {
    let d = fc_raw::decode_file(path, &DecodeOptions::proxy())?;
    let field = FlatField::from_linear(&d.frame.image, Some(&d.frame.clipped), (d.info.width, d.info.height), FlatFieldParams::default())
        .map_err(|error| AnalysisError::Flat { path: path.display().to_string(), error })?;
    Ok(Flat { field, meta: FrameMeta::of(&d.info) })
}

/// A frame at proxy resolution (stages 1–2): the superpixel decode,
/// flat-fielded.
pub fn decode(path: &Path, flat: Option<&Flat>) -> Result<(LinearFrame, FrameMeta), AnalysisError> {
    let mut d = fc_raw::decode_file(path, &DecodeOptions::proxy())?;
    if let Some(flat) = flat {
        d.frame.apply_flat(&flat.field);
    }
    Ok((d.frame, FrameMeta::of(&d.info)))
}

/// One frame's part in the roll's analysis.
#[derive(Clone, Debug)]
pub struct FrameAnalysis {
    pub meta: FrameMeta,
    /// The ~1024 px image the statistics come from: the tile proxy.
    pub small: LinearFrame,
    /// Its film base sample, from the whole proxy (uncropped, FR-CONV-02).
    pub base_sample: Option<[f32; 3]>,
}

/// Analyse a frame decoded at proxy resolution. `geometry` decides where
/// the base is sampled: outside a crop, when there is one.
pub fn analyse_frame(proxy: &LinearFrame, meta: FrameMeta, geometry: &Geometry) -> FrameAnalysis {
    FrameAnalysis { meta, small: tile(proxy), base_sample: base_sample(&proxy.downsample(DETAIL_LONG_EDGE), geometry) }
}

/// A frame's film base sample (FR-CONV-02), from its detail-size image: the
/// size an edited frame's base is sampled at, ample for the rebate, and a
/// quarter of the work of the whole proxy (#16).
pub fn base_sample(detail: &LinearFrame, geometry: &Geometry) -> Option<[f32; 3]> {
    detail.sample_base(geometry, AutoBaseOptions::default())
}

/// The tile proxy of a frame decoded at proxy resolution, its samples
/// rounded as the cache stores them: the app's statistics, taken from the
/// cache, are then the CLI's exactly.
pub fn tile(proxy: &LinearFrame) -> LinearFrame {
    let mut t = proxy.downsample(TILE_LONG_EDGE);
    fc_io::proxy::quantize(&mut t);
    t
}

/// The roll's film base: the median of the frames' base samples, the
/// skipped frames left out (FR-CONV-02, FR-LAB-08).
pub fn roll_base(samples: &[Option<[f32; 3]>], skipped: &[bool]) -> Option<[f32; 3]> {
    let used: Vec<[f32; 3]> = samples.iter().zip(skipped).filter(|(_, &skip)| !skip).filter_map(|(s, _)| *s).collect();
    fc_core::base::roll_base(&used)
}

/// How the roll's statistics are taken.
#[derive(Clone, Copy, Debug)]
pub struct StatsParams {
    pub base: [f32; 3],
    pub film: FilmType,
    pub bw_source: BwSource,
    pub has_flat: bool,
    pub clip: ClipFractions,
    /// `None`: plain FR-LVL-01 pooling.
    pub rejection: Option<OutlierRejection>,
}

/// One frame's statistics, from its small image after stages 3–5: inside
/// its crop (FR-LVL-05).
pub fn frame_stats(small: &LinearFrame, meta: &FrameMeta, stage3: Stage3, p: &StatsParams) -> FrameStats {
    small.prepare(&PrepareParams { stage3, base: p.base, film: p.film, bw_source: p.bw_source, luma: meta.luma }).stats(p.has_flat)
}

/// The roll's levels from each frame's statistics; skipped frames are left
/// out (FR-LAB-08), and the steps aren't an input (FR-LVL-06).
pub fn roll_levels(stats: &[Option<FrameStats>], skipped: &[bool], p: &StatsParams) -> Option<RollLevels> {
    roll_levels_detailed(stats, skipped, p.clip, p.rejection)
}
