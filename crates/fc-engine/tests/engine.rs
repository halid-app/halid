//! The engine against real files (#7): what's saved comes back, a killed
//! engine keeps its last autosave, M0 folders migrate, read-only folders
//! save to the data directory, and scan folders carry their roll.

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use fc_core::model::{FrameId, FrameState, Pick, Process, RollEntry, RollId, RollMeta, ScanId, ShotDates, Stock, VariantId};
use fc_core::LabControl;
use fc_engine::{Dirs, Engine, AUTOSAVE_DELAY};
use fc_state::*;

/// A user's machine: the app's directories and a folder of scans.
struct Lab {
    _root: Option<tempfile::TempDir>,
    root: PathBuf,
}

impl Lab {
    fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().to_owned();
        Self { _root: Some(tmp), root }
    }

    /// The same machine, from another process.
    fn at(root: PathBuf) -> Self {
        Self { _root: None, root }
    }

    fn dirs(&self) -> Dirs {
        Dirs::under(&self.root)
    }

    /// A scan folder of `frames` RAW files.
    fn folder(&self, name: &str, frames: u32) -> PathBuf {
        let dir = self.root.join("scans").join(name);
        std::fs::create_dir_all(&dir).unwrap();
        for i in 1..=frames {
            std::fs::write(dir.join(format!("DSC_{i:04}.NEF")), b"raw").unwrap();
        }
        std::fs::write(dir.join("notes.txt"), b"not a frame").unwrap();
        dir
    }

    fn start(&self) -> App {
        let batches = Arc::new(Mutex::new(Vec::new()));
        let sink = batches.clone();
        let engine = Engine::start(self.dirs(), move |b| sink.lock().unwrap().push(b)).unwrap();
        App { engine, batches }
    }
}

/// The engine, and every batch it sent.
struct App {
    engine: Engine,
    batches: Arc<Mutex<Vec<Batch>>>,
}

impl App {
    fn send(&self, command: Command) -> Result<Reply, CommandError> {
        match self.engine.dispatch(command).unwrap().outcome {
            Outcome::Ok(reply) => Ok(reply),
            Outcome::Error(e) => Err(e),
        }
    }

    fn ok(&self, command: Command) -> Reply {
        self.send(command).unwrap()
    }

    fn act(&self, frame: u32, action: Action) {
        self.ok(Command::ApplyAction { frame: FrameId::for_index(frame), action });
    }

    /// The latest event of a kind.
    fn last<T>(&self, pick: impl Fn(&Event) -> Option<T>) -> Option<T> {
        self.batches.lock().unwrap().iter().rev().flat_map(|b| b.events.iter().rev()).find_map(pick)
    }

    fn library(&self) -> (Vec<RollEntry>, Vec<Stock>) {
        self.ok(Command::Snapshot);
        self.last(|e| match e {
            Event::Library { rolls, custom_stocks, .. } => Some((rolls.clone(), custom_stocks.clone())),
            _ => None,
        })
        .unwrap()
    }

    fn open(&self, scan: &ScanId, variant: &str) -> ScanSnapshot {
        self.ok(Command::OpenScan { scan: scan.clone(), variant: variant.into() });
        self.last(|e| match e {
            Event::ScanOpened { snapshot } => Some((**snapshot).clone()),
            _ => None,
        })
        .unwrap()
    }
}

fn import(app: &App, folder: &Path, stock: Option<Stock>) -> (RollId, ScanId) {
    let mut meta = RollMeta::new("".into(), "");
    meta.stock = stock;
    meta.shot = ShotDates { start: Some("2026-09-20".parse().unwrap()), end: None };
    let target = ImportTarget::NewRoll { meta };
    match app.ok(Command::ImportScan { path: folder.to_owned(), target, setup: None, scan_date: None }) {
        Reply::Imported { roll, scan } => (roll, scan),
        other => panic!("{other:?}"),
    }
}

const STEP_D: Action = Action::Step { control: LabControl::D, direction: Direction::Increase, coarse: false };

fn states(s: &ScanSnapshot) -> Vec<FrameState> {
    s.frames.iter().map(|f| f.edit.state).collect()
}

