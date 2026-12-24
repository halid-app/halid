//! The engine against real files: saves, crashes, migrations, read-only and moved folders.

mod common;

use std::hash::{Hash, Hasher};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use common::App;
use halid_core::geometry::Crop;
use halid_core::model::{
    FrameId, FrameState, Pick, Process, RollEntry, RollId, RollMeta, ScanId, ShotDates, Stock,
    VariantId,
};
use halid_core::synth::SyntheticFilm;
use halid_core::{LabControl, RgbImage};
use halid_engine::{state_problem, Dirs, Engine, AUTOSAVE_DELAY};
use halid_io::dng::{Cfa, Synthetic};
use halid_state::export::ExportOffer;
use halid_state::jobs::JobState;
use halid_state::*;

/// A user's machine: the app's directories and a folder of scans.
struct Lab {
    _root: Option<tempfile::TempDir>,
    root: PathBuf,
}

impl Lab {
    fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().to_owned();
        Self {
            _root: Some(tmp),
            root,
        }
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
        App::start(self.dirs())
    }
}

impl App {
    fn act(&self, frame: u32, action: Action) {
        self.ok(Command::ApplyAction {
            frame: FrameId::for_index(frame),
            action,
            moves_to: None,
        });
    }

    fn library(&self) -> (Vec<RollEntry>, Vec<Stock>) {
        self.ok(Command::Snapshot);
        self.last(|e| match e {
            Event::Library {
                rolls,
                custom_stocks,
                ..
            } => Some((rolls.clone(), custom_stocks.clone())),
            _ => None,
        })
        .unwrap()
    }

