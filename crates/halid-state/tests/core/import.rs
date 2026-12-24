//! Import: new rolls and scans, setups, progress, carried state, unreadable state, renamed files.

use halid_core::model::Recipe;

use super::*;

fn scan_files(core: &Core, out: &Output) -> Vec<ScanFile> {
    written(core, out)
        .into_iter()
        .filter_map(|d| {
            if let Doc::Scan { file, .. } = d {
                Some(*file)
            } else {
                None
            }
        })
        .collect()
}

/// The setup's flat-field in the folder is no frame: the core leaves it out, not the shell.
#[test]
fn an_imports_flat_field_in_the_folder_is_not_a_frame() {
    let mut core = opened(1);
    let Input::Fact(Fact::Import(mut f)) = folder(
        "/scans/new",
        ImportTarget::ExistingRoll { roll: ROLL.into() },
        3,
        None,
    ) else {
        unreachable!()
    };
    f.setup = Some(draft("Copy stand", Some("/scans/new/IMG_0002.CR3")));
    let out = ok(core.handle(Input::Fact(Fact::Import(f))));
    let saved = scan_files(&core, &out).into_iter().next().unwrap();
    assert_eq!(
        saved
            .scan
            .frames
            .iter()
            .map(|f| f.file.as_str())
            .collect::<Vec<_>>(),
        ["IMG_0001.CR3", "IMG_0003.CR3"]
    );
}

#[test]
fn importing_a_new_roll() {
    let mut core = opened(1);
    flats_found(&mut core, &[FLAT]);
    let mut m = RollMeta::new("ignored".into(), "");
    m.stock = Some(stock("kodak-ektar-100"));
    m.shot = ShotDates {
        start: Some("2026-08-12".parse().unwrap()),
        end: None,
    };
    let out = ok(import(&mut core, ImportTarget::NewRoll { meta: m }, 36));
    let Outcome::Ok(Reply::Imported { roll, scan }) = out.response.outcome.clone() else {
        panic!()
    };
    let rolls = library(&mut core);
    assert_eq!(rolls[0].meta.id, roll, "new rolls come first");
    assert_eq!(
        rolls[0].meta.name, "Ektar 100 · 12 Aug 2026 · 2",
        "shot the same day as the Portra roll"
    );
    assert_eq!(rolls[0].meta.seq, Some(2));
    assert_eq!(
        rolls[0].pick,
        Some(Pick {
            scan: scan.clone(),
            variant: VariantId::first()
        })
    );
    assert_eq!(rolls[0].scans[0].summary.as_ref().unwrap().frames.len(), 36);
    let w = writes(&out);
    for doc in [
        DocRef::Library,
        DocRef::Scan { scan: scan.clone() },
        DocRef::Variant {
            scan: scan.clone(),
            variant: VariantId::first(),
        },
    ] {
        assert!(w.contains(&doc), "{doc:?} in {w:?}");
    }
    assert!(out.effects.iter().any(|e| matches!(e, Effect::Analyse { scan: s, variant, frames, .. } if s == &scan && variant == &VariantId::first() && frames.len() == 36)));
    assert!(out
        .batch
        .events
        .iter()
        .any(|e| matches!(e, Event::LibraryView { view } if view.rolls.len() == 2)));
}

#[test]
fn a_named_import_keeps_its_name_and_its_place_in_the_day() {
    let mut core = opened(1);
    flats_found(&mut core, &[FLAT]);
    let mut m = RollMeta::new("ignored".into(), "  Harbour  ");
    m.stock = Some(stock("kodak-ektar-100"));
    m.shot = ShotDates {
        start: Some("2026-08-12".parse().unwrap()),
        end: None,
    };
    ok(import(&mut core, ImportTarget::NewRoll { meta: m }, 36));
    let rolls = library(&mut core);
    assert_eq!(rolls[0].meta.name, "Harbour", "trimmed, as the roll page");
    assert_eq!(
        rolls[0].meta.seq,
        Some(2),
        "shot the same day as the Portra roll"
    );
}

fn setup_of(core: &Core, out: &Output) -> Option<String> {
    scan_files(core, out)
        .first()
        .expect("the scan is saved")
        .scan
        .scan_setup_id
        .clone()
}

#[test]
fn an_import_saves_its_setup_and_the_next_one_reuses_it() {
    let mut core = opened(1);
    let led = || Some(draft("Copy stand · LED panel", Some("/flats/a.NEF")));
    let out = import_with(&mut core, led());
    let id = setup_of(&core, &out);
    assert!(id.is_some());
    assert_eq!(setups(&mut core), ["Copy stand · LED panel"]);
    assert!(
        writes(&out).contains(&DocRef::Setups),
        "saved for reuse (FR-LENS-02)"
    );
    let checked = flats_found(&mut core, &["/flats/a.NEF"]);
    let source = checked
        .effects
        .iter()
        .find_map(|e| {
            if let Effect::Analyse { source, .. } = e {
                Some(source.clone())
            } else {
                None
            }
        })
        .unwrap();
    assert_eq!(
        source.flat.as_deref(),
        Some(std::path::Path::new("/flats/a.NEF")),
        "its frames are flat-fielded"
    );
    // The same name and flat: the same setup, nothing new to save.
    let out = import_with(&mut core, led());
    assert_eq!(setup_of(&core, &out), id);
    assert!(!writes(&out).contains(&DocRef::Setups));
    // A new flat for the same stand is the setup's from now on; earlier scans keep theirs.
    let out = import_with(
        &mut core,
        Some(draft("Copy stand · LED panel", Some("/flats/b.NEF"))),
    );
    assert_eq!(setup_of(&core, &out), id);
    assert_eq!(setups(&mut core), ["Copy stand · LED panel"]);
    let flat = |core: &mut Core| {
        let out = command(core, Command::Snapshot);
        event_of(&out, |e| {
            if let Event::Library { setups, .. } = e {
                setups[0].setup.flat_field.clone()
            } else {
                None
            }
        })
    };
    assert_eq!(flat(&mut core).as_deref(), Some("/flats/b.NEF"));
    // Another setup is first once it is used, and the stand again after it.
    import_with(&mut core, Some(draft("Valoi", None)));
    assert_eq!(setups(&mut core), ["Valoi", "Copy stand · LED panel"]);
    import_with(&mut core, led());
    assert_eq!(setups(&mut core), ["Copy stand · LED panel", "Valoi"]);
    // No name and no flat is no setup; a flat alone is named for it.
    let out = import_with(&mut core, Some(draft(" ", None)));
    assert_eq!(setup_of(&core, &out), None);
    let out = import_with(&mut core, None);
    assert_eq!(setup_of(&core, &out), None);
    let out = import_with(&mut core, Some(draft("", Some("/flats/c.NEF"))));
    assert!(setup_of(&core, &out).is_some());
    assert_eq!(setups(&mut core)[0], "Scan setup");
}

#[test]
fn an_import_says_which_side_of_the_film_faced_the_camera() {
    let mut core = opened(1);
    let side = |mirrored| {
        Some(SetupDraft {
            mirrored,
            ..draft("Copy stand", None)
        })
    };
    let mirrored = |core: &Core, out: &Output| {
        scan_files(core, out)
            .first()
            .and_then(|f| f.scan.setup.clone())
            .map(|s| s.mirrored)
    };
    let library = |core: &mut Core| {
        let out = command(core, Command::Snapshot);
        event_of(&out, |e| {
            if let Event::Library { setups, .. } = e {
                Some(setups[0].setup.mirrored)
            } else {
                None
            }
        })
        .unwrap()
    };
    // Emulsion side to the camera: the new setup, and the scan's copy, are mirrored (FR-GEO-03).
    let out = import_with(&mut core, side(Some(true)));
    assert_eq!(mirrored(&core, &out), Some(true));
    assert!(library(&mut core));
    // Not said: the setup's, as a flat not brought keeps the setup's.
    let out = import_with(&mut core, side(None));
    assert_eq!(mirrored(&core, &out), Some(true));
    // The other side: the setup's from now on. The scans made before keep theirs.
    let out = import_with(&mut core, side(Some(false)));
    assert_eq!(mirrored(&core, &out), Some(false));
    assert!(!library(&mut core));
    assert!(writes(&out).contains(&DocRef::Setups));
    // A mirror alone is a setup, named for it; not mirrored, with no name or flat, is none.
    let out = import_with(
        &mut core,
        Some(SetupDraft {
            mirrored: Some(true),
            ..draft("", None)
        }),
    );
    assert!(setup_of(&core, &out).is_some());
    assert_eq!(setups(&mut core)[0], "Scan setup");
    assert_eq!(mirrored(&core, &out), Some(true));
    let out = import_with(
        &mut core,
        Some(SetupDraft {
            mirrored: Some(false),
            ..draft("", None)
        }),
    );
    assert_eq!(setup_of(&core, &out), None);
}

/// A roll that went in upside down starts turned, as `Shift+]` turns one already imported (FR-GEO-12).
#[test]
fn an_import_says_the_roll_went_in_upside_down() {
    let mut core = opened(1);
    let asked = command(
        &mut core,
        Command::ImportScan {
            path: "/scans/upside".into(),
            target: ImportTarget::ExistingRoll { roll: ROLL.into() },
            setup: None,
            recipe: None,
            scan_date: None,
            settings: None,
            upside_down: true,
        },
    );
    assert!(asked.effects.iter().any(|e| matches!(
        e,
        Effect::ReadImport {
            upside_down: true,
            ..
        }
    )));
    let upside_down = |core: &mut Core, turned| {
        let Input::Fact(Fact::Import(mut f)) = folder(
            "/scans/upside",
            ImportTarget::ExistingRoll { roll: ROLL.into() },
            2,
            None,
        ) else {
            unreachable!()
        };
        f.upside_down = turned;
        let out = ok(core.handle(Input::Fact(Fact::Import(f))));
        scan_files(core, &out)[0].scan.upside_down
    };
    assert!(upside_down(&mut core, true));
    assert!(!upside_down(&mut opened(1), false));
}

