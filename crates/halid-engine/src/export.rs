//! Exports (§9.5): the runner that carries out the core's export jobs, for
//! the app and for `halid convert`.
//!
//! The core decides what a job includes and what each file is called; the
//! runner writes. One job runs at a time (the core hands the next when one
//! finishes). Its frames are written by a few workers at once, each frame
//! admitted by a memory budget from its sensor size, on threads of their
//! own, so a long export doesn't take the cores the screen needs
//! (FR-EXP-05, NFR-MEM-01).
//!
//! Each frame:
//! 1. its settings, from the same code and cached statistics as its
//!    previews ([`frames::conversion`]): the file is what Edit showed;
//! 2. decoded with the full demosaic (or as superpixels, when a long edge
//!    needs no more), and flat-fielded;
//! 3. stages 3–5, at the long edge's scale;
//! 4. stages 6–10 strip by strip into the encoder, greyscale for B&W, with
//!    the scanning camera's EXIF and the roll's details as XMP, unless the
//!    settings leave them out (FR-EXP-07);
//! 5. a temporary file in the destination, renamed as the existing-file
//!    setting says ([`halid_io::write_new`]).
//!
//! Cancel is checked between frames, between stages and between strips; a
//! cancelled frame leaves no file.

use std::collections::VecDeque;
use std::io;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use halid_core::color::Mat3;
use halid_core::geometry::{Extent, Stage3};
use halid_core::model::{ExportFormat, IfExists, ScanExif};
use halid_core::render::{render_rows_u16, render_u8};
use halid_core::{ConversionSettings, PreparedFrame};
use halid_io::{Embedded, Layout, Placed};
use halid_state::jobs::{ExportFailure, ExportFrame, ExportJob, FrameOutcome, JobId};
use halid_state::{Fact, FileProblem};

use crate::activity::{Activity, Source as ActivitySource};
use crate::analysis::{self, Flat, FrameMeta};
use crate::budget::Budget;
use crate::frames::{self, Frames, Job, RenderError};
use crate::previews::Previews;
use crate::Tuning;

/// The memory a frame takes while it's written, per sensor pixel: the RAW,
/// the demosaiced f32 RGB, the resampled frame and its density, and the
/// encoded file (§9.5). Measured on the engine: a 24 MP frame adds about
/// 1.05 GB to the app's footprint (docs/performance.md).
pub const BYTES_PER_PIXEL: usize = 44;

/// What exports may have in memory at once: with the previews' caches, the
/// app stays under NFR-MEM-01's 3 GB. A frame larger than this is written
/// alone.
pub const BUDGET_BYTES: usize = 1536 << 20;

/// How the runner is sized for a machine (§9.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sizing {
    /// Frames written at once, at most.
    pub workers: usize,
    /// The threads they share.
    pub threads: usize,
    /// What they may have in memory at once, in bytes.
    pub budget: usize,
}

impl Sizing {
    /// For `cores` cores: a frame per four cores at once, on all but two
    /// of the cores (the screen keeps the rest), within [`BUDGET_BYTES`].
    pub fn for_cores(cores: usize) -> Self {
        Self {
            workers: (cores / 4).max(1),
            threads: cores.saturating_sub(2).max(1),
            budget: BUDGET_BYTES,
        }
    }

    /// For the cores rayon uses: this machine's, or another's that
    /// `RAYON_NUM_THREADS` stands in for (`=8` for an M1).
    pub fn here() -> Self {
        Self::for_cores(rayon::current_num_threads())
    }
}

/// Stages 1–5 of a frame for export: decoded at full resolution with the
/// full demosaic, or as superpixels when the long edge needs no more, then
/// flat-fielded, then stages 3–5 at the long edge's scale (never enlarged).
pub fn prepare(
    raw: &Path,
    flat: Option<&Flat>,
    settings: &ConversionSettings,
    meta: &FrameMeta,
    long_edge: Option<u32>,
) -> Result<PreparedFrame, analysis::AnalysisError> {
    let stage3 = Stage3::cropped(&settings.geometry, settings.optics);
    let scale = match long_edge {
        None => 1.0,
        Some(edge) => {
            let full = settings
                .geometry
                .resolve([meta.width as f64, meta.height as f64], settings.optics)
                .inverse_map(1.0, Extent::Crop);
            (edge as f32 / full.out_w.max(full.out_h).max(1) as f32).min(1.0)
        }
    };
    let frame = analysis::decode_at(raw, flat, scale)?;
    let params = frames::prepare_params(stage3, settings, meta);
    Ok(if scale >= 1.0 && frame.scale >= 1.0 {
        frame.into_prepared(&params)
    } else {
        frame.prepare_at(&params, scale)
    })
}