#[test]
fn everything_comes_back_after_quitting() {
    let lab = Lab::new();
    let folder = lab.folder("ektar", 6);
    let (roll, scan, warm) = {
        let app = lab.start();
        let listing = match app.ok(Command::ScanFolder { path: folder.clone() }) {
            Reply::Folder { listing } => listing,
            other => panic!("{other:?}"),
        };
        assert_eq!(listing.files, ["DSC_0001.NEF", "DSC_0002.NEF", "DSC_0003.NEF", "DSC_0004.NEF", "DSC_0005.NEF", "DSC_0006.NEF"]);
        let stock = match app.ok(Command::AddCustomStock { name: "Rollei Retro 80S".into(), process: Process::Bw, iso: Some(80) }) {
            Reply::Stock { stock } => stock,
            other => panic!("{other:?}"),
        };
        let (roll, scan) = import(&app, &folder, Some(stock));
        app.open(&scan, "default");
        app.act(1, STEP_D);
        app.act(2, Action::Accept);
        app.act(3, Action::ToggleSkip);
        app.ok(Command::SetActiveFrame { frame: FrameId::for_index(3) });
        let warm = match app.ok(Command::CreateVariant { scan: scan.clone(), from: VariantSource::Duplicate { variant: VariantId::first() }, name: Some("warm".into()) }) {
            Reply::VariantCreated { variant } => variant,
            other => panic!("{other:?}"),
        };
        app.ok(Command::SetPick { roll: roll.clone(), pick: Pick { scan: scan.clone(), variant: warm.clone() } });
        app.engine.shutdown();
        (roll, scan, warm)
    };

    let app = lab.start();
    let (rolls, stocks) = app.library();
    assert_eq!(rolls.len(), 1);
    assert_eq!(rolls[0].meta.id, roll);
    assert_eq!(rolls[0].meta.name, "Rollei Retro 80S · Sep 2026");
    assert_eq!(rolls[0].pick, Some(Pick { scan: scan.clone(), variant: warm.clone() }));
    assert_eq!(stocks.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Rollei Retro 80S"]);
    let opened = app.open(&scan, "default");
    use FrameState::*;
    assert_eq!(states(&opened), [Corrected, Accepted, Skipped, Auto, Auto, Auto]);
    assert_eq!(opened.frames[0].edit.lab.d, 1);
    assert_eq!(opened.variant.strip.active_frame, 3, "the strip position (FR-DATA-04)");
    assert_eq!(states(&app.open(&scan, warm.as_str())), [Corrected, Accepted, Skipped, Auto, Auto, Auto]);
}

#[test]
fn preferences_come_back_after_quitting() {
    let lab = Lab::new();
    let prefs = Preferences {
        keys: KeyPreset::Numpad,
        steps: fc_core::StepConvention { invert_density: true, ..Default::default() },
        lab: fc_core::LabConfig { step_density: 0.04, ..Default::default() },
        preview: fc_core::model::PreviewRendering::Cpu,
        before: fc_core::model::BeforeShows::Uncorrected,
    };
    {
        let app = lab.start();
        app.ok(Command::SetPreferences { preferences: prefs });
        app.engine.shutdown();
    }
    assert!(lab.dirs().config.join("preferences.json").is_file());
    let app = lab.start();
    app.ok(Command::Snapshot);
    assert_eq!(app.last(|e| if let Event::Preferences { preferences, .. } = e { Some(*preferences) } else { None }), Some(prefs));
}

#[test]
fn a_save_waits_for_the_last_change() {
    let lab = Lab::new();
    let folder = lab.folder("portra", 2);
    let app = lab.start();
    let (_, scan) = import(&app, &folder, None);
    app.open(&scan, "default");
    let variant = folder.join(".filmconv/variants/default.json");
    std::thread::sleep(AUTOSAVE_DELAY * 2);
    let saved = std::fs::metadata(&variant).unwrap().modified().unwrap();
    for _ in 0..5 {
        app.act(1, STEP_D);
        std::thread::sleep(AUTOSAVE_DELAY / 5);
    }
    assert_eq!(std::fs::metadata(&variant).unwrap().modified().unwrap(), saved, "not while keys are still coming");
    std::thread::sleep(AUTOSAVE_DELAY * 2);
    let text = std::fs::read_to_string(&variant).unwrap();
    assert!(text.contains("\"d\": 5"), "{text}");
}

#[test]
fn a_scan_removed_from_the_library_keeps_its_last_change() {
    let lab = Lab::new();
    let folder = lab.folder("portra", 2);
    let app = lab.start();
    let (roll, scan) = import(&app, &folder, None);
    // A second scan, so the roll stays.
    let other = lab.folder("portra again", 2);
    app.ok(Command::ImportScan { path: other, target: ImportTarget::ExistingRoll { roll }, setup: None, scan_date: None });
    app.open(&scan, "default");
    app.act(1, STEP_D);
    // At once, before its autosave: the core forgets the scan, and the change is written first.
    app.ok(Command::RemoveFromLibrary { target: RemoveTarget::Scan { scan } });
    let text = std::fs::read_to_string(folder.join(".filmconv/variants/default.json")).unwrap();
    assert!(text.contains("\"d\": 1"), "{text}");
}

/// The crash test's other process: edit, wait for the autosave, edit again, and wait to be killed.
fn crash_child(root: PathBuf) {
    let lab = Lab::at(root);
    let app = lab.start();
    let (_, scan) = import(&app, &lab.root.join("scans/crash"), None);
    app.open(&scan, "default");
    app.act(1, Action::Accept);
    std::thread::sleep(AUTOSAVE_DELAY * 3);
    println!("saved");
    app.act(2, Action::ToggleSkip);
    println!("unsaved");
    loop {
        std::thread::sleep(Duration::from_secs(1));
    }
}

#[test]
fn a_killed_engine_comes_back_with_its_last_autosave() {
    if let Some(root) = std::env::var_os("FC_ENGINE_CRASH") {
        return crash_child(PathBuf::from(root));
    }
    let lab = Lab::new();
    lab.folder("crash", 3);
    let mut child = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "a_killed_engine_comes_back_with_its_last_autosave", "--nocapture", "--test-threads=1"])
        .env("FC_ENGINE_CRASH", &lab.root)
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let lines = BufReader::new(child.stdout.take().unwrap()).lines();
    for line in lines {
        if line.unwrap().trim() == "unsaved" {
            break;
        }
    }
    // SIGKILL on Unix: no chance to save (NFR-REL-01).
    child.kill().unwrap();
    child.wait().unwrap();

    let app = lab.start();
    let (rolls, _) = app.library();
    let scan = rolls[0].scans[0].id.clone();
    let opened = app.open(&scan, "default");
    assert_eq!(states(&opened), [FrameState::Accepted, FrameState::Auto, FrameState::Auto], "the skip came after the last save");
}

