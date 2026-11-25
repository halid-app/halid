//! A roll's analysis (§8, FR-CONV-02, FR-LVL-01): the steps the previews' analysis runs.

use std::path::Path;

use halid_core::color::Mat3;
use halid_core::detect::{self, Detection, Observation, Setup};
use halid_core::geometry::{CornerOrigin, Stage3};
use halid_core::levels::{OutlierRejection, RollLevels};
use halid_core::pipeline::roll_levels_detailed;
use halid_core::{
    BwSource, ClipFractions, FilmType, FlatField, FlatFieldParams, FrameStats, Geometry,
    LinearFrame, PrepareParams, SourceInfo,
};
use halid_raw::{DecodeOptions, RawInfo};
use serde::{Deserialize, Serialize};

/// The roll's statistics are taken from the tile too (§9.4).
pub const TILE_LONG_EDGE: usize = 1024;
/// For Edit (§9.4); proxies shrink by whole factors, so a detail is half this to this.
pub const DETAIL_LONG_EDGE: usize = 2560;
/// The largest a thumbnail is shown: a 6×9 frame on the roll page, on a 2× screen (§9.4).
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

pub fn raw_problem(e: &halid_raw::RawError) -> halid_state::FileProblem {
    match e {
        halid_raw::RawError::Io { error, .. } => halid_state::FileProblem::of(error),
        halid_raw::RawError::Decode { .. } | halid_raw::RawError::Unsupported { .. } => {
            halid_state::FileProblem::NotRaw
        }
    }
}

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
    /// When its EXIF says: its base follows it (FR-CONV-02).
    pub exposure: Option<halid_core::model::Exposure>,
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
            exposure: info.exposure,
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

/// At proxy size, with its gain map: its check makes its picture from the same decode.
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

/// At proxy resolution (stages 1–2), flat-fielded.
pub fn decode(path: &Path, flat: Option<&Flat>) -> Result<(LinearFrame, FrameMeta), AnalysisError> {
    let d = decode_with(path, flat, &DecodeOptions::proxy())?;
    Ok((d.frame, FrameMeta::of(&d.info)))
}

/// With the export's demosaic (§9.5): what zoomed views render from (FR-VIEW-03).
pub fn decode_full(path: &Path, flat: Option<&Flat>) -> Result<LinearFrame, AnalysisError> {
    Ok(decode_with(path, flat, &DecodeOptions::full())?.frame)
}

/// The superpixel decode when it has the pixels `scale` needs, in a fraction of the time.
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

/// A hair short of `want` is rounding.
pub fn covers(have: f32, want: f32) -> bool {
    have >= want * 0.999
}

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

/// Its detection's, from its rebate; from outside its corners when they were placed by hand.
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

/// What the core writes (FR-GEO-01), so the statistics are taken inside the same crop.
pub fn detected_geometry(geometry: &Geometry, detection: Option<&Detection>) -> Geometry {
    let mut g = geometry.clone();
    if let Some(d) = detection {
        g.take_detected(d.corners);
    }
    g
}

/// `None` observations (unread, or no film) get no setup; `teacher`'s corners are normalised.
pub fn place_roll(
    observations: &[Option<Observation>],
    aspect: Option<f32>,
    teacher: Option<(usize, [[f32; 2]; 4])>,
    place: impl Fn(usize, &Setup) -> Option<Detection> + Sync,
) -> Vec<Option<Detection>> {
    use rayon::prelude::*;
    let seen: Vec<&Observation> = observations.iter().flatten().collect();
    let mut setups = Setup::of_roll(&seen, aspect);
    if let Some((at, corners)) = teacher {
        if let Some(o) = observations.get(at).and_then(Option::as_ref) {
            let at = observations[..at].iter().flatten().count();
            Setup::teach(&mut setups, at, o, corners);
        }
    }
    let mut setups = setups.into_iter();
    let setups: Vec<Option<Setup>> = observations
        .iter()
        .map(|o| o.as_ref().and_then(|_| setups.next()))
        .collect();
    setups
        .par_iter()
        .enumerate()
        .map(|(i, s)| s.as_ref().and_then(|s| place(i, s)))
        .collect()
}

/// Rounded as the cache stores them: the app and `halid golden detect` see the same image.
pub fn detail(proxy: &LinearFrame) -> LinearFrame {
    let mut d = proxy.downsample(DETAIL_LONG_EDGE);
    halid_io::proxy::quantize(&mut d);
    d
}

/// Rounded as the cache stores them: statistics match whether decoded now or read back.
pub fn tile(proxy: &LinearFrame) -> LinearFrame {
    let mut t = proxy.downsample(TILE_LONG_EDGE);
    halid_io::proxy::quantize(&mut t);
    t
}

/// Each sample brought from its frame's exposure to the roll's, skipped frames left out.
pub fn roll_base(
    samples: &[Option<[f32; 3]>],
    stops: &[f32],
    skipped: &[bool],
) -> Option<[f32; 3]> {
    let used: Vec<[f32; 3]> = samples
        .iter()
        .zip(stops)
        .zip(skipped)
        .filter(|(_, &skip)| !skip)
        .filter_map(|((s, &stops), _)| Some(halid_core::base::at_stops((*s)?, -stops)))
        .collect();
    halid_core::base::roll_base(&used)
}

#[derive(Clone, Copy, Debug)]
pub struct StatsParams {
    /// The frame's base, at its scan exposure.
    pub base: [f32; 3],
    pub film: FilmType,
    pub bw_source: BwSource,
    pub has_flat: bool,
    pub clip: ClipFractions,
}

/// From its small image after stages 3–5, inside its crop (FR-LVL-05).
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

/// Skipped (FR-LAB-08) and outlier frames (FR-LVL-01) left out; the steps aren't an input.
pub fn roll_levels(
    stats: &[Option<FrameStats>],
    skipped: &[bool],
    p: &StatsParams,
) -> Option<RollLevels> {
    roll_levels_detailed(stats, skipped, p.clip, Some(OutlierRejection::default()))
}