/// Stages 1–5 of a draft ([`crate::Tuning::draft`]): from the superpixel
/// decode, at its own size.
fn draft(
    raw: &Path,
    flat: Option<&Flat>,
    settings: &ConversionSettings,
    meta: &FrameMeta,
) -> Result<PreparedFrame, analysis::AnalysisError> {
    let params = frames::prepare_params(
        Stage3::cropped(&settings.geometry, settings.optics),
        settings,
        meta,
    );
    Ok(analysis::decode(raw, flat)?.0.into_prepared(&params))
}

fn cancelled() -> io::Error {
    io::Error::new(io::ErrorKind::Interrupted, "cancelled")
}

/// What a frame's file says about it besides its pixels (FR-EXP-07).
struct About {
    /// The scanning camera's, from the frame's RAW file; none when it can't
    /// be read, which leaves the rest.
    exif: Option<ScanExif>,
    /// The roll's details, as XMP.
    xmp: String,
}

/// What a frame's file says about it, unless the job leaves metadata out.
fn about(job: &ExportJob, frame: &ExportFrame, raw: &Path) -> Option<About> {
    let roll = job.roll.as_ref()?;
    let exif = halid_raw::scan_exif(raw)
        .inspect_err(|e| {
            log::warn!(
                "couldn't read {}'s EXIF to export it: {e}",
                frame.render.file
            )
        })
        .ok();
    Some(About {
        exif,
        xmp: halid_io::metadata::xmp(roll, frame.render.index),
    })
}

/// Write a job's prepared frame to its file (FR-EXP-01, -02, -07): stages
/// 6–10 strip by strip into the TIFF encoder, or into the JPEG's samples,
/// dithered by the frame's number; greyscale for a B&W frame, with its ICC
/// profile and what `about` says; placed as the job's existing-file setting
/// says. `cancel` stops it between strips.
fn write_frame(
    prepared: &PreparedFrame,
    settings: &ConversionSettings,
    cam_to_2020: &Mat3,
    job: &ExportJob,
    frame: &ExportFrame,
    about: Option<&About>,
    cancel: &AtomicBool,
) -> io::Result<Placed> {
    let (output, seed, path, if_exists) = (
        &job.output,
        frame.render.index,
        &job.destination.join(&frame.name),
        job.if_exists,
    );
    let check = || {
        if cancel.load(Ordering::Relaxed) {
            Err(cancelled())
        } else {
            Ok(())
        }
    };
    let lut = settings.lut();
    let xf = settings.output_transform(cam_to_2020, output.space);
    let (w, h) = prepared.density.dims();
    let layout = Layout {
        width: w as u32,
        height: h as u32,
        channels: prepared.density.layout(),
    };
    let icc = halid_io::icc::icc_bytes(output.space, layout.channels).map_err(io::Error::other)?;
    let embedded = Embedded {
        icc: Some(&icc),
        exif: about.and_then(|a| a.exif.as_ref()),
        xmp: about.map(|a| a.xmp.as_str()),
    };
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    match output.format {
        ExportFormat::Tiff16 => halid_io::write_new(path, if_exists, |out| {
            halid_io::image_io::encode_tiff16_with(
                out,
                layout,
                &embedded,
                output.compression,
                |row0, strip| {
                    check()?;
                    render_rows_u16(&prepared.density, &lut, &xf, row0, strip);
                    Ok(())
                },
            )
        }),
        ExportFormat::Jpeg => {
            check()?;
            let samples = render_u8(&prepared.density, &lut, &xf, seed);
            check()?;
            let jpeg = halid_io::encode_jpeg(layout, &samples, output.quality, &embedded)?;
            halid_io::write_new(path, if_exists, |out| io::Write::write_all(out, &jpeg))
        }
    }
}

/// A placed file, as the core counts it.
fn outcome(placed: Placed) -> FrameOutcome {
    match placed {
        Placed::Written(path) => FrameOutcome::Written {
            path,
            renamed: false,
        },
        Placed::KeptBoth(path) => FrameOutcome::Written {
            path,
            renamed: true,
        },
        Placed::Replaced(path) => FrameOutcome::Replaced { path },
        Placed::Skipped(path) => FrameOutcome::Skipped { path },
    }
}

