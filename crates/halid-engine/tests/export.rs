//! Exports through the engine, on real files (#113, §9.5): the core's job
//! written by the runner, named by the template, placed as the existing-file
//! setting says, greyscale for B&W, at a long edge, with their metadata, a
//! frame that fails leaving the others, and a cancel leaving no temporary
//! file.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use halid_core::model::{FrameId, Process, RollMeta, ScanId, ShotDates, Stock, VariantId};
use halid_core::synth::SyntheticFilm;
use halid_core::{OutputSpace, RgbImage};
use halid_engine::{Dirs, Engine, Options};
use halid_state::export::ExportOffer;
use halid_state::jobs::{ExportFailure, JobId, JobState, JobView};
use halid_state::*;

const BLACK: u16 = 512;
const WHITE: u16 = 16383;

/// A 14-bit RGGB DNG of a linear image.
fn write_dng(path: &Path, img: &RgbImage) {
    let data: Vec<u16> = img
        .data
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let c = halid_io::dng::BAYER_RGGB[(i / img.width % 2) * 2 + i % img.width % 2] as usize;
            (BLACK as f32 + p[c].min(1.0) * (WHITE - BLACK) as f32).round() as u16
        })
        .collect();
    let dng = halid_io::dng::CfaDng {
        width: img.width as u32,
        height: img.height as u32,
        pattern: &halid_io::dng::BAYER_RGGB,
        pattern_dim: (2, 2),
        data: &data,
        black_levels: &[BLACK],
        black_repeat: (1, 1),
        white_level: WHITE,
        active_area: None,
        make: "Halid",
        model: "synthetic",
        color_matrix: halid_core::color::REC2020.xyz_to_rgb(),
        captured: Some("2026:09:22 14:00:00"),
    };
    halid_io::dng::write(path, &dng, halid_io::Overwrite::Replace).unwrap();
}

/// A roll of `frames` negatives of charts, `w` × `h`.
fn roll(dir: &Path, frames: u32, w: usize, h: usize) -> PathBuf {
    std::fs::create_dir_all(dir).unwrap();
    for i in 1..=frames as usize {
        let scene: Vec<[f32; 3]> = (0..w * h).map(|p| [((p % w / 24 + p / w / 32 + i) % 5) as f32 / 4.0; 3]).collect();
        write_dng(&dir.join(format!("DSC_{i:04}.dng")), &SyntheticFilm::c41().expose(&scene, w, h, 0.9, 0.3));
    }
    dir.to_owned()
}

struct App {
    engine: Engine,
    batches: Arc<Mutex<Vec<Batch>>>,
    _root: tempfile::TempDir,
    root: PathBuf,
}

fn start() -> App {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().to_owned();
    let batches = Arc::new(Mutex::new(Vec::new()));
    let sink = batches.clone();
    let engine = Engine::start_with(Dirs::under(&root), Options { workers: 2, ..Options::default() }, move |b| sink.lock().unwrap().push(b)).unwrap();
    App { engine, batches, _root: tmp, root }
}

impl App {
    fn ok(&self, command: impl Into<Request>) -> Reply {
        match self.engine.dispatch(command).unwrap().outcome {
            Outcome::Ok(reply) => reply,
            Outcome::Error(e) => panic!("{e:?}"),
        }
    }