#[test]
fn a_scan_keeps_a_copy_of_its_setup() {
    let mut core = opened(1);
    let out = import_with(
        &mut core,
        Some(draft("Copy stand · LED panel", Some("/flats/a.NEF"))),
    );
    let copy = scan_files(&core, &out)
        .into_iter()
        .find_map(|f| f.scan.setup)
        .expect("the scan's copy of its setup, saved with it (FR-LENS-02)");
    assert_eq!(
        (copy.name.as_str(), copy.flat_field.as_deref()),
        ("Copy stand · LED panel", Some("/flats/a.NEF"))
    );
}

#[test]
fn a_scan_from_before_schema_v3_takes_a_copy_of_its_setup_and_renders_with_it() {
    let setup = halid_core::model::ScanSetup {
        flat_field: Some("/flats/m1.NEF".into()),
        k1: 0.002,
        ..halid_core::model::ScanSetup::new("M1 stand", None, &mut CountingIds::default())
    };
    let mut core = Core::new(
        Init {
            library: LibraryFile::new(vec![RollEntry {
                meta: meta(),
                scans: vec![ScanEntry {
                    id: SCAN.into(),
                    path: "/scans/portra".into(),
                    summary: None,
                }],
                pick: Some(Pick {
                    scan: SCAN.into(),
                    variant: VariantId::first(),
                }),
            }]),
            setups: vec![setup.clone()],
            ..Default::default()
        },
        Box::new(CountingIds::default()),
    );
    let mut file = scan_file(2);
    file.scan.scan_setup_id = Some(setup.id.clone());
    let v = variant("default", &file);
    let out = ok(core.handle(Input::Fact(Fact::ScanLoaded {
        kept_at: None,
        scan: SCAN.into(),
        files: present(&file),
        file: Box::new(file),
        variants: vec![v],
        stamps: Stamps::default(),
    })));
    let saved = scan_files(&core, &out)
        .into_iter()
        .map(|f| f.scan.setup)
        .next()
        .expect("scan.json is written again with its copy");
    assert_eq!(saved, Some(setup));
    ok(command(
        &mut core,
        Command::OpenScan {
            scan: SCAN.into(),
            variant: VariantId::first(),
        },
    ));
    let out = flats_found(&mut core, &["/flats/m1.NEF"]);
    let source = out
        .effects
        .iter()
        .find_map(|e| {
            if let Effect::Render { source, .. } = e {
                Some(source.clone())
            } else {
                None
            }
        })
        .unwrap();
    assert_eq!(
        source.flat.as_deref(),
        Some(std::path::Path::new("/flats/m1.NEF")),
        "the copy's flat-field"
    );
}

#[test]
fn a_frame_that_cant_be_rendered_doesnt_hold_up_its_import() {
    let mut core = opened(1);
    let out = ok(import(
        &mut core,
        ImportTarget::ExistingRoll { roll: ROLL.into() },
        1,
    ));
    let Outcome::Ok(Reply::Imported { scan, .. }) = out.response.outcome.clone() else {
        panic!()
    };
    let f = FrameId::for_index(1);
    ok(core.handle(Input::Fact(Fact::FrameRead {
        scan: scan.clone(),
        frame: f.clone(),
        problem: None,
    })));
    let out = ok(core.handle(Input::Fact(Fact::RenderFailed {
        scan,
        variant: VariantId::first(),
        frame: f,
        rev: 0,
        problem: FileProblem::Other,
    })));
    let done = event_of(&out, |e| {
        if let Event::ImportProgress {
            total,
            rendered,
            failed,
            ..
        } = e
        {
            Some((*total, *rendered, failed.clone()))
        } else {
            None
        }
    });
    assert_eq!(
        done,
        Some((1, 1, vec!["IMG_0001.CR3".to_owned()])),
        "done with, and named"
    );
}

#[test]
fn an_imports_progress_moves_through_its_stages() {
    let mut core = opened(1);
    flats_found(&mut core, &[FLAT]);
    let out = ok(import(
        &mut core,
        ImportTarget::ExistingRoll { roll: ROLL.into() },
        3,
    ));
    let Outcome::Ok(Reply::Imported { scan, .. }) = out.response.outcome.clone() else {
        panic!()
    };
    let rev = analysis(&out);
    type Progress = (u32, u32, u32, Vec<String>, Vec<FrameId>);
    let progress = |out: Output| -> Option<Progress> {
        out.batch.events.into_iter().find_map(|e| match e {
            Event::ImportProgress {
                total: 3,
                read,
                detected,
                rendered,
                failed,
                check,
                ..
            } => Some((read, detected, rendered, failed, check)),
            _ => None,
        })
    };
    let f = FrameId::for_index;
    assert_eq!(progress(out), Some((0, 0, 0, vec![], vec![])));
    let read = |core: &mut Core, i: u32, problem: Option<FileProblem>| {
        progress(core.handle(Input::Fact(Fact::FrameRead {
            scan: scan.clone(),
            frame: f(i),
            problem,
        })))
    };
    assert_eq!(read(&mut core, 1, None), Some((1, 0, 0, vec![], vec![])));
    assert_eq!(
        read(&mut core, 1, None),
        None,
        "each frame counts once, whichever variant's analysis read it"
    );
    // A file that can't be read is done with in every stage.
    let unreadable = vec!["IMG_0002.CR3".to_owned()];
    assert_eq!(
        read(&mut core, 2, Some(FileProblem::NotRaw)),
        Some((2, 1, 1, unreadable.clone(), vec![]))
    );
    assert_eq!(
        read(&mut core, 3, None),
        Some((3, 1, 1, unreadable.clone(), vec![]))
    );
    // The frames detection was unsure of are to be checked, until an analysis places them sure.
    let corners = |origin| {
        Some(Corners {
            points: [[10.0, 10.0], [500.0, 10.0], [500.0, 300.0], [10.0, 300.0]],
            origin,
        })
    };
    let detected = |core: &mut Core, i: u32, origin| {
        progress(core.handle(Input::Fact(Fact::FrameDetected {
            scan: scan.clone(),
            variant: VariantId::first(),
            rev,
            frame: f(i),
            corners: corners(origin),
            edges: Default::default(),
            base_clips: false,
        })))
    };
    assert_eq!(
        detected(&mut core, 1, CornerOrigin::Detected),
        Some((3, 2, 1, unreadable.clone(), vec![]))
    );
    assert_eq!(
        detected(&mut core, 3, CornerOrigin::Unsure),
        Some((3, 3, 1, unreadable.clone(), vec![f(3)]))
    );
    assert_eq!(
        detected(&mut core, 3, CornerOrigin::Detected),
        Some((3, 3, 1, unreadable.clone(), vec![]))
    );
    // Rendered: done when every frame is.
    let rendered = |core: &mut Core, i: u32| {
        progress(core.handle(Input::Fact(Fact::Rendered {
            scan: scan.clone(),
            variant: VariantId::first(),
            frame: f(i),
            rev: 1,
            stats: stats(0.0),
            capture: [600, 400],
        })))
    };
    assert_eq!(
        rendered(&mut core, 1),
        Some((3, 3, 2, unreadable.clone(), vec![]))
    );
    assert_eq!(rendered(&mut core, 3), Some((3, 3, 3, unreadable, vec![])));
    assert_eq!(rendered(&mut core, 3), None, "done");
}

/// Renders can land first (a scan brought back with its settings, files slow off a share): the
/// reads and detections after them still count, and the import is done (#665).
#[test]
fn an_imports_progress_waits_for_every_stage_whichever_comes_first() {
    let mut core = opened(1);
    flats_found(&mut core, &[FLAT]);
    let out = ok(import(
        &mut core,
        ImportTarget::ExistingRoll { roll: ROLL.into() },
        2,
    ));
    let Outcome::Ok(Reply::Imported { scan, .. }) = out.response.outcome.clone() else {
        panic!()
    };
    let rev = analysis(&out);
    let f = FrameId::for_index;
    let progress = |out: Output| {
        out.batch.events.into_iter().find_map(|e| match e {
            Event::ImportProgress {
                read,
                detected,
                rendered,
                done,
                ..
            } => Some((read, detected, rendered, done)),
            _ => None,
        })
    };
    let mut fact = |fact: Fact| progress(core.handle(Input::Fact(fact)));
    let rendered = |i| Fact::Rendered {
        scan: scan.clone(),
        variant: VariantId::first(),
        frame: f(i),
        rev: 1,
        stats: stats(0.0),
        capture: [600, 400],
    };
    let read = |i| Fact::FrameRead {
        scan: scan.clone(),
        frame: f(i),
        problem: None,
    };
    let detected = |i| Fact::FrameDetected {
        scan: scan.clone(),
        variant: VariantId::first(),
        rev,
        frame: f(i),
        corners: None,
        edges: Default::default(),
        base_clips: false,
    };
    assert_eq!(fact(rendered(1)), Some((0, 0, 1, false)));
    assert_eq!(
        fact(rendered(2)),
        Some((0, 0, 2, false)),
        "rendered, not read"
    );
    assert_eq!(fact(read(1)), Some((1, 0, 2, false)));
    assert_eq!(
        fact(read(2)),
        Some((2, 0, 2, true)),
        "done once every frame is read"
    );
    assert_eq!(fact(detected(1)), Some((2, 1, 2, true)));
    assert_eq!(fact(detected(2)), Some((2, 2, 2, true)));
    assert_eq!(fact(rendered(2)), None, "every stage over: no more reports");
}

#[test]
fn importing_a_new_scan_of_a_roll_keeps_its_pick() {
    let mut core = opened(1);
    let out = ok(import(
        &mut core,
        ImportTarget::ExistingRoll { roll: ROLL.into() },
        3,
    ));
    let Outcome::Ok(Reply::Imported { roll, .. }) = out.response.outcome else {
        panic!()
    };
    assert_eq!(roll, RollId::from(ROLL));
    let rolls = library(&mut core);
    assert_eq!(rolls[0].scans.len(), 2);
    assert_eq!(
        rolls[0].pick,
        Some(Pick {
            scan: SCAN.into(),
            variant: VariantId::first()
        })
    );
    assert_eq!(
        err(&import(
            &mut core,
            ImportTarget::ExistingRoll { roll: ROLL.into() },
            0
        )),
        &CommandError::EmptyFolder
    );
}

