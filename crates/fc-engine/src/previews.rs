//! Previews (§9.4): the frames' proxies and renders, made on worker threads,
//! and what the UI asks for through `fc://preview`.
//!
//! * **Analysis** (an [`Effect::Analyse`](fc_state::Effect)): every frame's
//!   proxies, made at import and cached; the roll's base and levels from
//!   them, reported as [`Fact::Analysed`].
//! * **Renders** (an `Effect::Render`): stages 3–10 on the tile proxy,
//!   encoded as a quality-90 JPEG, with its statistics reported as
//!   [`Fact::Rendered`]; a 256 px thumbnail is kept on disk by its look.
//!   Each frame has at most one render waiting: a newer revision replaces
//!   it, so holding a key never builds a backlog (FR-KEY-04).
//! * **Detail, before and the other views**: rendered when asked for, from
//!   the detail proxy (Edit), at step 0 (`\`, FR-VIEW-01), or as a
//!   [`View`]: the frame uncropped (crop mode), or the whole capture,
//!   converted or as the negative (the frame's corners, the base
//!   eyedropper).
//! * **Embedded previews** (FR-IMP-03): what a frame shows until it's
//!   converted. An analysis makes them first for the frames it reads for
//!   the first time, before their proxies take the cores, so an import's
//!   grid fills at once (NFR-PERF-04).

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use fc_core::detect::{Detection, Prior};
use fc_core::levels::OutlierRejection;
use fc_core::model::{BaseMode, BeforeShows, FrameId, ScanId, VariantId, VariantLook};
use fc_core::pipeline::frame_levels;
use fc_core::geometry::{CornerOrigin, Crop, Extent, ScanOptics, Stage3};
use fc_core::render::{negative_preview, output_stats, quantize_u8, render_encoded, ClipEnd};
use fc_core::{BwSource, ConversionSettings, DensityImage, FilmType, FrameStats, Geometry, LabConfig, LabCorrection, Levels, LinearFrame, OutputSpace, PrepareParams, PreparedFrame, RgbImage};
use fc_state::{AnalyseFrame, Fact, FlatCheck, FlatState, RenderFrame, RenderStats, SampleJob, Source, Surface};

use crate::analysis::{self, Flat, FrameMeta, StatsParams, THUMB_LONG_EDGE};
use crate::cache::{Cache, Lru, Proxies};

/// JPEG quality of previews (§9.4).
pub const JPEG_QUALITY: u8 = 90;
/// Stage-5 buffers kept in memory: the current strip and the next, and a
/// detail frame or two (§9.4).
const DENSITIES: usize = 16;
const DETAIL_DENSITIES: usize = 3;
/// Embedded previews kept in memory: a roll or two's.
const EMBEDDED: usize = 80;

/// What a preview shows (§9.4).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum View {
    /// The frame as it renders.
    #[default]
    Final,
    /// The straightened frame, uncropped: crop mode (FR-GEO-02).
    Frame,
    /// The whole capture, as the negative it is: the frame's corners and
    /// the base eyedropper (FR-LENS-04, FR-CONV-03).
    CaptureNegative,
    /// The whole capture, converted.
    CaptureConverted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Size {
    /// ~1024 px: Review, and Edit's first render after a change.
    Tile,
    /// ~2560 px: Edit.
    Detail,
}

/// A frame of a variant.
pub type FrameKey = (ScanId, VariantId, FrameId);

/// The latest settings a frame was asked to render with.
#[derive(Clone, Debug)]
struct Job {
    raw: PathBuf,
    flat: Option<PathBuf>,
    optics: ScanOptics,
    look: VariantLook,
    lab: LabConfig,
    frame: RenderFrame,
}

impl Job {
    /// A frame to sample, as one to render.
    fn of(job: &SampleJob) -> Self {
        Self { raw: job.source.folder.join(&job.frame.file), flat: job.source.flat.clone(), optics: job.source.optics, look: job.look, lab: job.lab, frame: job.frame.clone() }
    }
}

struct AnalyseJob {
    scan: ScanId,
    variant: VariantId,
    source: Source,
    look: VariantLook,
    frames: Vec<AnalyseFrame>,
}

enum Task {
    Analyse(AnalyseJob),
    Render(FrameKey),
}

#[derive(Default)]
struct Queue {
    tasks: VecDeque<Task>,
    /// Frames with a render waiting in `tasks`: a newer job just replaces
    /// the settings it will use.
    waiting: HashSet<FrameKey>,
}

/// A finished render.
#[derive(Clone)]
struct Done {
    rev: u64,
    jpeg: Arc<Vec<u8>>,
}

type Report = Box<dyn Fn(Fact) + Send + Sync>;

/// Embedded previews as JPEGs, by frame: made (`None` for a file without
/// one), or being made by an analysis.
struct Embedded {
    made: Lru<(ScanId, FrameId), Option<Arc<Vec<u8>>>>,
    making: HashSet<(ScanId, FrameId)>,
}

struct Shared {
    cache: Cache,
    queue: Mutex<Queue>,
    wake: Condvar,
    jobs: Mutex<HashMap<FrameKey, Job>>,
    done: Mutex<HashMap<(FrameKey, Size), Done>>,
    finished: Condvar,
    /// What's known of each proxy: its meta.
    metas: Mutex<HashMap<String, FrameMeta>>,
    linear: Mutex<Lru<(String, Size), Arc<LinearFrame>>>,
    densities: Mutex<Lru<(String, Size, String), Arc<PreparedFrame>>>,
    /// Frame statistics, by proxy and by what they depend on.
    stats: Mutex<HashMap<(String, String), FrameStats>>,
    /// Base samples from outside corners placed by hand, by proxy and by
    /// the corners: analysing again doesn't read the detail proxy again.
    bases: Mutex<HashMap<PlacedKey, Option<[f32; 3]>>>,
    flats: Mutex<HashMap<PathBuf, Arc<Flat>>>,
    /// Where each frame's RAW file is, for its embedded preview.
    files: Mutex<HashMap<(ScanId, FrameId), PathBuf>>,
    embedded: Mutex<Embedded>,
    embedded_made: Condvar,
    /// The active frame decoded for zoomed views (FR-VIEW-03) and fit's
    /// sharp density, with its halvings ([`decoded`]): one at a time, by its
    /// proxies' key.
    decoded: Mutex<Option<(String, Arc<Vec<LinearFrame>>)>>,
    /// Renders a view is waiting on, in flight: full-resolution regions
    /// wait until there are none, so they never slow a correction (§9.4).
    busy: Mutex<usize>,
    quiet: Condvar,
    /// Full-resolution regions render one at a time, on threads of their
    /// own: on the shared pool, a region's parallel work would hold up the
    /// details and densities a correction waits on.
    region_turn: Mutex<()>,
    region_pool: rayon::ThreadPool,
    report: Report,
    stop: AtomicBool,
}

