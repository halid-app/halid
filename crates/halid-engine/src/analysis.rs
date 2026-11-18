//! A roll's analysis (§8, FR-CONV-02, FR-LVL-01), shared by the app and
//! `halid-cli` so both convert the same way:
//!
//! ```text
//! 1. decode each frame at proxy resolution; flat-field it
//! 2. find the frame on its detail-size image (FR-GEO-01), with its film
//!    base; keep a ~1024 px image (the tile proxy)
//! 3. once the sure frames agree on the frame's size, find the others again
//!    with it (the roll's second look)
//! 4. each frame's base sample: its detection's, from its rebate, or from
//!    outside its corners when they were placed by hand
//! 5. the roll's base: the median of the samples of the frames not skipped
//! 6. stages 3–5 on the small images, inside each frame's crop → each
//!    frame's statistics → roll levels
//! ```

use std::path::Path;

use halid_core::color::Mat3;
use halid_core::detect::{self, Detection, Prior};
use halid_core::geometry::{CornerOrigin, Stage3};
use halid_core::levels::{OutlierRejection, RollLevels};
use halid_core::pipeline::roll_levels_detailed;
use halid_core::{
    BwSource, ClipFractions, FilmType, FlatField, FlatFieldParams, FrameStats, Geometry,
    LinearFrame, PrepareParams, SourceInfo,
};
use halid_raw::{DecodeOptions, RawInfo};
use serde::{Deserialize, Serialize};

/// Long edge of a tile proxy, which the roll's statistics are taken from too
/// (§9.4).
pub const TILE_LONG_EDGE: usize = 1024;
/// Long edge of a detail proxy, for Edit (§9.4). Proxies shrink by whole
/// factors, so a detail proxy is between half this and this.
pub const DETAIL_LONG_EDGE: usize = 2560;
/// Long edge of a thumbnail (§9.4): the largest a thumbnail is shown, a 6×9
/// frame on the roll page at 180 × 120 CSS pixels, on a 2× screen. One size
/// serves every place, as thumbnails are kept by look for offline scans.
pub const THUMB_LONG_EDGE: u32 = 360;

#[derive(Debug, thiserror::Error)]
pub enum AnalysisError {
    #[error(transparent)]
    Raw(#[from] halid_raw::RawError),
    #[error("flat-field {path}: {error}")]
    Flat {
        path: String,
        error: halid_core::flatfield::FlatFieldError,
    },
}

impl AnalysisError {
    /// What the UI is told of it (NFR-REL-03): what it says goes in the log.
    pub fn problem(&self) -> halid_state::FileProblem {
        match self {
            AnalysisError::Raw(e) => raw_problem(e),
            AnalysisError::Flat { .. } => halid_state::FileProblem::Other,
        }
    }
}

/// What the UI is told of a RAW file that couldn't be read.
pub fn raw_problem(e: &halid_raw::RawError) -> halid_state::FileProblem {
    match e {
        halid_raw::RawError::Io { error, .. } => halid_state::FileProblem::of(error),
        halid_raw::RawError::Decode { .. } | halid_raw::RawError::Unsupported { .. } => {
            halid_state::FileProblem::NotRaw
        }
    }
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
        SourceInfo {
            make: self.make.clone(),
            model: self.model.clone(),
            width: self.width,
            height: self.height,
        }
    }
}

/// A flat-field frame (FR-IMP-06), decoded and low-passed.
pub struct Flat {
    pub field: FlatField,
    pub meta: FrameMeta,
}

pub fn load_flat(path: &Path) -> Result<Flat, AnalysisError> {
    read_flat(path).map(|(flat, _)| flat)
}

/// A flat-field file decoded at proxy size (stage 1), and its gain map
/// from that: its check makes its picture from the same decode.
pub fn read_flat(path: &Path) -> Result<(Flat, LinearFrame), AnalysisError> {
    let d = halid_raw::decode_file(path, &DecodeOptions::proxy())?;
    let field = FlatField::from_linear(
        &d.frame.image,
        Some(&d.frame.clipped),
        (d.info.width, d.info.height),
        FlatFieldParams::default(),
    )
    .map_err(|error| AnalysisError::Flat {
        path: path.display().to_string(),
        error,
    })?;
    Ok((
        Flat {
            field,
            meta: FrameMeta::of(&d.info),
        },
        d.frame,
    ))
}