/// A folder another library made: a roll of its own, with a corrected variant.
fn carried() -> ExistingScan {
    let mut meta = RollMeta::new("r-00000000ccc1".into(), "Gold 200 · May 2026");
    meta.stock = Some(Stock::custom("Gold 200 (expired)", Process::C41, Some(200)));
    let file = ScanFile::new(
        Scan::new("s-00000000ccc2".into(), &["A.NEF".into(), "B.NEF".into()]),
        meta,
    );
    let mut v = Variant::new(
        VariantMeta {
            id: "v-0000ccc3".into(),
            name: "warm".into(),
            film_type: FilmType::C41,
            bw_source: Default::default(),
        },
        &file.scan,
    );
    v.frame_mut(&FrameId::for_index(2)).unwrap().state = FrameState::Accepted;
    ExistingScan {
        file,
        variants: vec![v],
        stamps: Stamps::default(),
    }
}

#[test]
fn a_folder_that_carries_its_roll_brings_it_back() {
    let mut core = opened(1);
    let existing = carried();
    // The target doesn't apply: the folder knows its roll (FR-LIB-12).
    let out = ok(core.handle(carrying(
        "/old/gold",
        ImportTarget::ExistingRoll { roll: ROLL.into() },
        existing.clone(),
    )));
    assert_eq!(
        out.response.outcome,
        Outcome::Ok(Reply::Imported {
            roll: "r-00000000ccc1".into(),
            scan: "s-00000000ccc2".into()
        })
    );
    let roll = library(&mut core)
        .into_iter()
        .find(|r| r.meta.id.as_str() == "r-00000000ccc1")
        .unwrap();
    assert_eq!(roll.meta, existing.file.roll);
    assert_eq!(
        roll.pick,
        Some(Pick {
            scan: "s-00000000ccc2".into(),
            variant: "v-0000ccc3".into()
        })
    );
    let summary = roll.scans[0].summary.as_ref().unwrap();
    assert_eq!(
        summary.variants[0].states,
        [FrameState::Auto, FrameState::Accepted]
    );
    assert!(
        out.batch
            .events
            .iter()
            .any(|e| matches!(e, Event::CustomStocks { .. })),
        "its custom stock is remembered"
    );
    assert!(
        !writes(&out)
            .iter()
            .any(|d| matches!(d, DocRef::Scan { .. } | DocRef::Variant { .. })),
        "its files are as they were"
    );
    assert_eq!(renders(&out).len(), 2, "its previews are made");
    assert!(
        out.effects
            .iter()
            .any(|e| matches!(e, Effect::Analyse { .. })),
        "it is analysed, which reads its frames"
    );
    assert!(out.batch.events.iter().any(|e| matches!(
        e,
        Event::ImportProgress {
            total: 2,
            read: 0,
            ..
        }
    )));
    // Twice is refused.
    let again = core.handle(carrying(
        "/old/gold",
        ImportTarget::ExistingRoll { roll: ROLL.into() },
        existing,
    ));
    assert_eq!(
        err(&again),
        &CommandError::AlreadyInLibrary {
            scan: "s-00000000ccc2".into()
        }
    );
}

#[test]
fn a_folder_of_a_roll_in_the_library_joins_it() {
    let mut core = opened(1);
    let mut existing = carried();
    existing.file.roll = meta();
    existing.file.roll.notes = "the folder's older copy".into();
    let out = ok(core.handle(carrying(
        "/old/portra-2",
        ImportTarget::NewRoll {
            meta: RollMeta::new("x".into(), ""),
        },
        existing,
    )));
    let Outcome::Ok(Reply::Imported { roll, .. }) = out.response.outcome.clone() else {
        panic!()
    };
    assert_eq!(roll, RollId::from(ROLL));
    let rolls = library(&mut core);
    assert_eq!((rolls.len(), rolls[0].scans.len()), (1, 2));
    assert_eq!(rolls[0].meta.notes, "", "the library's metadata wins");
    assert!(
        writes(&out).contains(&DocRef::Scan {
            scan: "s-00000000ccc2".into()
        }),
        "and is written back to the folder"
    );
}

/// A folder whose saved state can't be read is never imported as new over it (NFR-REL-02).
#[test]
fn a_folder_whose_state_cant_be_read_isnt_imported() {
    let mut core = opened(1);
    let before = library(&mut core);
    for problem in [
        newer(),
        StateProblem::Damaged {
            file: "/old/gold/.halid/variants/default.json".into(),
        },
    ] {
        let out = core.handle(folder_with(
            "/old/gold",
            ImportTarget::ExistingRoll { roll: ROLL.into() },
            3,
            FolderState::Unreadable {
                problem: problem.clone(),
            },
        ));
        assert_eq!(err(&out), &CommandError::UnreadableState { problem });
        assert!(
            out.effects.is_empty(),
            "nothing written, nothing analysed: {:?}",
            out.effects
        );
    }
    assert_eq!(library(&mut core), before);
}

/// A library scan whose saved state can't be read doesn't open, nor goes offline (NFR-REL-02).
#[test]
fn a_scan_whose_state_cant_be_read_doesnt_open() {
    let mut core = unloaded();
    ok(core.handle(Input::Fact(Fact::ScanUnavailable {
        scan: SCAN.into(),
        gone: None,
    })));
    let out = ok(core.handle(Input::Fact(Fact::ScanUnreadable {
        scan: SCAN.into(),
        problem: newer(),
    })));
    assert!(
        out.batch.events.contains(&Event::ScanStatus {
            scan: SCAN.into(),
            offline: false
        }),
        "its folder is there"
    );
    assert!(out.effects.is_empty());
    // A command that needs it reads it again, and the shell finds it as it was.
    let read_again = |core: &mut Core, c: Command| {
        let out = command(core, c);
        assert_eq!(
            out.effects,
            [Effect::ReadScan {
                scan: SCAN.into(),
                folder: "/scans/portra".into(),
                unreadable: Some(newer()),
            }]
        );
        core.handle(Input::Fact(Fact::ScanUnreadable {
            scan: SCAN.into(),
            problem: newer(),
        }))
    };
    let open = read_again(
        &mut core,
        Command::OpenScan {
            scan: SCAN.into(),
            variant: VariantId::first(),
        },
    );
    assert_eq!(
        err(&open),
        &CommandError::UnreadableState { problem: newer() }
    );
    let get = read_again(
        &mut core,
        Command::GetVariant {
            scan: SCAN.into(),
            variant: VariantId::first(),
        },
    );
    assert_eq!(
        err(&get),
        &CommandError::UnreadableState { problem: newer() }
    );
    // The UI hears of it once, the snapshot lists it, and it hears again once it reads.
    assert!(out.batch.events.contains(&Event::ScanUnreadable {
        scan: SCAN.into(),
        problem: Some(newer())
    }));
    let again = ok(core.handle(Input::Fact(Fact::ScanUnreadable {
        scan: SCAN.into(),
        problem: newer(),
    })));
    assert!(
        !again
            .batch
            .events
            .iter()
            .any(|e| matches!(e, Event::ScanUnreadable { .. })),
        "nothing new"
    );
    let snapshot = command(&mut core, Command::Snapshot);
    let listed = event_of(&snapshot, |e| {
        if let Event::Library { unreadable, .. } = e {
            Some(unreadable.clone())
        } else {
            None
        }
    });
    assert_eq!(
        listed,
        Some(vec![UnreadableScan {
            scan: SCAN.into(),
            problem: newer()
        }])
    );
    let file = scan_file(2);
    let read = ok(core.handle(Input::Fact(Fact::ScanLoaded {
        kept_at: None,
        scan: SCAN.into(),
        files: present(&file),
        variants: vec![variant("default", &file)],
        file: Box::new(file),
        stamps: Stamps::default(),
    })));
    assert!(read.batch.events.contains(&Event::ScanUnreadable {
        scan: SCAN.into(),
        problem: None
    }));
    ok(command(
        &mut core,
        Command::OpenScan {
            scan: SCAN.into(),
            variant: VariantId::first(),
        },
    ));
}

fn damage() -> StateProblem {
    StateProblem::Damaged {
        file: "/scans/portra/.halid/scan.json".into(),
    }
}

/// A scan read before, with setup `rig`, pick `warm` and recipe `cool`, now damaged.
fn damaged() -> Core {
    let mut core = unloaded();
    let mut file = scan_file(2);
    file.scan.scan_date = Some("2026-09-01".parse().unwrap());
    let setup = ScanSetup {
        id: "rig".into(),
        name: "Rig".into(),
        flat_field: Some("/scans/portra/FLAT.NEF".into()),
        ..Default::default()
    };
    file.scan.scan_setup_id = Some(setup.id.clone());
    file.scan.setup = Some(setup);
    ok(core.handle(Input::Fact(Fact::ScanLoaded {
        kept_at: None,
        scan: SCAN.into(),
        files: present(&file),
        variants: vec![variant("warm", &file)],
        file: Box::new(file),
        stamps: Stamps::default(),
    })));
    let init = Init {
        library: LibraryFile::new(library(&mut core)),
        recipes: vec![Recipe {
            name: "cool".into(),
            steps: LabCorrection {
                y: 2,
                ..Default::default()
            },
        }],
        recipe_by_stock: [("kodak-portra-400".to_owned(), "cool".to_owned())].into(),
        ..Default::default()
    };
    let mut core = Core::new(init, Box::new(CountingIds::default()));
    ok(core.handle(Input::Fact(Fact::ScanUnreadable {
        scan: SCAN.into(),
        problem: damage(),
    })));
    core
}

/// RAW files shot at these minutes past two.
fn shot(files: &[(&str, u8)]) -> Vec<RawFile> {
    let at = |m: u8| halid_core::model::DateTime::new("2026-09-22".parse().unwrap(), 14, m, 0);
    files
        .iter()
        .enumerate()
        .map(|(i, &(n, m))| RawFile {
            name: n.into(),
            identity: RawIdentity {
                size: 1000 + i as u64,
                captured: at(m),
            },
        })
        .collect()
}

