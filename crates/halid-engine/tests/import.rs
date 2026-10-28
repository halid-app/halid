//! Import on real files (#14): a folder summed up, its flat-field found and
//! checked, a new roll with its metadata, scan date and scan setup, a new
//! scan of that roll, the import's progress, and what survives quitting.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use halid_core::model::{FrameId, FrameState, Process, RollEntry, RollId, RollMeta, ScanId, ScanSetup, ShotDates, Stock, VariantId};
use halid_core::synth::SyntheticFilm;
use halid_core::{FlatWarning, RgbImage};
use halid_engine::{Dirs, Engine, Options};
use halid_state::*;

const BLACK: u16 = 512;
const WHITE: u16 = 16383;
const W: usize = 192;
const H: usize = 128;

/// A 14-bit RGGB DNG of a linear image.
fn write_dng(path: &Path, img: &RgbImage, model: &str, captured: &str) {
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
        model,
        color_matrix: halid_core::color::REC2020.xyz_to_rgb(),
        captured: Some(captured),
    };
    halid_io::dng::write(path, &dng, halid_io::Overwrite::Replace).unwrap();
}

/// A negative of a chart: blocks of tones that vary with `seed`, lit with
/// some falloff.
fn negative(seed: usize) -> RgbImage {
    let scene: Vec<[f32; 3]> = (0..W * H).map(|i| [((i % W / 24 + i / W / 32 + seed) % 5) as f32 / 4.0; 3]).collect();
    SyntheticFilm::c41().expose(&scene, W, H, 0.9, 0.3)
}

/// The bare light source, with the same falloff.
fn flat(level: f32) -> RgbImage {
    SyntheticFilm::flat(W, H, [level, level * 0.95, level * 0.9], 0.3)
}

/// Four frames shot 14:01 to 14:04, and the flat-field after them if
/// `with_flat`.
fn roll(dir: &Path, with_flat: bool) -> PathBuf {
    std::fs::create_dir_all(dir).unwrap();
    for i in 1..=4 {
        write_dng(&dir.join(format!("DSC_{i:04}.dng")), &negative(i), "synthetic", &format!("2026:09:22 14:0{i}:00"));
    }
    if with_flat {
        write_dng(&dir.join("DSC_0005.dng"), &flat(0.9), "synthetic", "2026:09:22 14:05:00");
    }
    std::fs::write(dir.join("notes.txt"), b"not a frame").unwrap();
    dir.to_owned()
}

struct App {
    engine: Engine,
    batches: Arc<Mutex<Vec<Batch>>>,
}

fn start(root: &Path) -> App {
    let batches = Arc::new(Mutex::new(Vec::new()));
    let sink = batches.clone();
    let engine = Engine::start_with(Dirs::under(root), Options { workers: 2, ..Options::default() }, move |b| sink.lock().unwrap().push(b)).unwrap();
    App { engine, batches }
}

impl App {
    fn send(&self, command: impl Into<Request>) -> Result<Reply, CommandError> {
        match self.engine.dispatch(command).unwrap().outcome {
            Outcome::Ok(reply) => Ok(reply),
            Outcome::Error(e) => Err(e),
        }
    }

    fn ok(&self, command: impl Into<Request>) -> Reply {
        self.send(command).unwrap()
    }

