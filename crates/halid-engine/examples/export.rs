//! M3's export targets (§11, #116), measured on the engine: a roll of
//! copies of one RAW file, or of a folder's RAW files, exported whole at
//! full resolution as the app does (16-bit TIFF, Deflate, Adobe RGB).
//!
//! ```text
//! cargo run --release -p halid-engine --example export -- <RAW file | folder> [frames] [options]
//!
//!   --keys            correction keypresses on frame 7 while it exports
//!   --jpeg            JPEG instead of TIFF
//!   --workers N       frames written at once      (default: a frame per four cores)
//!   --threads N       threads they share          (default: all but two cores)
//!   --budget-mb N     memory they may take        (default: 1536)
//!   --import          stop after the import: the run's peak memory is its (#133)
//!   --dir PATH        keep the roll and the preview cache there: a second run's
//!                     import reads its proxies from the cache, so its peak is the export's
//! ```
//!
//! It times NFR-PERF-05 (under 2 s per 24 MP frame): each frame from the
//! moment its worker starts it to its file, and the whole export's
//! throughput. With `--keys` it times NFR-PERF-01 and -02 while the
//! export runs: a keypress to the new tile's JPEG, and to the detail's.
//! `RAYON_NUM_THREADS=8` stands in for an M1's eight cores, for exports
//! as for previews. Peak memory (NFR-MEM-01): run the built example under
//! `/usr/bin/time -l` (macOS) or `/usr/bin/time -v` (Linux).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use halid_core::model::{FrameId, RollMeta, VariantId};
use halid_core::LabControl;
use halid_engine::export::Sizing;
use halid_engine::{Dirs, Engine, Size, View};
use halid_state::controls::{Control, ControlValue, Op};
use halid_state::export::ExportOffer;
use halid_state::jobs::{JobId, JobState, JobView};
use halid_state::*;

struct Options {
    source: PathBuf,
    frames: u32,
    keys: bool,
    jpeg: bool,
    import_only: bool,
    dir: Option<PathBuf>,
    sizing: Sizing,
}

fn options() -> Options {
    let mut args = std::env::args().skip(1);
    let mut source = None;
    let mut frames = 36;
    let (mut keys, mut jpeg, mut import_only) = (false, false, false);
    let mut dir = None;
    let mut sizing = Sizing::here();
    let number = |v: Option<String>| -> usize { v.expect("a number").parse().expect("a number") };
    while let Some(a) = args.next() {
        match a.as_str() {
            "--keys" => keys = true,
            "--jpeg" => jpeg = true,
            "--import" => import_only = true,
            "--dir" => dir = Some(PathBuf::from(args.next().expect("a folder"))),
            "--workers" => sizing.workers = number(args.next()),
            "--threads" => sizing.threads = number(args.next()),
            "--budget-mb" => sizing.budget = number(args.next()) << 20,
            _ if source.is_none() => source = Some(PathBuf::from(a)),
            _ => frames = a.parse().expect("a number of frames"),
        }
    }
    Options {
        source: source.expect("usage: export <RAW file | folder> [frames] [--keys] [--jpeg] [--workers N] [--threads N] [--budget-mb N] [--import] [--dir PATH]"),
        frames,
        keys,
        jpeg,
        import_only,
        dir,
        sizing,
    }
}