    /// Once its frames have converted, or failed to: an accept waits for that (§5.3).
    fn open(&self, scan: &ScanId, variant: &str) -> ScanSnapshot {
        self.ok(Command::OpenScan {
            scan: scan.clone(),
            variant: variant.into(),
        });
        assert!(self.engine.wait_idle(Duration::from_secs(60)).unwrap());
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
    meta.shot = ShotDates {
        start: Some("2026-09-20".parse().unwrap()),
        end: None,
    };
    let target = ImportTarget::NewRoll { meta };
    // Keep: a folder with settings comes back with them, as the person would choose.
    match app.ok(Command::ImportScan {
        settings: Some(SettingsChoice::Keep),
        path: folder.to_owned(),
        target,
        setup: None,
        recipe: None,
        scan_date: None,
        upside_down: false,
    }) {
        Reply::Imported { roll, scan } => (roll, scan),
        other => panic!("{other:?}"),
    }
}

/// Windows won't while a file in it is open, and the workers read RAWs for a moment: so retry.
fn move_folder(from: impl AsRef<Path>, to: impl AsRef<Path>) {
    let (from, to) = (from.as_ref(), to.as_ref());
    let start = Instant::now();
    loop {
        match std::fs::rename(from, to) {
            Ok(()) => return,
            Err(e)
                if e.kind() == std::io::ErrorKind::PermissionDenied
                    && start.elapsed() < Duration::from_secs(10) =>
            {
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(e) => panic!("{} → {}: {e}", from.display(), to.display()),
        }
    }
}

const STEP_D: Action = Action::Step {
    control: LabControl::D,
    direction: Direction::Increase,
    coarse: false,
    run: None,
};

fn states(s: &ScanSnapshot) -> Vec<FrameState> {
    s.frames.iter().map(|f| f.edit.state).collect()
}

#[test]
fn everything_comes_back_after_quitting() {
    let lab = Lab::new();
    let folder = lab.folder("ektar", 6);
    let (roll, scan, warm) = {
        let app = lab.start();
        let listing = app.listing(&folder).unwrap();
        assert_eq!(
            listing.files,
            [
                "DSC_0001.NEF",
                "DSC_0002.NEF",
                "DSC_0003.NEF",
                "DSC_0004.NEF",
                "DSC_0005.NEF",
                "DSC_0006.NEF"
            ]
        );
        let stock = match app.ok(Command::AddCustomStock {
            name: "Rollei Retro 80S".into(),
            process: Process::Bw,
            iso: Some(80),
        }) {
            Reply::Stock { stock } => stock,
            other => panic!("{other:?}"),
        };
        let (roll, scan) = import(&app, &folder, Some(stock));
        app.open(&scan, "default");
        app.act(1, STEP_D);
        app.act(2, Action::Accept);
        app.act(3, Action::ToggleSkip);
        app.ok(Command::SetActiveFrame {
            frame: FrameId::for_index(3),
        });
        let warm = match app.ok(Command::CreateVariant {
            scan: scan.clone(),
            from: VariantSource::Duplicate {
                variant: VariantId::first(),
            },
            name: Some("warm".into()),
        }) {
            Reply::VariantCreated { variant } => variant,
            other => panic!("{other:?}"),
        };
        app.ok(Command::SetPick {
            roll: roll.clone(),
            pick: Pick {
                scan: scan.clone(),
                variant: warm.clone(),
            },
        });
        app.engine.shutdown();
        (roll, scan, warm)
    };

    let app = lab.start();
    let (rolls, stocks) = app.library();
    assert_eq!(rolls.len(), 1);
    assert_eq!(rolls[0].meta.id, roll);
    assert_eq!(rolls[0].meta.name, "Rollei Retro 80S · Sep 2026");
    assert_eq!(
        rolls[0].pick,
        Some(Pick {
            scan: scan.clone(),
            variant: warm.clone()
        })
    );
    assert_eq!(
        stocks.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(),
        ["Rollei Retro 80S"]
    );
    let opened = app.open(&scan, "default");
    use FrameState::*;
    assert_eq!(
        states(&opened),
        [Corrected, Accepted, Skipped, Auto, Auto, Auto]
    );
    assert_eq!(opened.frames[0].edit.lab.d, 1);
    assert_eq!(
        opened.variant.strip.active_frame, 3,
        "the strip position (FR-DATA-04)"
    );
    assert_eq!(
        states(&app.open(&scan, warm.as_str())),
        [Corrected, Accepted, Skipped, Auto, Auto, Auto]
    );
}

#[test]
fn preferences_come_back_after_quitting() {
    let lab = Lab::new();
    let prefs = Preferences {
        keys: KeyPreset::Numpad,
        steps: halid_core::StepConvention {
            invert_density: true,
            ..Default::default()
        },
        lab: halid_core::LabConfig {
            step_density: 0.04,
            ..Default::default()
        },
        preview: halid_core::model::PreviewRendering::Cpu,
        before: halid_core::model::BeforeShows::Uncorrected,
        theme: halid_core::model::Theme::HighContrast,
        ui_scale: halid_core::model::UiScale(150),
        edit_filmstrip: false,
        welcome_seen: true,
        skip_blanks: false,
        teach_from_placed: true,
        check_updates: true,
        last_version: Some("0.1.0".into()),
        // A preset is chosen only when there is one (FR-EXP-08).
        export_preset: None,
        // The export settings too (§6.9).
        export: halid_core::model::ExportSettings {
            format: halid_core::model::ExportFormat::Jpeg,
            destination: halid_core::model::Destination::Folder,
            folder: Some("/Volumes/Prints/film".into()),
            template: "{roll}_{frame:02}".into(),
            ..Default::default()
        },
    };
    {
        let app = lab.start();
        app.ok(Command::SetPreferences {
            preferences: prefs.clone(),
        });
        app.engine.shutdown();
    }
    assert!(lab.dirs().config.join("preferences.json").is_file());
    let app = lab.start();
    app.ok(Command::Snapshot);
    assert_eq!(
        app.last(|e| if let Event::Preferences { preferences, .. } = e {
            Some(preferences.clone())
        } else {
            None
        }),
        Some(prefs)
    );
}

#[test]
fn the_key_map_comes_back_after_quitting_and_goes_out_and_in_through_a_file() {
    let lab = Lab::new();
    let overrides = vec![halid_core::model::KeyOverride {
        preset: KeyPreset::Letters,
        scope: "edit".into(),
        command: "edit.crop".into(),
        args: None,
        keys: vec!["Shift+C".into()],
    }];
    let exported = lab.root.join("halid keys.json");
    {
        let app = lab.start();
        app.ok(Command::SetKeyMap {
            overrides: overrides.clone(),
        });
        assert_eq!(
            app.ok(Command::ExportKeyMap {
                path: exported.clone()
            }),
            Reply::Done
        );
        app.engine.shutdown();
    }
    assert!(lab.dirs().config.join("keymap.json").is_file());
    let app = lab.start();
    app.ok(Command::Snapshot);
    assert_eq!(
        app.last(|e| if let Event::KeyMap { overrides } = e {
            Some(overrides.clone())
        } else {
            None
        }),
        Some(overrides.clone())
    );

    // Read back, it's the same; reading changes nothing until the UI sends it.
    app.ok(Command::SetKeyMap { overrides: vec![] });
    assert_eq!(
        app.ok(Command::ReadKeyMap {
            path: exported.clone()
        }),
        Reply::KeyMap { overrides }
    );
    assert!(
        !lab.root.join("halid keys.json.bak").exists(),
        "an export is the user's file: no backup beside it"
    );

    // A file that isn't a key map, one that isn't there, a folder that isn't there.
    std::fs::write(lab.root.join("notes.json"), b"{ not json").unwrap();
    let refused =
        |r: Result<Reply, CommandError>| matches!(r, Err(CommandError::UnreadableState { .. }));
    assert!(refused(app.send(Command::ReadKeyMap {
        path: lab.root.join("notes.json")
    })));
    assert!(refused(app.send(Command::ReadKeyMap {
        path: lab.root.join("gone.json")
    })));
    let nowhere = lab.root.join("no such folder").join("keys.json");
    assert_eq!(
        app.send(Command::ExportKeyMap {
            path: nowhere.clone()
        }),
        Err(CommandError::NotWritten {
            file: nowhere,
            problem: FileProblem::NotFound
        })
    );
}

#[test]
fn recipes_come_back_after_quitting_and_a_variant_keeps_its_copy() {
    let lab = Lab::new();
    let folder = lab.folder("portra", 2);
    let steps = halid_core::LabCorrection {
        d: 1,
        ..Default::default()
    };
    let portra = halid_core::model::stock::catalog()
        .iter()
        .find(|c| c.id == "kodak-portra-400")
        .unwrap()
        .stock();
    let scan = {
        let app = lab.start();
        let (_, scan) = import(&app, &folder, Some(portra));
        app.open(&scan, "default");
        app.act(1, STEP_D);
        app.ok(Command::CreateRecipe {
            name: "LED panel".into(),
            from: FrameId::for_index(1),
        });
        app.ok(Command::SetVariantRecipe {
            scan: scan.clone(),
            variant: "default".into(),
            recipe: Some("LED panel".into()),
        });
        app.engine.shutdown();
        scan
    };
    assert!(lab.dirs().config.join("recipes.json").is_file());
    let app = lab.start();
    app.ok(Command::Snapshot);
    let (recipes, by_stock) = app
        .last(|e| {
            if let Event::Recipes { recipes, by_stock } = e {
                Some((recipes.clone(), by_stock.clone()))
            } else {
                None
            }
        })
        .unwrap();
    assert_eq!(
        recipes,
        [halid_core::model::Recipe {
            name: "LED panel".into(),
            steps
        }]
    );
    assert_eq!(
        by_stock.get("kodak-portra-400").map(String::as_str),
        Some("LED panel")
    );
    // Deleted from the library, it stays with the roll that used it.
    app.ok(Command::DeleteRecipe {
        recipe: "LED panel".into(),
    });
    assert_eq!(
        app.open(&scan, "default").variant.recipe.map(|r| r.steps),
        Some(steps)
    );
}

#[test]
fn export_presets_and_the_chosen_one_come_back_after_quitting() {
    let lab = Lab::new();
    {
        let app = lab.start();
        let mut prefs = Preferences::default();
        prefs.export.format = halid_core::model::ExportFormat::Jpeg;
        app.ok(Command::SetPreferences { preferences: prefs });
        app.ok(Command::CreateExportPreset { name: "Web".into() });
        app.engine.shutdown();
    }
    assert!(lab.dirs().config.join("export-presets.json").is_file());
    let app = lab.start();
    app.ok(Command::Snapshot);
    let presets = app
        .last(|e| {
            if let Event::ExportPresets { presets, changed } = e {
                Some((presets.clone(), *changed))
            } else {
                None
            }
        })
        .unwrap();
    assert_eq!(
        (
            presets.0.len(),
            presets.0[0].name.as_str(),
            presets.0[0].settings.format,
            presets.1
        ),
        (1, "Web", halid_core::model::ExportFormat::Jpeg, false)
    );
    let chosen = app
        .last(|e| {
            if let Event::Preferences { preferences, .. } = e {
                Some(preferences.export_preset.clone())
            } else {
                None
            }
        })
        .unwrap();
    assert_eq!(chosen.as_deref(), Some("Web"));
}

#[test]
fn a_save_waits_for_the_last_change() {
    let lab = Lab::new();
    let folder = lab.folder("portra", 2);
    let app = lab.start();
    let (_, scan) = import(&app, &folder, None);
    app.open(&scan, "default");
    let variant = folder.join(".halid/variants/default.json");
    // The import's save, however late a busy machine makes it, then quiet: nothing else due.
    eventually(|| variant.exists().then_some(())).expect("the import's state saved");
    std::thread::sleep(AUTOSAVE_DELAY * 2);
    let saved = std::fs::metadata(&variant).unwrap().modified().unwrap();
    for _ in 0..5 {
        app.act(1, STEP_D);
        std::thread::sleep(AUTOSAVE_DELAY / 5);
    }
    assert_eq!(
        std::fs::metadata(&variant).unwrap().modified().unwrap(),
        saved,
        "not while keys are still coming"
    );
    saved_with(&variant, "\"d\": 5");
}

#[test]
fn a_scan_removed_from_the_library_keeps_its_last_change() {
    let lab = Lab::new();
    let folder = lab.folder("portra", 2);
    let app = lab.start();
    let (roll, scan) = import(&app, &folder, None);
    // A second scan, so the roll stays.
    let other = lab.folder("portra again", 2);
    app.ok(Command::ImportScan {
        settings: None,
        path: other,
        target: ImportTarget::ExistingRoll { roll },
        setup: None,
        recipe: None,
        scan_date: None,
        upside_down: false,
    });
    app.open(&scan, "default");
    app.act(1, STEP_D);
    // At once, before its autosave: the core forgets the scan, and the change is written first.
    app.ok(Command::RemoveFromLibrary {
        target: RemoveTarget::Scan { scan },
        apply: true,
    });
    let text = std::fs::read_to_string(folder.join(".halid/variants/default.json")).unwrap();
    assert!(text.contains("\"d\": 1"), "{text}");
}

/// The crash test's other process: edit, wait for the autosave, edit again, and wait to be killed.
fn crash_child(root: PathBuf) {
    let lab = Lab::at(root);
    let app = lab.start();
    let (_, scan) = import(&app, &lab.root.join("scans/crash"), None);
    app.open(&scan, "default");
    app.act(1, Action::Accept);
    saved_with(
        &lab.root.join("scans/crash/.halid/variants/default.json"),
        "accepted",
    );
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
        .args([
            "--exact",
            "a_killed_engine_comes_back_with_its_last_autosave",
            "--nocapture",
            "--test-threads=1",
        ])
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
    assert_eq!(
        states(&opened),
        [FrameState::Accepted, FrameState::Auto, FrameState::Auto],
        "the skip came after the last save"
    );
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
    assert_eq!(
        entry.meta.stock.as_ref().map(|s| s.id.as_str()),
        Some("kodak-portra-400")
    );
    let opened = app.open(&scan, "default");
    assert_eq!(states(&opened), [FrameState::Accepted, FrameState::Skipped]);
    assert_eq!(
        (opened.frames[0].edit.lab.d, opened.frames[0].edit.lab.m),
        (2, -1)
    );
    assert_eq!(opened.variant.strip.active_frame, 2);
    assert!(
        folder.join(".halid/roll.json.v1").exists(),
        "M0's file is kept"
    );
    assert!(folder.join(".halid/scan.json").exists());
    assert!(!folder.join(".filmconv").exists(), "moved to the new name");
}

/// Its `.filmconv` is read, and its next save moves it to `.halid`, with everything in it.
#[test]
fn a_scan_saved_under_the_old_name_keeps_its_state() {
    let lab = Lab::new();
    let folder = lab.folder("portra", 2);
    let scan = {
        let app = lab.start();
        let (_, scan) = import(&app, &folder, None);
        app.open(&scan, "default");
        app.act(1, STEP_D);
        app.engine.shutdown();
        scan
    };
    move_folder(folder.join(".halid"), folder.join(".filmconv"));
    let app = lab.start();
    assert_eq!(
        app.open(&scan, "default").frames[0].edit.lab.d,
        1,
        "read from .filmconv"
    );
    app.act(2, Action::Accept);
    let saved = saved_with(&folder.join(".halid/variants/default.json"), "accepted");
    assert!(!folder.join(".filmconv").exists());
    assert!(saved.contains("\"d\": 1"), "{saved}");
    assert!(
        folder.join(".halid/variants/default.json.bak").exists(),
        "its .bak moved with it"
    );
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
    assert!(
        !folder.join(".halid").exists(),
        "nothing was written into the folder"
    );
    let app = lab.start();
    let opened = app.open(&scan, "default");
    assert_eq!(states(&opened), [FrameState::Auto, FrameState::Accepted]);
    mode(0o755);
}

/// Two copies would each write the whole library over the other's changes.
#[test]
fn a_second_engine_on_the_same_library_doesnt_start() {
    let lab = Lab::new();
    let first = lab.start();
    let second = halid_engine::Engine::start(lab.dirs(), |_| {});
    assert!(
        matches!(second, Err(halid_io::StoreError::InUse { .. })),
        "{:?}",
        second.err()
    );
    first.engine.shutdown();
    drop(first);
    lab.start();
}

/// It would come back when the scan is read again: it stays, and the user is told.
#[cfg(unix)]
#[test]
fn a_variant_a_read_only_folder_keeps_stays() {
    use std::os::unix::fs::PermissionsExt;
    let lab = Lab::new();
    let folder = lab.folder("archive", 2);
    let (scan, warm) = {
        let app = lab.start();
        let (_, scan) = import(&app, &folder, None);
        let warm = match app.ok(Command::CreateVariant {
            scan: scan.clone(),
            from: VariantSource::Auto,
            name: Some("warm".into()),
        }) {
            Reply::VariantCreated { variant } => variant,
            other => panic!("{other:?}"),
        };
        app.engine.shutdown();
        (scan, warm)
    };
    let variants = folder.join(".halid/variants");
    let mode = |m| std::fs::set_permissions(&variants, std::fs::Permissions::from_mode(m)).unwrap();
    mode(0o555);
    if std::fs::write(variants.join("probe"), b"").is_ok() {
        eprintln!("skipped: permissions aren't enforced here (running as root?)");
        return;
    }
    let get = |app: &App| {
        app.send(Command::GetVariant {
            scan: scan.clone(),
            variant: warm.clone(),
        })
    };
    {
        let app = lab.start();
        app.ok(Command::DeleteVariant {
            scan: scan.clone(),
            variant: warm.clone(),
            apply: true,
        });
        let problem = app.wait_for(|e| match e {
            Event::VariantNotDeleted {
                variant, problem, ..
            } if variant == &warm => Some(problem.clone()),
            _ => None,
        });
        assert_eq!(
            problem,
            SaveProblem::File {
                problem: FileProblem::ReadOnly
            }
        );
        assert!(get(&app).is_ok(), "still there");
        app.engine.shutdown();
    }
    // As it is after a restart.
    let app = lab.start();
    assert!(get(&app).is_ok());
    mode(0o755);
}

#[test]
fn a_scan_folder_carries_its_roll_to_another_library() {
    let lab = Lab::new();
    let folder = lab.folder("travels", 2);
    let (roll, scan) = {
        let app = lab.start();
        let (roll, scan) = import(&app, &folder, None);
        app.ok(Command::UpdateRollMeta {
            roll: roll.clone(),
            patch: RollPatch {
                notes: Some("Lisbon".into()),
                ..Default::default()
            },
        });
        app.open(&scan, "default");
        app.act(1, Action::Accept);
        app.engine.shutdown();
        (roll, scan)
    };
    let scan_json = std::fs::read_to_string(folder.join(".halid/scan.json")).unwrap();
    assert!(
        scan_json.contains(roll.as_str()) && scan_json.contains("Lisbon"),
        "{scan_json}"
    );

    // A new library on another machine: the folder brings its roll back (FR-LIB-12).
    let other = Lab::new();
    let app = other.start();
    let (again, same_scan) = import(&app, &folder, None);
    assert_eq!((again, same_scan.clone()), (roll, scan));
    let (rolls, _) = app.library();
    assert_eq!(rolls[0].meta.notes, "Lisbon");
    assert_eq!(
        states(&app.open(&same_scan, "default")),
        [FrameState::Accepted, FrameState::Auto]
    );
    assert_eq!(
        app.send(Command::ImportScan {
            settings: Some(SettingsChoice::Keep),
            path: folder,
            target: ImportTarget::NewRoll {
                meta: RollMeta::new("".into(), "")
            },
            setup: None,
            recipe: None,
            scan_date: None,
            upside_down: false,
        }),
        Err(CommandError::AlreadyInLibrary { scan: same_scan })
    );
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
    move_folder(&folder, &moved);
    let app = lab.start();
    app.ok(Command::Snapshot);
    assert_eq!(
        app.last(|e| if let Event::Library { offline, .. } = e {
            Some(offline.clone())
        } else {
            None
        }),
        Some(vec![scan.clone()])
    );
    assert_eq!(
        app.send(Command::OpenScan {
            scan: scan.clone(),
            variant: VariantId::first()
        }),
        Err(CommandError::Offline { scan: scan.clone() })
    );
    // The drive is back.
    move_folder(&moved, &folder);
    app.check_scans();
    assert!(app
        .send(Command::OpenScan {
            scan,
            variant: VariantId::first()
        })
        .is_ok());
}

// ---- offline scans and "Locate…" (FR-LIB-11) -------------------------------

impl App {
    fn offline(&self) -> Vec<ScanId> {
        self.ok(Command::Snapshot);
        let mut offline = self
            .last(|e| {
                if let Event::Library { offline, .. } = e {
                    Some(offline.clone())
                } else {
                    None
                }
            })
            .unwrap();
        offline.sort();
        offline
    }

    fn relink(&self, scan: &ScanId, path: &Path) -> Result<Reply, CommandError> {
        self.send(Command::RelinkScan {
            scan: scan.clone(),
            path: path.to_owned(),
        })
    }

    fn path_of(&self, scan: &ScanId) -> PathBuf {
        self.library()
            .0
            .into_iter()
            .flat_map(|r| r.scans)
            .find(|s| &s.id == scan)
            .unwrap()
            .path
    }
}

/// Once its autosave is surely done: for what must *not* have been saved.
fn saved_variant(folder: &Path) -> String {
    std::thread::sleep(AUTOSAVE_DELAY * 3);
    std::fs::read_to_string(folder.join(".halid/variants/default.json")).unwrap_or_default()
}

/// Waiting for its autosave as long as a slow machine may take, and no longer.
fn saved_with(path: &Path, wanted: &str) -> String {
    eventually(|| {
        std::fs::read_to_string(path)
            .ok()
            .filter(|t| t.contains(wanted))
    })
    .unwrap_or_else(|| {
        panic!(
            "{} never held {wanted}: {}",
            path.display(),
            std::fs::read_to_string(path).unwrap_or_default()
        )
    })
}

/// `f`'s answer as soon as it has one, within 10 s.
fn eventually<T>(f: impl Fn() -> Option<T>) -> Option<T> {
    let until = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(t) = f() {
            return Some(t);
        }
        if Instant::now() > until {
            return None;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_moved_scan_is_relinked_with_all_its_settings() {
    let lab = Lab::new();
    let folder = lab.folder("portra", 2);
    let app = lab.start();
    let (_, scan) = import(&app, &folder, None);
    app.open(&scan, "default");
    app.act(1, STEP_D);
    app.act(2, Action::Accept);
    app.ok(Command::CloseScan);
    // Moved while the app runs: offline once it looks again (the window got focus).
    let moved = lab.root.join("elsewhere/portra");
    std::fs::create_dir_all(moved.parent().unwrap()).unwrap();
    move_folder(&folder, &moved);
    app.check_scans();
    assert_eq!(app.offline(), std::slice::from_ref(&scan));
    assert_eq!(
        app.relink(&scan, &moved),
        Ok(Reply::Relinked {
            scan: scan.clone(),
            others: vec![],
            wrote_state: false
        })
    );
    assert!(app.offline().is_empty());
    assert_eq!(app.path_of(&scan), moved);
    let opened = app.open(&scan, "default");
    assert_eq!(
        states(&opened),
        [FrameState::Corrected, FrameState::Accepted]
    );
    assert_eq!(opened.frames[0].edit.lab.d, 1);
}

#[test]
fn after_a_relink_the_other_scans_on_a_renamed_drive_follow() {
    let lab = Lab::new();
    let a = lab.folder("ARCHIVE-02/2026/trix", 2);
    let b = lab.folder("ARCHIVE-02/2026/gold", 2);
    let (scan_a, scan_b) = {
        let app = lab.start();
        let (_, a) = import(&app, &a, None);
        let (_, b) = import(&app, &b, None);
        app.engine.shutdown();
        (a, b)
    };
    let drive = lab.root.join("scans/ARCHIVE-2026");
    move_folder(lab.root.join("scans/ARCHIVE-02"), &drive);
    let app = lab.start();
    let mut both = vec![scan_a.clone(), scan_b.clone()];
    both.sort();
    assert_eq!(app.offline(), both);
    let reply = app.relink(&scan_a, &drive.join("2026/trix"));
    assert_eq!(
        reply,
        Ok(Reply::Relinked {
            scan: scan_a.clone(),
            others: vec![scan_b.clone()],
            wrote_state: false
        })
    );
    assert!(app.offline().is_empty());
    assert_eq!(app.path_of(&scan_b), drive.join("2026/gold"));
    // And they stay found after a restart.
    app.engine.shutdown();
    assert!(lab.start().offline().is_empty());
}

#[test]
fn a_folder_that_holds_another_scan_is_refused() {
    let lab = Lab::new();
    let a = lab.folder("trix", 3);
    let b = lab.folder("hp5", 2);
    let app = lab.start();
    let (_, scan_a) = import(&app, &a, None);
    let (_, scan_b) = import(&app, &b, None);
    app.ok(Command::CloseScan); // everything saved
    move_folder(&a, lab.root.join("unplugged"));
    app.check_scans();
    match app.relink(&scan_a, &b) {
        Err(CommandError::NotThisScan { expected, found }) => {
            assert_eq!((expected.scan, expected.files), (Some(scan_a.clone()), 3));
            assert_eq!((found.scan, found.files), (Some(scan_b), 2));
            assert!(found.roll.is_some());
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(
        app.offline(),
        std::slice::from_ref(&scan_a),
        "still offline"
    );
    assert_eq!(app.path_of(&scan_a), a);
}

#[test]
fn a_folder_of_its_raw_files_only_is_relinked_and_gets_the_scans_state() {
    let lab = Lab::new();
    let folder = lab.folder("portra", 2);
    let app = lab.start();
    let (_, scan) = import(&app, &folder, None);
    app.open(&scan, "default");
    app.act(1, STEP_D);
    app.ok(Command::CloseScan);
    // Copied without its `.halid`, and the original gone.
    let copy = lab.root.join("usb/portra");
    std::fs::create_dir_all(&copy).unwrap();
    for i in 1..=2 {
        std::fs::copy(
            folder.join(format!("DSC_{i:04}.NEF")),
            copy.join(format!("DSC_{i:04}.NEF")),
        )
        .unwrap();
    }
    std::fs::remove_dir_all(&folder).unwrap();
    app.check_scans();
    assert_eq!(
        app.relink(&scan, &copy),
        Ok(Reply::Relinked {
            scan: scan.clone(),
            others: vec![],
            wrote_state: true
        })
    );
    saved_with(&copy.join(".halid/variants/default.json"), "\"d\": 1");
    assert!(copy.join(".halid/scan.json").is_file());
}

#[test]
fn raw_files_without_the_saved_state_the_library_has_not_got_are_refused() {
    let lab = Lab::new();
    let folder = lab.folder("portra", 2);
    let scan = {
        let app = lab.start();
        let (_, scan) = import(&app, &folder, None);
        app.engine.shutdown();
        scan
    };
    let copy = lab.root.join("usb/portra");
    std::fs::create_dir_all(&copy).unwrap();
    std::fs::copy(folder.join("DSC_0001.NEF"), copy.join("DSC_0001.NEF")).unwrap();
    std::fs::copy(folder.join("DSC_0002.NEF"), copy.join("DSC_0002.NEF")).unwrap();
    std::fs::remove_dir_all(&folder).unwrap();
    // A new session: the scan's files were never loaded.
    let app = lab.start();
    assert_eq!(
        app.relink(&scan, &copy),
        Err(CommandError::NoSavedState { scan: scan.clone() })
    );
    assert!(!copy.join(".halid").exists(), "nothing written");
}

#[test]
fn a_folder_gone_while_open_is_offline_and_comes_back_with_the_metadata_edited_meanwhile() {
    let lab = Lab::new();
    let folder = lab.folder("portra", 2);
    let app = lab.start();
    let (roll, scan) = import(&app, &folder, None);
    app.open(&scan, "default");
    let away = lab.root.join("unplugged");
    move_folder(&folder, &away);
    app.check_scans();
    assert_eq!(app.offline(), std::slice::from_ref(&scan));
    // Edits are refused, the roll's metadata isn't.
    let frame = FrameId::for_index(1);
    assert_eq!(
        app.send(Command::ApplyAction {
            frame: frame.clone(),
            action: STEP_D,
            moves_to: None,
        }),
        Err(CommandError::Offline { scan: scan.clone() })
    );
    app.ok(Command::UpdateRollMeta {
        roll,
        patch: RollPatch {
            notes: Some("Back from the lab".into()),
            ..Default::default()
        },
    });
    // Plugged in again: its files are the core's, and the folder gets the notes (§9.6).
    move_folder(&away, &folder);
    app.check_scans();
    assert!(app.offline().is_empty());
    app.act(1, STEP_D);
    saved_with(&folder.join(".halid/variants/default.json"), "\"d\": 1");
    let scan_json = std::fs::read_to_string(folder.join(".halid/scan.json")).unwrap();
    assert!(scan_json.contains("Back from the lab"), "{scan_json}");
}

/// #713: a key waits for no look; the folder is looked for after it, and the next edit is refused.
#[test]
fn an_edit_after_the_folder_went_is_kept_the_next_refused_and_no_folder_made() {
    let lab = Lab::new();
    let folder = lab.folder("portra", 2);
    let app = lab.start();
    let (_, scan) = import(&app, &folder, None);
    app.open(&scan, "default");
    let away = lab.root.join("unplugged");
    move_folder(&folder, &away);
    // No CheckScans: the window hasn't had focus since.
    app.act(1, STEP_D);
    assert!(app.engine.wait_idle(Duration::from_secs(60)).unwrap());
    assert_eq!(app.offline(), std::slice::from_ref(&scan));
    assert_eq!(
        app.send(Command::ApplyAction {
            frame: FrameId::for_index(1),
            action: STEP_D,
            moves_to: None,
        }),
        Err(CommandError::Offline { scan: scan.clone() })
    );
    std::thread::sleep(AUTOSAVE_DELAY * 3);
    assert!(!folder.exists(), "no folder made in its place");
    // Back: the edit made before it was found out is saved.
    move_folder(&away, &folder);
    app.check_scans();
    saved_with(&folder.join(".halid/variants/default.json"), "\"d\": 1");
}

#[test]
fn a_change_just_before_the_folder_went_is_saved_once_it_is_back_not_into_a_new_folder() {
    let lab = Lab::new();
    let folder = lab.folder("portra", 2);
    let app = lab.start();
    let (_, scan) = import(&app, &folder, None);
    app.open(&scan, "default");
    std::thread::sleep(AUTOSAVE_DELAY * 2);
    // The step's save is still to come when the folder goes.
    app.act(1, STEP_D);
    let away = lab.root.join("unplugged");
    move_folder(&folder, &away);
    std::thread::sleep(AUTOSAVE_DELAY * 3);
    assert!(!folder.exists(), "no folder made in its place");
    assert_eq!(app.offline(), std::slice::from_ref(&scan));
    assert!(
        !saved_variant(&away).contains("\"d\": 1"),
        "not saved anywhere yet"
    );
    // Back: the step is saved where the folder is.
    move_folder(&away, &folder);
    app.check_scans();
    assert!(app.offline().is_empty());
    saved_with(&folder.join(".halid/variants/default.json"), "\"d\": 1");
}

/// Another library's scan folder, saved: what another drive of the same name holds.
fn another_scan(lab: &Lab, name: &str) -> (PathBuf, ScanId) {
    let other = Lab::new();
    let folder = other.folder(name, 2);
    let app = other.start();
    let (_, scan) = import(&app, &folder, None);
    app.engine.shutdown();
    let to = lab.root.join("other-drive").join(name);
    std::fs::create_dir_all(to.parent().unwrap()).unwrap();
    move_folder(&folder, &to);
    (to, scan)
}

/// The scan a folder's saved state names.
fn saved_scan(folder: &Path) -> ScanId {
    halid_io::ScanStore::new(folder, None)
        .peek_scan()
        .unwrap()
        .unwrap()
        .scan
        .id
}

/// Whether `scan` came online in the batches after the first `from`.
fn came_online(app: &App, from: usize, scan: &ScanId) -> bool {
    app.batches
        .lock()
        .unwrap()
        .iter()
        .skip(from)
        .flat_map(|b| &b.events)
        .any(|e| matches!(e, Event::ScanStatus { scan: s, offline: false } if s == scan))
}

/// #480: another drive of the same name comes in: this scan stays offline, the other's untouched.
#[test]
fn a_loaded_scans_folder_back_with_another_scan_in_it_is_not_written_over() {
    let lab = Lab::new();
    let folder = lab.folder("CARD/roll-01", 2);
    let app = lab.start();
    let (_, scan) = import(&app, &folder, None);
    app.open(&scan, "default");
    app.act(1, STEP_D);
    app.ok(Command::CloseScan);
    move_folder(&folder, lab.root.join("unplugged"));
    app.check_scans();
    let (theirs, other) = another_scan(&lab, "roll-01");
    let their_variant =
        std::fs::read_to_string(theirs.join(".halid/variants/default.json")).unwrap();
    move_folder(&theirs, &folder);
    let from = app.batches.lock().unwrap().len();
    app.check_scans();
    assert_eq!(app.offline(), std::slice::from_ref(&scan));
    std::thread::sleep(AUTOSAVE_DELAY * 3);
    assert!(!came_online(&app, from, &scan), "never online");
    assert_eq!(saved_scan(&folder), other);
    assert_eq!(
        std::fs::read_to_string(folder.join(".halid/variants/default.json")).unwrap(),
        their_variant
    );
}

/// #480: folders swap while a change is due: it waits offline until "Locate…" finds its folder.
#[test]
fn a_change_still_to_save_when_folders_swap_is_not_written_over_the_other_scan() {
    let lab = Lab::new();
    let a = lab.folder("roll-01", 2);
    let b = lab.folder("roll-02", 2);
    let app = lab.start();
    let (_, mine) = import(&app, &a, None);
    let (_, theirs) = import(&app, &b, None);
    app.open(&mine, "default");
    std::thread::sleep(AUTOSAVE_DELAY * 2);
    app.act(1, STEP_D);
    // Swapped in the Finder, before the step's save.
    let aside = lab.root.join("scans/swapping");
    move_folder(&a, &aside);
    move_folder(&b, &a);
    move_folder(&aside, &b);
    assert!(
        !saved_variant(&a).contains("\"d\": 1"),
        "not written over the other scan's"
    );
    assert_eq!(saved_scan(&a), theirs);
    assert!(app.offline().contains(&mine));
    assert_eq!(
        app.relink(&mine, &b),
        Ok(Reply::Relinked {
            scan: mine.clone(),
            others: vec![],
            wrote_state: false
        })
    );
    saved_with(&b.join(".halid/variants/default.json"), "\"d\": 1");
    assert_eq!(saved_scan(&b), mine);
}

/// #480: edited offline while the other drive is in, saved only once its own drive is back.
#[test]
fn an_offline_scans_save_does_not_go_into_another_scan_found_where_it_was() {
    let lab = Lab::new();
    let folder = lab.folder("CARD/roll-01", 2);
    let app = lab.start();
    let (roll, scan) = import(&app, &folder, None);
    let away = lab.root.join("unplugged");
    move_folder(&folder, &away);
    app.check_scans();
    let (theirs, other) = another_scan(&lab, "roll-01");
    move_folder(&theirs, &folder);
    app.ok(Command::UpdateRollMeta {
        roll,
        patch: RollPatch {
            notes: Some("Back from the lab".into()),
            ..Default::default()
        },
    });
    std::thread::sleep(AUTOSAVE_DELAY * 3);
    assert_eq!(saved_scan(&folder), other);
    assert!(!std::fs::read_to_string(folder.join(".halid/scan.json"))
        .unwrap()
        .contains("Back from the lab"));
    assert_eq!(app.offline(), std::slice::from_ref(&scan));
    // Its own drive back in place of the other.
    move_folder(&folder, &theirs);
    move_folder(&away, &folder);
    app.check_scans();
    assert!(app.offline().is_empty());
    saved_with(&folder.join(".halid/scan.json"), "Back from the lab");
}

/// A roll never imported, at `folder`: RAW files of these names, and no saved state.
fn never_imported(folder: &Path, names: [&str; 2]) {
    std::fs::create_dir_all(folder).unwrap();
    for name in names {
        std::fs::write(folder.join(name), b"another raw").unwrap();
    }
}

/// #526: another drive of the same name, its roll never imported: this scan stays offline.
#[test]
fn a_loaded_scans_folder_back_with_other_raw_files_and_no_state_is_not_taken() {
    let lab = Lab::new();
    let folder = lab.folder("CARD/roll-01", 2);
    let app = lab.start();
    let (_, scan) = import(&app, &folder, None);
    app.open(&scan, "default");
    app.act(1, STEP_D);
    app.ok(Command::CloseScan);
    let away = lab.root.join("unplugged");
    move_folder(&folder, &away);
    app.check_scans();
    never_imported(&folder, ["IMG_0001.CR3", "IMG_0002.CR3"]);
    let from = app.batches.lock().unwrap().len();
    app.check_scans();
    assert_eq!(app.offline(), std::slice::from_ref(&scan));
    std::thread::sleep(AUTOSAVE_DELAY * 3);
    assert!(!came_online(&app, from, &scan), "never online");
    assert!(!folder.join(".halid").exists(), "nothing written there");
    // Its own drive back in place of the other.
    std::fs::remove_dir_all(&folder).unwrap();
    move_folder(&away, &folder);
    app.check_scans();
    assert!(app.offline().is_empty());
    saved_with(&folder.join(".halid/variants/default.json"), "\"d\": 1");
}

/// #526: folders reorganised while the scan is open: it goes offline until "Locate…" finds it.
#[test]
fn a_folder_of_other_raw_files_put_where_a_scans_was_takes_it_offline() {
    let lab = Lab::new();
    let folder = lab.folder("roll-01", 2);
    let app = lab.start();
    let (_, scan) = import(&app, &folder, None);
    app.open(&scan, "default");
    std::thread::sleep(AUTOSAVE_DELAY * 2);
    let moved = lab.root.join("scans/2026/roll-01");
    std::fs::create_dir_all(moved.parent().unwrap()).unwrap();
    move_folder(&folder, &moved);
    never_imported(&folder, ["IMG_0001.CR3", "IMG_0002.CR3"]);
    app.check_scans();
    assert_eq!(app.offline(), std::slice::from_ref(&scan));
    std::thread::sleep(AUTOSAVE_DELAY * 3);
    assert!(!folder.join(".halid").exists(), "nothing written there");
    assert_eq!(
        app.relink(&scan, &moved),
        Ok(Reply::Relinked {
            scan: scan.clone(),
            others: vec![],
            wrote_state: false
        })
    );
    assert!(app.offline().is_empty());
}

/// #568: another roll's folder, never imported, put where the scan's was while a change is due.
#[test]
fn a_change_still_to_save_when_a_folder_of_other_raw_files_takes_its_place_isnt_written_there() {
    let lab = Lab::new();
    let folder = lab.folder("roll-01", 2);
    let app = lab.start();
    let (roll, scan) = import(&app, &folder, None);
    app.open(&scan, "default");
    std::thread::sleep(AUTOSAVE_DELAY * 2);
    // A variant's change and the scan's, both still to save when the folders move.
    app.act(1, STEP_D);
    app.ok(Command::UpdateRollMeta {
        roll,
        patch: RollPatch {
            notes: Some("Back from the lab".into()),
            ..Default::default()
        },
    });
    let moved = lab.root.join("scans/2026/roll-01");
    std::fs::create_dir_all(moved.parent().unwrap()).unwrap();
    move_folder(&folder, &moved);
    never_imported(&folder, ["IMG_0001.CR3", "IMG_0002.CR3"]);
    std::thread::sleep(AUTOSAVE_DELAY * 3);
    assert!(!folder.join(".halid").exists(), "nothing written there");
    app.check_scans();
    assert_eq!(app.offline(), std::slice::from_ref(&scan));
    assert_eq!(
        app.relink(&scan, &moved),
        Ok(Reply::Relinked {
            scan: scan.clone(),
            others: vec![],
            wrote_state: false
        })
    );
    saved_with(&moved.join(".halid/variants/default.json"), "\"d\": 1");
    saved_with(&moved.join(".halid/scan.json"), "Back from the lab");
}

/// Two DNGs named `DSC_0001.NEF` and `DSC_0002.NEF` in a new folder, captured at `hour`.
fn shot_at(folder: &Path, hour: u8, width: usize) {
    std::fs::create_dir_all(folder).unwrap();
    for i in 1..=2 {
        let grey = RgbImage::from_vec(width, 48, vec![[0.3; 3]; width * 48]);
        halid_io::dng::write_linear(
            &folder.join(format!("DSC_{i:04}.NEF")),
            &grey,
            &Synthetic {
                cfa: Cfa::Bayer,
                make: "Halid",
                model: "synthetic",
                captured: Some(&format!("2026:09:20 {hour:02}:00:{i:02}")),
                exposure: None,
            },
        )
        .unwrap();
    }
}

/// #526: the same camera's names on another drive, captured at other times, aren't its frames.
#[test]
fn a_loaded_scan_doesnt_take_another_rolls_files_by_their_names() {
    let lab = Lab::new();
    let folder = lab.root.join("scans/CARD/roll-01");
    shot_at(&folder, 10, 64);
    let app = lab.start();
    let (_, scan) = import(&app, &folder, None);
    app.ok(Command::CloseScan);
    std::thread::sleep(AUTOSAVE_DELAY * 2);
    let mine = std::fs::read_to_string(folder.join(".halid/scan.json")).unwrap();
    let away = lab.root.join("unplugged");
    move_folder(&folder, &away);
    app.check_scans();
    shot_at(&folder, 11, 66);
    let from = app.batches.lock().unwrap().len();
    app.check_scans();
    assert_eq!(app.offline(), std::slice::from_ref(&scan));
    std::thread::sleep(AUTOSAVE_DELAY * 3);
    assert!(!came_online(&app, from, &scan), "never online");
    assert!(!folder.join(".halid").exists(), "nothing written there");
    std::fs::remove_dir_all(&folder).unwrap();
    move_folder(&away, &folder);
    app.check_scans();
    assert!(app.offline().is_empty());
    std::thread::sleep(AUTOSAVE_DELAY * 3);
    assert_eq!(
        std::fs::read_to_string(folder.join(".halid/scan.json")).unwrap(),
        mine,
        "its frames still its own files"
    );
}

/// Quoted, with Windows' backslashes escaped.
fn json_path(p: &Path) -> String {
    serde_json::to_string(&p.display().to_string()).unwrap()
}

#[test]
fn a_flat_field_in_a_relinked_folder_moves_with_it_and_one_gone_is_noticed_on_focus() {
    let lab = Lab::new();
    let folder = lab.folder("fotos 1", 2);
    let flat = folder.join("flat.dng");
    write_flat(&flat);
    let app = lab.start();
    let mut meta = RollMeta::new("".into(), "");
    meta.shot = ShotDates {
        start: Some("2026-09-20".parse().unwrap()),
        end: None,
    };
    let setup = SetupDraft {
        name: "In the folder".into(),
        flat: Some(flat.clone()),
        mirrored: None,
    };
    let Reply::Imported { scan, .. } = app.ok(Command::ImportScan {
        settings: None,
        path: folder.clone(),
        target: ImportTarget::NewRoll { meta },
        setup: Some(setup),
        recipe: None,
        scan_date: None,
        upside_down: false,
    }) else {
        panic!()
    };
    let moved = lab.root.join("scans").join("fotos");
    move_folder(&folder, &moved);
    app.check_scans();
    app.relink(&scan, &moved).unwrap();
    // The setups point where the flat-field is now; the scan's file keeps it from the folder.
    let now = moved.join("flat.dng").display().to_string();
    saved_with(
        &moved.join(".halid/scan.json"),
        r#""flatField": "flat.dng""#,
    );
    let setups = saved_with(
        &lab.dirs().config.join("setups.json"),
        &json_path(&moved.join("flat.dng")),
    );
    assert!(!setups.contains(&json_path(&flat)), "{setups}");
    // Found there, and read.
    let state = |app: &App| {
        app.last(|e| {
            if let Event::Flats { flats } = e {
                flats
                    .iter()
                    .find(|f| f.flat.display().to_string() == now)
                    .map(|f| f.state.clone())
            } else {
                None
            }
        })
    };
    let until = |app: &App, missing: bool| {
        let end = Instant::now() + Duration::from_secs(5);
        while Instant::now() < end
            && state(app).is_none_or(|s| (s == FlatState::Missing) != missing)
        {
            std::thread::sleep(Duration::from_millis(20));
        }
        state(app)
    };
    assert!(
        until(&app, false).is_some_and(|s| s != FlatState::Missing),
        "{:?}",
        state(&app)
    );
    // The flat-field moved away on its own: noticed when the window gets focus.
    std::fs::rename(moved.join("flat.dng"), lab.root.join("flat.dng")).unwrap();
    app.check_scans();
    assert_eq!(until(&app, true), Some(FlatState::Missing));
}

#[test]
fn a_flat_field_beside_the_scans_raws_is_found_there_though_its_setup_says_otherwise() {
    let lab = Lab::new();
    let folder = lab.folder("fotos 1", 2);
    write_flat(&folder.join("flat.dng"));
    let scan = {
        let app = lab.start();
        let mut meta = RollMeta::new("".into(), "");
        meta.shot = ShotDates {
            start: Some("2026-09-20".parse().unwrap()),
            end: None,
        };
        let setup = SetupDraft {
            name: "In the folder".into(),
            flat: Some(folder.join("flat.dng")),
            mirrored: None,
        };
        let Reply::Imported { scan, .. } = app.ok(Command::ImportScan {
            settings: None,
            path: folder.clone(),
            target: ImportTarget::NewRoll { meta },
            setup: Some(setup),
            recipe: None,
            scan_date: None,
            upside_down: false,
        }) else {
            panic!()
        };
        app.engine.shutdown();
        scan
    };
    // Renamed while closed, the flat-field by its full path, as builds before #338 saved it.
    let renamed = lab.root.join("scans").join("fotos");
    move_folder(&folder, &renamed);
    let library = lab.dirs().data.join("library.json");
    let path = |p: &Path| format!("\"path\": {}", json_path(p));
    let text = std::fs::read_to_string(&library).unwrap();
    assert!(text.contains(&path(&folder)));
    std::fs::write(&library, text.replace(&path(&folder), &path(&renamed))).unwrap();
    let scan_file = renamed.join(".halid/scan.json");
    let kept = r#""flatField": "flat.dng""#;
    let text = std::fs::read_to_string(&scan_file).unwrap();
    assert!(text.contains(kept), "{text}");
    std::fs::write(
        &scan_file,
        text.replace(
            kept,
            &format!("\"flatField\": {}", json_path(&folder.join("flat.dng"))),
        ),
    )
    .unwrap();
    // Opened: the flat-field is found beside its RAWs, and every setup that used it follows.
    let app = lab.start();
    app.open(&scan, "default");
    saved_with(&scan_file, kept);
    saved_with(
        &lab.dirs().config.join("setups.json"),
        &json_path(&renamed.join("flat.dng")),
    );
}

/// Saved on another computer with `flat` in it, here at another path: a drive mounted elsewhere.
fn scanned_on_another_computer(flat: &str, here: &Lab) -> PathBuf {
    let there = Lab::new();
    let folder = there.folder("negatives 2", 2);
    write_flat(&folder.join(flat));
    let app = there.start();
    let mut meta = RollMeta::new("".into(), "");
    meta.shot = ShotDates {
        start: Some("2026-09-20".parse().unwrap()),
        end: None,
    };
    let setup = SetupDraft {
        name: "In the folder".into(),
        flat: Some(folder.join(flat)),
        mirrored: None,
    };
    app.ok(Command::ImportScan {
        settings: None,
        path: folder.clone(),
        target: ImportTarget::NewRoll { meta },
        setup: Some(setup),
        recipe: None,
        scan_date: None,
        upside_down: false,
    });
    app.engine.shutdown();
    let arrived = here.root.join("Volumes").join("Photos").join("negatives 2");
    std::fs::create_dir_all(arrived.parent().unwrap()).unwrap();
    move_folder(&folder, &arrived);
    arrived
}

/// Its setup says so, and the file was found there and read.
fn renders_with_flat(app: &App, scan: &ScanId, flat: &Path) {
    let opened = app.open(scan, "default");
    assert_eq!(
        opened.scan.setup.and_then(|s| s.flat_field),
        Some(flat.display().to_string())
    );
    app.engine.wait_idle(Duration::from_secs(30)).unwrap();
    let state = app.last(|e| {
        if let Event::Flats { flats } = e {
            flats
                .iter()
                .find(|f| f.flat == flat)
                .map(|f| f.state.clone())
        } else {
            None
        }
    });
    assert!(
        state.as_ref().is_some_and(|s| *s != FlatState::Missing),
        "{state:?}"
    );
}

/// #338.
#[test]
fn a_scan_from_another_computer_keeps_the_flat_field_in_its_folder() {
    let here = Lab::new();
    let folder = scanned_on_another_computer("_1122942.dng", &here);
    let app = here.start();
    let (_, scan) = import(&app, &folder, None);
    renders_with_flat(&app, &scan, &folder.join("_1122942.dng"));
}

/// Saved before #338 by its Windows path, which macOS can't take apart: found by its name here.
#[test]
fn a_flat_field_by_another_computers_path_is_found_beside_the_raws() {
    let here = Lab::new();
    let folder = scanned_on_another_computer("_1122942.dng", &here);
    let scan_file = folder.join(".halid/scan.json");
    let kept = r#""flatField": "_1122942.dng""#;
    let text = std::fs::read_to_string(&scan_file).unwrap();
    assert!(text.contains(kept), "{text}");
    std::fs::write(
        &scan_file,
        text.replace(
            kept,
            r#""flatField": "Z:\\Photos\\negatives\\2\\_1122942.dng""#,
        ),
    )
    .unwrap();
    let app = here.start();
    let (_, scan) = import(&app, &folder, None);
    renders_with_flat(&app, &scan, &folder.join("_1122942.dng"));
    saved_with(&scan_file, kept);
}

/// #667: saved on Windows with the share at `Z:`, its flat-field in the folder beside the scan's.
#[test]
fn a_flat_field_in_a_sibling_folder_by_another_computers_path_is_found_there() {
    let here = Lab::new();
    let folder = scanned_on_another_computer("_1000001.dng", &here);
    let sibling = folder.with_file_name("negatives 1");
    std::fs::create_dir_all(&sibling).unwrap();
    std::fs::rename(folder.join("_1000001.dng"), sibling.join("_1000001.dng")).unwrap();
    let scan_file = folder.join(".halid/scan.json");
    let kept = r#""flatField": "_1000001.dng""#;
    let text = std::fs::read_to_string(&scan_file).unwrap();
    assert!(text.contains(kept), "{text}");
    std::fs::write(
        &scan_file,
        text.replace(
            kept,
            r#""flatField": "Z:\\Photos\\negatives 1\\_1000001.dng""#,
        ),
    )
    .unwrap();
    let app = here.start();
    let (_, scan) = import(&app, &folder, None);
    renders_with_flat(&app, &scan, &sibling.join("_1000001.dng"));
    saved_with(
        &scan_file,
        &format!(
            "\"flatField\": {}",
            json_path(&sibling.join("_1000001.dng"))
        ),
    );
}

/// An even grey flat-field frame, as a small 14-bit RGGB DNG.
fn write_flat(path: &Path) {
    let (w, h) = (64, 48);
    let grey = RgbImage::from_vec(w, h, vec![[0.4718; 3]; w * h]);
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

#[test]
fn a_folder_gone_since_it_was_looked_at_is_offline_before_it_opens() {
    let lab = Lab::new();
    let folder = lab.folder("portra", 2);
    let app = lab.start();
    let (_, scan) = import(&app, &folder, None);
    app.ok(Command::CloseScan);
    move_folder(&folder, lab.root.join("unplugged"));
    // Its files are loaded, so it opens, offline: to look at, not to edit.
    let opened = app.open(&scan, "default");
    assert!(opened.offline);
    assert_eq!(app.offline(), std::slice::from_ref(&scan));
    assert_eq!(
        app.send(Command::ApplyAction {
            frame: FrameId::for_index(1),
            action: STEP_D,
            moves_to: None,
        }),
        Err(CommandError::Offline { scan })
    );
}

// ---- saved state that can't be read (NFR-REL-02) ----------------------------

/// Every file under `dir`, with its bytes: what nothing may change.
fn contents(dir: &Path) -> std::collections::BTreeMap<PathBuf, Vec<u8>> {
    let mut out = std::collections::BTreeMap::new();
    let mut todo = vec![dir.to_owned()];
    while let Some(d) = todo.pop() {
        for entry in std::fs::read_dir(&d).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                todo.push(path);
            } else {
                out.insert(path.clone(), std::fs::read(&path).unwrap());
            }
        }
    }
    out
}

/// A scan folder another library imported and corrected, everything saved.
fn corrected_elsewhere(lab: &Lab, name: &str) -> (PathBuf, ScanId) {
    let folder = lab.folder(name, 2);
    let elsewhere = Lab::new();
    let app = elsewhere.start();
    let (_, scan) = import(&app, &folder, None);
    app.open(&scan, "default");
    app.act(1, STEP_D);
    app.engine.shutdown();
    (folder, scan)
}

/// What a newer version of the app would write: a schema this one doesn't know.
const NEWER: &[u8] = br#"{ "schemaVersion": 99, "scan": { "id": "s-000000000099" } }"#;

#[test]
fn a_folder_whose_state_cant_be_read_is_never_imported_over() {
    let lab = Lab::new();
    let app = lab.start();
    let damage: [(&str, &str, &[u8]); 3] = [
        ("newer", "scan.json", NEWER),
        ("scan", "scan.json", b"{ \"schemaVersion\": 4, \"sc"),
        ("variant", "variants/default.json", b""),
    ];
    for (name, file, bytes) in damage {
        let (folder, _) = corrected_elsewhere(&lab, name);
        let state = folder.join(".halid");
        std::fs::write(state.join(file), bytes).unwrap();
        let _ = std::fs::remove_file(state.join(format!("{file}.bak")));
        let before = contents(&folder);
        let refused = app.send(Command::ImportScan {
            settings: None,
            path: folder.clone(),
            target: ImportTarget::NewRoll {
                meta: RollMeta::new("".into(), ""),
            },
            setup: None,
            recipe: None,
            scan_date: None,
            upside_down: false,
        });
        match (name, refused) {
            (
                "newer",
                Err(CommandError::UnreadableState {
                    problem:
                        StateProblem::Newer {
                            file,
                            found: 99,
                            supported,
                        },
                }),
            ) => {
                assert_eq!(
                    (file, supported),
                    (state.join("scan.json"), halid_core::model::SCHEMA_VERSION)
                );
            }
            (
                _,
                Err(CommandError::UnreadableState {
                    problem: StateProblem::Damaged { file: damaged, .. },
                }),
            ) => assert_eq!(damaged, state.join(file)),
            (_, other) => panic!("{name}: {other:?}"),
        }
        std::thread::sleep(AUTOSAVE_DELAY * 3);
        assert_eq!(
            contents(&folder),
            before,
            "{name}: nothing in the folder changed"
        );
    }
    assert!(app.library().0.is_empty(), "nothing imported");
}

#[test]
fn a_damaged_file_comes_back_from_its_bak_and_says_so() {
    let lab = Lab::new();
    let folder = lab.folder("portra", 2);
    let scan = {
        let app = lab.start();
        let (_, scan) = import(&app, &folder, None);
        app.open(&scan, "default");
        app.act(1, STEP_D);
        app.ok(Command::CloseScan);
        app.open(&scan, "default");
        app.act(2, Action::Accept);
        app.engine.shutdown();
        scan
    };
    let variant = folder.join(".halid/variants/default.json");
    let damaged = b"{ \"schemaVersion\": 4, \"variant\": ".to_vec();
    std::fs::write(&variant, &damaged).unwrap();
    let app = lab.start();
    let opened = app.open(&scan, "default");
    assert_eq!(
        states(&opened),
        [FrameState::Corrected, FrameState::Auto],
        "the save before the last"
    );
    assert_eq!(
        app.last(|e| if let Event::Restored { files } = e {
            Some(files.clone())
        } else {
            None
        }),
        Some(vec![variant.clone()])
    );
    assert_eq!(
        std::fs::read(folder.join(".halid/variants/default.json.damaged")).unwrap(),
        damaged,
        "kept"
    );
    assert!(
        std::fs::read_to_string(&variant)
            .unwrap()
            .contains("\"d\": 1"),
        "repaired"
    );
}

#[test]
fn a_scan_a_newer_version_saved_doesnt_open_and_is_left_alone() {
    let lab = Lab::new();
    let folder = lab.folder("portra", 2);
    let scan = {
        let app = lab.start();
        let (_, scan) = import(&app, &folder, None);
        app.engine.shutdown();
        scan
    };
    std::fs::write(folder.join(".halid/scan.json"), NEWER).unwrap();
    let before = contents(&folder);
    let app = lab.start();
    match app.send(Command::OpenScan {
        scan: scan.clone(),
        variant: VariantId::first(),
    }) {
        Err(CommandError::UnreadableState {
            problem: StateProblem::Newer { found: 99, .. },
        }) => {}
        other => panic!("{other:?}"),
    }
    assert!(app.offline().is_empty(), "its folder is there");
    app.check_scans();
    app.engine.shutdown();
    assert_eq!(contents(&folder), before);
}

/// With no good copy, its state is set aside, nothing deleted, and it opens anew in its roll.
#[test]
fn a_damaged_scan_starts_over_and_keeps_what_was_damaged() {
    let lab = Lab::new();
    let folder = lab.folder("portra", 2);
    let scan = {
        let app = lab.start();
        let (_, scan) = import(&app, &folder, None);
        app.open(&scan, "default");
        app.act(1, STEP_D);
        app.engine.shutdown();
        scan
    };
    let state = folder.join(".halid");
    let cut = b"{ \"schemaVersion\": 4, \"sc".to_vec();
    for file in ["scan.json", "scan.json.bak"] {
        std::fs::write(state.join(file), &cut).unwrap();
    }
    let app = lab.start();
    match app.send(Command::OpenScan {
        scan: scan.clone(),
        variant: VariantId::first(),
    }) {
        Err(CommandError::UnreadableState {
            problem: StateProblem::Damaged { .. },
        }) => {}
        other => panic!("{other:?}"),
    }
    app.ok(Command::StartOver { scan: scan.clone() });
    let aside = folder.join(".halid.damaged");
    assert_eq!(
        std::fs::read(aside.join("scan.json")).unwrap(),
        cut,
        "kept as it was"
    );
    assert!(aside.join("variants/default.json").exists());
    let opened = app.open(&scan, "default");
    assert_eq!(
        states(&opened),
        [FrameState::Auto, FrameState::Auto],
        "every frame from auto"
    );
    let (rolls, _) = app.library();
    assert_eq!(
        rolls.iter().map(|r| r.scans.len()).collect::<Vec<_>>(),
        [1],
        "the same scan of the same roll"
    );
    app.engine.shutdown();
    assert!(
        std::fs::read_to_string(state.join("scan.json"))
            .unwrap()
            .contains(scan.as_str()),
        "saved anew"
    );
    // Once it reads, there's nothing to start over.
    let app = lab.start();
    app.open(&scan, "default");
    assert!(matches!(
        app.send(Command::StartOver { scan: scan.clone() }),
        Err(CommandError::NotDamaged { .. })
    ));
}

/// FR-IMP-09: a listing says whose and when, changing nothing; an import not told is refused.
#[test]
fn a_folder_with_settings_says_whose_and_changes_only_when_told() {
    let lab = Lab::new();
    let app = lab.start();
    let (folder, scan) = corrected_elsewhere(&lab, "trip");
    let before = contents(&folder);
    let listed = || app.listing(&folder).unwrap().settings;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    match listed() {
        Some(FoundSettings::Saved {
            scan: brief,
            saved: Some(saved),
        }) => {
            assert_eq!((brief.scan, brief.files), (Some(scan.clone()), 2));
            assert!(now.abs_diff(saved) < 600, "saved just now: {saved}, {now}");
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(contents(&folder), before, "read, not changed");
    let import = |settings| Command::ImportScan {
        settings,
        path: folder.clone(),
        target: ImportTarget::NewRoll {
            meta: RollMeta::new("".into(), ""),
        },
        setup: None,
        recipe: None,
        scan_date: None,
        upside_down: false,
    };
    assert_eq!(
        app.send(import(None)),
        Err(CommandError::SettingsFound),
        "not asked: refused"
    );
    assert_eq!(contents(&folder), before, "and not changed");
    assert!(app.library().0.is_empty());
    let Reply::Imported { roll, scan: new } = app.ok(import(Some(SettingsChoice::StartOver)))
    else {
        panic!()
    };
    assert_ne!(new, scan, "a new scan");
    assert!(
        std::fs::read_to_string(folder.join(".halid.previous/scan.json"))
            .unwrap()
            .contains(scan.as_str()),
        "the old settings, kept"
    );
    std::thread::sleep(AUTOSAVE_DELAY * 3);
    assert_eq!(
        listed(),
        Some(FoundSettings::InLibrary {
            roll,
            scan: new.clone()
        }),
        "the library's now"
    );
    let before = contents(&folder);
    assert_eq!(app.send(import(None)), Err(CommandError::SettingsFound));
    for settings in [SettingsChoice::Keep, SettingsChoice::StartOver] {
        assert_eq!(
            app.send(import(Some(settings))),
            Err(CommandError::AlreadyInLibrary { scan: new.clone() }),
            "{settings:?}"
        );
    }
    assert_eq!(contents(&folder), before);
}

/// For the window to say why (NFR-REL-03): a newer version's file, or a damaged one with no `.bak`.
#[test]
fn an_app_file_it_cant_read_stops_the_start_and_says_which() {
    let lab = Lab::new();
    let config = lab.dirs().config;
    let file = config.join("preferences.json");
    let cases: [(&[u8], StateProblem); 2] = [
        (
            br#"{ "schemaVersion": 99, "preferences": {} }"#,
            StateProblem::Newer {
                file: file.clone(),
                found: 99,
                supported: halid_core::model::PREFERENCES_SCHEMA_VERSION,
            },
        ),
        (
            b"{ \"schemaVersion\": 2, \"pref",
            StateProblem::Damaged { file: file.clone() },
        ),
    ];
    std::fs::create_dir_all(&config).unwrap();
    for (bytes, expected) in cases {
        std::fs::write(&file, bytes).unwrap();
        let Err(e) = Engine::start(lab.dirs(), |_| {}) else {
            panic!("started on {}", String::from_utf8_lossy(bytes));
        };
        assert_eq!(state_problem(e), expected);
        assert_eq!(std::fs::read(&file).unwrap(), bytes, "left as it was");
        assert_eq!(
            std::fs::read_dir(&config).unwrap().count(),
            1,
            "nothing beside it"
        );
    }
}

/// Damaged with no good copy: set aside as `.halid.damaged`; a newer one never is (NFR-REL-02).
#[test]
fn a_damaged_folder_imports_as_new_with_start_over_and_a_newer_one_not_at_all() {
    let lab = Lab::new();
    let app = lab.start();
    let import = |folder: &Path, settings| Command::ImportScan {
        settings,
        path: folder.to_owned(),
        target: ImportTarget::NewRoll {
            meta: RollMeta::new("".into(), ""),
        },
        setup: None,
        recipe: None,
        scan_date: None,
        upside_down: false,
    };
    let listed = |folder: &Path| app.listing(folder).unwrap().settings;
    let (cut, _) = corrected_elsewhere(&lab, "cut");
    std::fs::write(cut.join(".halid/scan.json"), b"{").unwrap();
    let _ = std::fs::remove_file(cut.join(".halid/scan.json.bak"));
    assert!(matches!(listed(&cut), Some(FoundSettings::Damaged { .. })));
    assert!(matches!(
        app.send(import(&cut, None)),
        Err(CommandError::UnreadableState { .. })
    ));
    assert!(matches!(
        app.send(import(&cut, Some(SettingsChoice::Keep))),
        Err(CommandError::UnreadableState { .. })
    ));
    app.ok(import(&cut, Some(SettingsChoice::StartOver)));
    assert_eq!(
        std::fs::read(cut.join(".halid.damaged/scan.json")).unwrap(),
        b"{",
        "kept as it was"
    );

    let (newer, _) = corrected_elsewhere(&lab, "newer");
    std::fs::write(newer.join(".halid/scan.json"), NEWER).unwrap();
    let before = contents(&newer);
    assert!(matches!(
        listed(&newer),
        Some(FoundSettings::Blocked {
            problem: StateProblem::Newer { found: 99, .. }
        })
    ));
    for settings in [
        None,
        Some(SettingsChoice::Keep),
        Some(SettingsChoice::StartOver),
    ] {
        assert!(
            matches!(
                app.send(import(&newer, settings)),
                Err(CommandError::UnreadableState {
                    problem: StateProblem::Newer { .. }
                })
            ),
            "{settings:?}"
        );
    }
    assert_eq!(contents(&newer), before, "never set aside nor written");
}

/// The folder's settings stay where they were (#349).
#[test]
fn a_start_over_the_import_refuses_leaves_the_settings_in_place() {
    let lab = Lab::new();
    let app = lab.start();
    let (folder, _) = corrected_elsewhere(&lab, "trip");
    let before = contents(&folder);
    let refused = app.send(Command::ImportScan {
        settings: Some(SettingsChoice::StartOver),
        path: folder.clone(),
        target: ImportTarget::ExistingRoll {
            roll: "r-00000000dead".into(),
        },
        setup: None,
        recipe: None,
        scan_date: None,
        upside_down: false,
    });
    assert!(
        matches!(
            refused,
            Err(CommandError::NotFound {
                what: Thing::Roll,
                ..
            })
        ),
        "{refused:?}"
    );
    assert_eq!(contents(&folder), before, "nothing set aside");
    assert!(!folder.join(".halid.previous").exists());
}

/// Their scan takes the place of the one that started over, whose settings go aside in turn.
#[test]
fn earlier_settings_come_back_and_the_scan_they_are_with_them() {
    let lab = Lab::new();
    let app = lab.start();
    let (folder, old) = corrected_elsewhere(&lab, "trip");
    let import = Command::ImportScan {
        settings: Some(SettingsChoice::StartOver),
        path: folder.clone(),
        target: ImportTarget::NewRoll {
            meta: RollMeta::new("".into(), "Started over"),
        },
        setup: None,
        recipe: None,
        scan_date: None,
        upside_down: false,
    };
    let Reply::Imported { scan: new, .. } = app.ok(import) else {
        panic!()
    };
    std::thread::sleep(AUTOSAVE_DELAY * 3);
    let earlier = |scan: &ScanId| match app.ok(Command::EarlierSettings { scan: scan.clone() }) {
        Reply::EarlierSettings { earlier } => earlier,
        other => panic!("{other:?}"),
    };
    match &earlier(&new)[..] {
        [EarlierSettings {
            name,
            settings:
                FolderSettings::Saved {
                    scan: brief,
                    saved: Some(_),
                },
        }] => {
            assert_eq!(
                (name.as_str(), brief.scan.as_ref()),
                ("previous", Some(&old))
            );
        }
        other => panic!("{other:?}"),
    }
    let back = app.ok(Command::BringBack {
        scan: new.clone(),
        name: "previous".into(),
    });
    let Reply::BroughtBack {
        roll,
        scan,
        set_aside,
    } = back
    else {
        panic!("{back:?}")
    };
    assert_eq!((&scan, set_aside.as_deref()), (&old, Some("previous-2")));
    let (rolls, _) = app.library();
    assert_eq!(
        rolls
            .iter()
            .flat_map(|r| r.scans.iter().map(|s| s.id.clone()))
            .collect::<Vec<_>>(),
        std::slice::from_ref(&old),
        "in place of the new one"
    );
    assert!(
        rolls.iter().all(|r| r.meta.name != "Started over"),
        "whose roll had no other scan"
    );
    assert_eq!(rolls[0].meta.id, roll);
    assert_ne!(
        app.open(&old, "default").frames[0].edit.lab,
        halid_core::LabCorrection::default(),
        "its corrections, as they were"
    );
    std::thread::sleep(AUTOSAVE_DELAY * 3);
    match &earlier(&old)[..] {
        [EarlierSettings {
            name,
            settings: FolderSettings::Saved { scan: brief, .. },
        }] => assert_eq!(
            (name.as_str(), brief.scan.as_ref()),
            ("previous-2", Some(&new))
        ),
        other => panic!("{other:?}"),
    }
    let Reply::BroughtBack {
        scan, set_aside, ..
    } = app.ok(Command::BringBack {
        scan: old.clone(),
        name: "previous-2".into(),
    })
    else {
        panic!()
    };
    assert_eq!((scan, set_aside.as_deref()), (new, Some("previous")));
    assert!(
        matches!(
            app.send(Command::BringBack {
                scan: old,
                name: "previous".into()
            }),
            Err(CommandError::NotFound { .. })
        ),
        "it left the library"
    );
}

#[test]
fn locate_refuses_a_folder_whose_state_cant_be_read() {
    let lab = Lab::new();
    let folder = lab.folder("portra", 2);
    let app = lab.start();
    let (_, scan) = import(&app, &folder, None);
    app.ok(Command::CloseScan);
    let (other, _) = corrected_elsewhere(&lab, "copy");
    std::fs::write(other.join(".halid/scan.json"), NEWER).unwrap();
    let before = contents(&other);
    move_folder(&folder, lab.root.join("unplugged"));
    app.check_scans();
    assert!(matches!(
        app.relink(&scan, &other),
        Err(CommandError::UnreadableState {
            problem: StateProblem::Newer { .. }
        })
    ));
    assert_eq!(app.offline(), std::slice::from_ref(&scan), "still offline");
    std::thread::sleep(AUTOSAVE_DELAY * 3);
    assert_eq!(contents(&other), before);
}

#[test]
fn a_save_never_writes_over_a_file_a_newer_version_wrote() {
    let lab = Lab::new();
    let folder = lab.folder("portra", 2);
    let app = lab.start();
    let (_, scan) = import(&app, &folder, None);
    app.open(&scan, "default");
    let variant = folder.join(".halid/variants/default.json");
    // A slow Windows runner can take longer than the pause below for the first save.
    eventually(|| variant.exists().then_some(())).expect("the variant is saved");
    std::thread::sleep(AUTOSAVE_DELAY * 3);
    // Meanwhile, a newer version of the app opened the folder too.
    std::fs::write(&variant, NEWER).unwrap();
    app.act(1, STEP_D);
    let failed = eventually(|| {
        app.last(|e| {
            if let Event::SaveFailed { doc, .. } = e {
                Some(doc.clone())
            } else {
                None
            }
        })
    });
    assert!(failed.is_some(), "the save says it failed");
    assert_eq!(std::fs::read(&variant).unwrap(), NEWER);
}

#[test]
fn a_raw_that_cant_be_read_shows_a_frame_that_says_why() {
    let lab = Lab::new();
    let app = lab.start();
    // The lab's RAW files are a few bytes: no decoder reads them.
    let (_, scan) = import(&app, &lab.folder("broken", 2), None);
    app.open(&scan, "default");
    // Its render may fail first; once the analysis has read it, it can't be read.
    let unreadable = Some(FrameProblem::Unreadable {
        problem: FileProblem::NotRaw,
    });
    let problem = eventually(|| {
        app.ok(Command::Snapshot);
        let problem = app.last(|e| match e {
            Event::ScanOpened { snapshot } => Some(snapshot.frames[0].problem),
            _ => None,
        })?;
        (problem == unreadable).then_some(problem)
    });
    assert_eq!(problem, Some(unreadable));
}

// ---- the RAW files (FR-DATA-01) ---------------------------------------------

/// Four negatives and the flat-field shot after them, as DNGs: RAW files every reader opens.
fn dng_roll(dir: &Path) -> PathBuf {
    std::fs::create_dir_all(dir).unwrap();
    let (w, h) = (192, 128);
    let write = |name: &str, img: &RgbImage| {
        let camera = Synthetic {
            cfa: Cfa::Bayer,
            make: "Halid",
            model: "synthetic",
            captured: Some("2026:09:22 14:00:00"),
            exposure: None,
        };
        halid_io::dng::write_linear(&dir.join(name), img, &camera).unwrap();
    };
    for i in 1..=4 {
        let scene: Vec<[f32; 3]> = (0..w * h)
            .map(|p| [((p % w / 24 + p / w / 32 + i) % 5) as f32 / 4.0; 3])
            .collect();
        write(
            &format!("DSC_{i:04}.dng"),
            &SyntheticFilm::c41().expose(&scene, w, h, 0.9, 0.3),
        );
    }
    write(
        "DSC_0005.dng",
        &SyntheticFilm::flat(w, h, [0.9, 0.85, 0.8], 0.3),
    );
    dir.to_owned()
}

/// Every RAW file under `dir`, by its path there: its bytes' hash, its size and when it was last modified.
fn raw_files(dir: &Path) -> std::collections::BTreeMap<PathBuf, (u64, usize, SystemTime)> {
    contents(dir)
        .into_iter()
        .filter(|(path, _)| halid_io::folder::is_raw(path))
        .map(|(path, bytes)| {
            let mut hash = std::hash::DefaultHasher::new();
            bytes.hash(&mut hash);
            let modified = std::fs::metadata(&path).unwrap().modified().unwrap();
            let file = (hash.finish(), bytes.len(), modified);
            (path.strip_prefix(dir).unwrap().to_owned(), file)
        })
        .collect()
}

/// What `dir` holds beside its RAW files.
fn not_raw(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| !halid_io::folder::is_raw(p))
        .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

impl App {
    fn exported(&self, scan: &ScanId) -> u32 {
        let Reply::ExportStarted { job } = self.ok(Command::Export {
            scan: scan.clone(),
            variant: VariantId::first(),
            offer: ExportOffer::All,
        }) else {
            panic!()
        };
        self.wait_for(|e| match e {
            Event::Exports { jobs } => jobs
                .iter()
                .find(|j| j.job == job && j.state == JobState::Done)
                .map(|j| j.written),
            _ => None,
        })
    }

    fn set(&self, control: Control, value: &str) {
        self.ok(Command::SetPreference {
            control,
            op: Op::Set {
                value: ControlValue::Text(value.into()),
            },
        });
    }
}

/// Everything Halid does to a scan reads its RAW files and writes beside them, never into them.
#[test]
fn no_raw_file_is_ever_changed() {
    let lab = Lab::new();
    let mut folder = dng_roll(&lab.root.join("scans/portra"));
    let raws = raw_files(&folder);
    assert_eq!(raws.len(), 5);
    let idle = |app: &App| assert!(app.engine.wait_idle(Duration::from_secs(60)).unwrap());

    let app = lab.start();
    app.listing(&folder).unwrap();
    let Reply::Imported { scan, .. } = app.ok(Command::ImportScan {
        settings: None,
        path: folder.clone(),
        target: ImportTarget::NewRoll {
            meta: RollMeta::new("".into(), ""),
        },
        setup: Some(SetupDraft {
            name: "Copy stand".into(),
            flat: Some(folder.join("DSC_0005.dng")),
            mirrored: None,
        }),
        recipe: None,
        scan_date: None,
        upside_down: false,
    }) else {
        panic!()
    };
    idle(&app);
    app.open(&scan, "default");
    app.act(1, STEP_D);
    app.act(
        2,
        Action::SetCrop {
            crop: Crop {
                x: 0.1,
                y: 0.1,
                w: 0.8,
                h: 0.8,
            },
        },
    );
    app.act(
        3,
        Action::PlaceCorners {
            corners: [[0.05, 0.05], [0.95, 0.05], [0.95, 0.95], [0.05, 0.95]],
        },
    );
    app.act(
        3,
        Action::Control {
            control: Control::Rotate,
            op: Op::Cycle {
                direction: Direction::Increase,
            },
            run: None,
        },
    );
    app.ok(Command::FlipScan {
        frame: FrameId::for_index(1),
    });
    app.ok(Command::TurnScan {
        frame: FrameId::for_index(1),
    });
    app.act(4, Action::ToggleSkip);
    app.act(1, Action::Accept);
    idle(&app);
    app.ok(Command::CloseScan);
    app.engine.shutdown();

    let app = lab.start();
    let opened = app.open(&scan, "default");
    assert_eq!(
        (opened.frames[0].edit.state, opened.frames[3].edit.state),
        (FrameState::Accepted, FrameState::Skipped),
        "saved, and back"
    );
    assert_eq!(app.exported(&scan), 4, "into the scan's export folder");
    app.set(Control::ExportDestination, "folder");
    app.set(Control::ExportFolder, &folder.display().to_string());
    app.set(Control::ExportIfExists, "replace");
    for _ in 0..2 {
        assert_eq!(app.exported(&scan), 4, "beside its RAW files");
    }

    app.ok(Command::CloseScan);
    let moved = lab.root.join("elsewhere/portra");
    std::fs::create_dir_all(moved.parent().unwrap()).unwrap();
    move_folder(&folder, &moved);
    folder = moved;
    app.check_scans();
    assert!(matches!(
        app.relink(&scan, &folder),
        Ok(Reply::Relinked { .. })
    ));
    idle(&app);

    // Out of the library, in again from scratch, and its own settings brought back.
    app.ok(Command::RemoveFromLibrary {
        target: RemoveTarget::Scan { scan: scan.clone() },
        apply: true,
    });
    let Reply::Imported { scan: anew, .. } = app.ok(Command::ImportScan {
        settings: Some(SettingsChoice::StartOver),
        path: folder.clone(),
        target: ImportTarget::NewRoll {
            meta: RollMeta::new("".into(), ""),
        },
        setup: None,
        recipe: None,
        scan_date: None,
        upside_down: false,
    }) else {
        panic!()
    };
    idle(&app);
    std::thread::sleep(AUTOSAVE_DELAY * 3);
    assert!(matches!(
        app.ok(Command::BringBack {
            scan: anew,
            name: "previous".into(),
        }),
        Reply::BroughtBack { .. }
    ));
    assert_eq!(states(&app.open(&scan, "default")), states(&opened));
    app.ok(Command::RemoveFromLibrary {
        target: RemoveTarget::Scan { scan },
        apply: true,
    });
    app.engine.shutdown();

    assert_eq!(raw_files(&folder), raws, "none changed, none added");
    assert_eq!(
        not_raw(&folder),
        [
            ".halid",
            ".halid.previous-2",
            "dsc_0001.tif",
            "dsc_0002.tif",
            "dsc_0003.tif",
            "dsc_0004.tif",
            "export"
        ],
        "beside them, only its state, the state set aside and the exports"
    );
}

fn find_stage(app: &App, from: usize, pick: impl Fn(&FindStage) -> bool) -> FindStage {
    app.wait_for_after(from, |e| match e {
        Event::FindScans {
            find: Some(FindView { stage, .. }),
        } if pick(stage) => Some(stage.clone()),
        _ => None,
    })
}

/// On another computer, the share's scans come back with their settings, nothing written while it looks (FR-LIB-15).
#[test]
fn a_new_computer_finds_every_scan_on_the_share_and_adds_them() {
    let share = Lab::new();
    let (roll, scan) = {
        let app = share.start();
        let folder = share.folder("2026/hp5", 3);
        import(&app, &folder, None)
    };
    let saved = share.root.join("scans/2026/hp5/.halid/scan.json");
    let before = std::fs::read(&saved).unwrap();
    std::fs::create_dir_all(share.root.join("scans/broken/.halid")).unwrap();
    std::fs::write(share.root.join("scans/broken/.halid/scan.json"), b"{").unwrap();

    let other = Lab::new();
    let app = other.start();
    let from = app.batches.lock().unwrap().len();
    app.ok(Command::FindScans {
        path: share.root.join("scans"),
    });
    let FindStage::Found {
        rolls,
        unreadable,
        adds,
        ..
    } = find_stage(&app, from, |s| matches!(s, FindStage::Found { .. }))
    else {
        unreachable!()
    };
    assert_eq!(adds, 1);
    assert_eq!(rolls[0].roll, Some(roll.clone()));
    assert_eq!(unreadable.len(), 1, "the damaged one is listed");
    assert_eq!(
        std::fs::read(&saved).unwrap(),
        before,
        "nothing written while it looks"
    );
    assert_eq!(
        std::fs::read(share.root.join("scans/broken/.halid/scan.json")).unwrap(),
        b"{"
    );

    let from = app.batches.lock().unwrap().len();
    app.ok(Command::AddFoundScans);
    let added = find_stage(&app, from, |s| matches!(s, FindStage::Added { .. }));
    assert_eq!(
        added,
        FindStage::Added {
            added: 1,
            relinked: 0,
            rolls: 1,
            left: 0
        }
    );
    let (rolls, _) = app.library();
    assert_eq!(rolls.len(), 1);
    assert_eq!(rolls[0].meta.id, roll);
    assert_eq!(rolls[0].scans[0].id, scan);
}

/// Frame 1's and frame 2's density, as the scan's default variant is saved.
fn densities(folder: &Path) -> [i32; 2] {
    let v = halid_io::ScanStore::new(folder, None)
        .load_variant(&VariantId::first())
        .unwrap()
        .unwrap();
    [1, 2].map(|i| v.frame(&FrameId::for_index(i)).unwrap().lab.d)
}

/// Two computers on one share: neither writes over what the other saved, unasked (FR-DATA-09).
#[test]
fn a_change_saved_on_another_computer_is_never_written_over_unasked() {
    let home = Lab::new();
    let folder = home.folder("portra", 2);
    let a = home.start();
    let (_, scan) = import(&a, &folder, None);
    a.ok(Command::CloseScan);

    let away = Lab::new();
    let b = away.start();
    import(&b, &folder, None);
    b.ok(Command::CloseScan);
    a.open(&scan, "default");
    b.open(&scan, "default");
    b.act(1, STEP_D);
    b.ok(Command::CloseScan);
    assert_eq!(densities(&folder), [1, 0]);

    // With nothing to save, on focus it reads what the other saved.
    let from = a.batches.lock().unwrap().len();
    a.check_scans();
    a.wait_for_after(from, |e| {
        matches!(e, Event::ScanReloaded { .. }).then_some(())
    });
    let opened = a
        .last(|e| match e {
            Event::ScanOpened { snapshot } => Some(snapshot.frames[0].edit.lab.d),
            _ => None,
        })
        .unwrap();
    assert_eq!(opened, 1);

    // Saved there again before this one's change is: its save is refused, and it asks.
    b.open(&scan, "default");
    b.act(1, STEP_D);
    b.ok(Command::CloseScan);
    let from = a.batches.lock().unwrap().len();
    a.act(2, STEP_D);
    let asked = a.wait_for_after(from, |e| match e {
        Event::ChangedElsewhere { scans } if !scans.is_empty() => Some(scans.clone()),
        _ => None,
    });
    assert_eq!(asked, std::slice::from_ref(&scan));
    assert_eq!(densities(&folder), [2, 0], "theirs, left as it is");

    a.ok(Command::KeepMine { scan: scan.clone() });
    a.ok(Command::CloseScan);
    assert_eq!(densities(&folder), [1, 1], "mine, over theirs once asked");
}
