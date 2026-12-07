//! Exports through the engine on real files (§9.5).

mod common;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::App;
use halid_core::model::{FrameId, Process, RollMeta, ScanId, ShotDates, Stock, VariantId};
use halid_core::synth::SyntheticFilm;
use halid_core::OutputSpace;
use halid_engine::Dirs;
use halid_io::dng::{Cfa, Synthetic};
use halid_state::export::{ExportOffer, ExportScope};
use halid_state::jobs::{ExportFailure, JobId, JobState, JobView};
use halid_state::*;

/// A roll of `frames` negatives of charts, `w` × `h`, as 14-bit RGGB DNGs.
fn roll(dir: &Path, frames: u32, w: usize, h: usize) -> PathBuf {
    std::fs::create_dir_all(dir).unwrap();
    let synthetic = Synthetic {
        cfa: Cfa::Bayer,
        make: "Halid",
        model: "synthetic",
        captured: Some("2026:09:22 14:00:00"),
        exposure: None,
    };
    for i in 1..=frames as usize {
        let scene: Vec<[f32; 3]> = (0..w * h)
            .map(|p| [((p % w / 24 + p / w / 32 + i) % 5) as f32 / 4.0; 3])
            .collect();
        halid_io::dng::write_linear(
            &dir.join(format!("DSC_{i:04}.dng")),
            &SyntheticFilm::c41().expose(&scene, w, h, 0.9, 0.3),
            &synthetic,
        )
        .unwrap();
    }
    dir.to_owned()
}

/// In that order, so the engine stops before the folder goes.
fn start() -> (tempfile::TempDir, App) {
    let root = tempfile::tempdir().unwrap();
    let app = App::start(Dirs::under(root.path()));
    (root, app)
}

impl App {
    /// A roll imported and analysed, its variant open.
    fn imported(&self, folder: &Path, process: Process) -> ScanId {
        let mut meta = RollMeta::new("".into(), "");
        meta.stock = Some(Stock::custom("Test 400", process, Some(400)));
        meta.shot = ShotDates {
            start: Some("2026-09-20".parse().unwrap()),
            end: None,
        };
        let target = ImportTarget::NewRoll { meta };
        let Reply::Imported { scan, .. } = self.ok(Command::ImportScan {
            settings: None,
            path: folder.to_owned(),
            target,
            setup: None,
            recipe: None,
            scan_date: None,
            upside_down: false,
        }) else {
            panic!()
        };
        self.wait_for(|e| match e {
            Event::ImportProgress {
                scan: s,
                total,
                rendered,
                ..
            } if *s == scan && rendered == total => Some(()),
            _ => None,
        });
        self.ok(Command::OpenScan {
            scan: scan.clone(),
            variant: VariantId::first(),
        });
        scan
    }

    fn set(&self, control: Control, value: ControlValue) {
        self.ok(Command::SetPreference {
            control,
            op: Op::Set { value },
        });
    }

    fn export(&self, scan: &ScanId, offer: ExportOffer) -> JobId {
        match self.ok(Command::Export {
            scan: scan.clone(),
            variant: VariantId::first(),
            offer,
        }) {
            Reply::ExportStarted { job } => job,
            other => panic!("{other:?}"),
        }
    }

    /// A job once it's finished.
    fn finished(&self, job: JobId) -> JobView {
        self.wait_for(|e| match e {
            Event::Exports { jobs } => jobs
                .iter()
                .find(|j| j.job == job && matches!(j.state, JobState::Done | JobState::Cancelled))
                .cloned(),
            _ => None,
        })
    }
}