/// A new scan's frames in frame order (FR-IMP-01), whatever order the shell found them in.
#[test]
fn a_new_scans_frames_are_in_frame_order() {
    let mut core = opened(1);
    let Input::Fact(Fact::Import(mut f)) = folder(
        "/scans/new",
        ImportTarget::ExistingRoll { roll: ROLL.into() },
        0,
        None,
    ) else {
        unreachable!()
    };
    f.files = shot(&[
        ("DSC_0002.NEF", 4),
        ("DSC_9999.NEF", 2),
        ("DSC_0001.NEF", 3),
        ("DSC_9998.NEF", 1),
    ]);
    let out = ok(core.handle(Input::Fact(Fact::Import(f))));
    let saved = scan_files(&core, &out).into_iter().next().unwrap();
    assert_eq!(
        saved
            .scan
            .frames
            .iter()
            .map(|f| f.file.as_str())
            .collect::<Vec<_>>(),
        [
            "DSC_9998.NEF",
            "DSC_9999.NEF",
            "DSC_0001.NEF",
            "DSC_0002.NEF"
        ]
    );
}

/// The damaged scan started over from `files`, its state set aside first.
fn started_over(core: &mut Core, files: Vec<RawFile>) -> Output {
    let asked = ok(core.handle(Input::Fact(Fact::StartingOver {
        scan: SCAN.into(),
        files,
    })));
    assert_eq!(asked.response.outcome, Outcome::Ok(Reply::Pending));
    assert_eq!(
        asked.effects,
        [Effect::SetAside {
            folder: "/scans/portra".into(),
            name: "damaged".into()
        }]
    );
    ok(core.handle(Input::Fact(Fact::SetAside {
        folder: "/scans/portra".into(),
        problem: None,
    })))
}

/// What start over would set `settings` aside as, or why not; the set-aside isn't answered.
fn set_aside_as(
    core: &mut Core,
    settings: &FolderSettings,
    import: &FolderImport,
) -> Result<String, CommandError> {
    let mut f = import.clone();
    f.aside = Some(settings.clone());
    let out = core.handle(Input::Fact(Fact::Import(Box::new(f))));
    match (out.response.outcome, &out.effects[..]) {
        (Outcome::Error(e), _) => Err(e),
        (Outcome::Ok(Reply::Pending), [Effect::SetAside { name, .. }]) => Ok(name.clone()),
        other => panic!("{other:?}"),
    }
}

/// Where earlier `settings` would come back to, or why not; the bring back isn't answered.
fn brought_back_to(
    core: &mut Core,
    scan: &str,
    settings: &FolderSettings,
    files: &[String],
) -> Result<std::path::PathBuf, CommandError> {
    let out = core.handle(Input::Fact(Fact::EarlierPeeked {
        scan: scan.into(),
        name: "previous".into(),
        settings: Some(settings.clone()),
        files: files.to_vec(),
    }));
    match (out.response.outcome, &out.effects[..]) {
        (Outcome::Error(e), _) => Err(e),
        (Outcome::Ok(Reply::Pending), [Effect::BringBack { folder, .. }]) => Ok(folder.clone()),
        other => panic!("{other:?}"),
    }
}

/// A scan started over keeps its import's frame order: the shell lists by name.
#[test]
fn a_scan_started_over_keeps_its_frame_order() {
    let mut core = damaged();
    let files = shot(&[
        ("DSC_0001.NEF", 3),
        ("DSC_0002.NEF", 4),
        ("DSC_9998.NEF", 1),
        ("DSC_9999.NEF", 2),
    ]);
    let out = started_over(&mut core, files);
    let [file] = &scan_files(&core, &out)[..] else {
        panic!("one scan.json written")
    };
    assert_eq!(
        file.scan
            .frames
            .iter()
            .map(|f| f.file.as_str())
            .collect::<Vec<_>>(),
        [
            "DSC_9998.NEF",
            "DSC_9999.NEF",
            "DSC_0001.NEF",
            "DSC_0002.NEF"
        ]
    );
}

/// "Start over": the same scan of the same roll, from its RAW files, as an import would.
#[test]
fn a_damaged_scan_starts_over_in_its_roll() {
    let mut core = damaged();
    let files = raws(["DSC_0001.NEF", "DSC_0002.NEF", "DSC_0003.NEF", "FLAT.NEF"]);
    let out = started_over(&mut core, files);
    assert!(out.batch.events.contains(&Event::ScanUnreadable {
        scan: SCAN.into(),
        problem: None
    }));
    let [file] = &scan_files(&core, &out)[..] else {
        panic!("one scan.json written")
    };
    assert_eq!(file.scan.id, ScanId::from(SCAN));
    assert_eq!(
        file.scan
            .frames
            .iter()
            .map(|f| f.file.as_str())
            .collect::<Vec<_>>(),
        ["DSC_0001.NEF", "DSC_0002.NEF", "DSC_0003.NEF"],
        "the flat-field isn't a frame"
    );
    assert_eq!(file.scan.scan_date, Some("2026-09-01".parse().unwrap()));
    assert_eq!(
        (
            file.scan.scan_setup_id.as_deref(),
            file.scan.setup.as_ref().map(|s| s.name.as_str())
        ),
        (Some("rig"), Some("Rig"))
    );
    assert_eq!(file.roll, meta());
    let variants: Vec<Variant> = written(&core, &out)
        .into_iter()
        .filter_map(|d| {
            if let Doc::Variant { variant, .. } = d {
                Some(*variant)
            } else {
                None
            }
        })
        .collect();
    let [v] = &variants[..] else {
        panic!("one variant written")
    };
    assert_eq!(
        (&v.meta.id, v.meta.name.as_str()),
        (&VariantId::first(), "default")
    );
    assert_eq!(
        v.recipe.as_ref().map(|r| r.name.as_str()),
        Some("cool"),
        "the stock's recipe"
    );
    assert!(
        v.frames
            .values()
            .all(|f| f.lab == LabCorrection::default() && f.state == FrameState::Auto),
        "every frame from auto"
    );
    let rolls = library(&mut core);
    assert_eq!(
        (rolls.len(), rolls[0].scans.len()),
        (1, 1),
        "the same scan of the same roll"
    );
    assert_eq!(
        rolls[0].pick,
        Some(Pick {
            scan: SCAN.into(),
            variant: VariantId::first()
        }),
        "the pick moves to its variant now"
    );
    ok(command(
        &mut core,
        Command::OpenScan {
            scan: SCAN.into(),
            variant: VariantId::first(),
        },
    ));
}

/// The settings a folder already has, read against the library (FR-IMP-09).
#[test]
fn a_folders_settings_say_what_importing_it_asks() {
    let mut core = opened(1);
    let brief = |scan: &str| {
        Box::new(ScanBrief {
            roll: Some("Portra".into()),
            scan: Some(scan.into()),
            files: 1,
            scanned: None,
        })
    };
    let saved = |scan: &str| FolderSettings::Saved {
        scan: brief(scan),
        saved: Some(1_762_800_000),
    };
    let listed = |core: &mut Core, settings: FolderSettings| {
        let found = ok(core.handle(Input::Fact(Fact::FolderFound {
            path: "/scans/old".into(),
            files: vec!["IMG_0001.CR3".into()],
            settings: Some(settings),
            beside: vec![],
        })));
        let files = vec![RawGlance {
            name: "IMG_0001.CR3".into(),
            camera: None,
            captured: None,
            exposure: None,
            unevenness: None,
        }];
        let out = ok(core.handle(Input::Fact(Fact::FolderRead {
            rev: read_rev(&found),
            files,
        })));
        event_of(&out, |e| {
            if let Event::FolderListed { listing: Some(l) } = e {
                l.settings.clone()
            } else {
                None
            }
        })
        .unwrap()
    };
    assert_eq!(
        listed(&mut core, saved(SCAN)),
        FoundSettings::InLibrary {
            roll: ROLL.into(),
            scan: SCAN.into()
        }
    );
    assert_eq!(
        listed(&mut core, saved("s-00000000beef")),
        FoundSettings::Saved {
            scan: brief("s-00000000beef"),
            saved: Some(1_762_800_000)
        }
    );
    assert_eq!(
        listed(&mut core, FolderSettings::Unreadable { problem: damage() }),
        FoundSettings::Damaged { problem: damage() }
    );
    assert_eq!(
        listed(&mut core, FolderSettings::Unreadable { problem: newer() }),
        FoundSettings::Blocked { problem: newer() }
    );
    // Start over may set aside only what the listing says it may.
    let Input::Fact(Fact::Import(import)) = folder(
        "/scans/old",
        ImportTarget::ExistingRoll { roll: ROLL.into() },
        2,
        None,
    ) else {
        unreachable!()
    };
    assert_eq!(
        set_aside_as(&mut core, &saved(SCAN), &import),
        Err(CommandError::AlreadyInLibrary { scan: SCAN.into() })
    );
    assert_eq!(
        set_aside_as(&mut core, &saved("s-00000000beef"), &import),
        Ok("previous".into())
    );
    assert_eq!(
        set_aside_as(
            &mut core,
            &FolderSettings::Unreadable { problem: damage() },
            &import
        ),
        Ok("damaged".into())
    );
    assert_eq!(
        set_aside_as(
            &mut core,
            &FolderSettings::Unreadable { problem: newer() },
            &import
        ),
        Err(CommandError::UnreadableState { problem: newer() })
    );
}

/// #349: a refused import never leaves a folder's settings set aside.
#[test]
fn start_over_is_refused_before_anything_moves_when_the_import_would_be() {
    let mut core = opened(1);
    let saved = FolderSettings::Saved {
        scan: Box::new(ScanBrief {
            roll: Some("Gold".into()),
            scan: Some("s-00000000beef".into()),
            files: 1,
            scanned: None,
        }),
        saved: None,
    };
    let Input::Fact(Fact::Import(base)) = folder(
        "/scans/old",
        ImportTarget::ExistingRoll { roll: ROLL.into() },
        1,
        None,
    ) else {
        unreachable!()
    };
    let mut refused = |change: &dyn Fn(&mut FolderImport)| {
        let mut import = (*base).clone();
        change(&mut import);
        set_aside_as(&mut core, &saved, &import).unwrap_err()
    };
    assert_eq!(
        refused(&|i| i.setup = Some(draft("Copy stand", Some("/scans/old/IMG_0001.CR3")))),
        CommandError::EmptyFolder
    );
    assert!(matches!(
        refused(&|i| i.target = ImportTarget::ExistingRoll {
            roll: "r-00000000dead".into()
        }),
        CommandError::NotFound {
            what: Thing::Roll,
            ..
        }
    ));
    assert!(matches!(
        refused(&|i| i.recipe = Some("Gone".into())),
        CommandError::NotFound {
            what: Thing::Recipe,
            ..
        }
    ));
}