pub struct Previews {
    shared: Arc<Shared>,
    workers: Mutex<Vec<JoinHandle<()>>>,
}

#[derive(Debug, thiserror::Error)]
enum RenderError {
    #[error(transparent)]
    Cache(#[from] crate::cache::CacheError),
    #[error(transparent)]
    Analysis(#[from] analysis::AnalysisError),
    #[error("not analysed yet")]
    NotAnalysed,
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

/// A render a view is waiting on, counted while it runs.
struct Busy<'a>(&'a Shared);

impl<'a> Busy<'a> {
    fn new(s: &'a Shared) -> Self {
        *s.busy.lock().unwrap() += 1;
        Busy(s)
    }
}

impl Drop for Busy<'_> {
    fn drop(&mut self) {
        let mut busy = self.0.busy.lock().unwrap();
        *busy -= 1;
        if *busy == 0 {
            self.0.quiet.notify_all();
        }
    }
}

impl Shared {
    /// Wait until no render a view is waiting on is in flight or queued.
    fn wait_quiet(&self) {
        let mut busy = self.busy.lock().unwrap();
        while (*busy > 0 || !self.queue.lock().unwrap().tasks.is_empty()) && !self.stop.load(Ordering::SeqCst) {
            // The queue doesn't signal `quiet`: look again shortly.
            busy = self.quiet.wait_timeout(busy, Duration::from_millis(20)).unwrap().0;
        }
    }
}

impl Previews {
    /// Start `workers` threads on the cache in `cache_dir`. Results go to
    /// `report`, from the worker threads.
    pub fn start(cache_dir: PathBuf, workers: usize, report: impl Fn(Fact) + Send + Sync + 'static) -> Self {
        let shared = Arc::new(Shared {
            cache: Cache::new(cache_dir),
            queue: Mutex::default(),
            wake: Condvar::new(),
            jobs: Mutex::default(),
            done: Mutex::default(),
            finished: Condvar::new(),
            metas: Mutex::default(),
            linear: Mutex::new(Lru::new(6)),
            densities: Mutex::new(Lru::new(DENSITIES + DETAIL_DENSITIES)),
            stats: Mutex::default(),
            bases: Mutex::default(),
            flats: Mutex::default(),
            files: Mutex::default(),
            embedded: Mutex::new(Embedded { made: Lru::new(EMBEDDED), making: HashSet::new() }),
            embedded_made: Condvar::new(),
            decoded: Mutex::default(),
            busy: Mutex::new(0),
            quiet: Condvar::new(),
            region_turn: Mutex::new(()),
            region_pool: rayon::ThreadPoolBuilder::new()
                .num_threads(std::thread::available_parallelism().map_or(1, |n| (n.get() / 4).clamp(1, 2)))
                .thread_name(|i| format!("fc-region-{i}"))
                .build()
                .expect("can build the regions' threads"),
            report: Box::new(report),
            stop: AtomicBool::new(false),
        });
        let workers = (0..workers.max(1))
            .map(|i| {
                let shared = shared.clone();
                std::thread::Builder::new().name(format!("fc-previews-{i}")).spawn(move || work(&shared)).expect("can spawn a worker")
            })
            .collect();
        Self { shared, workers: Mutex::new(workers) }
    }

    /// The number of workers that leaves the engine and the UI room.
    pub fn default_workers() -> usize {
        std::thread::available_parallelism().map_or(2, |n| (n.get() / 2).clamp(1, 4))
    }

    /// Render these frames of a variant (an `Effect::Render`).
    pub fn render(&self, scan: ScanId, variant: VariantId, source: Source, look: VariantLook, lab: LabConfig, frames: Vec<RenderFrame>) {
        let s = &self.shared;
        {
            let mut files = s.files.lock().unwrap();
            for f in &frames {
                files.insert((scan.clone(), f.frame.clone()), source.folder.join(&f.file));
            }
        }
        let mut jobs = s.jobs.lock().unwrap();
        let mut queue = s.queue.lock().unwrap();
        for frame in frames {
            let key = (scan.clone(), variant.clone(), frame.frame.clone());
            let raw = source.folder.join(&frame.file);
            jobs.insert(key.clone(), Job { raw, flat: source.flat.clone(), optics: source.optics, look, lab, frame });
            if queue.waiting.insert(key.clone()) {
                queue.tasks.push_back(Task::Render(key));
            }
        }
        drop(jobs);
        drop(queue);
        s.wake.notify_all();
    }

    /// Analyse a variant (an `Effect::Analyse`). It goes ahead of renders:
    /// they need its base and levels.
    pub fn analyse(&self, scan: ScanId, variant: VariantId, source: Source, look: VariantLook, frames: Vec<AnalyseFrame>) {
        let s = &self.shared;
        {
            let mut files = s.files.lock().unwrap();
            for f in &frames {
                files.insert((scan.clone(), f.frame.clone()), source.folder.join(&f.file));
            }
        }
        let mut queue = s.queue.lock().unwrap();
        // A newer analysis of the same variant replaces one still waiting.
        queue.tasks.retain(|t| !matches!(t, Task::Analyse(j) if j.scan == scan && j.variant == variant));
        queue.tasks.push_front(Task::Analyse(AnalyseJob { scan, variant, source, look, frames }));
        drop(queue);
        s.wake.notify_all();
    }