/// Why a frame stopped before its file was placed.
enum Stop {
    Cancelled,
    Failed(ExportFailure),
}

/// A file a frame is made from that couldn't be read, logged with what went
/// wrong. The cache, or a roll not analysed (which the core doesn't
/// export), is the app's own failing.
fn not_read(file: &str, e: &RenderError) -> Stop {
    log::warn!("couldn't read {file} to export it: {e}");
    Stop::Failed(match e {
        RenderError::Cache(_) | RenderError::NotAnalysed => ExportFailure::Internal,
        RenderError::Analysis(_) | RenderError::Io(_) => ExportFailure::Unreadable {
            file: file.to_owned(),
            problem: e.problem(),
        },
    })
}

/// A file that couldn't be written, logged with what the system said.
fn not_written(path: &Path, e: &io::Error) -> Stop {
    log::warn!("couldn't write {}: {e}", path.display());
    let problem = match e.kind() {
        io::ErrorKind::PermissionDenied => FileProblem::ReadOnly,
        _ => FileProblem::of(e),
    };
    Stop::Failed(ExportFailure::NotWritten { problem })
}

/// A path's last part, as the UI names a file.
fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// Panic writing the next frame: how the tests check a panic is caught.
#[cfg(test)]
static PANIC_NEXT: AtomicBool = AtomicBool::new(false);

struct Running {
    job: ExportJob,
    cancel: AtomicBool,
}

/// A job on the runner's list, which it stays on until its last frame has
/// ended: a cancel reaches the frames being written, and the runner is
/// busy until they're done.
struct Listed {
    running: Arc<Running>,
    /// The next frame to start.
    next: usize,
    /// Frames a worker has taken and not finished.
    in_hand: usize,
}

impl Listed {
    /// Whether a worker may start its next frame: it has one, and it isn't cancelled.
    fn startable(&self) -> bool {
        self.next < self.running.job.frames.len() && !self.running.cancel.load(Ordering::SeqCst)
    }
}

#[derive(Default)]
struct State {
    /// The jobs not done, in the order they came.
    jobs: VecDeque<Listed>,
    /// Whether the engine's activity has been told there's work.
    told: ActivitySource,
}

impl State {
    /// Drop the jobs that are done, with nothing to start and nothing in
    /// hand, and tell the engine's activity whether there's work now.
    fn settle(&mut self, activity: &Activity) {
        self.jobs.retain(|l| l.in_hand > 0 || l.startable());
        self.told.set(!self.jobs.is_empty(), activity);
    }
}

/// A frame a worker has taken, until it's done with it.
struct InHand<'a> {
    s: &'a Shared,
    running: Arc<Running>,
}

impl Drop for InHand<'_> {
    fn drop(&mut self) {
        let mut state = self.s.state.lock().unwrap();
        if let Some(listed) = state
            .jobs
            .iter_mut()
            .find(|l| Arc::ptr_eq(&l.running, &self.running))
        {
            listed.in_hand -= 1;
        }
        state.settle(&self.s.activity);
    }
}

type Report = Box<dyn Fn(Fact) + Send + Sync>;

struct Shared {
    frames: Arc<Frames>,
    previews: Arc<Previews>,
    activity: Arc<Activity>,
    state: Mutex<State>,
    wake: Condvar,
    pool: rayon::ThreadPool,
    /// What the frames being written hold (NFR-MEM-01).
    budget: Budget,
    tuning: Tuning,
    report: Report,
    stop: AtomicBool,
}

/// The export runner (§9.5).
pub struct Exports {
    shared: Arc<Shared>,
    workers: Mutex<Vec<JoinHandle<()>>>,
}

impl Exports {
    /// Start the runner on the previews' cache, sized as `sizing` says,
    /// yielding to the previews a view is waiting on, and writing as
    /// `tuning` says. Facts go to `report`, from the workers.
    pub fn start(
        previews: Arc<Previews>,
        sizing: Sizing,
        tuning: Tuning,
        report: impl Fn(Fact) + Send + Sync + 'static,
    ) -> Self {
        let shared = Arc::new(Shared {
            frames: previews.frames(),
            activity: previews.activity(),
            previews,
            state: Mutex::default(),
            wake: Condvar::new(),
            pool: rayon::ThreadPoolBuilder::new()
                .num_threads(sizing.threads.max(1))
                .thread_name(|i| format!("fc-export-{i}"))
                .build()
                .expect("can build the export threads"),
            budget: Budget::new(sizing.budget),
            tuning,
            report: Box::new(report),
            stop: AtomicBool::new(false),
        });
        let workers = (0..sizing.workers.max(1))
            .map(|i| {
                let shared = shared.clone();
                std::thread::Builder::new()
                    .name(format!("fc-exports-{i}"))
                    .spawn(move || work(&shared))
                    .expect("can spawn an export worker")
            })
            .collect();
        Self {
            shared,
            workers: Mutex::new(workers),
        }
    }

