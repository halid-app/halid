//! Previews (§9.4): the frames' proxies and renders, made on worker threads,
//! and what the UI asks for through `fc://preview`.
//!
//! * **Analysis** (an [`Effect::Analyse`](halid_state::Effect)): every frame's
//!   proxies, made at import and cached; the roll's base and levels from
//!   them, reported as [`Fact::Analysed`].
//! * **Renders** (an `Effect::Render`): stages 3–10 on the tile proxy, as a
//!   PNG, with its statistics reported as [`Fact::Rendered`]; a thumbnail is
//!   kept on disk by its look. Each frame has at most one render waiting: a
//!   newer revision replaces it, so holding a key never builds a backlog
//!   (FR-KEY-04).
//! * **Detail, before and the other views**: rendered when asked for, from
//!   the detail proxy (Edit), at step 0 (`\`, FR-VIEW-01), or as a
//!   [`View`]: the frame uncropped (crop mode), or the whole capture,
//!   converted or as the negative (the frame's corners, the base
//!   eyedropper); and at the exact pixels a view shows it at
//!   ([`PreviewSize::Pixels`]), from the smallest source that has them.
//! * **Embedded previews** (FR-IMP-03): what a frame shows until it's
//!   converted. An analysis makes them first for the frames it reads for
//!   the first time, before their proxies take the cores, so an import's
//!   grid fills at once (NFR-PERF-04). Before that, the folder listed for
//!   import shows its files' embedded thumbnails (FR-IMP-01), and its
//!   setup step the flat-fields checked (FR-IMP-06).
//!
//! By job: the workers ([`queue`]), the analysis ([`analyse`]), rendering
//! ([`render`]), the finished renders kept for the views ([`renders`]), what
//! the views ask for ([`serve`]), the samplers ([`samplers`]), thumbnails
//! and embedded previews ([`thumbs`]), and the flat-fields' pictures
//! ([`flats`]).

mod analyse;
mod flats;
mod queue;
mod render;
mod renders;
mod samplers;
mod serve;
mod thumbs;

pub(crate) use flats::flat_picture;
/// A frame rendered as the views get it: what the benchmarks time.
pub use render::{render_frame, Rendered, RgbFrame};
pub use serve::Ask;

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use halid_core::model::{FrameId, ScanFrame, ScanId, VariantId, VariantLook};
use halid_core::{LabConfig, LinearFrame, PreparedFrame};
use halid_state::{AnalyseFrame, Fact, FileProblem, FlatCheck, FlatState, RenderFrame, Source};

use crate::activity::{Activity, Source as ActivitySource};
use crate::cache::{Cache, Lru};
use crate::frames::{Frames, Job, RenderError};
use crate::Tuning;
use queue::{flat_found, flat_state, trim, work};
use render::Densities;
use renders::{Done, Renders};

/// JPEG quality of thumbnails, kept on disk (§9.4). Previews go to the
/// webview as PNGs, every sample as rendered.
pub const JPEG_QUALITY: u8 = 90;
/// Stage-5 buffers kept in memory, each size's apart: the tiles of the
/// current strip and the next, and a few detail frames (§9.4).
const DENSITIES: usize = 16;
const DETAIL_DENSITIES: usize = 3;
/// Views' densities at their own pixels, made from the decoded RAW: Edit's
/// frame, its before, and the next frame's, made ahead.
const SIZED_DENSITIES: usize = 3;
/// Embedded previews kept in memory: a roll or two's.
const EMBEDDED: usize = 80;
/// Flat-field pictures kept: the import's choices of flat, a few at most.
const FLAT_PICTURES: usize = 4;

/// How long a variant goes without another analysis asked for before one
/// asked for again runs: a held key or a drag analyses its roll, and
/// renders it again, once it stops, not at every step (§9.4).
const SETTLE: Duration = Duration::from_millis(150);

/// The longest an analysis waits for its variant to settle: changes that
/// never stop for [`SETTLE`] still get one this often.
const SETTLE_AT_MOST: Duration = Duration::from_secs(1);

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

/// A proxy (§9.4): what a frame renders from, and the renders made at its
/// size.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Proxy {
    /// ~1024 px: the statistics and the thumbnail, and what a view shows
    /// until its own size has come; Edit's first render after a change.
    Tile,
    /// ~2560 px: Edit's, and the GPU's density.
    Detail,
}