/// A folder carrying its state is refused without the person's answer (FR-IMP-09).
#[test]
fn an_import_keeps_a_folders_settings_only_when_told() {
    let mut core = opened(1);
    let before = library(&mut core);
    let Input::Fact(Fact::Import(mut asked)) = carrying(
        "/old/gold",
        ImportTarget::ExistingRoll { roll: ROLL.into() },
        carried(),
    ) else {
        unreachable!()
    };
    for settings in [None, Some(SettingsChoice::StartOver)] {
        asked.settings = settings;
        let out = core.handle(Input::Fact(Fact::Import(asked.clone())));
        assert_eq!(err(&out), &CommandError::SettingsFound, "{settings:?}");
        assert!(
            out.effects.is_empty(),
            "nothing written, nothing analysed: {:?}",
            out.effects
        );
    }
    assert_eq!(library(&mut core), before);
    asked.settings = Some(SettingsChoice::Keep);
    let out = ok(core.handle(Input::Fact(Fact::Import(asked))));
    assert_eq!(
        out.response.outcome,
        Outcome::Ok(Reply::Imported {
            roll: "r-00000000ccc1".into(),
            scan: "s-00000000ccc2".into()
        })
    );
    let Input::Fact(Fact::Import(mut fresh)) = folder(
        "/scans/new",
        ImportTarget::ExistingRoll { roll: ROLL.into() },
        2,
        None,
    ) else {
        unreachable!()
    };
    fresh.settings = Some(SettingsChoice::Keep);
    let out = ok(core.handle(Input::Fact(Fact::Import(fresh))));
    let Outcome::Ok(Reply::Imported { roll, .. }) = out.response.outcome else {
        panic!()
    };
    assert_eq!(
        roll,
        RollId::from(ROLL),
        "a new scan of the roll it was told"
    );
}

/// Earlier settings come back only to an online scan, readable, not another's (FR-DATA-08).
#[test]
fn earlier_settings_come_back_only_when_they_can() {
    let mut core = opened(1);
    let files = ["DSC_0001.NEF".to_owned()];
    let brief = |scan: &str| FolderSettings::Saved {
        scan: Box::new(ScanBrief {
            roll: Some("Gold".into()),
            scan: Some(scan.into()),
            files: 2,
            scanned: None,
        }),
        saved: None,
    };
    assert_eq!(
        brought_back_to(&mut core, SCAN, &brief("s-00000000ccc2"), &files),
        Ok("/scans/portra".into())
    );
    assert_eq!(
        brought_back_to(&mut core, SCAN, &brief(SCAN), &files),
        Ok("/scans/portra".into()),
        "its own, set aside by hand"
    );
    assert_eq!(
        brought_back_to(&mut core, SCAN, &brief("s-00000000ccc2"), &[]),
        Err(CommandError::EmptyFolder),
        "into a folder without RAW files"
    );
    assert_eq!(
        brought_back_to(
            &mut core,
            SCAN,
            &FolderSettings::Unreadable { problem: damage() },
            &files
        ),
        Err(CommandError::UnreadableState { problem: damage() })
    );
    assert!(matches!(
        brought_back_to(
            &mut core,
            "s-00000000dead",
            &brief("s-00000000ccc2"),
            &files
        ),
        Err(CommandError::NotFound {
            what: Thing::Scan,
            ..
        })
    ));
    ok(core.handle(carrying(
        "/old/gold",
        ImportTarget::NewRoll {
            meta: RollMeta::new("".into(), ""),
        },
        carried(),
    )));
    assert_eq!(
        brought_back_to(&mut core, SCAN, &brief("s-00000000ccc2"), &files),
        Err(CommandError::AlreadyInLibrary {
            scan: "s-00000000ccc2".into()
        })
    );
    ok(core.handle(Input::Fact(Fact::ScanUnavailable {
        scan: SCAN.into(),
        gone: None,
    })));
    assert!(matches!(
        brought_back_to(&mut core, SCAN, &brief("s-00000000beef"), &files),
        Err(CommandError::Offline { .. })
    ));
}

/// Earlier settings brought back take the library's place of the scan in the folder.
#[test]
fn a_scan_brought_back_takes_the_place_of_the_one_in_its_folder() {
    let mut core = opened(1);
    let back = |core: &mut Core, state: ExistingScan| {
        core.handle(Input::Fact(Fact::BroughtBack {
            scan: SCAN.into(),
            name: "previous".into(),
            path: "/scans/portra".into(),
            files: raws(["A.NEF", "B.NEF"]),
            state: FolderState::Saved {
                scan: Box::new(state),
            },
            set_aside: Some("previous-2".into()),
            kept_at: None,
            restored: Vec::new(),
        }))
    };
    let mut theirs = carried();
    theirs.file.scan.id = "s-00000000dead".into();
    ok(core.handle(carrying(
        "/old/dead",
        ImportTarget::NewRoll {
            meta: RollMeta::new("".into(), ""),
        },
        theirs.clone(),
    )));
    let before = library(&mut core);
    let out = back(&mut core, theirs);
    assert_eq!(
        err(&out),
        &CommandError::AlreadyInLibrary {
            scan: "s-00000000dead".into()
        }
    );
    assert_eq!(
        out.effects,
        [Effect::SwapBack {
            folder: "/scans/portra".into(),
            own: Some("previous-2".into()),
            name: "previous".into()
        }],
        "the two change places again"
    );
    assert_eq!(library(&mut core), before, "nothing changed");
    let out = ok(back(&mut core, carried()));
    assert_eq!(
        out.response.outcome,
        Outcome::Ok(Reply::BroughtBack {
            roll: "r-00000000ccc1".into(),
            scan: "s-00000000ccc2".into(),
            set_aside: Some("previous-2".into())
        })
    );
    let rolls = library(&mut core);
    assert!(
        rolls.iter().all(|r| r.meta.id.as_str() != ROLL),
        "the roll it left, with no scans, goes"
    );
    let gold = rolls
        .iter()
        .find(|r| r.meta.id.as_str() == "r-00000000ccc1")
        .unwrap();
    let entry = gold
        .scans
        .iter()
        .find(|e| e.id.as_str() == "s-00000000ccc2")
        .unwrap();
    assert_eq!(entry.path.to_str(), Some("/scans/portra"));
    assert_eq!(
        entry.summary.as_ref().unwrap().variants[0].states,
        [FrameState::Auto, FrameState::Accepted]
    );
}

/// Only a damaged scan starts over; anything else is refused and nothing changes.
#[test]
fn only_a_damaged_scan_starts_over() {
    let scan = ScanId::from(SCAN);
    let files = raws(["DSC_0001.NEF"]);
    let refused = |core: &mut Core, files: Vec<RawFile>| {
        let out = core.handle(Input::Fact(Fact::StartingOver {
            scan: SCAN.into(),
            files,
        }));
        assert!(
            out.effects.is_empty() && writes(&out).is_empty(),
            "{:?}",
            out.effects
        );
        err(&out).clone()
    };
    let mut core = opened(1);
    assert_eq!(
        refused(&mut core, files.clone()),
        CommandError::NotDamaged { scan: scan.clone() }
    );
    let mut core = unloaded();
    ok(core.handle(Input::Fact(Fact::ScanUnreadable {
        scan: SCAN.into(),
        problem: newer(),
    })));
    assert_eq!(
        refused(&mut core, files.clone()),
        CommandError::NotDamaged { scan: scan.clone() }
    );
    let mut core = unloaded();
    ok(core.handle(Input::Fact(Fact::ScanUnavailable {
        scan: SCAN.into(),
        gone: None,
    })));
    assert_eq!(
        refused(&mut core, files.clone()),
        CommandError::Offline { scan: scan.clone() }
    );
    let mut core = damaged();
    assert_eq!(
        refused(&mut core, raws(["FLAT.NEF"])),
        CommandError::EmptyFolder,
        "only its flat-field"
    );
    let out = core.handle(Input::Fact(Fact::StartingOver {
        scan: "s-00000000dead".into(),
        files,
    }));
    assert!(matches!(err(&out), CommandError::NotFound { .. }));
}

#[test]
fn files_restored_from_their_bak_are_told() {
    let mut core = opened(1);
    let files = vec![std::path::PathBuf::from("/scans/portra/.halid/scan.json")];
    let out = ok(core.handle(Input::Fact(Fact::Restored {
        files: files.clone(),
    })));
    assert!(out.batch.events.contains(&Event::Restored { files }));
}

/// A scan of `frames` frames whose RAW files' identities were recorded.
fn identified(frames: u32) -> ScanFile {
    let mut file = scan_file(frames);
    for (i, f) in file.scan.frames.iter_mut().enumerate() {
        f.identity = Some(RawIdentity {
            size: 5000 + i as u64,
            captured: format!("2026-09-20T10:00:{i:02}").parse().ok(),
        });
    }
    file
}