    /// A frame as a JPEG, at revision `rev` or later. A tile waits for its
    /// render, up to `timeout`; a detail, a before or another view is
    /// rendered now if it hasn't been. `None` when the frame can't be
    /// rendered (yet).
    pub fn frame(&self, key: &FrameKey, size: Size, rev: u64, before: Option<BeforeShows>, view: View, timeout: Duration) -> Option<Arc<Vec<u8>>> {
        let s = &self.shared;
        let _busy = Busy::new(s);
        if before.is_some() || view != View::Final {
            let job = s.jobs.lock().unwrap().get(key).cloned()?;
            return render(s, &job, size, view, before).ok().map(|r| Arc::new(r.jpeg));
        }
        if size == Size::Detail {
            if let Some(d) = s.done.lock().unwrap().get(&(key.clone(), size)).filter(|d| d.rev >= rev) {
                return Some(d.jpeg.clone());
            }
            let job = s.jobs.lock().unwrap().get(key).cloned()?;
            let jpeg = Arc::new(render(s, &job, Size::Detail, View::Final, None).ok()?.jpeg);
            store(s, key, Size::Detail, job.frame.rev, jpeg.clone());
            return Some(jpeg);
        }
        let deadline = Instant::now() + timeout;
        let mut done = s.done.lock().unwrap();
        loop {
            let latest = done.get(&(key.clone(), size)).cloned();
            if let Some(d) = &latest {
                if d.rev >= rev {
                    return Some(d.jpeg.clone());
                }
            }
            let now = Instant::now();
            if now >= deadline {
                return latest.map(|d| d.jpeg);
            }
            done = s.finished.wait_timeout(done, deadline - now).unwrap().0;
        }
    }

    /// The pixels of a frame's detail render that clip at one end, as a PNG
    /// mask (FR-VIEW-04): the clipping warnings, from the test the
    /// statistics use.
    pub fn clip_mask(&self, key: &FrameKey, end: ClipEnd) -> Option<Vec<u8>> {
        let s = &self.shared;
        let _busy = Busy::new(s);
        let job = s.jobs.lock().unwrap().get(key).cloned()?;
        let r = render(s, &job, Size::Detail, View::Final, None).ok()?;
        let mask = fc_core::render::clip_mask(&r.encoded, end);
        fc_io::encode_png_mask(r.encoded.width as u32, r.encoded.height as u32, &mask).ok()
    }

    /// Part of a frame's final view at full resolution, as a JPEG
    /// (FR-VIEW-03): `rect` normalised to the view, `scale` output pixels
    /// per full-resolution pixel. The frame is decoded at full resolution
    /// with the export's demosaic once, and kept while it's the one asked
    /// for. Regions render one at a time, behind every render a view is
    /// waiting on. `asked` is the revision the view has, if it names one:
    /// older than the frame's, the tile is out of date and nothing is
    /// rendered (stepping, the view asks again for each revision it gets).
    pub fn region(&self, key: &FrameKey, rect: Crop, scale: f32, before: Option<BeforeShows>, asked: Option<u64>) -> Option<Vec<u8>> {
        let s = &self.shared;
        let current = || {
            let job = s.jobs.lock().unwrap().get(key).cloned()?;
            (!asked.is_some_and(|rev| rev < job.frame.rev)).then_some(job)
        };
        current()?;
        let _turn = s.region_turn.lock().unwrap();
        s.wait_quiet();
        let job = current()?;
        s.region_pool.install(|| region(s, &job, rect, scale, before)).ok()
    }

    /// GPU previews (§9.4): a frame's stage 5 density at detail size, in
    /// the renderer's format (`fc_core::gpu`): what the CPU's detail
    /// preview renders from.
    pub fn density(&self, key: &FrameKey) -> Option<Vec<u8>> {
        let s = &self.shared;
        let _busy = Busy::new(s);
        let job = s.jobs.lock().unwrap().get(key).cloned()?;
        let p = proxies(s, &job.raw, job.flat.as_deref()).ok()?;
        let meta = &p.meta.frame;
        let (settings, _) = conversion(s, &job, &p.key, meta).ok()?;
        let stage3 = Stage3::cropped(&settings.geometry, settings.optics);
        let prepared = density(s, &p.key, Size::Detail, meta, stage3, settings.base, job.look.film_type, settings.bw_source).ok()?;
        Some(fc_core::gpu::encode_density(&prepared.density))
    }

    /// GPU previews at fit (§9.4): a frame's stage 5 density, the whole of
    /// its final view, at `scale` output pixels per full-resolution pixel,
    /// from the decoded frame's level just above it: what the GPU draws once
    /// the detail has fewer pixels than the screen shows. Like a region, it
    /// waits behind every render a view is waiting on, on the regions'
    /// threads; asked for at a density `digest` the frame has moved on from,
    /// it's out of date and nothing is made. Made `ahead` (the next frame's),
    /// its decode isn't kept: the frame on show keeps its own.
    pub fn sharp_density(&self, key: &FrameKey, digest: &str, scale: f32, ahead: bool) -> Option<Vec<u8>> {
        let s = &self.shared;
        let current = || {
            let job = s.jobs.lock().unwrap().get(key).cloned()?;
            (job.look.density_digest(&job.frame.edit, job.flat.as_deref(), &job.optics) == digest).then_some(job)
        };
        current()?;
        let _turn = s.region_turn.lock().unwrap();
        s.wait_quiet();
        let job = current()?;
        s.region_pool.install(|| sharp_density(s, &job, scale, ahead)).ok()
    }

    /// GPU previews: a frame's look, stages 6–8 baked and stages 9–10's
    /// transform to sRGB, in the renderer's format; a before's when asked.
    pub fn look(&self, key: &FrameKey, before: Option<BeforeShows>) -> Option<Vec<u8>> {
        let s = &self.shared;
        let _busy = Busy::new(s);
        let job = before_job(&s.jobs.lock().unwrap().get(key).cloned()?, before);
        let p = proxies(s, &job.raw, job.flat.as_deref()).ok()?;
        let meta = &p.meta.frame;
        let (settings, _) = conversion_before(s, &job, &p.key, meta, before).ok()?;
        Some(fc_core::gpu::encode_look(&settings.lut(), &settings.output_transform(&meta.cam_to_2020, OutputSpace::Srgb)))
    }

    /// A frame's detail render before it is quantised and encoded: what the
    /// GPU parity tests compare the renderer with (§12).
    pub fn detail_encoded(&self, key: &FrameKey) -> Option<RgbImage> {
        let s = &self.shared;
        let job = s.jobs.lock().unwrap().get(key).cloned()?;
        render(s, &job, Size::Detail, View::Final, None).ok().map(|r| r.encoded)
    }

    /// The parity tests' judge (§12): how far a renderer's read-back of a
    /// frame (8-bit RGBA, rows top first) is from the CPU's detail render.
    pub fn parity(&self, key: &FrameKey, rgba: &[u8]) -> Option<fc_core::gpu::Parity> {
        fc_core::gpu::parity(rgba, &self.detail_encoded(key)?)
    }

    /// The revision a frame renders at now.
    pub fn rev(&self, key: &FrameKey) -> Option<u64> {
        Some(self.shared.jobs.lock().unwrap().get(key)?.frame.rev)
    }