/// A size in pixels, across and down: what a view shows a frame, or part
/// of it, at (§9.4), from its `fc://` URL (`WxH`) to the key its render is
/// kept by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PixelSize {
    pub across: u32,
    pub down: u32,
}

impl PixelSize {
    pub const fn new(across: u32, down: u32) -> Self {
        Self { across, down }
    }

    /// Each side through `f`.
    pub(crate) fn map(self, f: impl Fn(u32) -> u32) -> Self {
        Self::new(f(self.across), f(self.down))
    }
}

/// As halid-core's pipeline takes it.
impl From<PixelSize> for [usize; 2] {
    fn from(px: PixelSize) -> Self {
        [px.across as usize, px.down as usize]
    }
}

/// How large a preview is asked for (§9.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PreviewSize {
    /// A proxy's own size.
    Proxy(Proxy),
    /// Exactly the pixels a view shows the frame at: from the smallest
    /// source that has them, never more than the frame's own.
    Pixels(PixelSize),
}

/// A frame of a variant.
pub type FrameKey = (ScanId, VariantId, FrameId);

/// Why a sampler couldn't sample a frame.
#[derive(Debug, thiserror::Error)]
pub enum SampleError {
    /// The roll's film base or levels aren't known yet: its analysis is
    /// still running (FR-IMP-04).
    #[error("not analysed yet")]
    NotAnalysed,
    #[error("{0:?}")]
    Unreadable(FileProblem),
    #[error("the region has no pixels to sample")]
    EmptyRegion,
}

impl From<RenderError> for SampleError {
    fn from(e: RenderError) -> Self {
        match e {
            RenderError::NotAnalysed => Self::NotAnalysed,
            e => {
                log::warn!("couldn't sample a frame: {e}");
                Self::Unreadable(e.problem())
            }
        }
    }
}

struct AnalyseJob {
    scan: ScanId,
    variant: VariantId,
    /// Its revision, which what it reports carries.
    rev: u64,
    source: Source,
    look: VariantLook,
    frames: Vec<AnalyseFrame>,
}

enum Task {
    Analyse(Box<AnalyseJob>),
    Render(FrameKey),
}

#[derive(Default)]
struct Queue {
    tasks: VecDeque<Task>,
    /// Frames with a render waiting in `tasks`: a newer job just replaces
    /// the settings it will use.
    waiting: HashSet<FrameKey>,
    /// Tasks taken from `tasks` and under way: with none queued, the
    /// previews are idle ([`Previews::wait_idle`]).
    working: usize,
    /// Whether the engine's activity has been told there's work.
    told: ActivitySource,
    /// When each variant's analysis was last asked for.
    asked: HashMap<(ScanId, VariantId), Instant>,
    /// Analyses asked for again within [`SETTLE`] of the last, by variant:
    /// each joins `tasks` once its variant has gone that long without
    /// another, or has waited [`SETTLE_AT_MOST`]. Out of `tasks` meanwhile,
    /// so no view waits for it.
    settling: HashMap<(ScanId, VariantId), Settling>,
}

/// An analysis waiting for its variant to settle.
struct Settling {
    /// When it joins the queue.
    due: Instant,
    /// When the first it took the place of was asked for.
    since: Instant,
    job: Box<AnalyseJob>,
}

impl Queue {
    /// Tell the engine's activity whether there's work now.
    fn settle(&mut self, activity: &Activity) {
        self.told.set(!self.idle(), activity);
    }

    /// Nothing queued, settling or under way.
    fn idle(&self) -> bool {
        self.tasks.is_empty() && self.settling.is_empty() && self.working == 0
    }

    /// An analysis asked for at `now`, in place of one of its variant still
    /// waiting: to the front, or, asked for again within [`SETTLE`] of the
    /// last, settling until its variant has gone that long without another,
    /// for at most [`SETTLE_AT_MOST`].
    fn ask(&mut self, job: Box<AnalyseJob>, now: Instant) {
        let key = (job.scan.clone(), job.variant.clone());
        self.tasks
            .retain(|t| !matches!(t, Task::Analyse(j) if j.scan == key.0 && j.variant == key.1));
        match self.asked.insert(key.clone(), now) {
            Some(last) if now.saturating_duration_since(last) < SETTLE => {
                let since = self.settling.get(&key).map_or(now, |s| s.since);
                let due = (now + SETTLE).min(since + SETTLE_AT_MOST);
                self.settling.insert(key, Settling { due, since, job });
            }
            _ => {
                self.settling.remove(&key);
                self.tasks.push_front(Task::Analyse(job));
            }
        }
    }