#[test]
fn a_renamed_raw_is_found_again_and_a_gone_one_shows_as_missing() {
    let mut core = unloaded();
    let file = identified(3);
    let mut now: Vec<RawFile> = file
        .scan
        .frames
        .iter()
        .map(|f| RawFile {
            name: f.file.clone(),
            identity: f.identity.unwrap(),
        })
        .collect();
    now[1].name = "renamed in Finder.NEF".into();
    now.remove(2);
    let out = ok(core.handle(Input::Fact(Fact::ScanLoaded {
        kept_at: None,
        scan: SCAN.into(),
        files: now,
        variants: vec![variant("default", &file)],
        file: Box::new(file),
        stamps: Stamps::default(),
    })));
    let saved = scan_files(&core, &out)
        .into_iter()
        .next()
        .expect("scan.json is saved with the new name");
    assert_eq!(saved.scan.frames[1].file, "renamed in Finder.NEF");
    assert_eq!(
        saved.scan.frames[2].file, "DSC_0003.NEF",
        "a gone file keeps its frame"
    );
    let open = ok(command(
        &mut core,
        Command::OpenScan {
            scan: SCAN.into(),
            variant: VariantId::first(),
        },
    ));
    let Some(Event::ScanOpened { snapshot }) = open
        .batch
        .events
        .iter()
        .find(|e| matches!(e, Event::ScanOpened { .. }))
    else {
        panic!()
    };
    assert_eq!(
        snapshot
            .frames
            .iter()
            .map(|f| f.missing)
            .collect::<Vec<_>>(),
        [false, false, true]
    );
    assert_eq!(snapshot.frames[1].file, "renamed in Finder.NEF");
}

/// #226: on focus a read scan is matched to its RAW files again (FR-DATA-07).
#[test]
fn a_raw_renamed_or_gone_since_the_scan_was_read_is_found_at_focus() {
    let mut core = unloaded();
    let file = identified(3);
    let mut now: Vec<RawFile> = file
        .scan
        .frames
        .iter()
        .map(|f| RawFile {
            name: f.file.clone(),
            identity: f.identity.unwrap(),
        })
        .collect();
    ok(core.handle(Input::Fact(Fact::ScanLoaded {
        kept_at: None,
        scan: SCAN.into(),
        files: now.clone(),
        variants: vec![variant("default", &file)],
        file: Box::new(file),
        stamps: Stamps::default(),
    })));
    ok(command(
        &mut core,
        Command::OpenScan {
            scan: SCAN.into(),
            variant: VariantId::first(),
        },
    ));
    now[1].name = "renamed in Finder.NEF".into();
    now.remove(2);
    let check = |files: &[RawFile]| {
        Input::Fact(Fact::FoldersChecked {
            folders: vec![FolderCheck {
                scan: SCAN.into(),
                folder: "/scans/portra".into(),
                gone: None,
                holds: Some(SCAN.into()),
                files: Some(files.to_vec()),
            }],
        })
    };
    let out = ok(core.handle(check(&now)));
    let saved = scan_files(&core, &out)
        .into_iter()
        .next()
        .expect("scan.json is saved with the new name");
    assert_eq!(saved.scan.frames[1].file, "renamed in Finder.NEF");
    let changed = changed_frames(&out);
    assert_eq!(
        changed
            .iter()
            .map(|f| (f.file.as_str(), f.missing))
            .collect::<Vec<_>>(),
        [
            ("DSC_0001.NEF", false),
            ("renamed in Finder.NEF", false),
            ("DSC_0003.NEF", true)
        ]
    );
    assert!(!renders(&out).is_empty(), "rendered again");
    // Nothing has changed since: nothing to do.
    let again = ok(core.handle(check(&now)));
    assert!(
        writes(&again).is_empty() && renders(&again).is_empty(),
        "{:?}",
        again.effects
    );
}

#[test]
fn a_scan_kept_in_the_data_directory_says_so() {
    let mut core = opened(2);
    let at = std::path::PathBuf::from("/data/scans/0123456789abcdef");
    let out = ok(core.handle(Input::Fact(Fact::KeptAt {
        scan: SCAN.into(),
        at: Some(at.clone()),
    })));
    assert!(out.batch.events.contains(&Event::ScanKeptAt {
        scan: SCAN.into(),
        at: Some(at.clone())
    }));
    let again = ok(core.handle(Input::Fact(Fact::KeptAt {
        scan: SCAN.into(),
        at: Some(at),
    })));
    assert!(again.batch.events.is_empty(), "told once");
}

/// The folder being read to import, if one is, as a snapshot says.
fn reading(core: &mut Core) -> Option<std::path::PathBuf> {
    let out = command(core, Command::Snapshot);
    out.batch.events.iter().find_map(|e| match e {
        Event::FolderReading { reading } => Some(reading.as_ref()?.path.clone()),
        _ => None,
    })
}

/// A folder to import, as the shell finds it: its RAW files by name.
fn found(core: &mut Core, path: &str, files: &[&str]) -> Output {
    let files = files.iter().map(|f| f.to_string()).collect();
    core.handle(Input::Fact(Fact::FolderFound {
        path: path.into(),
        files,
        settings: None,
        beside: vec![],
    }))
}

/// The revision of the folder read `out` asks for.
fn read_rev(out: &Output) -> u64 {
    out.effects
        .iter()
        .find_map(|e| {
            if let Effect::ReadFolder { rev, .. } = e {
                Some(*rev)
            } else {
                None
            }
        })
        .expect("a read")
}

fn glances(files: &[&str]) -> Vec<RawGlance> {
    files
        .iter()
        .map(|f| RawGlance {
            name: f.to_string(),
            camera: Some("Nikon Z 6II".into()),
            captured: None,
            exposure: None,
            unevenness: None,
        })
        .collect()
}

fn folder_events(out: &Output) -> Vec<&Event> {
    out.batch
        .events
        .iter()
        .filter(|e| matches!(e, Event::FolderReading { .. } | Event::FolderListed { .. }))
        .collect()
}

/// #339: the folder step says a folder is being read, and how far, before its listing.
#[test]
fn a_folder_to_import_is_read_in_the_background_saying_how_far_it_has_got() {
    let mut core = opened(1);
    let out = ok(found(
        &mut core,
        "/scans/roll",
        &["DSC_0002.NEF", "DSC_0001.NEF", "DSC_0003.NEF"],
    ));
    let rev = read_rev(&out);
    let reading = |read| Event::FolderReading {
        reading: Some(FolderReading {
            path: "/scans/roll".into(),
            files: 3,
            read,
        }),
    };
    assert_eq!(
        folder_events(&out),
        [&reading(0)],
        "at once, before any file is read"
    );
    assert!(out.effects.contains(&Effect::ReadFolder {
        path: "/scans/roll".into(),
        rev,
        files: vec![
            "DSC_0002.NEF".into(),
            "DSC_0001.NEF".into(),
            "DSC_0003.NEF".into()
        ]
    }));
    let progress =
        |core: &mut Core, read| ok(core.handle(Input::Fact(Fact::FolderProgress { rev, read })));
    assert_eq!(folder_events(&progress(&mut core, 2)), [&reading(2)]);
    assert!(
        folder_events(&progress(&mut core, 1)).is_empty(),
        "reported out of order: it never goes back"
    );
    let out = ok(core.handle(Input::Fact(Fact::FolderRead {
        rev,
        files: glances(&["DSC_0003.NEF", "DSC_0001.NEF", "DSC_0002.NEF"]),
    })));
    let [Event::FolderListed {
        listing: Some(listing),
    }, Event::FolderReading { reading: None }] = folder_events(&out)[..]
    else {
        panic!("{:?}", out.batch.events)
    };
    assert_eq!(
        listing.files,
        ["DSC_0001.NEF", "DSC_0002.NEF", "DSC_0003.NEF"],
        "in frame order"
    );
    assert_eq!(listing.camera.as_deref(), Some("Nikon Z 6II"));
    // A snapshot has it too.
    let out = command(&mut core, Command::Snapshot);
    assert!(out.batch.events.contains(&Event::FolderListed {
        listing: Some(listing.clone())
    }));
    assert!(out
        .batch
        .events
        .contains(&Event::FolderReading { reading: None }));
}

/// #339: another folder chosen is read instead; the first one's reports are dropped.
#[test]
fn a_folder_chosen_while_another_is_read_supersedes_it() {
    let mut core = opened(1);
    let first = read_rev(&ok(found(&mut core, "/scans/a", &["a1.NEF", "a2.NEF"])));
    let second = read_rev(&ok(found(&mut core, "/scans/b", &["b1.NEF"])));
    assert!(second > first);
    assert_eq!(
        reading(&mut core).as_deref(),
        Some(std::path::Path::new("/scans/b"))
    );
    assert!(
        folder_events(&ok(core.handle(Input::Fact(Fact::FolderProgress {
            rev: first,
            read: 1
        }))))
        .is_empty()
    );
    assert!(
        folder_events(&ok(core.handle(Input::Fact(Fact::FolderRead {
            rev: first,
            files: glances(&["a1.NEF", "a2.NEF"])
        }))))
        .is_empty(),
        "the first's listing never shows"
    );
    let out = ok(core.handle(Input::Fact(Fact::FolderRead {
        rev: second,
        files: glances(&["b1.NEF"]),
    })));
    assert!(
        matches!(folder_events(&out)[0], Event::FolderListed { listing: Some(l) } if l.path == std::path::Path::new("/scans/b"))
    );
    assert_eq!(reading(&mut core), None);
    // Read again, the next listing replaces this one only once it's read.
    let third = read_rev(&ok(found(&mut core, "/scans/a", &["a1.NEF", "a2.NEF"])));
    let out = command(&mut core, Command::Snapshot);
    assert!(out.batch.events.iter().any(|e| matches!(e, Event::FolderListed { listing: Some(l) } if l.path == std::path::Path::new("/scans/b"))), "still on show");
    assert!(out.batch.events.iter().any(|e| matches!(e, Event::FolderReading { reading: Some(r) } if r.path == std::path::Path::new("/scans/a"))));
    assert!(third > second);
}