    /// Write a job's frames (an `Effect::Export`).
    pub fn run(&self, job: ExportJob) {
        let running = Arc::new(Running {
            job,
            cancel: AtomicBool::new(false),
        });
        let mut state = self.shared.state.lock().unwrap();
        state.jobs.push_back(Listed {
            running,
            next: 0,
            in_hand: 0,
        });
        state.settle(&self.shared.activity);
        drop(state);
        self.shared.wake.notify_all();
    }

    /// Stop a job (an `Effect::CancelExport`): the frames being written end
    /// cancelled, unless they finish first; no others start.
    pub fn cancel(&self, job: JobId) {
        let mut state = self.shared.state.lock().unwrap();
        for listed in state.jobs.iter().filter(|l| l.running.job.job == job) {
            listed.running.cancel.store(true, Ordering::SeqCst);
        }
        state.settle(&self.shared.activity);
        drop(state);
        // A frame waiting for the budget gives up.
        self.shared.budget.wake();
    }

    /// Whether a job is being written: until its last frame has ended.
    pub fn busy(&self) -> bool {
        !self.shared.state.lock().unwrap().jobs.is_empty()
    }

    /// Stop every job and the workers; frames being written leave no file.
    pub fn stop(&self) {
        self.shared.stop.store(true, Ordering::SeqCst);
        let mut state = self.shared.state.lock().unwrap();
        for listed in &state.jobs {
            listed.running.cancel.store(true, Ordering::SeqCst);
        }
        state.settle(&self.shared.activity);
        drop(state);
        self.shared.wake.notify_all();
        self.shared.budget.wake();
        for w in self.workers.lock().unwrap().drain(..) {
            let _ = w.join();
        }
    }
}

impl Drop for Exports {
    fn drop(&mut self) {
        self.stop();
    }
}

/// A worker: the next frame of the running job, admitted by the budget.
fn work(s: &Shared) {
    loop {
        let Some((running, i)) = next_frame(s) else {
            return;
        };
        // Until its end is reported: the job stays on the list until then.
        let _in_hand = InHand {
            s,
            running: running.clone(),
        };
        let frame = &running.job.frames[i];
        let job = running.job.job;
        let id = frame.render.frame.clone();
        // Its proxies tell its size: what it takes in memory.
        let src = Job::new(
            &running.job.source,
            running.job.look.clone(),
            running.job.lab,
            frame.render.clone(),
        );
        let proxies = frames::proxies(&s.frames, &src.raw, src.flat.as_deref());
        let bytes = proxies.as_ref().map_or(0, |p| {
            p.meta.frame.width * p.meta.frame.height * BYTES_PER_PIXEL
        });
        // Once it fits the budget, or nothing else is being written; not
        // once the job is cancelled meanwhile.
        let Some(held) = s.budget.take_unless(bytes, || {
            running.cancel.load(Ordering::SeqCst) || s.stop.load(Ordering::SeqCst)
        }) else {
            continue;
        };
        (s.report)(Fact::ExportFrameStarted {
            job,
            frame: id.clone(),
        });
        // A panic writing it fails the frame, and the job goes on (NFR-REL-03).
        let written = catch_unwind(AssertUnwindSafe(|| {
            let p = proxies.map_err(|e| not_read(&frame.render.file, &e))?;
            // Here, not on the pool's threads: it may wait for another load.
            let flat = frames::flat(&s.frames, src.flat.as_deref()).map_err(|e| {
                not_read(
                    &src.flat.as_deref().map(file_name).unwrap_or_default(),
                    &e.into(),
                )
            })?;
            s.pool.install(|| {
                export_frame(
                    s,
                    &running,
                    frame,
                    &src,
                    flat.as_deref(),
                    &p.key,
                    &p.meta.frame,
                )
            })
        }));
        drop(held);
        let outcome = match written {
            Ok(Ok(placed)) => outcome(placed),
            Ok(Err(_)) if running.cancel.load(Ordering::SeqCst) => FrameOutcome::Cancelled,
            Ok(Err(Stop::Cancelled)) => FrameOutcome::Cancelled,
            Ok(Err(Stop::Failed(reason))) => FrameOutcome::Failed { reason },
            Err(_) => {
                log::error!("exporting {} panicked", frame.render.file);
                FrameOutcome::Failed {
                    reason: ExportFailure::Internal,
                }
            }
        };
        (s.report)(Fact::ExportFrameEnded {
            job,
            frame: id,
            outcome,
        });
    }
}

