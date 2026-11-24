//! What previews and exports share (§9.4, §9.5): each frame's proxies,
//! made once and cached on disk; its statistics, by what they depend on;
//! the flat-fields; and what a frame renders with. An export's levels come
//! from here as the screen's do, so a file is what Edit showed.

use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use halid_core::geometry::{ScanOptics, Stage3};
use halid_core::levels::OutlierRejection;
use halid_core::model::{BeforeShows, VariantLook};
use halid_core::pipeline::frame_levels;
use halid_core::{
    BwSource, ConversionSettings, FilmType, FrameStats, LabConfig, LabCorrection, Levels,
    LinearFrame, PrepareParams,
};
use halid_state::{FileProblem, RenderFrame, SampleJob, Source};

use crate::analysis::{self, Flat, FrameMeta, StatsParams};
use crate::cache::{Cache, Lru, Proxies};
use crate::previews::Size;

pub(crate) struct Frames {
    pub(crate) cache: Cache,
    linear: Mutex<Lru<(String, Size), Arc<LinearFrame>>>,
    /// Frame statistics, by proxy and by what they depend on: each geometry
    /// a frame has had makes one, so only the latest are kept.
    stats: Mutex<Lru<(String, String), FrameStats>>,
    /// The flat-fields in use, a few scan setups' at most: each loaded once
    /// ([`flat`]).
    flats: Mutex<Lru<PathBuf, FlatSlot>>,
}

/// A flat-field's place: empty until it's loaded, and locked while it loads.
type FlatSlot = Arc<Mutex<Option<Arc<Flat>>>>;

/// Frame statistics kept: a few rolls' frames, in a few variants each.
const STATS_KEPT: usize = 1024;
/// Flat-fields kept: each is a whole frame.
const FLATS_KEPT: usize = 4;

impl Frames {
    pub(crate) fn new(cache: Cache) -> Self {
        Self {
            cache,
            linear: Mutex::new(Lru::new(6)),
            stats: Mutex::new(Lru::new(STATS_KEPT)),
            flats: Mutex::new(Lru::new(FLATS_KEPT)),
        }
    }
}

/// The latest settings a frame was asked to render with.
#[derive(Clone, Debug)]
pub(crate) struct Job {
    pub(crate) raw: PathBuf,
    pub(crate) flat: Option<PathBuf>,
    pub(crate) optics: ScanOptics,
    pub(crate) look: VariantLook,
    pub(crate) lab: LabConfig,
    pub(crate) frame: RenderFrame,
}

impl Job {
    /// A frame of `source` to render with `look`.
    pub(crate) fn new(
        source: &Source,
        look: VariantLook,
        lab: LabConfig,
        frame: RenderFrame,
    ) -> Self {
        Self {
            raw: source.folder.join(&frame.file),
            flat: source.flat.clone(),
            optics: source.optics,
            look,
            lab,
            frame,
        }
    }

    /// A frame to sample, as one to render.
    pub(crate) fn of(job: &SampleJob) -> Self {
        Self::new(&job.source, job.look.clone(), job.lab, job.frame.clone())
    }
}

