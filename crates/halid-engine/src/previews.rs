//! Previews (§9.4): proxies and renders on worker threads, served through `fc://`.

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

use halid_core::model::{FrameId, ScanFrame, ScanId, StockAxis, VariantId, VariantLook};
use halid_core::{LabConfig, LinearFrame, PreparedFrame};
use halid_state::{AnalyseFrame, Fact, FileProblem, FlatCheck, FlatState, RenderFrame, Source};

use crate::activity::{Activity, Source as ActivitySource};
use crate::cache::{Cache, Lru};
use crate::frames::{Frames, Job, RenderError};
use queue::{flat_found, flat_state, trim, work};
use render::Densities;
use renders::{Done, Renders};

/// Thumbnails' on disk (§9.4); previews go to the webview as PNGs.
pub const JPEG_QUALITY: u8 = 90;
/// Stage-5 buffers in memory: this strip's tiles and the next's, and a few details (§9.4).
const DENSITIES: usize = 16;
const DETAIL_DENSITIES: usize = 3;
/// Edit's frame, its before, and the next frame's, made ahead.
const SIZED_DENSITIES: usize = 3;
/// Embedded previews kept in memory: a roll or two's.
const EMBEDDED: usize = 80;
/// Flat-field pictures kept: the import's choices of flat, a few at most.
const FLAT_PICTURES: usize = 4;

/// A held key or a drag analyses its roll once it stops, not at every step (§9.4).
const SETTLE: Duration = Duration::from_millis(150);

/// Changes that never stop for [`SETTLE`] still get an analysis this often.
const SETTLE_AT_MOST: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum View {
    #[default]
    Final,
    /// Straightened, uncropped: crop mode (FR-GEO-02).
    Frame,
    /// The frame's corners and the base eyedropper (FR-LENS-04, FR-CONV-03).
    CaptureNegative,
    CaptureConverted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Proxy {
    /// ~1024 px: the statistics, the thumbnail, and a view until its own size has come.
    Tile,
    /// ~2560 px: Edit's, and the GPU's density.
    Detail,
}

/// Across and down, as a view shows a frame (§9.4); `WxH` in its `fc://` URL.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PixelSize {
    pub across: u32,
    pub down: u32,
}

impl PixelSize {
    pub const fn new(across: u32, down: u32) -> Self {
        Self { across, down }
    }

    pub(crate) fn map(self, f: impl Fn(u32) -> u32) -> Self {
        Self::new(f(self.across), f(self.down))
    }
}

impl From<PixelSize> for [usize; 2] {
    fn from(px: PixelSize) -> Self {
        [px.across as usize, px.down as usize]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PreviewSize {
    Proxy(Proxy),
    /// From the smallest source that has them, never more than the frame's own.
    Pixels(PixelSize),
}

pub type FrameKey = (ScanId, VariantId, FrameId);

#[derive(Debug, thiserror::Error)]
pub enum SampleError {
    /// The roll's analysis is still running (FR-IMP-04).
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
    rev: u64,
    source: Source,
    look: VariantLook,
    frames: Vec<AnalyseFrame>,
    stock_axis: Option<StockAxis>,
}

enum Task {
    Analyse(Box<AnalyseJob>),
    Render(FrameKey),
}

#[derive(Default)]
struct Queue {
    tasks: VecDeque<Task>,
    /// Frames with a render in `tasks`: a newer job only replaces its settings.
    waiting: HashSet<FrameKey>,
    /// Under way: with none queued too, the previews are idle.
    working: usize,
    /// Whether the engine's activity has been told there's work.
    told: ActivitySource,
    /// When each variant's analysis was last asked for.
    asked: HashMap<(ScanId, VariantId), Instant>,
    /// Out of `tasks` until their variant settles, so no view waits for them.
    settling: HashMap<(ScanId, VariantId), Settling>,
}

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

    /// Replaces its variant's waiting one: to the front, or settling if asked again soon (§9.4).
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

    /// Moves the settled ones to the front of `tasks`; returns when the next one will be.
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

/// `None` made for a file without one.
struct Embedded {
    made: Lru<(ScanId, FrameId), Option<Arc<Vec<u8>>>>,
    making: HashSet<(ScanId, FrameId)>,
}

/// What the folder step shows (FR-IMP-01): its files' embedded thumbnails, by name.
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
    /// Last revision whose tile failed, by frame: a request for it needn't wait (NFR-REL-03).
    failed: Mutex<HashMap<FrameKey, u64>>,
    finished: Condvar,
    tile_densities: Mutex<Lru<(String, String), Arc<PreparedFrame>>>,
    detail_densities: Mutex<Lru<(String, String), Arc<PreparedFrame>>>,
    sized_densities: Densities,
    /// By proxy and corners: analysing again doesn't read the detail proxy again.
    bases: Mutex<HashMap<PlacedKey, Option<[f32; 3]>>>,
    /// Where each frame's RAW file is, for its embedded preview.
    files: Mutex<HashMap<(ScanId, FrameId), PathBuf>>,
    /// The latest asked for, by variant: one under way that a newer supersedes stops.
    analyses: Mutex<HashMap<(ScanId, VariantId), u64>>,
    embedded: Mutex<Embedded>,
    embedded_made: Condvar,
    listed: Mutex<Option<ListedFolder>>,
    /// The import's setup step shows them (FR-IMP-06).
    flat_pictures: Mutex<Lru<PathBuf, Vec<u8>>>,
    /// The active frame for zoomed views and fit's sharp density, with its halvings: one at a time.
    decoded: Mutex<Option<(String, Arc<Vec<LinearFrame>>)>>,
    /// Full-resolution regions wait until there are none, so they never slow a correction.
    views: InFlight,
    /// A view's detail, before, density or look being made: the workers' next tasks yield to it.
    computing: InFlight,
    /// One at a time, on their own threads: on the pool they'd hold up a correction's work.
    region_turn: Mutex<()>,
    region_pool: rayon::ThreadPool,
    /// Signalled when the last task under way ends with none queued.
    rested: Condvar,
    /// Whether the engine has work under way, the exports' too.
    activity: Arc<Activity>,
    report: Report,
    stop: AtomicBool,
}

pub struct Previews {
    shared: Arc<Shared>,
    workers: Mutex<Vec<JoinHandle<()>>>,
}

/// Counted: the last to end signals `none`.
#[derive(Default)]
struct InFlight {
    count: Mutex<usize>,
    none: Condvar,
}

/// Counted while it lasts.
struct Entered<'a>(&'a InFlight);