fn files(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .map(|d| {
            d.map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

#[test]
fn an_export_writes_its_frames_named_and_placed_as_set() {
    let (root, app) = start();
    let folder = roll(&root.path().join("scans/portra"), 4, 900, 600);
    let scan = app.imported(&folder, Process::C41);
    // The Export tab's preview: whether its folder can be written to comes after (FR-EXP-10).
    app.ok(Command::NamePreview {
        frame: FrameId::for_index(1),
    });
    assert!(app.wait_for(|e| match e {
        Event::Destination {
            folder: f,
            writable,
        } if *f == folder.join("export") => Some(*writable),
        _ => None,
    }));
    for f in [1, 3] {
        app.ok(Command::ApplyAction {
            frame: FrameId::for_index(f),
            action: Action::Accept,
            moves_to: None,
        });
    }
    let job = app.export(&scan, ExportOffer::Accepted);
    let done = app.finished(job);
    assert_eq!(
        (done.state, done.written, done.failed.clone()),
        (JobState::Done, 2, vec![])
    );
    let out = folder.join("export");
    assert_eq!(files(&out), ["dsc_0001.tif", "dsc_0003.tif"]);
    // 16-bit RGB, with the default space's profile (Adobe RGB, §6.9).
    let t = halid_io::read_tiff16(&out.join("dsc_0001.tif")).unwrap();
    assert_eq!(t.layout.channels, halid_io::Channels::Rgb);
    assert_eq!(
        t.icc.unwrap(),
        halid_io::icc::icc_bytes(OutputSpace::AdobeRgb, halid_io::Channels::Rgb).unwrap()
    );

    // The plan says which are there before the next export (FR-EXP-04).
    let Reply::ExportPlan { plan } = app.ok(Command::PlanExport {
        scan: scan.clone(),
        variant: VariantId::first(),
        scope: ExportScope::Roll,
    }) else {
        panic!()
    };
    assert_eq!(
        plan.offers
            .iter()
            .map(|o| (o.offer.clone(), o.count, o.existing))
            .collect::<Vec<_>>(),
        [(ExportOffer::Accepted, 2, 2), (ExportOffer::All, 4, 2)]
    );
    // Again: both kept, the new ones numbered (FR-EXP-04).
    let again = app.finished(app.export(&scan, ExportOffer::Accepted));
    assert_eq!((again.written, again.kept_both), (2, 2));
    assert_eq!(
        files(&out),
        [
            "dsc_0001.tif",
            "dsc_0001_2.tif",
            "dsc_0003.tif",
            "dsc_0003_2.tif"
        ]
    );
    // Skipped when set so: nothing new.
    app.set(Control::ExportIfExists, ControlValue::Text("skip".into()));
    let skipped = app.finished(app.export(&scan, ExportOffer::Accepted));
    assert_eq!((skipped.skipped, files(&out).len()), (2, 4));

    // A template with a folder, as JPEG at a long edge.
    app.set(
        Control::ExportTemplate,
        ControlValue::Text("{roll}/{frame:02}".into()),
    );
    app.set(Control::ExportFormat, ControlValue::Text("jpeg".into()));
    app.set(Control::ExportSize, ControlValue::Text("longEdge".into()));
    app.set(Control::ExportLongEdge, ControlValue::Number(500.0));
    let jpegs = app.finished(app.export(&scan, ExportOffer::All));
    assert_eq!(jpegs.written, 4);
    let sub = out.join("test_400_sep_2026");
    assert_eq!(
        files(&sub),
        ["01.jpg", "02.jpg", "03.jpg", "04.jpg"],
        "{:?}",
        files(&out)
    );
    let bytes = std::fs::read(sub.join("02.jpg")).unwrap();
    let (w, h) = jpeg_size(&bytes);
    assert!(
        (499..=500).contains(&w.max(h)),
        "a long edge of 500 px (FR-EXP-06): {w} × {h}"
    );
    assert!(files(&out).iter().all(|n| !n.ends_with(".tmp")));
}

/// A JPEG's size, from its start-of-frame marker.
fn jpeg_size(bytes: &[u8]) -> (u16, u16) {
    let at = bytes
        .windows(2)
        .position(|w| w == [0xFF, 0xC0] || w == [0xFF, 0xC2])
        .expect("a frame header");
    let h = u16::from_be_bytes([bytes[at + 5], bytes[at + 6]]);
    let w = u16::from_be_bytes([bytes[at + 7], bytes[at + 8]]);
    (w, h)
}

#[test]
fn the_engine_says_when_it_has_work_under_way_and_when_it_has_none() {
    let (root, app) = start();
    let heard = Arc::new(Mutex::new(Vec::new()));
    let h = heard.clone();
    app.engine.on_busy(move |busy| h.lock().unwrap().push(busy));
    let folder = roll(&root.path().join("scans/portra"), 2, 192, 128);
    let scan = app.imported(&folder, Process::C41);
    assert!(app.engine.wait_idle(Duration::from_secs(30)).unwrap());
    assert_eq!(
        heard.lock().unwrap().first(),
        Some(&true),
        "busy with the import's analysis and renders (#201)"
    );
    assert_eq!(
        heard.lock().unwrap().last(),
        Some(&false),
        "and idle after, so the app naps again"
    );
    heard.lock().unwrap().clear();
    app.set(
        Control::ExportFolder,
        ControlValue::Text(root.path().join("out").display().to_string()),
    );
    app.set(
        Control::ExportDestination,
        ControlValue::Text("folder".into()),
    );
    let job = app.export(&scan, ExportOffer::All);
    app.finished(job);
    let until = Instant::now() + Duration::from_secs(10);
    while heard.lock().unwrap().last() != Some(&false) {
        assert!(
            Instant::now() < until,
            "idle once the export is written: {:?}",
            heard.lock().unwrap()
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(
        heard.lock().unwrap().first(),
        Some(&true),
        "busy while it's written"
    );
}

/// FR-EXP-07: the RAW's camera and scan time as EXIF, the roll's details as XMP; off, neither.
#[test]
fn the_files_carry_the_scanning_camera_and_the_roll_unless_left_out() {
    let (root, app) = start();
    let folder = roll(&root.path().join("scans/meta"), 2, 192, 128);
    let scan = app.imported(&folder, Process::C41);
    let has = |bytes: &[u8], text: &str| bytes.windows(text.len()).any(|w| w == text.as_bytes());
    assert_eq!(app.finished(app.export(&scan, ExportOffer::All)).written, 2);
    let out = folder.join("export");
    let tiff = std::fs::read(out.join("dsc_0002.tif")).unwrap();
    for text in [
        "synthetic",
        "2026:09:22 14:00:00",
        "<halid:stock>Test 400</halid:stock>",
        "<halid:frame>2</halid:frame>",
        "<halid:shotStart>2026-09-20</halid:shotStart>",
        "<rdf:li>Test 400</rdf:li>",
    ] {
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
    let (root, app) = start();
    let folder = roll(&root.path().join("scans/hp5"), 2, 192, 128);
    let scan = app.imported(&folder, Process::Bw);
    let job = app.finished(app.export(&scan, ExportOffer::All));
    assert_eq!(job.written, 2);
    let t = halid_io::read_tiff16(&folder.join("export/dsc_0001.tif")).unwrap();
    assert_eq!(t.layout.channels, halid_io::Channels::Grey);
    assert_eq!(
        t.icc.unwrap(),
        halid_io::icc::icc_bytes(OutputSpace::AdobeRgb, halid_io::Channels::Grey).unwrap()
    );
}

#[test]
fn a_frame_that_cant_be_written_leaves_the_others() {
    let (root, app) = start();
    let folder = roll(&root.path().join("scans/gone"), 3, 192, 128);
    let scan = app.imported(&folder, Process::C41);
    std::fs::remove_file(folder.join("DSC_0002.dng")).unwrap();
    let job = app.finished(app.export(&scan, ExportOffer::All));
    assert_eq!((job.state, job.written), (JobState::Done, 2));
    assert_eq!(job.failed.len(), 1);
    assert_eq!(
        (job.failed[0].number, job.failed[0].name.as_str()),
        (2, "dsc_0002.tif")
    );
    assert_eq!(
        job.failed[0].reason,
        ExportFailure::RawGone {
            file: "DSC_0002.dng".into()
        }
    );
    assert_eq!(
        files(&folder.join("export")),
        ["dsc_0001.tif", "dsc_0003.tif"]
    );
}

#[test]
fn a_cancelled_export_keeps_what_it_wrote_and_leaves_no_temporary_file() {
    let (root, app) = start();
    let folder = roll(&root.path().join("scans/long"), 4, 3000, 2000);
    let scan = app.imported(&folder, Process::C41);
    let job = app.export(&scan, ExportOffer::All);
    // Cancelled while its first frame is being written.
    app.wait_for(|e| match e {
        Event::Exports { jobs } => jobs
            .iter()
            .find(|j| j.job == job && !j.writing.is_empty())
            .map(|_| ()),
        _ => None,
    });
    app.ok(Command::CancelJob { job });
    let end = app.finished(job);
    let out = folder.join("export");
    let written = files(&out);
    assert!(
        written
            .iter()
            .all(|n| !n.starts_with('.') && n.ends_with(".tif")),
        "no temporary files: {written:?}"
    );
    assert_eq!(
        written.len() as u32,
        end.written,
        "what's there is what was written"
    );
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

#[test]
fn a_scan_turned_180_exports_every_frame_turned_and_turned_back_as_it_was() {
    let (root, app) = start();
    let folder = roll(&root.path().join("scans/upside-down"), 2, 192, 128);
    let scan = app.imported(&folder, Process::C41);
    // Each export into a folder of its own, its frames in frame order.
    let exported = |n: u32| -> Vec<halid_io::Tiff16> {
        assert_eq!(app.finished(app.export(&scan, ExportOffer::All)).written, 2);
        let kept = root.path().join(format!("export-{n}"));
        std::fs::rename(folder.join("export"), &kept).unwrap();
        files(&kept)
            .iter()
            .map(|f| halid_io::read_tiff16(&kept.join(f)).unwrap())
            .collect()
    };
    let turn = || {
        app.ok(Command::TurnScan {
            frame: FrameId::for_index(1),
        })
    };
    let pixels = |t: &halid_io::Tiff16| -> Vec<Vec<u16>> {
        t.samples.chunks(3).map(<[u16]>::to_vec).collect()
    };
    let plain = exported(1);
    turn();
    let turned = exported(2);
    for (p, t) in plain.iter().zip(&turned) {
        assert_eq!(
            (t.layout.width, t.layout.height),
            (p.layout.width, p.layout.height)
        );
        assert_ne!(t.samples, p.samples);
        let mut back = pixels(t);
        back.reverse();
        assert_eq!(
            back,
            pixels(p),
            "a half turn: every pixel where its opposite was"
        );
    }
    turn();
    let again = exported(3);
    assert!(plain
        .iter()
        .zip(&again)
        .all(|(p, a)| p.samples == a.samples));
}