fn main() {
    let launched = Instant::now();
    let o = options();
    let tmp = tempfile::tempdir().unwrap();
    let kept = o.dir.clone().unwrap_or_else(|| tmp.path().to_owned());
    let (folder, n) = roll(&o.source, &kept.join("roll"), o.frames);

    let events: Arc<Mutex<Seen>> = Arc::default();
    let sink = events.clone();
    // The library is the run's own; the preview cache is kept with the roll.
    let dirs = Dirs { cache: kept.join("cache"), ..Dirs::under(&tmp.path().join("app")) };
    let engine = Engine::start_with(dirs, halid_engine::Options { exports: o.sizing, ..Default::default() }, move |b| {
        let now = Instant::now();
        sink.lock().unwrap().extend(b.events.into_iter().map(|e| (now, e)));
    })
    .unwrap();
    let send = |c: Command| match engine.dispatch(c).unwrap().outcome {
        Outcome::Ok(r) => r,
        Outcome::Error(e) => panic!("{e:?}"),
    };
    let shell = |c: ShellCommand| match engine.dispatch(c).unwrap().outcome {
        Outcome::Ok(r) => r,
        Outcome::Error(e) => panic!("{e:?}"),
    };
    let wait = |what: &str, done: &dyn Fn(&Seen) -> bool| {
        let until = Instant::now() + Duration::from_secs(600);
        while !done(&events.lock().unwrap()) {
            assert!(Instant::now() < until, "timed out waiting for {what}");
            std::thread::sleep(Duration::from_millis(1));
        }
    };

    let first = std::fs::read_dir(&folder).unwrap().next().unwrap().unwrap().path();
    println!(
        "{n} frames like {} ({} MB) · {} cores: {} at once on {} threads, budget {} MB",
        first.file_name().unwrap().to_string_lossy(),
        std::fs::metadata(&first).unwrap().len() / 1_000_000,
        rayon::current_num_threads(),
        o.sizing.workers,
        o.sizing.threads,
        o.sizing.budget >> 20
    );

    // The roll, imported and analysed, its tiles rendered, as before an export.
    let t = Instant::now();
    let target = ImportTarget::NewRoll { meta: RollMeta::new("".into(), "") };
    let Reply::Imported { scan, .. } = shell(ShellCommand::ImportScan { start_over: false, path: folder.clone(), target, setup: None, recipe: None, scan_date: None }) else { panic!() };
    let frames: Vec<FrameId> = (1..=n).map(FrameId::for_index).collect();
    send(Command::OpenScan { scan: scan.clone(), variant: VariantId::first() });
    wait("every tile", &|ev| rendered(ev, &frames) == frames.len());
    println!("import, analysis and tiles  {:>8.2} s  (done at {:.2} s)", t.elapsed().as_secs_f64(), launched.elapsed().as_secs_f64());
    if o.import_only {
        return;
    }
    if o.jpeg {
        send(Command::SetPreference { control: Control::ExportFormat, op: Op::Set { value: ControlValue::Text("jpeg".into()) } });
    }

    // A moment for the import's memory to go back, so the export's own shows.
    std::thread::sleep(Duration::from_secs(1));

    // The export: every frame.
    events.lock().unwrap().clear();
    let t = Instant::now();
    let Reply::ExportStarted { job } = send(Command::Export { scan: scan.clone(), variant: VariantId::first(), offer: ExportOffer::All }) else { panic!() };

    // Keypresses while it runs (FR-EXP-05), on frame 7 as M1 measured.
    let (mut tile, mut detail) = (Vec::new(), Vec::new());
    if o.keys {
        let previews = engine.previews();
        let frame = FrameId::for_index(7.min(n));
        let key = (scan.clone(), VariantId::first(), frame.clone());
        let mut i = 0;
        while !finished(&events.lock().unwrap(), job) {
            let direction = if i % 2 == 0 { Direction::Increase } else { Direction::Decrease };
            i += 1;
            let t = Instant::now();
            send(Command::ApplyAction { frame: frame.clone(), action: Action::Step { control: LabControl::D, direction, coarse: false, run: false } });
            let rev = events
                .lock()
                .unwrap()
                .iter()
                .rev()
                .find_map(|(_, e)| if let Event::FramesChanged { frames } = e { frames.iter().find(|f| f.id == frame).map(|f| f.rev) } else { None })
                .expect("the step changed the frame");
            previews.frame(&key, Size::Tile, rev, None, View::Final, Duration::from_secs(5)).expect("its tile");
            tile.push(ms(t.elapsed()));
            previews.frame(&key, Size::Detail, rev, None, View::Final, Duration::from_secs(5)).expect("its detail");
            detail.push(ms(t.elapsed()));
            // A person's pace: about eight keys a second.
            std::thread::sleep(Duration::from_millis(120));
        }
    }
    wait("the export", &|ev| finished(ev, job));
    let total = t.elapsed();

    let seen = events.lock().unwrap();
    let per_frame = frame_times(&seen, job);
    let end = last_view(&seen, job).expect("the job's views");
    assert_eq!((end.state, end.written as usize, end.failed.len()), (JobState::Done, n as usize, 0), "{:?}", end.failed);
    let first_file = per_frame.iter().map(|f| f.1).fold(f64::MAX, f64::min);
    let times: Vec<f64> = per_frame.iter().map(|f| f.1 - f.0).collect();
    println!(
        "export, {n} frames           {:>8.2} s  ({:.2} s a frame; the first file at {:.2} s; from {:.2} s to {:.2} s)",
        total.as_secs_f64(),
        total.as_secs_f64() / n as f64,
        first_file / 1000.0,
        (t - launched).as_secs_f64(),
        (t - launched + total).as_secs_f64()
    );
    println!("one frame, start to file    p50 {:>6.0} ms  p95 {:>6.0} ms  max {:>6.0} ms", pct(&times, 50.0), pct(&times, 95.0), pct(&times, 100.0));
    let bytes: u64 = std::fs::read_dir(folder.join("export")).map(|d| d.map(|e| e.unwrap().metadata().unwrap().len()).sum()).unwrap_or(0);
    println!("files                       {:>8.1} MB a frame", bytes as f64 / n as f64 / 1e6);
    if o.keys {
        println!("while exporting, {} keys:", tile.len());
        println!("  keypress → tile JPEG      p50 {:>5.1} ms  p95 {:>5.1} ms  max {:>5.1} ms", pct(&tile, 50.0), pct(&tile, 95.0), pct(&tile, 100.0));
        println!("  keypress → detail JPEG    p50 {:>5.1} ms  p95 {:>5.1} ms  max {:>5.1} ms", pct(&detail, 50.0), pct(&detail, 95.0), pct(&detail, 100.0));
    }
    drop(seen);
    engine.shutdown();
}