#[derive(Debug, thiserror::Error)]
pub(crate) enum RenderError {
    #[error(transparent)]
    Cache(#[from] crate::cache::CacheError),
    #[error(transparent)]
    Analysis(#[from] analysis::AnalysisError),
    #[error("not analysed yet")]
    NotAnalysed,
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

impl RenderError {
    /// What the UI is told of it (NFR-REL-03): what it says goes in the log.
    pub(crate) fn problem(&self) -> FileProblem {
        match self {
            RenderError::Cache(crate::cache::CacheError::Analysis(e))
            | RenderError::Analysis(e) => e.problem(),
            RenderError::Cache(crate::cache::CacheError::Io { error, .. })
            | RenderError::Io(error) => FileProblem::of(error),
            RenderError::NotAnalysed => FileProblem::Other,
        }
    }
}

/// A flat-field, loaded once: a thread that asks while another loads it
/// waits for that load, rather than reading the file too (the analysis asks
/// on a thread per core, and a flat-field is a whole RAW file).
pub(crate) fn flat(
    s: &Frames,
    path: Option<&Path>,
) -> Result<Option<Arc<Flat>>, analysis::AnalysisError> {
    plain_thread();
    path.map(|path| loaded_flat(s, path)).transpose()
}

fn loaded_flat(s: &Frames, path: &Path) -> Result<Arc<Flat>, analysis::AnalysisError> {
    let slot = s
        .flats
        .lock()
        .unwrap()
        .get_or_insert_with(path.to_owned(), FlatSlot::default);
    // A load that panicked left it empty, and this one tries again.
    let mut slot = slot.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(f) = &*slot {
        return Ok(f.clone());
    }
    let f = Arc::new(analysis::load_flat(path)?);
    *slot = Some(f.clone());
    Ok(f)
}

/// Proxies and flat-fields are read on plain threads, never a rayon pool's
/// (budget.rs): a flat-field's load may wait on another thread's, and a
/// pool's thread waiting could be one that load needs, or take another
/// frame's work that asks for it and wait on itself.
fn plain_thread() {
    debug_assert!(
        rayon::current_thread_index().is_none(),
        "proxies and flat-fields are read on plain threads"
    );
}

/// A frame's proxies, made if need be, with its meta remembered. A RAW
/// that's gone (its scan offline) renders from the proxies it last had.
pub(crate) fn proxies(
    s: &Frames,
    raw: &Path,
    flat_path: Option<&Path>,
) -> Result<Proxies, RenderError> {
    plain_thread();
    let p = if raw.exists() {
        s.cache
            .proxies(raw, flat_path, |path| loaded_flat(s, path))?
    } else {
        s.cache.last_proxies(raw)?
    };
    let mut linear = s.linear.lock().unwrap();
    linear.insert((p.key.clone(), Size::Tile), Arc::new(p.tile.clone()));
    if let Some(d) = &p.detail {
        linear.insert((p.key.clone(), Size::Detail), Arc::new(d.clone()));
    }
    Ok(p)
}

/// The proxy of a size, from memory or the cache.
pub(crate) fn linear(s: &Frames, key: &str, size: Size) -> Result<Arc<LinearFrame>, RenderError> {
    if let Some(f) = s.linear.lock().unwrap().get(&(key.to_owned(), size)) {
        return Ok(f);
    }
    let f = Arc::new(match size {
        Size::Tile => s.cache.tile(key)?,
        Size::Detail => s.cache.detail(key)?,
    });
    s.linear
        .lock()
        .unwrap()
        .insert((key.to_owned(), size), f.clone());
    Ok(f)
}

/// What statistics and stages 3–5 depend on.
pub(crate) fn prepare_key(
    stage3: &Stage3,
    base: [f32; 3],
    film: FilmType,
    bw_source: BwSource,
) -> String {
    halid_core::digest::digest(&(
        stage3.geometry,
        stage3.optics,
        stage3.extent,
        base,
        film,
        bw_source,
    ))
}

/// A frame's statistics with this base, from its tile proxy (cached).
pub(crate) fn frame_stats(
    s: &Frames,
    key: &str,
    meta: &FrameMeta,
    stage3: Stage3,
    p: &StatsParams,
) -> Result<FrameStats, RenderError> {
    let k = (
        key.to_owned(),
        halid_core::digest::digest(&(
            prepare_key(&stage3, p.base, p.film, p.bw_source),
            p.has_flat,
        )),
    );
    if let Some(st) = s.stats.lock().unwrap().get(&k) {
        return Ok(st);
    }
    let tile = linear(s, key, Size::Tile)?;
    let st = analysis::frame_stats(&tile, meta, stage3, p);
    s.stats.lock().unwrap().insert(k, st.clone());
    Ok(st)
}

pub(crate) fn stats_params(look: &VariantLook, base: [f32; 3], has_flat: bool) -> StatsParams {
    StatsParams {
        base,
        film: look.film_type,
        bw_source: look.bw_source,
        has_flat,
        clip: look.levels.clip(),
        rejection: Some(OutlierRejection::default()),
    }
}

/// A frame's render inputs, worked out: its proxies' key and meta, its
/// settings, and the levels in use ([`conversion`]).
pub(crate) struct Resolved {
    pub(crate) key: String,
    pub(crate) meta: FrameMeta,
    pub(crate) settings: ConversionSettings,
    pub(crate) in_use: Levels,
}

/// A frame's proxies, made if need be, and what it renders with; a
/// before's when asked for one. A before is the auto result, or the plain
/// inversion: the base and fixed levels (FR-VIEW-01).
pub(crate) fn resolve(
    s: &Frames,
    job: &Job,
    before: Option<BeforeShows>,
) -> Result<Resolved, RenderError> {
    let p = proxies(s, &job.raw, job.flat.as_deref())?;
    let (mut settings, in_use) = conversion(s, &before_job(job, before), &p.key, &p.meta.frame)?;
    // The plain inversion has no recipe either (FR-ADJ-06): an auto before has it.
    if before == Some(BeforeShows::Uncorrected) {
        (settings.levels, settings.lab) = (Levels::PLAIN, LabCorrection::default());
    }
    Ok(Resolved {
        key: p.key,
        meta: p.meta.frame,
        settings,
        in_use,
    })
}

/// The job as a before shows it (FR-VIEW-01): every correction off, the
/// geometry kept.
fn before_job(job: &Job, before: Option<BeforeShows>) -> Cow<'_, Job> {
    if before.is_none() {
        return Cow::Borrowed(job);
    }
    let mut job = job.clone();
    let edit = &mut job.frame.edit;
    (edit.lab, edit.levels, edit.fine_tune) = (LabCorrection::default(), None, Default::default());
    Cow::Owned(job)
}

/// Stages 3–5's parameters: through `stage3`, with the base, film and B&W
/// source `settings` have.
pub(crate) fn prepare_params<'a>(
    stage3: Stage3<'a>,
    settings: &ConversionSettings,
    meta: &FrameMeta,
) -> PrepareParams<'a> {
    PrepareParams {
        stage3,
        base: settings.base,
        film: settings.film,
        bw_source: settings.bw_source,
        luma: meta.luma,
    }
}