    /// Check flat-field files (FR-LENS-03), off this thread: are they there,
    /// and how are they exposed? Reports [`Fact::FlatsChecked`].
    pub fn check_flats(&self, flats: Vec<PathBuf>) {
        let s = self.shared.clone();
        std::thread::spawn(move || {
            let flats = flats.into_iter().map(|flat| FlatCheck { state: flat_state(&s, &flat), flat }).collect();
            (s.report)(Fact::FlatsChecked { flats });
        });
    }

    /// A thumbnail by its look, from the cache (offline too, FR-LIB-11).
    /// When a render that makes it is on its way, waits for it, up to
    /// `timeout`.
    pub fn thumb(&self, scan: &str, frame: &str, look: &str, timeout: Duration) -> Option<Vec<u8>> {
        let s = &self.shared;
        let coming = || s.jobs.lock().unwrap().iter().any(|((sc, _, fr), job)| sc.as_str() == scan && fr.as_str() == frame && job.frame.look == look);
        let deadline = Instant::now() + timeout;
        loop {
            if let Some(t) = s.cache.thumb(scan, frame, look) {
                return Some(t);
            }
            let now = Instant::now();
            if now >= deadline || !coming() {
                return None;
            }
            let done = s.done.lock().unwrap();
            drop(s.finished.wait_timeout(done, (deadline - now).min(Duration::from_millis(250))).unwrap());
        }
    }

    /// A frame's embedded preview, as a JPEG (FR-IMP-03), while it has no
    /// render. One an analysis is making is waited for, up to `timeout`.
    /// `None` when the frame isn't known yet, or its file has none.
    pub fn embedded(&self, scan: &ScanId, frame: &FrameId, timeout: Duration) -> Option<Vec<u8>> {
        let s = &self.shared;
        let k = (scan.clone(), frame.clone());
        let deadline = Instant::now() + timeout;
        let mut e = s.embedded.lock().unwrap();
        loop {
            if let Some(made) = e.made.get(&k) {
                return made.map(|j| j.as_ref().clone());
            }
            let now = Instant::now();
            if !e.making.contains(&k) || now >= deadline {
                break;
            }
            e = s.embedded_made.wait_timeout(e, deadline - now).unwrap().0;
        }
        drop(e);
        let raw = s.files.lock().unwrap().get(&k).cloned()?;
        let made = embedded_jpeg(&raw);
        s.embedded.lock().unwrap().made.insert(k, made.clone());
        made.map(|j| j.as_ref().clone())
    }

    /// Pick neutral's sample (FR-LAB-18): a region of a frame's final view,
    /// normalised, as its mean `N` per channel with the frame's levels and
    /// no Lab steps (stage 5's density, before stages 6 and 7's steps).
    pub fn sample_neutral(&self, job: &SampleJob, region: Crop) -> Result<[f32; 3], String> {
        let s = &self.shared;
        let job = Job::of(job);
        let p = proxies(s, &job.raw, job.flat.as_deref()).map_err(|e| e.to_string())?;
        let meta = &p.meta.frame;
        let (settings, _) = conversion(s, &job, &p.key, meta).map_err(|e| e.to_string())?;
        let stage3 = Stage3::cropped(&settings.geometry, settings.optics);
        let prepared = density(s, &p.key, Size::Detail, meta, stage3, settings.base, settings.film, settings.bw_source).map_err(|e| e.to_string())?;
        let (w, h) = prepared.density.dims();
        let (x0, y0) = ((region.x.clamp(0.0, 1.0) * w as f32) as usize, (region.y.clamp(0.0, 1.0) * h as f32) as usize);
        let (x1, y1) = ((((region.x + region.w) * w as f32).ceil() as usize).min(w), (((region.y + region.h) * h as f32).ceil() as usize).min(h));
        let (mut sum, mut n) = ([0f64; 3], 0usize);
        for y in y0..y1 {
            for x in x0..x1 {
                let i = y * w + x;
                if prepared.excluded.data[i] {
                    continue;
                }
                let d = match &prepared.density {
                    DensityImage::Rgb(img) => img.data[i],
                    DensityImage::Gray(img) => [img.data[i]; 3],
                };
                (0..3).for_each(|c| sum[c] += d[c] as f64);
                n += 1;
            }
        }
        if n == 0 {
            return Err("the region has no pixels to sample".into());
        }
        let l = settings.levels;
        Ok(std::array::from_fn(|c| ((sum[c] / n as f64) as f32 - l.lo[c]) / (l.hi[c] - l.lo[c])))
    }

    /// The base eyedropper's sample (FR-CONV-03): a region of a frame's
    /// capture, normalised, on its detail proxy: what it lies on, and its
    /// base when there is film.
    pub fn sample_base(&self, job: &SampleJob, region: Crop) -> Result<(Surface, Option<[f32; 3]>), String> {
        let s = &self.shared;
        let job = Job::of(job);
        let p = proxies(s, &job.raw, job.flat.as_deref()).map_err(|e| e.to_string())?;
        let detail = linear(s, &p.key, Size::Detail).map_err(|e| e.to_string())?;
        let [w, h] = capture_of(&p.meta.frame).map(|v| v as f32);
        let px = [region.x * w, region.y * h, region.w * w, region.h * h];
        fc_core::detect::sample_region(&detail, job.frame.edit.geometry.quad(), px).ok_or_else(|| "the region has no pixels to sample".into())
    }