/// A frame at proxy resolution (stages 1–2): the superpixel decode,
/// flat-fielded.
pub fn decode(path: &Path, flat: Option<&Flat>) -> Result<(LinearFrame, FrameMeta), AnalysisError> {
    let d = decode_with(path, flat, &DecodeOptions::proxy())?;
    Ok((d.frame, FrameMeta::of(&d.info)))
}

/// Stages 1–2 of a RAW file at full resolution, with the export's demosaic
/// (§9.5): what zoomed views render from (FR-VIEW-03).
pub fn decode_full(path: &Path, flat: Option<&Flat>) -> Result<LinearFrame, AnalysisError> {
    Ok(decode_with(path, flat, &DecodeOptions::full())?.frame)
}

/// Stages 1–2 with the pixels `scale` (per full-resolution pixel) needs:
/// the superpixel decode when it has them, a fraction of the time, else
/// [`decode_full`].
pub fn decode_at(
    path: &Path,
    flat: Option<&Flat>,
    scale: f32,
) -> Result<LinearFrame, AnalysisError> {
    // A superpixel is 2 × 2 photosites (3 × 3 for X-Trans): at most half.
    if scale <= 0.5 {
        let (proxy, _) = decode(path, flat)?;
        if covers(proxy.scale, scale) {
            return Ok(proxy);
        }
    }
    decode_full(path, flat)
}

/// Whether a frame decoded at `have` has the pixels `want` needs: a hair
/// short of it is rounding.
pub fn covers(have: f32, want: f32) -> bool {
    have >= want * 0.999
}

/// Stages 1–2 as `opts` say, flat-fielded.
fn decode_with(
    path: &Path,
    flat: Option<&Flat>,
    opts: &DecodeOptions,
) -> Result<halid_raw::Decoded, AnalysisError> {
    let mut d = halid_raw::decode_file(path, opts)?;
    if let Some(flat) = flat {
        d.frame.apply_flat(&flat.field);
    }
    Ok(d)
}

/// One frame's part in the roll's analysis, all in memory (the CLI's).
#[derive(Clone, Debug)]
pub struct FrameAnalysis {
    pub meta: FrameMeta,
    /// The ~1024 px image the statistics come from: the tile proxy.
    pub small: LinearFrame,
    /// Where its frame is (FR-GEO-01), and its film base.
    pub detection: Detection,
    /// Its film base sample (see [`base_sample`]).
    pub base_sample: Option<[f32; 3]>,
    /// Its detail-size image, kept while detection isn't sure of the frame:
    /// the roll's second look finds it again on it.
    pub detail: Option<LinearFrame>,
}

impl FrameAnalysis {
    /// Analyse a frame decoded at proxy resolution, with `geometry` its
    /// stored geometry (corners placed by hand stay).
    pub fn of(proxy: &LinearFrame, meta: FrameMeta, geometry: &Geometry, prior: Prior) -> Self {
        let detail = detail(proxy);
        let detection = detect::detect(&detail, prior);
        let base_sample = base_sample(geometry, &detection, || Some(&detail));
        let sure = detection
            .corners
            .is_some_and(|c| c.origin == CornerOrigin::Detected);
        Self {
            meta,
            small: tile(proxy),
            detection,
            base_sample,
            detail: (!sure).then_some(detail),
        }
    }

    /// Find the frame again on its detail-size image, with what the roll
    /// has told of it.
    pub fn find_again(&mut self, detail: &LinearFrame, geometry: &Geometry, prior: Prior) {
        self.detection = detect::detect(detail, prior);
        self.base_sample = base_sample(geometry, &self.detection, || Some(detail));
    }
}

/// A frame's film base sample (FR-CONV-02): its detection's, from its
/// rebate; or from outside its corners, on its detail-size image, when they
/// were placed by hand.
pub fn base_sample<D: std::ops::Deref<Target = LinearFrame>>(
    geometry: &Geometry,
    detection: &Detection,
    detail: impl FnOnce() -> Option<D>,
) -> Option<[f32; 3]> {
    match geometry.corners {
        Some(c) if c.origin == CornerOrigin::Placed => detect::base_outside(&*detail()?, c.points),
        _ => detection.base,
    }
}