/// The first job's next frame to start, waiting for one; none once stopped.
/// A job whose frames have all started stays on the list, being written,
/// and the next job's frames start meanwhile.
fn next_frame(s: &Shared) -> Option<(Arc<Running>, usize)> {
    let mut state = s.state.lock().unwrap();
    loop {
        if s.stop.load(Ordering::SeqCst) {
            return None;
        }
        if let Some(listed) = state.jobs.iter_mut().find(|l| l.startable()) {
            let i = listed.next;
            listed.next += 1;
            listed.in_hand += 1;
            return Some((listed.running.clone(), i));
        }
        state = s.wake.wait(state).unwrap();
    }
}

/// A frame from its settings to its file: stages 1–10, yielding between
/// stages to renders a view is waiting on.
fn export_frame(
    s: &Shared,
    running: &Running,
    frame: &ExportFrame,
    src: &Job,
    flat: Option<&Flat>,
    key: &str,
    meta: &FrameMeta,
) -> Result<Placed, Stop> {
    #[cfg(test)]
    if PANIC_NEXT.swap(false, Ordering::SeqCst) {
        panic!("a panic writing a frame, for a test");
    }
    let job = &running.job;
    let check = || {
        if running.cancel.load(Ordering::SeqCst) {
            Err(Stop::Cancelled)
        } else {
            Ok(())
        }
    };
    let path = job.destination.join(&frame.name);
    // Skipped, a file there costs no decode.
    if job.if_exists == IfExists::Skip && path.exists() {
        return Ok(Placed::Skipped(path));
    }
    let file = &frame.render.file;
    if !src.raw.exists() {
        return Err(Stop::Failed(ExportFailure::RawGone { file: file.clone() }));
    }
    let (mut settings, _) =
        frames::conversion(&s.frames, src, key, meta).map_err(|e| not_read(file, &e))?;
    if let Some(print) = s.tuning.print {
        settings.print = print;
    }
    yield_to_views(s);
    check()?;
    let prepared = if s.tuning.draft {
        draft(&src.raw, flat, &settings, meta)
    } else {
        prepare(&src.raw, flat, &settings, meta, job.output.long_edge)
    };
    let prepared = prepared.map_err(|e| not_read(file, &e.into()))?;
    let about = about(job, frame, &src.raw);
    yield_to_views(s);
    check()?;
    write_frame(
        &prepared,
        &settings,
        &meta.cam_to_2020,
        job,
        frame,
        about.as_ref(),
        &running.cancel,
    )
    .map_err(|e| not_written(&path, &e))
}

/// Let renders a view is waiting on go first (FR-EXP-05), for a moment.
fn yield_to_views(s: &Shared) {
    s.previews.wait_for_views(Duration::from_millis(250));
}

#[cfg(test)]
mod tests {
    use super::*;
    use halid_core::model::{BaseSettings, ExportSettings, FrameId, VariantLook};
    use halid_io::dng::{Cfa, Synthetic};
    use halid_state::{RenderFrame, Source};