    /// The first event so far, or within a while, that `pick` takes.
    fn wait_for<T>(&self, pick: impl Fn(&Event) -> Option<T>) -> T {
        let until = Instant::now() + Duration::from_secs(60);
        loop {
            if let Some(t) = self.batches.lock().unwrap().iter().flat_map(|b| &b.events).find_map(&pick) {
                return t;
            }
            assert!(Instant::now() < until, "timed out");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// A roll imported and analysed, its variant open.
    fn imported(&self, folder: &Path, process: Process) -> ScanId {
        let mut meta = RollMeta::new("".into(), "");
        meta.stock = Some(Stock::custom("Test 400", process, Some(400)));
        meta.shot = ShotDates { start: Some("2026-09-20".parse().unwrap()), end: None };
        let target = ImportTarget::NewRoll { meta };
        let Reply::Imported { scan, .. } = self.ok(ShellCommand::ImportScan { start_over: false, path: folder.to_owned(), target, setup: None, recipe: None, scan_date: None }) else { panic!() };
        self.wait_for(|e| match e {
            Event::ImportProgress { scan: s, total, rendered, .. } if *s == scan && rendered == total => Some(()),
            _ => None,
        });
        self.ok(Command::OpenScan { scan: scan.clone(), variant: VariantId::first() });
        scan
    }

    fn set(&self, control: Control, value: ControlValue) {
        self.ok(Command::SetPreference { control, op: Op::Set { value } });
    }

    fn export(&self, scan: &ScanId, offer: ExportOffer) -> JobId {
        match self.ok(Command::Export { scan: scan.clone(), variant: VariantId::first(), offer }) {
            Reply::ExportStarted { job } => job,
            other => panic!("{other:?}"),
        }
    }

    /// A job once it's finished.
    fn finished(&self, job: JobId) -> JobView {
        self.wait_for(|e| match e {
            Event::Exports { jobs } => jobs.iter().find(|j| j.job == job && matches!(j.state, JobState::Done | JobState::Cancelled)).cloned(),
            _ => None,
        })
    }
}

fn files(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir).map(|d| d.map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
    v.sort();
    v
}

#[test]
fn an_export_writes_its_frames_named_and_placed_as_set() {
    let app = start();
    let folder = roll(&app.root.join("scans/portra"), 4, 900, 600);
    let scan = app.imported(&folder, Process::C41);
    for f in [1, 3] {
        app.ok(Command::ApplyAction { frame: FrameId::for_index(f), action: Action::Accept });
    }
    let job = app.export(&scan, ExportOffer::Accepted);
    let done = app.finished(job);
    assert_eq!((done.state, done.written, done.failed.clone()), (JobState::Done, 2, vec![]));
    let out = folder.join("export");
    assert_eq!(files(&out), ["dsc_0001.tif", "dsc_0003.tif"]);
    // 16-bit RGB, with the default space's profile (Adobe RGB, §6.9).
    let t = halid_io::read_tiff16(&out.join("dsc_0001.tif")).unwrap();
    assert_eq!(t.layout.channels, halid_io::Channels::Rgb);
    assert_eq!(t.icc.unwrap(), halid_io::icc::icc_bytes(OutputSpace::AdobeRgb, halid_io::Channels::Rgb).unwrap());

    // Again: both kept, the new ones numbered (FR-EXP-04).
    let again = app.finished(app.export(&scan, ExportOffer::Accepted));
    assert_eq!((again.written, again.kept_both), (2, 2));
    assert_eq!(files(&out), ["dsc_0001.tif", "dsc_0001_2.tif", "dsc_0003.tif", "dsc_0003_2.tif"]);
    // Skipped when set so: nothing new.
    app.set(Control::ExportIfExists, ControlValue::Text("skip".into()));
    let skipped = app.finished(app.export(&scan, ExportOffer::Accepted));
    assert_eq!((skipped.skipped, files(&out).len()), (2, 4));

    // A template with a folder, as JPEG at a long edge.
    app.set(Control::ExportTemplate, ControlValue::Text("{roll}/{frame:02}".into()));
    app.set(Control::ExportFormat, ControlValue::Text("jpeg".into()));
    app.set(Control::ExportSize, ControlValue::Text("longEdge".into()));
    app.set(Control::ExportLongEdge, ControlValue::Number(500.0));
    let jpegs = app.finished(app.export(&scan, ExportOffer::All));
    assert_eq!(jpegs.written, 4);
    let sub = out.join("test_400_sep_2026");
    assert_eq!(files(&sub), ["01.jpg", "02.jpg", "03.jpg", "04.jpg"], "{:?}", files(&out));
    let bytes = std::fs::read(sub.join("02.jpg")).unwrap();
    let (w, h) = jpeg_size(&bytes);
    assert!((499..=500).contains(&w.max(h)), "a long edge of 500 px (FR-EXP-06): {w} × {h}");
    assert!(files(&out).iter().all(|n| !n.ends_with(".tmp")));
}

/// A JPEG's size, from its start-of-frame marker.
fn jpeg_size(bytes: &[u8]) -> (u16, u16) {
    let at = bytes.windows(2).position(|w| w == [0xFF, 0xC0] || w == [0xFF, 0xC2]).expect("a frame header");
    let h = u16::from_be_bytes([bytes[at + 5], bytes[at + 6]]);
    let w = u16::from_be_bytes([bytes[at + 7], bytes[at + 8]]);
    (w, h)
}

#[test]
fn the_engine_says_when_it_has_work_under_way_and_when_it_has_none() {
    let app = start();
    let heard = Arc::new(Mutex::new(Vec::new()));
    let h = heard.clone();
    app.engine.on_busy(move |busy| h.lock().unwrap().push(busy));
    let folder = roll(&app.root.join("scans/portra"), 2, 192, 128);
    let scan = app.imported(&folder, Process::C41);
    assert!(app.engine.wait_idle(Duration::from_secs(30)).unwrap());
    assert_eq!(heard.lock().unwrap().first(), Some(&true), "busy with the import's analysis and renders (#201)");
    assert_eq!(heard.lock().unwrap().last(), Some(&false), "and idle after, so the app naps again");
    heard.lock().unwrap().clear();
    app.set(Control::ExportFolder, ControlValue::Text(app.root.join("out").display().to_string()));
    app.set(Control::ExportDestination, ControlValue::Text("folder".into()));
    let job = app.export(&scan, ExportOffer::All);
    app.finished(job);
    let until = Instant::now() + Duration::from_secs(10);
    while heard.lock().unwrap().last() != Some(&false) {
        assert!(Instant::now() < until, "idle once the export is written: {:?}", heard.lock().unwrap());
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(heard.lock().unwrap().first(), Some(&true), "busy while it's written");
}

/// FR-EXP-07: each file carries its RAW file's camera and scan time as
/// EXIF, and the roll's details as XMP; with the setting off, neither.
#[test]
fn the_files_carry_the_scanning_camera_and_the_roll_unless_left_out() {
    let app = start();
    let folder = roll(&app.root.join("scans/meta"), 2, 192, 128);
    let scan = app.imported(&folder, Process::C41);
    let has = |bytes: &[u8], text: &str| bytes.windows(text.len()).any(|w| w == text.as_bytes());
    assert_eq!(app.finished(app.export(&scan, ExportOffer::All)).written, 2);
    let out = folder.join("export");
    let tiff = std::fs::read(out.join("dsc_0002.tif")).unwrap();
    for text in ["synthetic", "2026:09:22 14:00:00", "<halid:stock>Test 400</halid:stock>", "<halid:frame>2</halid:frame>", "<halid:shotStart>2026-09-20</halid:shotStart>", "<rdf:li>Test 400</rdf:li>"] {
        assert!(has(&tiff, text), "{text}");
    }
    halid_io::read_tiff16(&out.join("dsc_0002.tif")).expect("still a TIFF the reader takes");

    app.set(Control::ExportMetadata, ControlValue::Toggle(false));
    app.set(Control::ExportFormat, ControlValue::Text("jpeg".into()));
    assert_eq!(app.finished(app.export(&scan, ExportOffer::All)).written, 2);
    let jpeg = std::fs::read(out.join("dsc_0002.jpg")).unwrap();
    for text in ["synthetic", "2026:09:22", "Exif", "halid:", "Test 400"] {
        assert!(!has(&jpeg, text), "{text} left out");
    }
}

#[test]
fn a_bw_roll_is_exported_as_greyscale() {
    let app = start();
    let folder = roll(&app.root.join("scans/hp5"), 2, 192, 128);
    let scan = app.imported(&folder, Process::Bw);
    let job = app.finished(app.export(&scan, ExportOffer::All));
    assert_eq!(job.written, 2);
    let t = halid_io::read_tiff16(&folder.join("export/dsc_0001.tif")).unwrap();
    assert_eq!(t.layout.channels, halid_io::Channels::Grey);
    assert_eq!(t.icc.unwrap(), halid_io::icc::icc_bytes(OutputSpace::AdobeRgb, halid_io::Channels::Grey).unwrap());
}

#[test]
fn a_frame_that_cant_be_written_leaves_the_others() {
    let app = start();
    let folder = roll(&app.root.join("scans/gone"), 3, 192, 128);
    let scan = app.imported(&folder, Process::C41);
    std::fs::remove_file(folder.join("DSC_0002.dng")).unwrap();
    let job = app.finished(app.export(&scan, ExportOffer::All));
    assert_eq!((job.state, job.written), (JobState::Done, 2));
    assert_eq!(job.failed.len(), 1);
    assert_eq!((job.failed[0].number, job.failed[0].name.as_str()), (2, "dsc_0002.tif"));
    assert_eq!(job.failed[0].reason, ExportFailure::RawGone { file: "DSC_0002.dng".into() });
    assert_eq!(files(&folder.join("export")), ["dsc_0001.tif", "dsc_0003.tif"]);
}

#[test]
fn a_cancelled_export_keeps_what_it_wrote_and_leaves_no_temporary_file() {
    let app = start();
    let folder = roll(&app.root.join("scans/long"), 4, 3000, 2000);
    let scan = app.imported(&folder, Process::C41);
    let job = app.export(&scan, ExportOffer::All);
    // Cancelled while its first frame is being written.
    app.wait_for(|e| match e {
        Event::Exports { jobs } => jobs.iter().find(|j| j.job == job && !j.writing.is_empty()).map(|_| ()),
        _ => None,
    });
    app.ok(Command::CancelJob { job });
    let end = app.finished(job);
    let out = folder.join("export");
    let written = files(&out);
    assert!(written.iter().all(|n| !n.starts_with('.') && n.ends_with(".tif")), "no temporary files: {written:?}");
    assert_eq!(written.len() as u32, end.written, "what's there is what was written");
    for name in &written {
        halid_io::read_tiff16(&out.join(name)).expect("every file there is whole");
    }
    assert_eq!(end.state, JobState::Cancelled);
    assert!(end.written < 4);
    assert_eq!(end.written + end.cancelled, 4);
    // Nothing runs on.
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(files(&out), written);
}