    /// The analyses that have settled to the front of `tasks`, as any
    /// analysis goes ahead of the renders; when the next one will.
    fn settled(&mut self, now: Instant) -> Option<Instant> {
        let due: Vec<_> = self
            .settling
            .iter()
            .filter(|(_, s)| s.due <= now)
            .map(|(key, _)| key.clone())
            .collect();
        for key in due {
            let s = self.settling.remove(&key).expect("just found");
            self.tasks.push_front(Task::Analyse(s.job));
        }
        self.settling.values().map(|s| s.due).min()
    }
}

pub(crate) type Report = Box<dyn Fn(Fact) + Send + Sync>;

/// Embedded previews as JPEGs, by frame: made (`None` for a file without
/// one), or being made by an analysis.
struct Embedded {
    made: Lru<(ScanId, FrameId), Option<Arc<Vec<u8>>>>,
    making: HashSet<(ScanId, FrameId)>,
}

/// The folder last listed for import, and its files' embedded thumbnails
/// as JPEGs, by name: what the folder step shows (FR-IMP-01).
struct ListedFolder {
    folder: PathBuf,
    thumbnails: HashMap<String, Vec<u8>>,
}

/// A proxy's key, and a digest of the corners placed on it.
type PlacedKey = (String, String);

struct Shared {
    /// What previews share with exports: proxies, statistics, flat-fields.
    frames: Arc<Frames>,
    queue: Mutex<Queue>,
    wake: Condvar,
    jobs: Mutex<HashMap<FrameKey, Job>>,
    done: Mutex<Renders>,
    /// What `done` may keep, in bytes.
    done_budget: AtomicUsize,
    /// The last revision of each frame whose tile couldn't be rendered: a
    /// request for it needn't wait (NFR-REL-03).
    failed: Mutex<HashMap<FrameKey, u64>>,
    finished: Condvar,
    tile_densities: Mutex<Lru<(String, String), Arc<PreparedFrame>>>,
    detail_densities: Mutex<Lru<(String, String), Arc<PreparedFrame>>>,
    sized_densities: Densities,
    /// Base samples from outside corners placed by hand, by proxy and by
    /// the corners: analysing again doesn't read the detail proxy again.
    bases: Mutex<HashMap<PlacedKey, Option<[f32; 3]>>>,
    /// Where each frame's RAW file is, for its embedded preview.
    files: Mutex<HashMap<(ScanId, FrameId), PathBuf>>,
    /// Each variant's analysis asked for last, while it's to do: one under
    /// way that a newer one supersedes ([`Effect::Analyse`]) stops.
    analyses: Mutex<HashMap<(ScanId, VariantId), u64>>,
    embedded: Mutex<Embedded>,
    embedded_made: Condvar,
    listed: Mutex<Option<ListedFolder>>,
    /// The flat-field files checked last, and their pictures as JPEGs: what
    /// the import's setup step shows of them (FR-IMP-06).
    flat_pictures: Mutex<Lru<PathBuf, Vec<u8>>>,
    /// The active frame decoded for zoomed views (FR-VIEW-03) and fit's
    /// sharp density, with its halvings ([`decoded`]): one at a time, by its
    /// proxies' key.
    decoded: Mutex<Option<(String, Arc<Vec<LinearFrame>>)>>,
    /// Renders a view is waiting on, in flight: full-resolution regions
    /// wait until there are none, so they never slow a correction (§9.4).
    views: InFlight,
    /// What a view asked for that is being worked out now (a detail, a
    /// before or a mode's view, the GPU's density and look): the workers'
    /// next tasks wait for it a moment, so a correction's comes first.
    computing: InFlight,
    /// Full-resolution regions render one at a time, on threads of their
    /// own: on the shared pool, a region's parallel work would hold up the
    /// details and densities a correction waits on.
    region_turn: Mutex<()>,
    region_pool: rayon::ThreadPool,
    /// Signalled when the last task under way ends with none queued.
    rested: Condvar,
    /// Whether the engine has work under way, the exports' too.
    activity: Arc<Activity>,
    tuning: Tuning,
    report: Report,
    stop: AtomicBool,
}