    /// A small grey negative, as a DNG.
    fn raw(path: &Path) {
        let (w, h) = (48, 32);
        let grey = halid_core::RgbImage::from_vec(w, h, vec![[0.2198; 3]; w * h]);
        halid_io::dng::write_linear(
            path,
            &grey,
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

    /// A job writing two small grey negatives from `dir`/roll to `dir`/out.
    fn two_frames(dir: &Path, job: JobId) -> ExportJob {
        let folder = dir.join("roll");
        std::fs::create_dir_all(&folder).unwrap();
        raw(&folder.join("A.dng"));
        raw(&folder.join("B.dng"));
        let frame = |i: u32, file: &str| ExportFrame {
            render: RenderFrame {
                frame: FrameId::for_index(i),
                index: i,
                file: file.into(),
                rev: 1,
                edit: Default::default(),
                look: String::new(),
            },
            name: format!("{i}.tif"),
        };
        ExportJob {
            job,
            source: Source {
                folder,
                flat: None,
                optics: Default::default(),
            },
            look: VariantLook {
                base: BaseSettings {
                    rgb: Some([0.8, 0.45, 0.25]),
                    ..Default::default()
                },
                ..Default::default()
            },
            lab: Default::default(),
            destination: dir.join("out"),
            output: ExportSettings::default().output(),
            if_exists: IfExists::Replace,
            roll: None,
            frames: vec![frame(1, "A.dng"), frame(2, "B.dng")],
        }
    }

    /// A runner on `dir`/cache, and the facts it reports.
    fn runner(dir: &Path, sizing: Sizing) -> (Exports, std::sync::mpsc::Receiver<Fact>) {
        let previews = Arc::new(Previews::start(dir.join("cache"), 1, |_| {}));
        let (tx, rx) = std::sync::mpsc::channel();
        let exports = Exports::start(previews, sizing, Tuning::default(), move |f| {
            let _ = tx.send(f);
        });
        (exports, rx)
    }

    #[test]
    fn a_panic_writing_a_frame_fails_it_and_the_job_goes_on() {
        let dir = tempfile::tempdir().unwrap();
        let (exports, rx) = runner(
            dir.path(),
            Sizing {
                workers: 1,
                threads: 1,
                budget: BUDGET_BYTES,
            },
        );
        PANIC_NEXT.store(true, Ordering::SeqCst);
        exports.run(two_frames(dir.path(), 1));
        let mut ended = Vec::new();
        while ended.len() < 2 {
            if let Fact::ExportFrameEnded { outcome, .. } =
                rx.recv_timeout(Duration::from_secs(60)).unwrap()
            {
                ended.push(outcome);
            }
        }
        assert_eq!(
            ended[0],
            FrameOutcome::Failed {
                reason: ExportFailure::Internal
            }
        );
        assert_eq!(exports.shared.budget.held(), 0, "its memory is released");
    }

    #[test]
    fn a_cancel_reaches_a_jobs_last_frames_and_it_stays_busy_until_they_end() {
        let dir = tempfile::tempdir().unwrap();
        // A worker more than the frames, free to look for more (#251).
        let (exports, rx) = runner(
            dir.path(),
            Sizing {
                workers: 3,
                threads: 1,
                budget: 1,
            },
        );
        // Both frames wait for the memory this holds.
        let held = exports.shared.budget.take(1);
        exports.run(two_frames(dir.path(), 7));
        let until = std::time::Instant::now() + Duration::from_secs(30);
        let waiting = |exports: &Exports| {
            exports
                .shared
                .state
                .lock()
                .unwrap()
                .jobs
                .front()
                .is_some_and(|l| l.next == 2 && l.in_hand == 2)
        };
        while !waiting(&exports) {
            assert!(std::time::Instant::now() < until, "both frames taken");
            std::thread::sleep(Duration::from_millis(5));
        }
        // Every frame started, and the third worker has looked for more:
        // the job is still on the list, busy, and a cancel reaches it.
        std::thread::sleep(Duration::from_millis(50));
        assert!(waiting(&exports) && exports.busy());
        exports.cancel(7);
        while exports.busy() {
            assert!(std::time::Instant::now() < until, "both frames gave up");
            std::thread::sleep(Duration::from_millis(5));
        }
        drop(held);
        std::thread::sleep(Duration::from_millis(100));
        assert!(
            rx.try_iter()
                .all(|f| !matches!(f, Fact::ExportFrameStarted { .. })),
            "neither frame started"
        );
        assert!(!dir.path().join("out").exists(), "nothing written");
    }

    #[test]
    fn the_runner_is_sized_by_the_cores() {
        // An M5 Pro, an M1, and a small machine: a frame per four cores, two cores left over.
        assert_eq!(
            Sizing::for_cores(15),
            Sizing {
                workers: 3,
                threads: 13,
                budget: BUDGET_BYTES
            }
        );
        assert_eq!(
            Sizing::for_cores(8),
            Sizing {
                workers: 2,
                threads: 6,
                budget: BUDGET_BYTES
            }
        );
        assert_eq!(
            Sizing::for_cores(2),
            Sizing {
                workers: 1,
                threads: 1,
                budget: BUDGET_BYTES
            }
        );
    }
}