    /// Stop the workers; jobs still waiting are dropped.
    pub fn stop(&self) {
        self.shared.stop.store(true, Ordering::SeqCst);
        self.shared.wake.notify_all();
        for w in self.workers.lock().unwrap().drain(..) {
            let _ = w.join();
        }
    }
}

impl Drop for Previews {
    fn drop(&mut self) {
        self.stop();
    }
}

fn work(s: &Shared) {
    loop {
        let task = {
            let mut queue = s.queue.lock().unwrap();
            loop {
                if s.stop.load(Ordering::SeqCst) {
                    return;
                }
                if let Some(t) = queue.tasks.pop_front() {
                    if let Task::Render(key) = &t {
                        queue.waiting.remove(key);
                    }
                    break t;
                }
                queue = s.wake.wait(queue).unwrap();
            }
        };
        match task {
            Task::Analyse(job) => {
                if let Some(fact) = analyse(s, &job) {
                    (s.report)(fact);
                }
            }
            Task::Render(key) => {
                let _busy = Busy::new(s);
                let Some(job) = s.jobs.lock().unwrap().get(&key).cloned() else { continue };
                match render(s, &job, Size::Tile, View::Final, None) {
                    Ok(r) => {
                        let f = &job.frame;
                        if !s.cache.has_thumb(key.0.as_str(), f.frame.as_str(), &f.look) {
                            if let Some(thumb) = thumbnail(&r.rgb) {
                                let _ = s.cache.save_thumb(key.0.as_str(), f.frame.as_str(), &f.look, &thumb);
                            }
                        }
                        store(s, &key, Size::Tile, f.rev, Arc::new(r.jpeg));
                        let fact = Fact::Rendered { scan: key.0.clone(), variant: key.1.clone(), frame: key.2.clone(), rev: f.rev, stats: r.stats, capture: r.capture };
                        (s.report)(fact);
                    }
                    // Waits for the analysis, which renders every frame when it's done.
                    Err(RenderError::NotAnalysed) => {}
                    Err(e) => eprintln!("film-converter: couldn't render {} {}: {e}", key.0, key.2),
                }
            }
        }
    }
}

fn store(s: &Shared, key: &FrameKey, size: Size, rev: u64, jpeg: Arc<Vec<u8>>) {
    let mut done = s.done.lock().unwrap();
    let slot = done.entry((key.clone(), size)).or_insert(Done { rev, jpeg: jpeg.clone() });
    if rev >= slot.rev {
        *slot = Done { rev, jpeg };
    }
    drop(done);
    s.finished.notify_all();
}

fn flat(s: &Shared, path: Option<&Path>) -> Result<Option<Arc<Flat>>, analysis::AnalysisError> {
    let Some(path) = path else { return Ok(None) };
    if let Some(f) = s.flats.lock().unwrap().get(path) {
        return Ok(Some(f.clone()));
    }
    let f = Arc::new(analysis::load_flat(path)?);
    s.flats.lock().unwrap().insert(path.to_owned(), f.clone());
    Ok(Some(f))
}

/// A flat-field file as found: missing (or unreadable), or how it is exposed.
fn flat_state(s: &Shared, path: &Path) -> FlatState {
    if !path.is_file() {
        return FlatState::Missing;
    }
    match flat(s, Some(path)) {
        Ok(Some(f)) => match fc_core::flatfield::validate_exposure(&f.field) {
            w if w.is_empty() => FlatState::Ok,
            warnings => FlatState::Warned { warnings },
        },
        _ => FlatState::Missing,
    }
}

/// A frame's proxies, made if need be, with its meta remembered. A RAW
/// that's gone (its scan offline) renders from the proxies it last had.
fn proxies(s: &Shared, raw: &Path, flat_path: Option<&Path>) -> Result<Proxies, RenderError> {
    let p = if raw.exists() {
        let flat = flat(s, flat_path)?;
        s.cache.proxies(raw, flat_path.zip(flat.as_deref()))?
    } else {
        s.cache.last_proxies(raw)?
    };
    s.metas.lock().unwrap().insert(p.key.clone(), p.meta.frame.clone());
    let mut linear = s.linear.lock().unwrap();
    linear.insert((p.key.clone(), Size::Tile), Arc::new(p.tile.clone()));
    if let Some(d) = &p.detail {
        linear.insert((p.key.clone(), Size::Detail), Arc::new(d.clone()));
    }
    Ok(p)
}

/// The proxy of a size, from memory or the cache.
fn linear(s: &Shared, key: &str, size: Size) -> Result<Arc<LinearFrame>, RenderError> {
    if let Some(f) = s.linear.lock().unwrap().get(&(key.to_owned(), size)) {
        return Ok(f);
    }
    let f = Arc::new(match size {
        Size::Tile => s.cache.tile(key)?,
        Size::Detail => s.cache.detail(key)?,
    });
    s.linear.lock().unwrap().insert((key.to_owned(), size), f.clone());
    Ok(f)
}

/// What statistics and stages 3–5 depend on.
fn prepare_key(stage3: &Stage3, base: [f32; 3], film: FilmType, bw_source: BwSource) -> String {
    fc_core::digest::digest(&(stage3.geometry, stage3.optics, stage3.extent, base, film, bw_source))
}

/// A frame's statistics with this base, from its tile proxy (cached).
fn frame_stats(s: &Shared, key: &str, meta: &FrameMeta, stage3: Stage3, p: &StatsParams) -> Result<FrameStats, RenderError> {
    let k = (key.to_owned(), fc_core::digest::digest(&(prepare_key(&stage3, p.base, p.film, p.bw_source), p.has_flat)));
    if let Some(st) = s.stats.lock().unwrap().get(&k) {
        return Ok(st.clone());
    }
    let tile = linear(s, key, Size::Tile)?;
    let st = analysis::frame_stats(&tile, meta, stage3, p);
    s.stats.lock().unwrap().insert(k, st.clone());
    Ok(st)
}

fn stats_params(look: &VariantLook, base: [f32; 3], has_flat: bool) -> StatsParams {
    StatsParams {
        base,
        film: look.film_type,
        bw_source: look.bw_source,
        has_flat,
        clip: look.levels.clip(),
        rejection: Some(OutlierRejection::default()),
    }
}

/// A RAW file's embedded preview, ~1024 px, as a JPEG.
fn embedded_jpeg(raw: &Path) -> Option<Arc<Vec<u8>>> {
    let p = fc_raw::embedded_preview(raw, analysis::TILE_LONG_EDGE as u32).ok()??;
    fc_io::encode_jpeg(fc_io::Layout::rgb(p.width as u32, p.height as u32), &p.rgb, JPEG_QUALITY, None).ok().map(Arc::new)
}

/// The embedded previews of the frames read for the first time, all of them
/// before any proxy: they are what those frames show meanwhile.
fn embedded_first(s: &Shared, job: &AnalyseJob) {
    use rayon::prelude::*;
    let flat = job.source.flat.as_deref();
    let new: Vec<(ScanId, FrameId, PathBuf)> = {
        let mut e = s.embedded.lock().unwrap();
        job.frames
            .iter()
            .map(|f| (job.scan.clone(), f.frame.clone(), job.source.folder.join(&f.file)))
            .filter(|(scan, frame, raw)| {
                let k = (scan.clone(), frame.clone());
                e.made.get(&k).is_none() && !s.cache.has_proxies(raw, flat) && e.making.insert(k)
            })
            .collect()
    };
    new.into_par_iter().for_each(|(scan, frame, raw)| {
        let made = embedded_jpeg(&raw);
        let mut e = s.embedded.lock().unwrap();
        e.making.remove(&(scan.clone(), frame.clone()));
        e.made.insert((scan, frame), made);
        drop(e);
        s.embedded_made.notify_all();
    });
}

/// A frame's detection with this prior: from the cache, or found on its
/// detail proxy (`fresh` when it was just made) and cached, so it runs once
/// per proxy (FR-GEO-01).
fn detection(s: &Shared, key: &str, fresh: Option<&LinearFrame>, prior: Prior) -> Detection {
    if let Some(d) = s.cache.detection(key, &prior) {
        return d;
    }
    let loaded;
    let detail = match fresh {
        Some(d) => d,
        None => match linear(s, key, Size::Detail) {
            Ok(d) => {
                loaded = d;
                &*loaded
            }
            Err(e) => {
                eprintln!("film-converter: couldn't read a detail proxy to find its frame: {e}");
                return Detection::default();
            }
        },
    };
    let d = fc_core::detect::detect(detail, prior);
    if let Err(e) = s.cache.save_detection(key, &prior, &d) {
        eprintln!("film-converter: couldn't cache a frame's detection: {e}");
    }
    d
}

/// A proxy's key, and a digest of the corners placed on it.
type PlacedKey = (String, String);

/// A frame's base sample (see [`analysis::base_sample`]). One from outside
/// corners placed by hand is kept by them.
fn base_sample(s: &Shared, key: &str, geometry: &Geometry, detection: &Detection) -> Option<[f32; 3]> {
    let Some(placed) = geometry.corners.filter(|c| c.origin == CornerOrigin::Placed) else { return detection.base };
    let k = (key.to_owned(), fc_core::digest::digest(&placed.points));
    if let Some(&b) = s.bases.lock().unwrap().get(&k) {
        return b;
    }
    let b = analysis::base_sample(geometry, detection, || linear(s, key, Size::Detail).ok());
    s.bases.lock().unwrap().insert(k, b);
    b
}

fn analyse(s: &Shared, job: &AnalyseJob) -> Option<Fact> {
    use rayon::prelude::*;
    embedded_first(s, job);
    let flat_path = job.source.flat.as_deref();
    let prior = Prior::of(job.source.optics);
    let detected = |f: &AnalyseFrame, d: &Detection| (s.report)(Fact::FrameDetected { scan: job.scan.clone(), frame: f.frame.clone(), corners: d.corners });
    // Each frame read, and found on its capture.
    let made: Vec<Option<(Proxies, Detection)>> = job
        .frames
        .par_iter()
        .map(|f| {
            let made = proxies(s, &job.source.folder.join(&f.file), flat_path);
            let error = made.as_ref().err().map(|e| e.to_string());
            if let Some(e) = &error {
                eprintln!("film-converter: couldn't analyse {}: {e}", f.file);
            }
            (s.report)(Fact::FrameRead { scan: job.scan.clone(), frame: f.frame.clone(), error });
            let p = made.ok()?;
            let d = detection(s, &p.key, p.detail.as_ref(), prior);
            detected(f, &d);
            Some((p, d))
        })
        .collect();
    // The roll's second look, with the frame size its sure frames agree on.
    let mut detections: Vec<Option<Detection>> = made.iter().map(|m| m.as_ref().map(|(_, d)| d.clone())).collect();
    if let Some((again, frames)) = analysis::second_look(&detections.iter().map(Option::as_ref).collect::<Vec<_>>(), prior) {
        let found: Vec<(usize, Detection)> = frames
            .into_par_iter()
            .filter_map(|i| {
                let (p, _) = made[i].as_ref()?;
                Some((i, detection(s, &p.key, p.detail.as_ref(), again)))
            })
            .collect();
        for (i, d) in found {
            detected(&job.frames[i], &d);
            detections[i] = Some(d);
        }
    }
    // The statistics are taken inside the crops the core now has.
    let geometries: Vec<Geometry> = job.frames.iter().zip(&detections).map(|(f, d)| analysis::detected_geometry(&f.geometry, d.as_ref())).collect();
    let skipped: Vec<bool> = job.frames.iter().zip(&made).map(|(f, p)| f.skipped || p.is_none()).collect();
    let samples: Vec<Option<[f32; 3]>> = made
        .iter()
        .zip(&detections)
        .zip(&geometries)
        .map(|((p, d), g)| {
            let (p, _) = p.as_ref()?;
            base_sample(s, &p.key, g, d.as_ref()?)
        })
        .collect();
    let auto = job.look.base.mode == BaseMode::Auto || job.look.base.rgb.is_none();
    let base = if auto { analysis::roll_base(&samples, &skipped) } else { job.look.base.rgb };
    let Some(base) = base else {
        eprintln!("film-converter: no film base could be sampled in {}", job.source.folder.display());
        return None;
    };
    let params = stats_params(&job.look, base, flat_path.is_some());
    let stats: Vec<Option<FrameStats>> = made
        .par_iter()
        .zip(&geometries)
        .map(|(p, g)| p.as_ref().and_then(|(p, _)| frame_stats(s, &p.key, &p.meta.frame, Stage3::cropped(g, job.source.optics), &params).ok()))
        .collect();
    let roll = analysis::roll_levels(&stats, &skipped, &params).map(|r| r.levels);
    Some(Fact::Analysed { scan: job.scan.clone(), variant: job.variant.clone(), base: auto.then_some(base), roll })
}

/// The job as a before shows it (FR-VIEW-01): every correction off, the
/// geometry kept.
fn before_job(job: &Job, before: Option<BeforeShows>) -> Job {
    let mut job = job.clone();
    if before.is_some() {
        let edit = &mut job.frame.edit;
        (edit.lab, edit.levels, edit.fine_tune) = (LabCorrection::default(), None, Default::default());
    }
    job
}

/// Stages 3–10 of a frame at a size, as a view: the JPEG, the 8-bit RGB it
/// encodes, and its statistics. A before is the auto result, or the plain
/// inversion: the base and fixed levels.
fn render(s: &Shared, job: &Job, size: Size, view: View, before: Option<BeforeShows>) -> Result<Rendering, RenderError> {
    let job = &before_job(job, before);
    let f = &job.frame;
    let p = proxies(s, &job.raw, job.flat.as_deref())?;
    let meta = &p.meta.frame;
    if view == View::CaptureNegative {
        // Stage 2 as it is: no base, levels or geometry needed.
        let lin = linear(s, &p.key, size)?;
        let encoded = negative_preview(&lin.image, &lin.clipped, &meta.cam_to_2020);
        let st = output_stats(&encoded, OutputSpace::Srgb, false, 2);
        let rgb = RgbFrame { width: encoded.width, height: encoded.height, data: quantize_u8(&encoded, f.index) };
        let jpeg = fc_io::encode_jpeg(fc_io::Layout::rgb(rgb.width as u32, rgb.height as u32), &rgb.data, JPEG_QUALITY, None)?;
        let stats = RenderStats { histogram: st.histogram, clip_low: st.clip_low, clip_high: st.clip_high, ev: st.ev, levels: None, points: None, density: Vec::new() };
        return Ok(Rendering { jpeg, rgb, stats, capture: capture_of(meta), encoded });
    }
    let (settings, in_use) = conversion_before(s, job, &p.key, meta, before)?;
    // The capture as captured: no corners, turns or lens correction.
    let whole = Geometry::default();
    let stage3 = match view {
        View::Final | View::CaptureNegative => Stage3::cropped(&settings.geometry, settings.optics),
        View::Frame => Stage3 { geometry: &settings.geometry, optics: settings.optics, extent: Extent::Frame },
        View::CaptureConverted => Stage3::cropped(&whole, ScanOptics::default()),
    };
    let prepared = density(s, &p.key, size, meta, stage3, settings.base, job.look.film_type, settings.bw_source)?;
    let mut r = render_frame(&prepared, meta, &settings, f.index);
    r.stats.levels = Some(in_use);
    r.stats.points = Some(settings.levels);
    r.stats.density = fc_core::render::density_histogram(&prepared.density, &prepared.excluded, 2);
    let jpeg = fc_io::encode_jpeg(fc_io::Layout::rgb(r.rgb.width as u32, r.rgb.height as u32), &r.rgb.data, JPEG_QUALITY, None)?;
    Ok(Rendering { jpeg, rgb: r.rgb, stats: r.stats, capture: capture_of(meta), encoded: r.encoded })
}

/// Part of the final view at full resolution (see [`Previews::region`]).
fn region(s: &Shared, job: &Job, rect: Crop, scale: f32, before: Option<BeforeShows>) -> Result<Vec<u8>, RenderError> {
    let job = &before_job(job, before);
    let p = proxies(s, &job.raw, job.flat.as_deref())?;
    let meta = &p.meta.frame;
    let (settings, _) = conversion_before(s, job, &p.key, meta, before)?;
    let levels = decoded(s, &p.key, job, scale, false)?;
    let level = level_for(&levels, scale);
    let stage3 = Stage3 { geometry: &settings.geometry, optics: settings.optics, extent: Extent::Region(rect) };
    // Stages 3–5 of the region at the zoom's scale, from the level of the
    // decoded frame just above it.
    let params = PrepareParams { stage3, base: settings.base, film: job.look.film_type, bw_source: settings.bw_source, luma: meta.luma };
    let prepared = level.prepare_at(&params, scale.clamp(0.01, level.scale));
    let r = render_frame(&prepared, meta, &settings, job.frame.index);
    Ok(fc_io::encode_jpeg(fc_io::Layout::rgb(r.rgb.width as u32, r.rgb.height as u32), &r.rgb.data, JPEG_QUALITY, None)?)
}

/// The whole of a frame's final view at `scale`, stage 5, in the GPU's
/// format: from the decoded frame's level just above it.
fn sharp_density(s: &Shared, job: &Job, scale: f32, ahead: bool) -> Result<Vec<u8>, RenderError> {
    let p = proxies(s, &job.raw, job.flat.as_deref())?;
    let meta = &p.meta.frame;
    let (settings, _) = conversion(s, job, &p.key, meta)?;
    let levels = decoded(s, &p.key, job, scale, ahead)?;
    let level = level_for(&levels, scale);
    let stage3 = Stage3::cropped(&settings.geometry, settings.optics);
    let params = PrepareParams { stage3, base: settings.base, film: job.look.film_type, bw_source: settings.bw_source, luma: meta.luma };
    let prepared = level.prepare_at(&params, scale.clamp(0.01, level.scale));
    Ok(fc_core::gpu::encode_density(&prepared.density))
}

/// The frame decoded with the pixels `scale` needs, and its halvings: the
/// superpixel decode (the proxies', a fraction of the time) when it has
/// them, as at fit, else full resolution with the export's demosaic. Kept
/// while it's the one asked for, at most that scale; the one before is
/// dropped first, so only one is ever in memory. Asked for `ahead`, it's
/// decoded without taking the place of the one kept.
fn decoded(s: &Shared, key: &str, job: &Job, scale: f32, ahead: bool) -> Result<Arc<Vec<LinearFrame>>, RenderError> {
    let mut slot = s.decoded.lock().unwrap();
    if let Some((_, f)) = slot.as_ref().filter(|(k, f)| k == key && f[0].scale >= scale * 0.999) {
        return Ok(f.clone());
    }
    if !ahead {
        *slot = None;
    }
    let flat = flat(s, job.flat.as_deref())?;
    // A superpixel is 2 × 2 photosites (3 × 3 for X-Trans): at most half.
    let proxy = if scale <= 0.5 { Some(analysis::decode(&job.raw, flat.as_deref())?.0) } else { None };
    let frame = match proxy.filter(|p| p.scale >= scale * 0.999) {
        Some(p) => p,
        None => analysis::decode_full(&job.raw, flat.as_deref())?,
    };
    let f = Arc::new(pyramid(frame));
    if !ahead {
        *slot = Some((key.to_owned(), f.clone()));
    }
    Ok(f)
}

/// The smallest a halving gets: below it, a region samples a level that is
/// already about the size of the screen.
const PYRAMID_FLOOR: usize = 1024;

/// A decoded frame and its halvings (box averages) down to about
/// [`PYRAMID_FLOOR`] across: a region below 100% samples the level just
/// above its scale, not every few pixels of the whole (which aliases), and
/// costs its own pixels, not the frame's.
fn pyramid(decoded: LinearFrame) -> Vec<LinearFrame> {
    let mut levels = vec![decoded];
    loop {
        let last = levels.last().expect("one level");
        let long = last.image.width.max(last.image.height);
        if long / 2 < PYRAMID_FLOOR {
            return levels;
        }
        let half = last.downsample(long.div_ceil(2));
        levels.push(half);
    }
}

/// The smallest level with at least `scale` of its pixels per
/// full-resolution pixel, else the largest.
fn level_for(levels: &[LinearFrame], scale: f32) -> &LinearFrame {
    levels.iter().rev().find(|l| l.scale >= scale * 0.999).unwrap_or(&levels[0])
}

#[cfg(test)]
mod tests {
    use fc_core::image::{Mask, RgbImage};