pub struct Previews {
    shared: Arc<Shared>,
    workers: Mutex<Vec<JoinHandle<()>>>,
}

/// Work of a kind in flight, counted: what waits for there to be none
/// waits on `none`, which the last to end signals.
#[derive(Default)]
struct InFlight {
    count: Mutex<usize>,
    none: Condvar,
}

/// A piece of work in flight, counted while it lasts.
struct Entered<'a>(&'a InFlight);

impl InFlight {
    fn enter(&self) -> Entered<'_> {
        *self.count.lock().unwrap() += 1;
        Entered(self)
    }

    /// Wait until none is in flight, until `until` at most.
    fn wait_none(&self, until: Instant, stop: &AtomicBool) {
        let mut count = self.count.lock().unwrap();
        while *count > 0 && !stop.load(Ordering::SeqCst) {
            let Some(left) = until.checked_duration_since(Instant::now()) else {
                return;
            };
            count = self.none.wait_timeout(count, left).unwrap().0;
        }
    }

    /// Wait until none is in flight and `also` no longer holds. `also` is
    /// asked with the count locked, and doesn't signal `none`: it's asked
    /// again every `poll`.
    fn wait_none_while(&self, also: impl Fn() -> bool, poll: Duration, stop: &AtomicBool) {
        let mut count = self.count.lock().unwrap();
        while (*count > 0 || also()) && !stop.load(Ordering::SeqCst) {
            count = self.none.wait_timeout(count, poll).unwrap().0;
        }
    }
}

impl Drop for Entered<'_> {
    fn drop(&mut self) {
        let mut count = self.0.count.lock().unwrap();
        *count -= 1;
        if *count == 0 {
            self.0.none.notify_all();
        }
    }
}

/// A task taken from the queue, under way while it lasts.
struct Working<'a>(&'a Shared);

impl Drop for Working<'_> {
    fn drop(&mut self) {
        let mut queue = self.0.queue.lock().unwrap();
        queue.working -= 1;
        queue.settle(&self.0.activity);
        if queue.idle() {
            self.0.rested.notify_all();
        }
    }
}

impl Shared {
    /// The latest settings a frame was asked to render with.
    fn job(&self, key: &FrameKey) -> Option<Job> {
        self.jobs.lock().unwrap().get(key).cloned()
    }

    /// Whether a newer analysis of `job`'s variant has been asked for since
    /// it was ([`Effect::Analyse`]): a change made while it ran. It reads
    /// and reports no more; the newer one does it all. Or the previews are
    /// stopping, and nothing will take what it finds.
    fn superseded(&self, job: &AnalyseJob) -> bool {
        self.stop.load(Ordering::SeqCst)
            || self
                .analyses
                .lock()
                .unwrap()
                .get(&(job.scan.clone(), job.variant.clone()))
                .is_some_and(|&latest| latest > job.rev)
    }

    /// Let what a view is waiting to have worked out go first, for up to
    /// `at_most`: a worker's next task waits.
    fn yield_to_views(&self, at_most: Duration) {
        self.computing
            .wait_none(Instant::now() + at_most, &self.stop);
    }

    /// Wait until no render a view is waiting on is in flight or queued.
    fn wait_quiet(&self) {
        // The views first, then the queue: the order the locks are taken in.
        self.views.wait_none_while(
            || !self.queue.lock().unwrap().tasks.is_empty(),
            Duration::from_millis(20),
            &self.stop,
        );
    }
}

impl Previews {
    /// Start `workers` threads on the cache in `cache_dir`. Results go to
    /// `report`, from the worker threads.
    pub fn start(
        cache_dir: PathBuf,
        workers: usize,
        report: impl Fn(Fact) + Send + Sync + 'static,
    ) -> Self {
        Self::start_with(cache_dir, workers, Tuning::default(), report)
    }