/// #339: leaving the import, or starting another, lets its folder go.
#[test]
fn closing_the_import_folder_stops_its_read_and_forgets_its_listing() {
    let mut core = opened(1);
    let rev = read_rev(&ok(found(&mut core, "/scans/a", &["a1.NEF"])));
    ok(core.handle(Input::Fact(Fact::FolderRead {
        rev,
        files: glances(&["a1.NEF"]),
    })));
    let rev = read_rev(&ok(found(&mut core, "/scans/b", &["b1.NEF"])));
    let out = ok(command(&mut core, Command::CloseFolder));
    assert_eq!(
        folder_events(&out),
        [
            &Event::FolderReading { reading: None },
            &Event::FolderListed { listing: None }
        ]
    );
    assert_eq!(
        out.effects,
        [
            Effect::LookAfter {
                scan: SCAN.into(),
                folder: "/scans/portra".into(),
            },
            Effect::StopReadingFolder
        ]
    );
    let late = ok(core.handle(Input::Fact(Fact::FolderRead {
        rev,
        files: glances(&["b1.NEF"]),
    })));
    assert!(folder_events(&late).is_empty(), "read after it was let go");
    let again = ok(command(&mut core, Command::CloseFolder));
    assert!(
        again.batch.events.is_empty() && again.effects.is_empty(),
        "nothing to let go"
    );
}

/// A folder without RAW files is refused before anything is read; the one on show stays.
#[test]
fn a_folder_without_raw_files_is_refused_at_once() {
    let mut core = opened(1);
    let out = found(&mut core, "/scans/empty", &[]);
    assert_eq!(err(&out), &CommandError::EmptyFolder);
    assert!(out.batch.events.is_empty() && out.effects.is_empty());
}

/// The import being set up, as its steps are last told of it.
fn import_view(core: &mut Core) -> ImportView {
    let out = command(core, Command::Snapshot);
    event_of(&out, |e| match e {
        Event::Import { import } => Some(import.clone()),
        _ => None,
    })
    .expect("a snapshot says")
}

/// A folder listed for import; `flat`, its file that looks like a flat-field.
fn listed(core: &mut Core, path: &str, files: &[&str], flat: Option<&str>) -> Output {
    let rev = read_rev(&ok(found(core, path, files)));
    let mut glanced = glances(files);
    for g in &mut glanced {
        g.unevenness = Some(if Some(g.name.as_str()) == flat {
            0.0
        } else {
            1.0
        });
    }
    ok(core.handle(Input::Fact(Fact::FolderRead {
        rev,
        files: glanced,
    })))
}

fn change(core: &mut Core, patch: ImportPatch) -> Output {
    ok(command(core, Command::ChangeImport { patch }))
}

/// A setup in the library of this name, flat-field and film side: its ID.
fn stand(core: &mut Core, name: &str, flat: &str, mirrored: bool) -> String {
    let Outcome::Ok(Reply::Setup { setup }) =
        ok(command(core, Command::CreateSetup { name: name.into() }))
            .response
            .outcome
    else {
        panic!()
    };
    ok(command(
        core,
        Command::SetSetupFlat {
            setup: setup.id.clone(),
            flat: Some(flat.into()),
        },
    ));
    ok(command(
        core,
        Command::UpdateSetup {
            setup: setup.id.clone(),
            patch: SetupPatch {
                mirrored: Some(mirrored),
                ..Default::default()
            },
        },
    ));
    setup.id
}

/// #344: the setup step's flat, frames and film side are the core's to work out.
#[test]
fn an_import_suggests_the_folders_flat_field_or_else_its_setups() {
    let mut core = opened(1);
    stand(&mut core, "Stand", "/flats/stand.NEF", true);
    change(
        &mut core,
        ImportPatch {
            setup: Some("Stand".into()),
            ..Default::default()
        },
    );
    // No file of the folder looks like a flat-field: the setup's.
    listed(&mut core, "/scans/a", &["A1.NEF", "A2.NEF"], None);
    let v = import_view(&mut core);
    assert_eq!(
        v.suggested,
        Some(SuggestedFlat {
            path: "/flats/stand.NEF".into(),
            from: FlatFrom::Setup
        })
    );
    assert_eq!(v.flat, Some("/flats/stand.NEF".into()));
    assert_eq!(v.frames, ["A1.NEF", "A2.NEF"]);
    assert!(v.mirrored, "as the setup has it");
    // One does: the folder's own, and it's no frame.
    listed(
        &mut core,
        "/scans/b",
        &["B1.NEF", "FLAT.NEF", "B2.NEF"],
        Some("FLAT.NEF"),
    );
    let v = import_view(&mut core);
    assert_eq!(v.flat, Some("/scans/b/FLAT.NEF".into()));
    assert_eq!(v.suggested.map(|s| s.from), Some(FlatFrom::Folder));
    assert_eq!(v.frames, ["B1.NEF", "B2.NEF"]);
    // None: the file is a frame again.
    change(
        &mut core,
        ImportPatch {
            flat: Some(FlatChoice::None),
            ..Default::default()
        },
    );
    let v = import_view(&mut core);
    assert_eq!((v.flat, v.frames.len()), (None, 3));
    // A file picked, kept while another choice is made.
    let picked = || ImportPatch {
        flat_file: Some("/flats/other.NEF".into()),
        ..Default::default()
    };
    change(&mut core, picked());
    assert_eq!(import_view(&mut core).flat, Some("/flats/other.NEF".into()));
    change(
        &mut core,
        ImportPatch {
            flat: Some(FlatChoice::Suggested),
            ..Default::default()
        },
    );
    let v = import_view(&mut core);
    assert_eq!(v.flat, Some("/scans/b/FLAT.NEF".into()));
    assert_eq!(v.chosen.flat_file, Some("/flats/other.NEF".into()));
    // Another folder: its own suggested again, the file picked gone.
    change(&mut core, picked());
    listed(&mut core, "/scans/c", &["C1.NEF"], None);
    let v = import_view(&mut core);
    assert_eq!(
        (v.chosen.flat, v.chosen.flat_file),
        (FlatChoice::Suggested, None)
    );
}

/// #344: the film's side follows the setup chosen, unless the side itself is chosen.
#[test]
fn an_imports_film_side_follows_its_setup_unless_chosen() {
    let mut core = opened(1);
    stand(&mut core, "Stand", "/flats/stand.NEF", true);
    stand(&mut core, "Plain", "/flats/plain.NEF", false);
    let side = |core: &mut Core, patch| {
        change(core, patch);
        import_view(core).mirrored
    };
    let setup = |name: &str| ImportPatch {
        setup: Some(name.into()),
        ..Default::default()
    };
    let mirrored = |m| ImportPatch {
        mirrored: Some(m),
        ..Default::default()
    };
    assert!(side(&mut core, setup("Stand")));
    assert!(!side(&mut core, mirrored(false)));
    assert!(!side(&mut core, setup("Plain")));
    assert!(side(&mut core, mirrored(true)));
    assert!(side(&mut core, setup("New rig")), "typed: kept");
    assert!(!side(&mut core, setup("Plain")), "a setup of the library's");
    // A new import starts again from the last used setup's.
    ok(command(&mut core, Command::CloseFolder));
    let v = import_view(&mut core);
    assert_eq!(v.chosen, ImportSetup::default());
    assert_eq!(v.setup, "Stand", "neither used yet: the first");
}

/// #367: the setup the scan gets: the library's of that name, with the import's flat and side.
#[test]
fn an_imports_setup_is_the_librarys_with_the_flat_and_side_chosen() {
    let mut core = opened(1);
    let id = stand(&mut core, "Stand", "/flats/stand.NEF", false);
    ok(command(
        &mut core,
        Command::UpdateSetup {
            setup: id.clone(),
            patch: SetupPatch {
                lens: Some("Nikkor 60mm".into()),
                magnification: Some(1.0),
                ..Default::default()
            },
        },
    ));
    listed(
        &mut core,
        "/scans/b",
        &["B1.NEF", "FLAT.NEF", "B2.NEF"],
        Some("FLAT.NEF"),
    );
    change(
        &mut core,
        ImportPatch {
            mirrored: Some(true),
            ..Default::default()
        },
    );
    let copy = import_view(&mut core).copy.expect("the library's");
    assert_eq!(
        (copy.id.as_str(), copy.lens.as_deref(), copy.magnification),
        (id.as_str(), Some("Nikkor 60mm"), Some(1.0))
    );
    assert_eq!(
        copy.flat_field.as_deref().map(std::path::Path::new),
        Some(std::path::Path::new("/scans/b/FLAT.NEF"))
    );
    assert!(copy.mirrored, "the side chosen");
    change(
        &mut core,
        ImportPatch {
            flat: Some(FlatChoice::None),
            ..Default::default()
        },
    );
    assert_eq!(import_view(&mut core).copy.unwrap().flat_field, None);
    change(
        &mut core,
        ImportPatch {
            setup: Some("New rig".into()),
            ..Default::default()
        },
    );
    assert_eq!(import_view(&mut core).copy, None, "a new setup");
}

/// #367: a new setup without a name is named after the folder's camera, or "Scan setup".
#[test]
fn an_unnamed_setup_is_named_after_the_camera() {
    let mut core = opened(1);
    assert_eq!(import_view(&mut core).new_name, "Scan setup", "no folder");
    listed(&mut core, "/scans/new", &["A1.NEF", "A2.NEF"], None);
    assert_eq!(import_view(&mut core).new_name, "Nikon Z 6II setup");
    import_with(&mut core, Some(draft("", Some("/flats/a.NEF"))));
    assert_eq!(setups(&mut core)[0], "Nikon Z 6II setup");
}

/// #344: the setup step's flat-field is checked once; an answer to an earlier ask is dropped.
#[test]
fn an_imports_flat_field_is_checked_once_and_a_stale_answer_dropped() {
    let mut core = opened(1);
    listed(
        &mut core,
        "/scans/b",
        &["B1.NEF", "FLAT.NEF"],
        Some("FLAT.NEF"),
    );
    let asked = |out: &Output| {
        out.effects.iter().find_map(|e| match e {
            Effect::CheckImportFlat { flat, folder, rev } => {
                Some((flat.clone(), folder.clone(), *rev))
            }
            _ => None,
        })
    };
    let out = ok(command(&mut core, Command::CheckImportFlat));
    let (flat, folder, rev) = asked(&out).expect("asked");
    assert_eq!(
        (flat, folder),
        ("/scans/b/FLAT.NEF".into(), "/scans/b".into())
    );
    assert_eq!(
        asked(&ok(command(&mut core, Command::CheckImportFlat))),
        None,
        "once"
    );
    let checked = FlatReport::Checked {
        warnings: vec![],
        peak: 0.7,
        camera: Some("Nikon Z 6II".into()),
    };
    let answer = |core: &mut Core, rev| {
        ok(core.handle(Input::Fact(Fact::ImportFlatChecked {
            rev,
            check: checked.clone(),
        })))
    };
    answer(&mut core, rev + 100);
    assert_eq!(import_view(&mut core).check, None, "not the one asked");
    answer(&mut core, rev);
    assert_eq!(import_view(&mut core).check, Some(checked.clone()));
    // Another flat-field has no check until it's asked for and answered.
    change(
        &mut core,
        ImportPatch {
            flat_file: Some("/flats/other.NEF".into()),
            ..Default::default()
        },
    );
    assert_eq!(import_view(&mut core).check, None);
    let again = asked(&ok(command(&mut core, Command::CheckImportFlat))).expect("asked");
    assert_eq!(again.0, std::path::PathBuf::from("/flats/other.NEF"));
    answer(&mut core, rev);
    assert_eq!(import_view(&mut core).check, None, "the first one's answer");
}