impl InFlight {
    fn enter(&self) -> Entered<'_> {
        *self.count.lock().unwrap() += 1;
        Entered(self)
    }

    fn wait_none(&self, until: Instant, stop: &AtomicBool) {
        let mut count = self.count.lock().unwrap();
        while *count > 0 && !stop.load(Ordering::SeqCst) {
            let Some(left) = until.checked_duration_since(Instant::now()) else {
                return;
            };
            count = self.none.wait_timeout(count, left).unwrap().0;
        }
    }

    /// `also` is asked with the count locked and doesn't signal `none`: it's polled every `poll`.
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

/// Under way while it lasts.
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

    /// A newer analysis of its variant was asked for (it does it all), or the previews stop.
    fn superseded(&self, job: &AnalyseJob) -> bool {
        self.stop.load(Ordering::SeqCst)
            || self
                .analyses
                .lock()
                .unwrap()
                .get(&(job.scan.clone(), job.variant.clone()))
                .is_some_and(|&latest| latest > job.rev)
    }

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
    /// `report` is called from the worker threads.
    pub fn start(
        cache_dir: PathBuf,
        workers: usize,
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

    /// Its RAW files are `files` in `folder`, or, when they aren't known, those it holds now.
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

    /// `renders::BUDGET` unless a test sets it smaller.
    pub fn set_render_budget(&self, bytes: usize) {
        self.shared.done_budget.store(bytes, Ordering::Relaxed);
    }

    pub(crate) fn activity(&self) -> Arc<Activity> {
        self.shared.activity.clone()
    }

    /// The cache previews share with exports (§9.5).
    pub(crate) fn frames(&self) -> Arc<Frames> {
        self.shared.frames.clone()
    }

    /// An export lets the views go first (FR-EXP-05).
    pub(crate) fn wait_for_views(&self, at_most: Duration) {
        self.shared
            .views
            .wait_none(Instant::now() + at_most, &self.shared.stop);
    }

    /// Whether no analysis or render is queued or under way.
    pub fn idle(&self) -> bool {
        self.shared.queue.lock().unwrap().idle()
    }

    /// False if it never was; what a task found is reported before it ends.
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

    /// An `Effect::FrameFiles`: for their embedded previews.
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

    /// An `Effect::Analyse`, ahead of the renders; one asked again soon waits to settle (§9.4).
    #[allow(clippy::too_many_arguments)] // `Effect::Analyse`'s seven fields
    pub fn analyse(
        &self,
        scan: ScanId,
        variant: VariantId,
        rev: u64,
        source: Source,
        look: VariantLook,
        frames: Vec<AnalyseFrame>,
        stock_axis: Option<StockAxis>,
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
                stock_axis,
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

    /// FR-LENS-03, off this thread: whether each is there first, side by side, then its exposure.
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

    /// `work` on a thread of its own, counted as a task so [`Previews::wait_idle`] waits for it.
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
            stock_axis: None,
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

    /// A held key or a drag re-analysed and re-rendered the roll at every step (#202).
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
        // Changes that never stop for 150 ms, each taken once due: one a second.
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