    use super::*;

    #[test]
    fn a_region_samples_the_halving_just_above_its_scale() {
        let full = LinearFrame::new(RgbImage::from_vec(4800, 3200, vec![[0.5; 3]; 4800 * 3200]), Some(Mask::none(4800, 3200)), 1.0);
        let levels = pyramid(full);
        let sizes: Vec<_> = levels.iter().map(|l| (l.image.width, l.scale)).collect();
        assert_eq!(sizes, [(4800, 1.0), (2400, 0.5), (1200, 0.25)]);
        let at = |scale| level_for(&levels, scale).scale;
        assert_eq!([at(1.0), at(0.6), at(0.5), at(0.46), at(0.3), at(0.25), at(0.1)], [1.0, 1.0, 0.5, 0.5, 0.5, 0.25, 0.25]);
    }
}

/// [`conversion`] as a before shows it: the plain inversion is the base
/// and fixed levels (FR-VIEW-01).
fn conversion_before(s: &Shared, job: &Job, key: &str, meta: &FrameMeta, before: Option<BeforeShows>) -> Result<(ConversionSettings, Levels), RenderError> {
    let (mut settings, in_use) = conversion(s, job, key, meta)?;
    if before == Some(BeforeShows::Uncorrected) {
        settings.levels = Levels::PLAIN;
    }
    Ok((settings, in_use))
}

/// What a frame renders with, and the levels in use without the fine-tune
/// on top (what locking takes): its own locked levels, its auto levels in
/// frame mode (from its statistics inside its crop), or the roll's.
fn conversion(s: &Shared, job: &Job, key: &str, meta: &FrameMeta) -> Result<(ConversionSettings, Levels), RenderError> {
    let f = &job.frame;
    let base = job.look.base.rgb.ok_or(RenderError::NotAnalysed)?;
    let auto_frame = match job.look.levels.mode {
        fc_core::model::LevelsMode::Frame => {
            let params = stats_params(&job.look, base, job.flat.is_some());
            frame_stats(s, key, meta, Stage3::cropped(&f.edit.geometry, job.optics), &params).ok().and_then(|st| frame_levels(&st, job.look.levels.clip()))
        }
        fc_core::model::LevelsMode::Roll => None,
    };
    let settings = job.look.conversion_settings(&f.edit, auto_frame, job.lab, job.optics).ok_or(RenderError::NotAnalysed)?;
    let in_use = job.look.levels_for(&f.edit, auto_frame).ok_or(RenderError::NotAnalysed)?;
    Ok((settings, in_use))
}

/// A render: the JPEG, the 8-bit RGB it encodes, its statistics, and the
/// size of the capture it came from.
struct Rendering {
    jpeg: Vec<u8>,
    rgb: RgbFrame,
    stats: RenderStats,
    capture: [u32; 2],
    /// The render before quantising: what the clipping masks are taken from.
    encoded: RgbImage,
}

/// A capture's full-resolution size.
fn capture_of(meta: &FrameMeta) -> [u32; 2] {
    [meta.width as u32, meta.height as u32]
}

/// A frame rendered for the screen: 8-bit sRGB, what it shows, and the
/// encoded render it was quantised from.
pub struct Rendered {
    pub rgb: RgbFrame,
    pub stats: RenderStats,
    pub encoded: RgbImage,
}

/// Stages 6–10 of a prepared frame (its stage-5 density) with these
/// settings, to sRGB, dithered with `seed`: what a preview shows, before
/// JPEG encoding. The CLI's renders run the same stages.
pub fn render_frame(prepared: &PreparedFrame, meta: &FrameMeta, settings: &ConversionSettings, seed: u32) -> Rendered {
    let lut = settings.lut();
    let xf = settings.output_transform(&meta.cam_to_2020, OutputSpace::Srgb);
    let encoded = render_encoded(&prepared.density, &lut, &xf);
    let st = output_stats(&encoded, OutputSpace::Srgb, settings.film == FilmType::Bw, 2);
    let rgb = RgbFrame { width: encoded.width, height: encoded.height, data: quantize_u8(&encoded, seed) };
    Rendered { rgb, stats: RenderStats { histogram: st.histogram, clip_low: st.clip_low, clip_high: st.clip_high, ev: st.ev, levels: None, points: None, density: Vec::new() }, encoded }
}

/// Stage 5 of a frame (cached for the current strip and the next).
#[allow(clippy::too_many_arguments)]
fn density(
    s: &Shared,
    key: &str,
    size: Size,
    meta: &FrameMeta,
    stage3: Stage3,
    base: [f32; 3],
    film: FilmType,
    bw_source: BwSource,
) -> Result<Arc<PreparedFrame>, RenderError> {
    let k = (key.to_owned(), size, prepare_key(&stage3, base, film, bw_source));
    if let Some(d) = s.densities.lock().unwrap().get(&k) {
        return Ok(d);
    }
    let linear = linear(s, key, size)?;
    let d = Arc::new(linear.prepare(&PrepareParams { stage3, base, film, bw_source, luma: meta.luma }));
    s.densities.lock().unwrap().insert(k, d.clone());
    Ok(d)
}

/// 8-bit RGB, interleaved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RgbFrame {
    pub width: usize,
    pub height: usize,
    pub data: Vec<u8>,
}

/// A 256 px thumbnail of a render, box-averaged.
fn thumbnail(rgb: &RgbFrame) -> Option<Vec<u8>> {
    let k = rgb.width.max(rgb.height).div_ceil(THUMB_LONG_EDGE).max(1);
    let (w, h) = (rgb.width / k, rgb.height / k);
    let mut out = Vec::with_capacity(w * h * 3);
    for by in 0..h {
        for bx in 0..w {
            for c in 0..3 {
                let mut sum = 0u32;
                for y in by * k..(by + 1) * k {
                    for x in bx * k..(bx + 1) * k {
                        sum += rgb.data[(y * rgb.width + x) * 3 + c] as u32;
                    }
                }
                out.push(((sum + (k * k / 2) as u32) / (k * k) as u32) as u8);
            }
        }
    }
    fc_io::encode_jpeg(fc_io::Layout::rgb(w as u32, h as u32), &out, JPEG_QUALITY, None).ok()
}