/// #344: a folder's settings' answers and its scan date are the core's (FR-IMP-09, FR-LIB-05).
#[test]
fn a_listing_says_its_settings_answers_and_scan_date() {
    let mut core = opened(1);
    let rev = read_rev(&ok(core.handle(Input::Fact(Fact::FolderFound {
        path: "/old/gold".into(),
        files: vec!["A.NEF".into()],
        settings: Some(FolderSettings::Saved {
            scan: Box::new(ScanBrief::of(&carried().file)),
            saved: None,
        }),
        beside: vec![],
    }))));
    let mut files = glances(&["A.NEF"]);
    files[0].captured = Some("2026-09-22T14:02:00".parse().unwrap());
    let out = ok(core.handle(Input::Fact(Fact::FolderRead { rev, files })));
    let listing = event_of(&out, |e| match e {
        Event::FolderListed { listing } => listing.clone(),
        _ => None,
    })
    .unwrap();
    assert_eq!(
        listing.answers,
        [SettingsAnswer::Keep, SettingsAnswer::StartOver]
    );
    assert_eq!(listing.scan_date, Some("2026-09-22".parse().unwrap()));
    // Each kind of settings, and what it takes.
    let problem = damage();
    assert_eq!(
        FoundSettings::Damaged {
            problem: problem.clone()
        }
        .answers(),
        [SettingsAnswer::StartOver]
    );
    assert!(FoundSettings::Blocked { problem }.answers().is_empty());
    assert_eq!(
        FoundSettings::InLibrary {
            roll: ROLL.into(),
            scan: SCAN.into()
        }
        .answers(),
        [SettingsAnswer::OpenRoll, SettingsAnswer::NewVariant]
    );
}

/// #344: an import is done once every frame is read, before they're all rendered (FR-IMP-04).
#[test]
fn an_import_is_done_once_every_frame_is_read() {
    let mut core = opened(1);
    flats_found(&mut core, &[FLAT]);
    let out = ok(import(
        &mut core,
        ImportTarget::ExistingRoll { roll: ROLL.into() },
        2,
    ));
    let Outcome::Ok(Reply::Imported { scan, .. }) = out.response.outcome.clone() else {
        panic!()
    };
    let done = |out: Output| {
        event_of(&out, |e| match e {
            Event::ImportProgress { done, rendered, .. } => Some((*done, *rendered)),
            _ => None,
        })
    };
    let read = |core: &mut Core, i: u32, problem| {
        done(core.handle(Input::Fact(Fact::FrameRead {
            scan: scan.clone(),
            frame: FrameId::for_index(i),
            problem,
        })))
    };
    assert_eq!(read(&mut core, 1, None), Some((false, 0)));
    assert_eq!(
        read(&mut core, 2, Some(FileProblem::NotRaw)),
        Some((true, 1)),
        "done, though not rendered"
    );
}

/// #344: an import of a folder without RAW files is the core's to refuse.
#[test]
fn a_folder_without_raw_files_isnt_imported() {
    let mut core = opened(1);
    let Input::Fact(Fact::Import(mut f)) = carrying(
        "/old/gold",
        ImportTarget::ExistingRoll { roll: ROLL.into() },
        carried(),
    ) else {
        unreachable!()
    };
    f.files.clear();
    assert_eq!(
        err(&core.handle(Input::Fact(Fact::Import(f.clone())))),
        &CommandError::EmptyFolder
    );
    let settings = FolderSettings::Saved {
        scan: Box::new(ScanBrief::of(&carried().file)),
        saved: None,
    };
    f.state = FolderState::Fresh;
    assert_eq!(
        set_aside_as(&mut core, &settings, &f),
        Err(CommandError::EmptyFolder)
    );
}

/// #356: start over at import imports once the shell has set the settings aside.
#[test]
fn start_over_at_import_waits_for_the_settings_to_be_set_aside() {
    let mut core = opened(1);
    let ask = |core: &mut Core| {
        let Input::Fact(Fact::Import(mut f)) = folder(
            "/scans/old",
            ImportTarget::ExistingRoll { roll: ROLL.into() },
            2,
            None,
        ) else {
            unreachable!()
        };
        f.settings = Some(SettingsChoice::StartOver);
        f.aside = Some(FolderSettings::Unreadable { problem: damage() });
        ok(core.handle(Input::Fact(Fact::Import(f))))
    };
    let asked = ask(&mut core);
    assert_eq!(asked.response.outcome, Outcome::Ok(Reply::Pending));
    assert_eq!(
        asked.effects,
        [Effect::SetAside {
            folder: "/scans/old".into(),
            name: "damaged".into()
        }]
    );
    assert_eq!(library(&mut core)[0].scans.len(), 1, "nothing imported yet");
    // The shell couldn't: refused, nothing imported.
    let refused = core.handle(Input::Fact(Fact::SetAside {
        folder: "/scans/old".into(),
        problem: Some(FileProblem::Other),
    }));
    assert_eq!(
        err(&refused),
        &CommandError::NotWritten {
            file: "/scans/old".into(),
            problem: FileProblem::Other
        }
    );
    assert_eq!(library(&mut core)[0].scans.len(), 1);
    // Asked again, and set aside: imported as new.
    ask(&mut core);
    let out = ok(core.handle(Input::Fact(Fact::SetAside {
        folder: "/scans/old".into(),
        problem: None,
    })));
    assert!(matches!(
        out.response.outcome,
        Outcome::Ok(Reply::Imported { .. })
    ));
    assert_eq!(library(&mut core)[0].scans.len(), 2);
}

/// #356: a folder read's thumbnails are shown only for the read the core still wants.
#[test]
fn a_folder_reads_thumbnails_are_shown_only_when_its_wanted() {
    let mut core = opened(1);
    let first = read_rev(&ok(found(&mut core, "/scans/a", &["A1.NEF"])));
    let second = read_rev(&ok(found(&mut core, "/scans/b", &["B1.NEF"])));
    let read = |core: &mut Core, rev| {
        ok(core.handle(Input::Fact(Fact::FolderRead {
            rev,
            files: glances(&["X.NEF"]),
        })))
        .effects
    };
    assert!(read(&mut core, first).is_empty(), "superseded");
    assert_eq!(
        read(&mut core, second),
        [Effect::ShowFolder { rev: second }]
    );
}

/// #356: a loaded scan's flat-field is looked for beside its RAW files, by name.
#[test]
fn a_flat_field_found_beside_a_scans_raws_is_the_one_it_uses() {
    let mut core = opened(1);
    let flats = |out: &Output| {
        out.effects.iter().find_map(|e| match e {
            Effect::FindFlats { flats } => Some(flats.clone()),
            _ => None,
        })
    };
    let out = command(&mut core, Command::Snapshot);
    assert_eq!(
        flats(&out),
        None,
        "only when scans are read, imported or found"
    );
    let Input::Fact(Fact::Import(mut f)) = folder(
        "/scans/new",
        ImportTarget::ExistingRoll { roll: ROLL.into() },
        2,
        None,
    ) else {
        unreachable!()
    };
    f.setup = Some(draft("Stand", Some("/old/disk/flat.NEF")));
    let out = ok(core.handle(Input::Fact(Fact::Import(f))));
    let Outcome::Ok(Reply::Imported { scan, .. }) = out.response.outcome.clone() else {
        panic!()
    };
    let asked = flats(&out).expect("asked");
    let this = asked
        .iter()
        .find(|f| f.scan == scan)
        .expect("the scan imported");
    assert_eq!(this.flat, std::path::PathBuf::from("/old/disk/flat.NEF"));
    assert_eq!(
        this.places,
        ["/scans/new/flat.NEF"].map(std::path::PathBuf::from)
    );
    let out = ok(core.handle(Input::Fact(Fact::FlatsFound {
        flats: vec![FlatFound {
            scan: scan.clone(),
            at: this.places[0].clone(),
        }],
    })));
    assert!(writes(&out).contains(&DocRef::Scan { scan: scan.clone() }));
    let Some(Doc::Scan { file, .. }) = core.document(&DocRef::Scan { scan }) else {
        panic!("loaded")
    };
    assert_eq!(
        file.scan.setup.and_then(|s| s.flat_field).as_deref(),
        Some("/scans/new/flat.NEF")
    );
}

/// A new roll's format starts as the last roll's, and says which (FR-LIB-06); the library's first, 35mm.
#[test]
fn a_new_rolls_format_starts_from_the_last_rolls() {
    let mut core = Core::new(Init::default(), Box::new(CountingIds::default()));
    let view = import_view(&mut core);
    assert_eq!((view.format, view.format_from), (Format::Mm35, None));
    let mut m = RollMeta::new("ignored".into(), "");
    m.format = Format::M67;
    let out = ok(import(&mut core, ImportTarget::NewRoll { meta: m }, 3));
    let Outcome::Ok(Reply::Imported { roll, .. }) = out.response.outcome.clone() else {
        panic!()
    };
    let view = event_of(&out, |e| match e {
        Event::Import { import } => Some(import.clone()),
        _ => None,
    })
    .expect("the import's batch says it");
    assert_eq!((view.format, view.format_from), (Format::M67, Some(roll)));
}