/// Every event so far, with when it came.
type Seen = Vec<(Instant, Event)>;

/// A roll of `n` frames in `dir`: copies of one RAW file, or of a folder's
/// RAW files in turn. The source is only read.
fn roll(source: &Path, dir: &Path, n: u32) -> (PathBuf, u32) {
    std::fs::create_dir_all(dir).unwrap();
    let files: Vec<PathBuf> = if source.is_dir() {
        let mut v: Vec<PathBuf> = std::fs::read_dir(source)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| halid_io::folder::is_raw(p))
            .collect();
        v.sort();
        v
    } else {
        vec![source.to_owned()]
    };
    assert!(!files.is_empty(), "no RAW files in {}", source.display());
    for i in 1..=n {
        let from = &files[(i as usize - 1) % files.len()];
        let ext = from.extension().and_then(|e| e.to_str()).unwrap_or("raw");
        // Kept from a run before (`--dir`), a copy keeps its cached proxies.
        let to = dir.join(format!("DSC_{i:04}.{ext}"));
        if !to.exists() {
            std::fs::copy(from, to).unwrap();
        }
    }
    (dir.to_owned(), n)
}

/// How many of these frames have been rendered since the analysis.
fn rendered(events: &Seen, frames: &[FrameId]) -> usize {
    frames.iter().filter(|f| events.iter().any(|(_, e)| matches!(e, Event::FrameRendered { frame, .. } if frame == *f))).count()
}

/// The job's latest view.
fn last_view(events: &Seen, job: JobId) -> Option<JobView> {
    events.iter().rev().find_map(|(_, e)| match e {
        Event::Exports { jobs } => jobs.iter().find(|j| j.job == job).cloned(),
        _ => None,
    })
}

fn finished(events: &Seen, job: JobId) -> bool {
    last_view(events, job).is_some_and(|j| matches!(j.state, JobState::Done | JobState::Cancelled))
}

/// Each frame's start and end, in ms from the first event: from when the
/// queue shows it being written to when it no longer does.
fn frame_times(events: &Seen, job: JobId) -> Vec<(f64, f64)> {
    let Some(t0) = events.first().map(|(t, _)| *t) else { return Vec::new() };
    let mut started: HashMap<u32, f64> = HashMap::new();
    let mut ended: HashMap<u32, f64> = HashMap::new();
    for (t, e) in events {
        let Event::Exports { jobs } = e else { continue };
        let Some(j) = jobs.iter().find(|j| j.job == job) else { continue };
        let at = ms(t.duration_since(t0));
        for w in &j.writing {
            started.entry(w.number).or_insert(at);
        }
        for n in started.keys() {
            if !j.writing.iter().any(|w| w.number == *n) {
                ended.entry(*n).or_insert(at);
            }
        }
    }
    let mut v: Vec<(f64, f64)> = started.iter().filter_map(|(n, s)| ended.get(n).map(|e| (*s, *e))).collect();
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    v
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

fn pct(values: &[f64], p: f64) -> f64 {
    if values.is_empty() {
        return f64::NAN;
    }
    let mut v = values.to_vec();
    v.sort_by(f64::total_cmp);
    v[((p / 100.0) * (v.len() - 1) as f64).round() as usize]
}