/// What a frame renders with, and the levels in use without the fine-tune
/// on top (what locking takes): its own locked levels, its auto levels in
/// frame mode (from its statistics inside its crop), or the roll's.
pub(crate) fn conversion(
    s: &Frames,
    job: &Job,
    key: &str,
    meta: &FrameMeta,
) -> Result<(ConversionSettings, Levels), RenderError> {
    let f = &job.frame;
    let base = job.look.base.of(&f.frame).ok_or(RenderError::NotAnalysed)?;
    let auto_frame = match job.look.levels.mode {
        halid_core::model::LevelsMode::Frame => {
            let params = stats_params(&job.look, base, job.flat.is_some());
            frame_stats(
                s,
                key,
                meta,
                Stage3::cropped(&f.edit.geometry, job.optics),
                &params,
            )
            .ok()
            .and_then(|st| frame_levels(&st, job.look.levels.clip(), job.look.levels.roll.as_ref()))
        }
        halid_core::model::LevelsMode::Roll => None,
    };
    let settings = job
        .look
        .conversion_settings(&f.frame, &f.edit, auto_frame, job.lab, job.optics)
        .ok_or(RenderError::NotAnalysed)?;
    let in_use = job
        .look
        .levels_for(&f.edit, auto_frame)
        .ok_or(RenderError::NotAnalysed)?;
    Ok((settings, in_use))
}

#[cfg(test)]
mod tests {
    use super::*;
    use halid_core::RgbImage;
    use halid_io::dng::{Cfa, Synthetic};
    use std::sync::Barrier;

    /// A small grey DNG: a negative, or a flat-field.
    fn dng(path: &Path, grey: f32) {
        let (w, h) = (64, 48);
        let image = RgbImage::from_vec(w, h, vec![[grey; 3]; w * h]);
        halid_io::dng::write_linear(
            path,
            &image,
            &Synthetic {
                cfa: Cfa::Bayer,
                make: "Halid",
                model: "synthetic",
                captured: None,
                exposure: None,
            },
        )
        .unwrap();
    }

    #[test]
    fn a_frame_whose_proxies_are_cached_is_read_without_its_flat_field() {
        // #386: a roll on a slow share showed nothing until its flat-field was read.
        let dir = tempfile::tempdir().unwrap();
        let (raw, flat) = (dir.path().join("A.dng"), dir.path().join("flat.dng"));
        dng(&raw, 0.2198);
        dng(&flat, 0.4718);
        let made = proxies(
            &Frames::new(Cache::new(dir.path().join("cache"))),
            &raw,
            Some(&flat),
        )
        .unwrap();
        // Opened again: the proxies on disk, nothing in memory.
        let again = Frames::new(Cache::new(dir.path().join("cache")));
        let read = proxies(&again, &raw, Some(&flat)).unwrap();
        assert_eq!(read.key, made.key);
        assert!(read.detail.is_none(), "read, not made");
        assert!(
            again.flats.lock().unwrap().get(&flat).is_none(),
            "the flat-field wasn't loaded"
        );
    }

    #[test]
    fn threads_asking_for_a_flat_field_at_once_share_one_load() {
        // #386: each of the analysis's threads decoded it.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("flat.dng");
        dng(&path, 0.4718);
        let frames = Frames::new(Cache::new(dir.path().join("cache")));
        let ready = Barrier::new(8);
        let loaded: Vec<Arc<Flat>> = std::thread::scope(|scope| {
            let asks: Vec<_> = (0..8)
                .map(|_| {
                    scope.spawn(|| {
                        ready.wait();
                        flat(&frames, Some(&path)).unwrap().unwrap()
                    })
                })
                .collect();
            asks.into_iter().map(|a| a.join().unwrap()).collect()
        });
        assert!(
            loaded.iter().all(|f| Arc::ptr_eq(f, &loaded[0])),
            "one load"
        );
    }
}