    /// [`Previews::start`], analysing as `tuning` says.
    pub fn start_with(
        cache_dir: PathBuf,
        workers: usize,
        tuning: Tuning,
        report: impl Fn(Fact) + Send + Sync + 'static,
    ) -> Self {
        let shared = Arc::new(Shared {
            frames: Arc::new(Frames::new(Cache::new(cache_dir))),
            queue: Mutex::default(),
            wake: Condvar::new(),
            jobs: Mutex::default(),
            done: Mutex::default(),
            done_budget: AtomicUsize::new(renders::BUDGET),
            failed: Mutex::default(),
            finished: Condvar::new(),
            tile_densities: Mutex::new(Lru::new(DENSITIES)),
            detail_densities: Mutex::new(Lru::new(DETAIL_DENSITIES)),
            sized_densities: Mutex::new(Lru::new(SIZED_DENSITIES)),
            bases: Mutex::default(),
            files: Mutex::default(),
            analyses: Mutex::default(),
            embedded: Mutex::new(Embedded {
                made: Lru::new(EMBEDDED),
                making: HashSet::new(),
            }),
            embedded_made: Condvar::new(),
            listed: Mutex::default(),
            flat_pictures: Mutex::new(Lru::new(FLAT_PICTURES)),
            decoded: Mutex::default(),
            views: InFlight::default(),
            computing: InFlight::default(),
            region_turn: Mutex::new(()),
            region_pool: rayon::ThreadPoolBuilder::new()
                .num_threads(
                    std::thread::available_parallelism().map_or(1, |n| (n.get() / 4).clamp(1, 2)),
                )
                .thread_name(|i| format!("fc-region-{i}"))
                .build()
                .expect("can build the regions' threads"),
            rested: Condvar::new(),
            activity: Arc::default(),
            tuning,
            report: Box::new(report),
            stop: AtomicBool::new(false),
        });
        let mut workers: Vec<JoinHandle<()>> = (0..workers.max(1))
            .map(|i| {
                let shared = shared.clone();
                std::thread::Builder::new()
                    .name(format!("fc-previews-{i}"))
                    .spawn(move || work(&shared))
                    .expect("can spawn a worker")
            })
            .collect();
        // The cache to its budget, from the start.
        let trimming = shared.clone();
        workers.push(
            std::thread::Builder::new()
                .name("fc-cache-trim".into())
                .spawn(move || trim(&trimming))
                .expect("can spawn the trim"),
        );
        Self {
            shared,
            workers: Mutex::new(workers),
        }
    }

    /// Only these scans' thumbnails stay in the cache: the library's (§9.4).
    pub fn keep_thumbs_of(&self, scans: &[ScanId]) {
        let keep: Vec<&str> = scans.iter().map(ScanId::as_str).collect();
        self.shared.frames.cache.keep_thumbs_of(&keep);
    }

    /// A scan removed from the library: its previews go, from memory and
    /// from the cache. Its RAW files are `files` in `folder`, or,
    /// when they aren't known, those the folder holds now.
    pub fn forget(&self, scan: &ScanId, folder: &Path, files: &[String]) {
        let s = &self.shared;
        let raws: Vec<PathBuf> = if files.is_empty() {
            halid_io::folder::list_raw_files(folder, None).unwrap_or_default()
        } else {
            files.iter().map(|f| folder.join(f)).collect()
        };
        s.frames.cache.forget(scan.as_str(), &raws);
        s.jobs.lock().unwrap().retain(|(sc, _, _), _| sc != scan);
        s.done.lock().unwrap().forget(scan);
        s.failed.lock().unwrap().retain(|(sc, _, _), _| sc != scan);
        s.analyses.lock().unwrap().retain(|(sc, _), _| sc != scan);
    }

    /// What the finished renders may keep in memory, in bytes:
    /// [`renders::BUDGET`] unless a test sets it smaller.
    pub fn set_render_budget(&self, bytes: usize) {
        self.shared.done_budget.store(bytes, Ordering::Relaxed);
    }

    /// Whether the engine has work under way: what the export runner
    /// tells too.
    pub(crate) fn activity(&self) -> Arc<Activity> {
        self.shared.activity.clone()
    }

    /// The cache previews share with exports (§9.5).
    pub(crate) fn frames(&self) -> Arc<Frames> {
        self.shared.frames.clone()
    }

    /// Wait, at most `at_most`, until no render a view is waiting on is in
    /// flight: an export lets them go first (FR-EXP-05).
    pub(crate) fn wait_for_views(&self, at_most: Duration) {
        self.shared
            .views
            .wait_none(Instant::now() + at_most, &self.shared.stop);
    }