/// A frame's geometry with its detection taken: what the core writes
/// (FR-GEO-01), so the statistics are taken inside the same crop.
pub fn detected_geometry(geometry: &Geometry, detection: Option<&Detection>) -> Geometry {
    let mut g = geometry.clone();
    if let Some(d) = detection {
        g.take_detected(d.corners);
    }
    g
}

/// The roll's second look (FR-GEO-01): once its sure frames agree on the
/// frame's size, the frames to find again with it (detection was unsure of
/// them, or found another size), and the prior to do it with.
fn second_look(detections: &[Option<&Detection>], prior: Prior) -> Option<(Prior, Vec<usize>)> {
    let size = detect::roll_size(detections.iter().flatten().copied())?;
    let again: Vec<usize> = detections
        .iter()
        .enumerate()
        .filter(|(_, d)| d.is_some_and(|d| d.needs_size(size)))
        .map(|(i, _)| i)
        .collect();
    (!again.is_empty()).then_some((
        Prior {
            size: Some(size),
            ..prior
        },
        again,
    ))
}

/// The roll's second look, taken: each frame it names found again by
/// `find` (its index, and the prior with the roll's frame size), in
/// parallel. A frame `find` can't find keeps its first look.
pub fn look_again(
    detections: &mut [Option<Detection>],
    prior: Prior,
    find: impl Fn(usize, Prior) -> Option<Detection> + Sync,
) {
    use rayon::prelude::*;
    let Some((again, frames)) = second_look(
        &detections.iter().map(Option::as_ref).collect::<Vec<_>>(),
        prior,
    ) else {
        return;
    };
    let found: Vec<(usize, Detection)> = frames
        .into_par_iter()
        .filter_map(|i| Some((i, find(i, again)?)))
        .collect();
    for (i, d) in found {
        detections[i] = Some(d);
    }
}

/// The detail proxy of a frame decoded at proxy resolution, its samples
/// rounded as the cache stores them: the frame is found on the same image
/// in the app and in the CLI.
pub fn detail(proxy: &LinearFrame) -> LinearFrame {
    let mut d = proxy.downsample(DETAIL_LONG_EDGE);
    halid_io::proxy::quantize(&mut d);
    d
}

/// The tile proxy of a frame decoded at proxy resolution, its samples
/// rounded as the cache stores them: the app's statistics, taken from the
/// cache, are then the CLI's exactly.
pub fn tile(proxy: &LinearFrame) -> LinearFrame {
    let mut t = proxy.downsample(TILE_LONG_EDGE);
    halid_io::proxy::quantize(&mut t);
    t
}

/// The roll's film base: the median of the frames' base samples, the
/// skipped frames left out (FR-CONV-02, FR-LAB-08).
pub fn roll_base(samples: &[Option<[f32; 3]>], skipped: &[bool]) -> Option<[f32; 3]> {
    let used: Vec<[f32; 3]> = samples
        .iter()
        .zip(skipped)
        .filter(|(_, &skip)| !skip)
        .filter_map(|(s, _)| *s)
        .collect();
    halid_core::base::roll_base(&used)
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
pub fn frame_stats(
    small: &LinearFrame,
    meta: &FrameMeta,
    stage3: Stage3,
    p: &StatsParams,
) -> FrameStats {
    small
        .prepare(&PrepareParams {
            stage3,
            base: p.base,
            film: p.film,
            bw_source: p.bw_source,
            luma: meta.luma,
        })
        .stats(p.has_flat)
}

/// The roll's levels from each frame's statistics; skipped frames are left
/// out (FR-LAB-08), and the steps aren't an input (FR-LVL-06).
pub fn roll_levels(
    stats: &[Option<FrameStats>],
    skipped: &[bool],
    p: &StatsParams,
) -> Option<RollLevels> {
    roll_levels_detailed(stats, skipped, p.clip, p.rejection)
}