    /// The first event so far, or within a few seconds, that `pick` takes.
    fn wait_for<T>(&self, pick: impl Fn(&Event) -> Option<T>) -> T {
        let until = Instant::now() + Duration::from_secs(20);
        loop {
            if let Some(t) = self.batches.lock().unwrap().iter().flat_map(|b| &b.events).find_map(&pick) {
                return t;
            }
            assert!(Instant::now() < until, "timed out");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn library(&self) -> (Vec<RollEntry>, Vec<Stock>, Vec<ScanSetup>) {
        self.batches.lock().unwrap().clear();
        self.ok(Command::Snapshot);
        self.wait_for(|e| match e {
            Event::Library { rolls, custom_stocks, setups, .. } => Some((rolls.clone(), custom_stocks.clone(), setups.iter().map(|s| s.setup.clone()).collect())),
            _ => None,
        })
    }

    fn import(&self, folder: &Path, target: ImportTarget, flat: Option<PathBuf>) -> (RollId, ScanId) {
        let setup = Some(SetupDraft { name: "Copy stand · LED panel".into(), flat });
        match self.ok(ShellCommand::ImportScan { start_over: false, path: folder.to_owned(), target, setup, recipe: None, scan_date: Some("2026-09-22".parse().unwrap()) }) {
            Reply::Imported { roll, scan } => (roll, scan),
            other => panic!("{other:?}"),
        }
    }
}

fn check(app: &App, flat: &Path, folder: &Path) -> Result<Vec<FlatWarning>, CommandError> {
    app.send(ShellCommand::CheckFlat { flat: flat.to_owned(), folder: Some(folder.to_owned()) }).map(|r| match r {
        Reply::FlatChecked { warnings, .. } => warnings,
        other => panic!("{other:?}"),
    })
}

#[test]
fn a_folder_is_summed_up_and_its_flat_field_found_and_checked() {
    let tmp = tempfile::tempdir().unwrap();
    let folder = roll(&tmp.path().join("scans/lomo"), true);
    let app = start(tmp.path());
    let Reply::Folder { listing } = app.ok(ShellCommand::ScanFolder { path: folder.clone() }) else { panic!() };
    assert_eq!(listing.files, ["DSC_0001.dng", "DSC_0002.dng", "DSC_0003.dng", "DSC_0004.dng", "DSC_0005.dng"]);
    assert_eq!(listing.camera.as_deref(), Some("Halid synthetic"));
    let at = |m: u8| halid_core::model::DateTime::new("2026-09-22".parse().unwrap(), 14, m, 0).unwrap();
    assert_eq!(listing.captured, Some(CaptureWindow { first: at(1), last: at(5) }));
    assert_eq!(listing.flat_field.as_deref(), Some("DSC_0005.dng"), "the even, featureless one");
    // It is a good flat for these frames (FR-LENS-03).
    let good = folder.join("DSC_0005.dng");
    assert_eq!(check(&app, &good, &folder), Ok(vec![]));
    // One shot too dark, with another camera, is not.
    let other = tmp.path().join("flats");
    std::fs::create_dir_all(&other).unwrap();
    write_dng(&other.join("dark.dng"), &flat(0.1), "another body", "2026:09:01 10:00:00");
    let warnings = check(&app, &other.join("dark.dng"), &folder).unwrap();
    assert!(matches!(warnings.as_slice(), [FlatWarning::Underexposed { .. }, FlatWarning::CameraMismatch { .. }]), "{warnings:?}");
    assert!(matches!(check(&app, &folder.join("notes.txt"), &folder), Err(CommandError::Unreadable { .. })));
    // Without a folder (a setup's new flat): its exposure alone.
    let alone = app.send(ShellCommand::CheckFlat { flat: other.join("dark.dng"), folder: None }).unwrap();
    assert!(matches!(alone, Reply::FlatChecked { warnings, camera: None, peak } if matches!(warnings.as_slice(), [FlatWarning::Underexposed { .. }]) && peak < 0.25));
    let Reply::FlatChecked { camera, peak, .. } = app.ok(ShellCommand::CheckFlat { flat: good.clone(), folder: Some(folder.clone()) }) else { panic!() };
    assert_eq!(camera.as_deref(), Some("Halid synthetic"));
    assert!(peak > 0.25);
    assert_eq!(app.send(ShellCommand::ScanFolder { path: tmp.path().join("nowhere") }), Err(CommandError::EmptyFolder));
}

#[test]
fn a_new_roll_and_a_new_scan_of_it_come_back_after_quitting() {
    let tmp = tempfile::tempdir().unwrap();
    let first = roll(&tmp.path().join("scans/lomo-1"), true);
    let app = start(tmp.path());
    // A new roll of a custom stock, with its flat-field from the folder.
    let mut meta = RollMeta::new("".into(), "");
    meta.stock = Some(Stock::custom("Lomo 400", Process::C41, Some(400)));
    meta.shot = ShotDates { start: Some("2026-09-20".parse().unwrap()), end: None };
    meta.camera = "Nikon F3".into();
    let (roll_id, scan) = app.import(&first, ImportTarget::NewRoll { meta: meta.clone() }, Some(first.join("DSC_0005.dng")));
    // Its four frames are read, the flat-field left out (FR-IMP-04).
    app.wait_for(|e| matches!(e, Event::ImportProgress { scan: s, read: 4, total: 4, failed, .. } if s == &scan && failed.is_empty()).then_some(()));
    // Analysed, it renders.
    app.ok(Command::OpenScan { scan: scan.clone(), variant: "default".into() });
    for i in 1..=4 {
        let frame = halid_core::model::FrameId::for_index(i);
        app.wait_for(|e| matches!(e, Event::FrameRendered { frame: f, .. } if f == &frame).then_some(()));
    }
    app.ok(Command::CloseScan);
    // A new scan of the same roll, on the same setup and flat-field.
    let second = roll(&tmp.path().join("scans/lomo-2"), false);
    let (again, scan2) = app.import(&second, ImportTarget::ExistingRoll { roll: roll_id.clone() }, Some(first.join("DSC_0005.dng")));
    assert_eq!(again, roll_id);
    // Another roll shot the same day.
    let third = roll(&tmp.path().join("scans/lomo-3"), false);
    let (other, _) = app.import(&third, ImportTarget::NewRoll { meta: meta.clone() }, None);
    // The rolls and their scans, without the summaries' looks: an analysis
    // still running may change those before the app quits.
    let shape = |rolls: &[RollEntry]| rolls.iter().map(|r| (r.meta.clone(), r.scans.iter().map(|s| s.id.clone()).collect::<Vec<_>>(), r.pick.clone())).collect::<Vec<_>>();
    let before = shape(&app.library().0);
    drop(app);

    let app = start(tmp.path());
    let (rolls, stocks, setups) = app.library();
    assert_eq!(shape(&rolls), before, "the rolls, their names and same-day order");
    let named = |id: &RollId| rolls.iter().find(|r| &r.meta.id == id).unwrap();
    let lomo = named(&roll_id);
    assert_eq!((lomo.meta.stock.as_ref().unwrap().name.as_str(), lomo.meta.camera.as_str()), ("Lomo 400", "Nikon F3"));
    assert_eq!(named(&other).meta.seq, Some(2), "second that day");
    assert!(named(&other).meta.name.ends_with("· 2"), "{}", named(&other).meta.name);
    let scans: Vec<_> = lomo.scans.iter().map(|s| (s.id.clone(), s.summary.clone().unwrap())).collect();
    assert_eq!(scans.iter().map(|(id, _)| id.clone()).collect::<Vec<_>>(), [scan, scan2]);
    for (_, summary) in &scans {
        assert_eq!(summary.frames.len(), 4);
        assert_eq!(summary.scan_date, Some("2026-09-22".parse().unwrap()));
    }
    // Every scan is on the one setup, which keeps its flat; the roll
    // imported without one has a copy without it.
    assert_eq!(scans[0].1.scan_setup_id, scans[1].1.scan_setup_id);
    assert_eq!(setups.iter().map(|s| (s.id.as_str(), s.flat_field.is_some())).collect::<Vec<_>>(), [("copy-stand-led-panel", true)]);
    let other_copy = rolls.iter().find(|r| r.meta.id == other).unwrap().scans[0].summary.as_ref().unwrap().setup.clone().unwrap();
    assert_eq!((other_copy.id.as_str(), other_copy.flat_field), ("copy-stand-led-panel", None));
    assert_eq!(stocks.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Lomo 400"]);
    let Reply::RollName { seq, .. } = app.ok(Command::SuggestRollName { stock: None, shot: meta.shot }) else { panic!() };
    assert_eq!(seq, Some(3));
}

#[test]
fn a_scan_whose_flat_went_missing_renders_without_it_and_with_it_once_located() {
    let tmp = tempfile::tempdir().unwrap();
    let folder = roll(&tmp.path().join("scans/lomo"), true);
    let flats = tmp.path().join("flats");
    std::fs::create_dir_all(&flats).unwrap();
    std::fs::copy(folder.join("DSC_0005.dng"), flats.join("led.dng")).unwrap();
    let app = start(tmp.path());
    let (_, scan) = app.import(&folder, ImportTarget::NewRoll { meta: RollMeta::new("".into(), "") }, Some(flats.join("led.dng")));
    // The shell checks the setup's flat: there, and well exposed.
    app.wait_for(|e| match e {
        Event::Flats { flats: f } => f.iter().any(|c| c.flat == flats.join("led.dng") && c.state == FlatState::Ok).then_some(()),
        _ => None,
    });
    // Moved away: missing at the next start, and the scan renders without it.
    drop(app);
    std::fs::create_dir_all(flats.join("moved")).unwrap();
    std::fs::rename(flats.join("led.dng"), flats.join("moved/led.dng")).unwrap();
    let app = start(tmp.path());
    app.ok(Command::Snapshot);
    app.wait_for(|e| match e {
        Event::Flats { flats: f } => f.iter().any(|c| c.flat == flats.join("led.dng") && c.state == FlatState::Missing).then_some(()),
        _ => None,
    });
    app.ok(Command::OpenScan { scan: scan.clone(), variant: "default".into() });
    app.wait_for(|e| matches!(e, Event::FrameRendered { .. }).then_some(()));
    // Located: the scan's copy points to it, and it is checked again.
    app.ok(Command::RelinkFlat { scan: scan.clone(), flat: flats.join("moved/led.dng") });
    app.wait_for(|e| match e {
        Event::Flats { flats: f } => f.iter().any(|c| c.flat == flats.join("moved/led.dng") && c.state == FlatState::Ok).then_some(()),
        _ => None,
    });
}

/// A RAW renamed outside the app keeps its frame's settings, and one
/// deleted keeps its frame, shown as missing (FR-DATA-07).
#[test]
fn a_renamed_raw_keeps_its_settings_and_a_deleted_one_shows_as_missing() {
    let tmp = tempfile::tempdir().unwrap();
    let folder = roll(&tmp.path().join("scans/trip"), false);
    let scan = {
        let app = start(tmp.path());
        let (_, scan) = app.import(&folder, ImportTarget::NewRoll { meta: RollMeta::new("".into(), "") }, None);
        app.ok(Command::OpenScan { scan: scan.clone(), variant: VariantId::first() });
        app.ok(Command::ApplyAction { frame: FrameId::for_index(2), action: Action::Accept });
        app.engine.shutdown();
        scan
    };
    std::fs::rename(folder.join("DSC_0002.dng"), folder.join("trip_02.dng")).unwrap();
    std::fs::remove_file(folder.join("DSC_0003.dng")).unwrap();
    let app = start(tmp.path());
    app.ok(Command::OpenScan { scan, variant: VariantId::first() });
    let snapshot = app.wait_for(|e| if let Event::ScanOpened { snapshot } = e { Some(snapshot.clone()) } else { None });
    let files: Vec<&str> = snapshot.frames.iter().map(|f| f.file.as_str()).collect();
    assert_eq!(files, ["DSC_0001.dng", "trip_02.dng", "DSC_0003.dng", "DSC_0004.dng"]);
    assert_eq!(snapshot.frames[1].edit.state, FrameState::Accepted, "its settings followed it");
    assert_eq!(snapshot.frames.iter().map(|f| f.missing).collect::<Vec<_>>(), [false, false, true, false]);
    app.engine.shutdown();
    let scan_json = std::fs::read_to_string(folder.join(".halid/scan.json")).unwrap();
    assert!(scan_json.contains("trip_02.dng") && scan_json.contains("DSC_0003.dng"), "{scan_json}");
}

/// The same while the app has the scan open (#226): found when the window
/// gets focus, and the renamed one renders from its new name.
#[test]
fn a_raw_renamed_or_deleted_while_the_scan_is_open_is_found_at_focus() {
    let tmp = tempfile::tempdir().unwrap();
    let folder = roll(&tmp.path().join("scans/trip"), false);
    let app = start(tmp.path());
    let (_, scan) = app.import(&folder, ImportTarget::NewRoll { meta: RollMeta::new("".into(), "") }, None);
    app.ok(Command::OpenScan { scan: scan.clone(), variant: VariantId::first() });
    app.ok(Command::ApplyAction { frame: FrameId::for_index(2), action: Action::Accept });
    app.wait_for(|e| matches!(e, Event::ImportProgress { total: 4, rendered: 4, .. }).then_some(()));
    std::fs::rename(folder.join("DSC_0002.dng"), folder.join("trip_02.dng")).unwrap();
    std::fs::remove_file(folder.join("DSC_0003.dng")).unwrap();
    app.batches.lock().unwrap().clear();
    app.ok(ShellCommand::CheckScans);
    let frames = app.wait_for(|e| if let Event::FramesChanged { frames } = e { frames.iter().any(|f| f.missing).then(|| frames.clone()) } else { None });
    let files: Vec<&str> = frames.iter().map(|f| f.file.as_str()).collect();
    assert_eq!(files, ["DSC_0001.dng", "trip_02.dng", "DSC_0003.dng", "DSC_0004.dng"]);
    assert_eq!(frames[1].edit.state, FrameState::Accepted, "its settings followed it");
    assert_eq!(frames.iter().map(|f| f.missing).collect::<Vec<_>>(), [false, false, true, false]);
    app.wait_for(|e| matches!(e, Event::FrameRendered { frame, .. } if *frame == FrameId::for_index(2)).then_some(()));
    app.engine.shutdown();
    let scan_json = std::fs::read_to_string(folder.join(".halid/scan.json")).unwrap();
    assert!(scan_json.contains("trip_02.dng"), "{scan_json}");
}

#[test]
fn a_scan_removed_from_the_library_leaves_nothing_in_the_preview_cache() {
    let tmp = tempfile::tempdir().unwrap();
    let folder = roll(&tmp.path().join("scans/gone"), false);
    let app = start(tmp.path());
    let (roll, _) = app.import(&folder, ImportTarget::NewRoll { meta: RollMeta::new("".into(), "") }, None);
    // Analysed and rendered: its proxies, their keys and its thumbnails are cached.
    app.wait_for(|e| matches!(e, Event::ImportProgress { total: 4, rendered: 4, .. }).then_some(()));
    let cache = tmp.path().join("cache");
    let count = |sub: &str| std::fs::read_dir(cache.join(sub)).map_or(0, |d| d.count());
    assert_eq!((count("proxies"), count("keys"), count("thumbs")), (4, 4, 1));
    app.ok(Command::RemoveFromLibrary { target: RemoveTarget::Roll { roll } });
    assert_eq!((count("proxies"), count("keys"), count("thumbs")), (0, 0, 0));
    assert_eq!(std::fs::read_dir(&folder).unwrap().filter(|e| e.as_ref().unwrap().path().extension().is_some_and(|x| x == "dng")).count(), 4, "its files stay");
}