    /// Whether no analysis or render is queued or under way.
    pub fn idle(&self) -> bool {
        self.shared.queue.lock().unwrap().idle()
    }

    /// Wait, at most `at_most`, until [`Previews::idle`]; false if it never
    /// was. What a task found is reported before it ends.
    pub fn wait_idle(&self, at_most: Duration) -> bool {
        let s = &self.shared;
        let until = Instant::now() + at_most;
        let mut queue = s.queue.lock().unwrap();
        while !queue.idle() {
            if s.stop.load(Ordering::SeqCst) {
                return false;
            }
            let Some(left) = until.checked_duration_since(Instant::now()) else {
                return false;
            };
            queue = s.rested.wait_timeout(queue, left).unwrap().0;
        }
        true
    }

    /// The number of workers that leaves the engine and the UI room.
    pub fn default_workers() -> usize {
        // The cores rayon uses: `RAYON_NUM_THREADS` stands in for another machine's.
        (rayon::current_num_threads() / 2).clamp(1, 4)
    }

    /// Where a scan's frames' RAW files are (an `Effect::FrameFiles`), for
    /// their embedded previews.
    pub fn frame_files(&self, scan: &ScanId, folder: &Path, frames: &[ScanFrame]) {
        self.learn_files(
            scan,
            folder,
            frames.iter().map(|f| (&f.id, f.file.as_str())),
        );
    }