/// M0's `roll.json` (SPEC §9.6's v1 example, cut down).
const M0_ROLL: &str = r#"{
  "schemaVersion": 1,
  "roll": { "name": "2026-09 Portra 400", "filmType": "c41", "stock": "Kodak Portra 400" },
  "base": { "mode": "auto", "rgb": [0.842, 0.463, 0.271] },
  "levels": { "mode": "roll", "clipLow": 0.002, "clipHigh": 0.001, "roll": null },
  "grid": { "pageSize": 6, "activeFrame": 2 },
  "frames": [
    { "id": "f001", "file": "DSC_0001.NEF", "index": 1, "state": "accepted", "lab": { "d": 2, "c": 0, "m": -1, "y": 1, "k": 0 } },
    { "id": "f002", "file": "DSC_0002.NEF", "index": 2, "state": "skipped" }
  ]
}"#;

#[test]
fn an_m0_folder_migrates_without_losing_state() {
    let lab = Lab::new();
    let folder = lab.folder("m0", 2);
    std::fs::create_dir_all(folder.join(".filmconv")).unwrap();
    std::fs::write(folder.join(".filmconv/roll.json"), M0_ROLL).unwrap();
    let app = lab.start();
    let (roll, scan) = import(&app, &folder, None);
    let (rolls, _) = app.library();
    let entry = rolls.iter().find(|r| r.meta.id == roll).unwrap();
    assert_eq!(entry.meta.name, "2026-09 Portra 400");
    assert_eq!(entry.meta.stock.as_ref().map(|s| s.id.as_str()), Some("kodak-portra-400"));
    let opened = app.open(&scan, "default");
    assert_eq!(states(&opened), [FrameState::Accepted, FrameState::Skipped]);
    assert_eq!((opened.frames[0].edit.lab.d, opened.frames[0].edit.lab.m), (2, -1));
    assert_eq!(opened.variant.strip.active_frame, 2);
    assert!(folder.join(".filmconv/roll.json.v1").exists(), "M0's file is kept");
    assert!(folder.join(".filmconv/scan.json").exists());
}

