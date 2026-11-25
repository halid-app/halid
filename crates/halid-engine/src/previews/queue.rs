//! The workers: renders and analyses as they're queued, a frame's render
//! stored for the views, and the cache kept to its budget.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

use halid_state::{Fact, FileProblem, FlatState};

use super::analyse::analyse;
use super::render::render;
use super::thumbs::thumbnail;
use super::{Done, FrameKey, PreviewSize, Proxy, Shared, Task, View, Working};
use crate::cache::DISK_BUDGET;
use crate::frames::{flat, Job, RenderError};

/// How long a worker's next task waits for a view's request to be worked out.
const YIELD: Duration = Duration::from_millis(250);

pub(super) fn work(s: &Shared) {
    loop {
        // A correction's detail, density or look first.
        s.yield_to_views(YIELD);
        let task = {
            let mut queue = s.queue.lock().unwrap();
            loop {
                if s.stop.load(Ordering::SeqCst) {
                    return;
                }
                let next = queue.settled(Instant::now());
                if let Some(t) = queue.tasks.pop_front() {
                    if let Task::Render(key) = &t {
                        queue.waiting.remove(key);
                    }
                    queue.working += 1;
                    break t;
                }
                queue = match next {
                    Some(at) => {
                        let left = at.saturating_duration_since(Instant::now());
                        s.wake.wait_timeout(queue, left).unwrap().0
                    }
                    None => s.wake.wait(queue).unwrap(),
                };
            }
        };
        let _working = Working(s);
        // A panic fails its task, not the worker (NFR-REL-03). One reading
        // a frame fails only that frame (`analyse`); one after leaves the
        // roll's analysis unfinished.
        match task {
            Task::Analyse(job) => {
                if let Ok(Some(fact)) = catch_unwind(AssertUnwindSafe(|| analyse(s, &job))) {
                    (s.report)(fact);
                }
                // Done: nothing to stop, unless a newer one was asked for meanwhile.
                let key = (job.scan.clone(), job.variant.clone());
                let mut analyses = s.analyses.lock().unwrap();
                if analyses.get(&key) == Some(&job.rev) {
                    analyses.remove(&key);
                }
                // What it added to the cache may take it over its budget.
                trim(s);
            }
            Task::Render(key) => {
                let _view = s.views.enter();
                let Some(job) = s.job(&key) else { continue };
                if catch_unwind(AssertUnwindSafe(|| render_tile(s, &key, &job))).is_err() {
                    render_failed(s, &key, job.frame.rev, FileProblem::Other);
                }
            }
        }
    }
}

/// A frame's tile rendered, stored for the views and reported, and its
/// thumbnail kept.
fn render_tile(s: &Shared, key: &FrameKey, job: &Job) {
    match render(s, job, Proxy::Tile, View::Final, None) {
        Ok(r) => {
            let f = &job.frame;
            store(
                s,
                key,
                PreviewSize::Proxy(Proxy::Tile),
                f.rev,
                Arc::new(r.png),
            );
            let fact = Fact::Rendered {
                scan: key.0.clone(),
                variant: key.1.clone(),
                frame: key.2.clone(),
                rev: f.rev,
                stats: r.stats,
                capture: r.capture,
            };
            (s.report)(fact);
            // After the tile, which a view may be waiting on; a request for
            // the thumbnail waits for it.
            if !s
                .frames
                .cache
                .has_thumb(key.0.as_str(), f.frame.as_str(), &f.look)
            {
                match thumbnail(s, job) {
                    Ok(thumb) => drop(s.frames.cache.save_thumb(
                        key.0.as_str(),
                        f.frame.as_str(),
                        &f.look,
                        &thumb,
                    )),
                    Err(e) => log::warn!("couldn't make the thumbnail of {} {}: {e}", key.0, key.2),
                }
            }
        }
        // Waits for the analysis, which renders every frame when it's done.
        Err(RenderError::NotAnalysed) => {}
        Err(e) => {
            log::warn!("couldn't render {} {}: {e}", key.0, key.2);
            render_failed(s, key, job.frame.rev, e.problem());
        }
    }
}

/// A frame's tile couldn't be rendered at `rev`: a request for it needn't
/// wait, and the core is told.
fn render_failed(s: &Shared, key: &FrameKey, rev: u64, problem: FileProblem) {
    s.failed.lock().unwrap().insert(key.clone(), rev);
    s.finished.notify_all();
    (s.report)(Fact::RenderFailed {
        scan: key.0.clone(),
        variant: key.1.clone(),
        frame: key.2.clone(),
        rev,
        problem,
    });
}

pub(super) fn store(s: &Shared, key: &FrameKey, size: PreviewSize, rev: u64, png: Arc<Vec<u8>>) {
    let budget = s.done_budget.load(Ordering::Relaxed);
    s.done
        .lock()
        .unwrap()
        .store((key.clone(), size), Done { rev, png }, budget);
    s.finished.notify_all();
}

/// A flat-field file at a look, without reading it: there, or missing.
pub(super) fn flat_found(path: &Path) -> FlatState {
    if path.is_file() {
        FlatState::Found
    } else {
        FlatState::Missing
    }
}

/// A flat-field file's exposure, as the cache kept it while the file is
/// the same, else read: missing when it's gone or can't be read.
pub(super) fn flat_state(s: &Shared, path: &Path) -> FlatState {
    let read = || Some(flat(&s.frames, Some(path)).ok()??.field.stats);
    match s.frames.cache.flat_stats(path, read) {
        Some(stats) => match halid_core::flatfield::validate_exposure(&stats) {
            w if w.is_empty() => FlatState::Ok,
            warnings => FlatState::Warned { warnings },
        },
        None => FlatState::Missing,
    }
}

/// The cache to its budget on disk.
pub(super) fn trim(s: &Shared) {
    let freed = s.frames.cache.trim(DISK_BUDGET);
    if freed > 0 {
        log::info!("the preview cache freed {} MB", freed >> 20);
    }
}