    fn learn_files<'a>(
        &self,
        scan: &ScanId,
        folder: &Path,
        frames: impl Iterator<Item = (&'a FrameId, &'a str)>,
    ) {
        let mut files = self.shared.files.lock().unwrap();
        for (frame, file) in frames {
            files.insert((scan.clone(), frame.clone()), folder.join(file));
        }
    }

    /// Render these frames of a variant (an `Effect::Render`).
    pub fn render(
        &self,
        scan: ScanId,
        variant: VariantId,
        source: Source,
        look: VariantLook,
        lab: LabConfig,
        frames: Vec<RenderFrame>,
    ) {
        let s = &self.shared;
        self.learn_files(
            &scan,
            &source.folder,
            frames.iter().map(|f| (&f.frame, f.file.as_str())),
        );
        let mut jobs = s.jobs.lock().unwrap();
        let mut queue = s.queue.lock().unwrap();
        for frame in frames {
            let key = (scan.clone(), variant.clone(), frame.frame.clone());
            jobs.insert(key.clone(), Job::new(&source, look.clone(), lab, frame));
            if queue.waiting.insert(key.clone()) {
                queue.tasks.push_back(Task::Render(key));
            }
        }
        queue.settle(&s.activity);
        drop(jobs);
        drop(queue);
        s.wake.notify_all();
    }

    /// Analyse a variant (an `Effect::Analyse`) at revision `rev`. It goes
    /// ahead of renders: they need its base and levels. One asked for again
    /// within [`SETTLE`] of the last waits until its variant has gone that
    /// long without another: the frames it changed render meanwhile, at the
    /// base and levels the variant has.
    pub fn analyse(
        &self,
        scan: ScanId,
        variant: VariantId,
        rev: u64,
        source: Source,
        look: VariantLook,
        frames: Vec<AnalyseFrame>,
    ) {
        let s = &self.shared;
        self.learn_files(
            &scan,
            &source.folder,
            frames.iter().map(|f| (&f.frame, f.file.as_str())),
        );
        // One under way stops: see [`Shared::superseded`].
        s.analyses
            .lock()
            .unwrap()
            .insert((scan.clone(), variant.clone()), rev);
        let mut queue = s.queue.lock().unwrap();
        queue.ask(
            Box::new(AnalyseJob {
                scan,
                variant,
                rev,
                source,
                look,
                frames,
            }),
            Instant::now(),
        );
        queue.settle(&s.activity);
        drop(queue);
        s.wake.notify_all();
    }

    /// The revision a frame renders at now.
    pub fn rev(&self, key: &FrameKey) -> Option<u64> {
        Some(self.shared.jobs.lock().unwrap().get(key)?.frame.rev)
    }

    /// Check flat-field files (FR-LENS-03), off this thread: are they there,
    /// and how are they exposed? Reports [`Fact::FlatsChecked`]: whether
    /// each is there first, from a look at it, as soon as that's known, as
    /// the renders of a scan whose file it is wait for it; the looks are
    /// taken side by side, so a file on a share that doesn't answer holds up
    /// no other. Then how those there are exposed: kept in the cache for a
    /// file unchanged since it was read, else read, one at a time. Under
    /// way as a task is until it has, so [`Previews::wait_idle`] waits for
    /// it.
    pub fn check_flats(&self, flats: Vec<PathBuf>) {
        let s = self.shared.clone();
        self.aside(move |report| {
            let there: Vec<PathBuf> = std::thread::scope(|scope| {
                let looks: Vec<_> = flats
                    .into_iter()
                    .map(|flat| {
                        scope.spawn(move || {
                            let state = flat_found(&flat);
                            let there = state == FlatState::Found;
                            report(Fact::FlatsChecked {
                                flats: vec![FlatCheck {
                                    flat: flat.clone(),
                                    state,
                                }],
                            });
                            there.then_some(flat)
                        })
                    })
                    .collect();
                looks
                    .into_iter()
                    .filter_map(|look| look.join().unwrap())
                    .collect()
            });
            if !there.is_empty() {
                let flats = there
                    .into_iter()
                    .map(|flat| FlatCheck {
                        state: flat_state(&s, &flat),
                        flat,
                    })
                    .collect();
                report(Fact::FlatsChecked { flats });
            }
        });
    }

    /// Run `work` on a thread of its own, off the engine's, with where its
    /// facts go: under way as a task is until it's done, so
    /// [`Previews::wait_idle`] waits for it and what it reports.
    pub(crate) fn aside(&self, work: impl FnOnce(&Report) + Send + 'static) {
        let s = self.shared.clone();
        let mut queue = s.queue.lock().unwrap();
        queue.working += 1;
        queue.settle(&s.activity);
        drop(queue);
        std::thread::spawn(move || {
            let _working = Working(&s);
            work(&s.report);
        });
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

#[cfg(test)]
mod tests {
    use super::*;

    fn job(rev: u64) -> Box<AnalyseJob> {
        Box::new(AnalyseJob {
            scan: "s-1".into(),
            variant: "default".into(),
            rev,
            source: Source {
                folder: PathBuf::new(),
                flat: None,
                optics: Default::default(),
            },
            look: VariantLook::default(),
            frames: Vec::new(),
        })
    }

    fn queued(queue: &Queue) -> Vec<u64> {
        queue
            .tasks
            .iter()
            .filter_map(|t| match t {
                Task::Analyse(job) => Some(job.rev),
                Task::Render(_) => None,
            })
            .collect()
    }

    /// A geometry change re-analyses the roll, and a new base or levels
    /// render every frame again: a held key or a drag, a step every few
    /// milliseconds, did that at every step (#202).
    #[test]
    fn a_variant_asked_for_again_while_it_changes_is_analysed_once_it_stops() {
        let mut queue = Queue::default();
        let t = Instant::now();
        let ms = |n| t + Duration::from_millis(n);
        // After a quiet spell, at once.
        queue.ask(job(1), t);
        assert_eq!(queued(&queue), [1]);
        queue.tasks.clear();
        // A key held, a step every 33 ms: each waits for the next.
        for (rev, at) in [(2, 33), (3, 66), (4, 99)] {
            queue.ask(job(rev), ms(at));
            assert_eq!(queue.settled(ms(at)), Some(ms(at + 150)));
            assert!(queued(&queue).is_empty());
            assert!(!queue.idle(), "work to wait for");
        }
        // The last, once they've stopped.
        assert_eq!(queue.settled(ms(248)), Some(ms(249)));
        assert_eq!(queue.settled(ms(249)), None);
        assert_eq!(queued(&queue), [4]);
        // Quiet again: at once.
        queue.tasks.clear();
        queue.ask(job(5), ms(500));
        assert_eq!(queued(&queue), [5]);
        queue.tasks.clear();
        // Changes that never stop for 150 ms, each one due taken at once, as
        // a worker would: one a second.
        let mut taken = Vec::new();
        for (rev, at) in (6..).zip((600..2_000).step_by(100)) {
            queue.ask(job(rev), ms(at));
            queue.settled(ms(at));
            taken.extend(queued(&queue));
            queue.tasks.clear();
        }
        assert_eq!(
            taken,
            [16],
            "the one asked for at 1,600 ms, a second after the first"
        );
    }
}