#[cfg(unix)]
#[test]
fn a_read_only_folder_saves_to_the_data_directory() {
    use std::os::unix::fs::PermissionsExt;
    let lab = Lab::new();
    let folder = lab.folder("archive", 2);
    let mode = |m| std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(m)).unwrap();
    mode(0o555);
    if std::fs::write(folder.join("probe"), b"").is_ok() {
        eprintln!("skipped: permissions aren't enforced here (running as root?)");
        return;
    }
    let scan = {
        let app = lab.start();
        let (_, scan) = import(&app, &folder, None);
        app.open(&scan, "default");
        app.act(2, Action::Accept);
        app.engine.shutdown();
        scan
    };
    assert!(!folder.join(".filmconv").exists(), "nothing was written into the folder");
    let app = lab.start();
    let opened = app.open(&scan, "default");
    assert_eq!(states(&opened), [FrameState::Auto, FrameState::Accepted]);
    mode(0o755);
}

#[test]
fn a_scan_folder_carries_its_roll_to_another_library() {
    let lab = Lab::new();
    let folder = lab.folder("travels", 2);
    let (roll, scan) = {
        let app = lab.start();
        let (roll, scan) = import(&app, &folder, None);
        app.ok(Command::UpdateRollMeta { roll: roll.clone(), patch: RollPatch { notes: Some("Lisbon".into()), ..Default::default() } });
        app.open(&scan, "default");
        app.act(1, Action::Accept);
        app.engine.shutdown();
        (roll, scan)
    };
    let scan_json = std::fs::read_to_string(folder.join(".filmconv/scan.json")).unwrap();
    assert!(scan_json.contains(roll.as_str()) && scan_json.contains("Lisbon"), "{scan_json}");

    // A new library on another machine: the folder brings its roll back (FR-LIB-12).
    let other = Lab::new();
    let app = other.start();
    let (again, same_scan) = import(&app, &folder, None);
    assert_eq!((again, same_scan.clone()), (roll, scan));
    let (rolls, _) = app.library();
    assert_eq!(rolls[0].meta.notes, "Lisbon");
    assert_eq!(states(&app.open(&same_scan, "default")), [FrameState::Accepted, FrameState::Auto]);
    assert_eq!(app.send(Command::ImportScan { path: folder, target: ImportTarget::NewRoll { meta: RollMeta::new("".into(), "") }, setup: None, scan_date: None }), Err(CommandError::AlreadyInLibrary { scan: same_scan }));
}

#[test]
fn a_missing_folder_is_offline_and_comes_back() {
    let lab = Lab::new();
    let folder = lab.folder("drive", 1);
    let scan = {
        let app = lab.start();
        let (_, scan) = import(&app, &folder, None);
        app.engine.shutdown();
        scan
    };
    let moved = lab.root.join("unplugged");
    std::fs::rename(&folder, &moved).unwrap();
    let app = lab.start();
    app.ok(Command::Snapshot);
    assert_eq!(app.last(|e| if let Event::Library { offline, .. } = e { Some(offline.clone()) } else { None }), Some(vec![scan.clone()]));
    assert_eq!(app.send(Command::OpenScan { scan: scan.clone(), variant: VariantId::first() }), Err(CommandError::Offline { scan: scan.clone() }));
    // The drive is back.
    std::fs::rename(&moved, &folder).unwrap();
    app.ok(Command::CheckScan { scan: scan.clone() });
    assert!(app.send(Command::OpenScan { scan, variant: VariantId::first() }).is_ok());
}
