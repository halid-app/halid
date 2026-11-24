//! The scan-setup library (FR-LENS-02) and flat-field files (FR-LENS-03).

use super::*;

/// A scan imported with the LED stand's setup and flat, which the shell
/// found there: its ID.
fn led_scan(core: &mut Core) -> ScanId {
    let out = import_with(
        core,
        Some(draft("Copy stand · LED panel", Some("/flats/a.NEF"))),
    );
    let Outcome::Ok(Reply::Imported { scan, .. }) = out.response.outcome else {
        panic!()
    };
    flats_found(core, &["/flats/a.NEF"]);
    scan
}

/// What a scan's frames were analysed with, by the effects of an input.
fn sources(out: &Output, scan: &ScanId) -> Vec<Source> {
    out.effects
        .iter()
        .filter_map(|e| {
            if let Effect::Analyse {
                scan: s, source, ..
            } = e
            {
                (s == scan).then(|| source.clone())
            } else {
                None
            }
        })
        .collect()
}

fn setup_views(core: &mut Core) -> Vec<SetupView> {
    let out = command(core, Command::Snapshot);
    out.batch
        .events
        .into_iter()
        .find_map(|e| {
            if let Event::Library { setups, .. } = e {
                Some(setups)
            } else {
                None
            }
        })
        .unwrap()
}

fn new_setup(core: &mut Core, name: &str) -> ScanSetup {
    let Outcome::Ok(Reply::Setup { setup }) =
        command(core, Command::CreateSetup { name: name.into() })
            .response
            .outcome
    else {
        panic!()
    };
    setup
}

#[test]
fn editing_or_deleting_a_setup_leaves_every_scan_as_it_was() {
    let mut core = opened(1);
    let scan = led_scan(&mut core);
    let id = setup_views(&mut core)[0].setup.id.clone();
    for c in [
        Command::UpdateSetup {
            setup: id.clone(),
            patch: SetupPatch {
                k1: Some(0.02),
                lens: Some("Nikkor 60mm".into()),
                ..Default::default()
            },
        },
        Command::SetSetupFlat {
            setup: id.clone(),
            flat: Some("/flats/z.NEF".into()),
        },
        Command::DeleteSetup { setup: id.clone() },
    ] {
        let out = ok(command(&mut core, c));
        assert!(sources(&out, &scan).is_empty(), "nothing renders again");
        assert!(
            !writes(&out)
                .iter()
                .any(|d| matches!(d, DocRef::Scan { .. })),
            "no scan is saved"
        );
    }
    // The scan still renders with its own copy: the flat it was made with, k1 0.
    let spare = new_setup(&mut core, "Spare").id;
    let out = ok(command(
        &mut core,
        Command::SetScanSetup {
            scan: scan.clone(),
            setup: spare,
            apply: true,
        },
    ));
    assert_eq!(sources(&out, &scan)[0].flat, None, "Spare has no flat");
    assert!(
        setup_views(&mut core).iter().all(|s| s.setup.id != id),
        "deleted"
    );
}

#[test]
fn change_setup_renders_every_variant_with_the_new_flat_k1_and_mirror() {
    let mut core = opened(1);
    let scan = led_scan(&mut core);
    ok(command(
        &mut core,
        Command::CreateVariant {
            scan: scan.clone(),
            from: VariantSource::Duplicate {
                variant: VariantId::first(),
            },
            name: None,
        },
    ));
    let b = new_setup(&mut core, "Old light box");
    ok(command(
        &mut core,
        Command::UpdateSetup {
            setup: b.id.clone(),
            patch: SetupPatch {
                k1: Some(0.011),
                mirrored: Some(true),
                ..Default::default()
            },
        },
    ));
    ok(command(
        &mut core,
        Command::SetSetupFlat {
            setup: b.id.clone(),
            flat: Some("/flats/old.NEF".into()),
        },
    ));
    let out = ok(command(
        &mut core,
        Command::SetScanSetup {
            scan: scan.clone(),
            setup: b.id.clone(),
            apply: true,
        },
    ));
    let s = sources(&flats_found(&mut core, &["/flats/old.NEF"]), &scan);
    assert_eq!(s.len(), 2, "both variants");
    assert!(s.iter().all(
        |s| s.flat.as_deref() == Some(std::path::Path::new("/flats/old.NEF"))
            && s.optics.k1 == 0.011
            && s.optics.mirrored
    ));
    let copy = written(&core, &out)
        .into_iter()
        .find_map(|d| {
            if let Doc::Scan { file, .. } = d {
                file.scan.setup.clone()
            } else {
                None
            }
        })
        .unwrap();
    assert_eq!(
        (copy.id.as_str(), copy.k1, copy.mirrored),
        (b.id.as_str(), 0.011, true),
        "the scan's own copy"
    );
    let views = setup_views(&mut core);
    assert_eq!(views[0].setup.id, b.id, "now the last used");
    assert_eq!(
        (views[0].scans, views[1].scans),
        (1, 0),
        "the scan counts as Old light box's now"
    );
    // The same setup again changes nothing.
    let out = ok(command(
        &mut core,
        Command::SetScanSetup {
            scan: scan.clone(),
            setup: b.id,
            apply: true,
        },
    ));
    assert!(sources(&out, &scan).is_empty());
}

#[test]
fn a_mirrored_setup_renders_the_open_scan_again_and_its_view_shows_the_flip() {
    let mut core = opened(2);
    // The first render tells the capture's size: the frame has a layout.
    let rev = changed_frames(&ok(act(&mut core, 1, Action::Accept)))[0].rev;
    ok(core.handle(Input::Fact(Fact::Rendered {
        scan: SCAN.into(),
        variant: VariantId::first(),
        frame: FrameId::for_index(1),
        rev,
        stats: stats(0.0),
        capture: [6000, 4000],
    })));
    let mirror = new_setup(&mut core, "Base side");
    ok(command(
        &mut core,
        Command::UpdateSetup {
            setup: mirror.id.clone(),
            patch: SetupPatch {
                mirrored: Some(true),
                ..Default::default()
            },
        },
    ));
    let out = ok(command(
        &mut core,
        Command::SetScanSetup {
            scan: SCAN.into(),
            setup: mirror.id,
            apply: true,
        },
    ));
    // A mirror leaves the base and levels as they were, so the analysis
    // won't render the frames again: they render now.
    assert_eq!(renders(&out).len(), 2);
    let frames = event_of(&out, |e| {
        if let Event::FramesChanged { frames } = e {
            Some(frames)
        } else {
            None
        }
    })
    .expect("the frames, again");
    assert_eq!(
        frames[0].layout.as_ref().map(|l| l.turn.flip),
        Some(true),
        "the view shows the frame flipped back"
    );
    // `]` and `.` turn it clockwise as shown, and Copy reads it as shown.
    ok(act(&mut core, 1, control(Control::Rotate, nudge(true))));
    let out = ok(act(&mut core, 1, control(Control::Straighten, nudge(true))));
    let view = &changed_frames(&out)[0];
    assert_eq!(
        (view.edit.geometry.rotate90, view.edit.geometry.straighten),
        (3, -0.1),
        "kept before the flip"
    );
    assert_eq!(
        (
            &view.controls[&Control::Rotate],
            &view.controls[&Control::Straighten]
        ),
        (&ControlValue::Text("90".into()), &ControlValue::Number(0.1))
    );
    let out = ok(command(
        &mut core,
        Command::CopySettings {
            frame: FrameId::for_index(1),
        },
    ));
    let copied = event_of(&out, |e| {
        if let Event::Clipboard { copied } = e {
            Some(copied.controls.clone())
        } else {
            None
        }
    })
    .unwrap();
    assert_eq!(copied[&Control::Rotate], ControlValue::Text("90".into()));
}

#[test]
fn a_missing_flat_renders_without_it_until_it_is_located() {
    let mut core = opened(1);
    let out = import_with(
        &mut core,
        Some(draft("Copy stand · LED panel", Some("/flats/a.NEF"))),
    );
    assert!(
        out.effects.iter().any(|e| matches!(e, Effect::CheckFlats { flats } if flats.iter().any(|f| f == std::path::Path::new("/flats/a.NEF")))),
        "the shell checks a new flat-field file"
    );
    let Outcome::Ok(Reply::Imported { scan, .. }) = out.response.outcome else {
        panic!()
    };
    let missing = FlatCheck {
        flat: "/flats/a.NEF".into(),
        state: FlatState::Missing,
    };
    let out = ok(core.handle(Input::Fact(Fact::FlatsChecked {
        flats: vec![missing.clone()],
    })));
    assert_eq!(sources(&out, &scan)[0].flat, None, "it renders without it");
    assert!(out
        .batch
        .events
        .iter()
        .any(|e| matches!(e, Event::Flats { flats } if flats == std::slice::from_ref(&missing))));
    // The same news again: nothing renders again, and the UI isn't told.
    let out = ok(core.handle(Input::Fact(Fact::FlatsChecked {
        flats: vec![missing],
    })));
    assert!(sources(&out, &scan).is_empty());
    assert!(!out
        .batch
        .events
        .iter()
        .any(|e| matches!(e, Event::Flats { .. })));
    // Located: the scan's copy points to it, and it renders with it.
    let out = ok(command(
        &mut core,
        Command::RelinkFlat {
            scan: scan.clone(),
            flat: "/flats/moved/a.NEF".into(),
        },
    ));
    assert!(out.effects.iter().any(|e| matches!(e, Effect::CheckFlats { flats } if flats == &[std::path::PathBuf::from("/flats/moved/a.NEF")])));
    let out = flats_found(&mut core, &["/flats/moved/a.NEF"]);
    assert_eq!(
        sources(&out, &scan)[0].flat.as_deref(),
        Some(std::path::Path::new("/flats/moved/a.NEF"))
    );
    // The library's setup that used the same file follows it.
    let stand = setup_views(&mut core)
        .into_iter()
        .find(|v| v.setup.name == "Copy stand · LED panel")
        .unwrap();
    assert_eq!(
        stand.setup.flat_field.as_deref(),
        Some("/flats/moved/a.NEF")
    );
}

/// The scan read with its own copy of a setup whose flat-field file is
/// `flat`, which the shell is asked about, and opened: what opening it asked.
fn opened_with_flat(core: &mut Core, flat: &str) -> Output {
    let mut file = scan_file(2);
    file.scan.setup = Some(ScanSetup {
        flat_field: Some(flat.into()),
        ..ScanSetup::new("LED panel", None, &mut CountingIds::default())
    });
    let v = variant("default", &file);
    let out = ok(core.handle(Input::Fact(Fact::ScanLoaded {
        kept_at: None,
        scan: SCAN.into(),
        files: present(&file),
        file: Box::new(file),
        variants: vec![v],
    })));
    assert!(out.effects.iter().any(
        |e| matches!(e, Effect::CheckFlats { flats } if flats == &[std::path::PathBuf::from(flat)])
    ));
    ok(command(
        core,
        Command::OpenScan {
            scan: SCAN.into(),
            variant: VariantId::first(),
        },
    ))
}

/// The frames `out` renders, each with the flat-field it renders with.
fn rendered_with(out: &Output) -> Vec<(FrameId, Option<std::path::PathBuf>)> {
    out.effects
        .iter()
        .filter_map(|e| {
            if let Effect::Render { source, frames, .. } = e {
                Some(
                    frames
                        .iter()
                        .map(|f| (f.frame.clone(), source.flat.clone())),
                )
            } else {
                None
            }
        })
        .flatten()
        .collect()
}

/// A scan's analysis and renders wait until the shell has said whether its
/// flat-field file is there, which it can from a look at the file, before
/// reading it: then each frame renders once, with it (#342).
#[test]
fn a_scans_renders_wait_until_its_flat_field_is_found_there() {
    let mut core = unloaded();
    let scan = ScanId::from(SCAN);
    let out = opened_with_flat(&mut core, "/flats/a.NEF");
    assert!(
        sources(&out, &scan).is_empty() && renders(&out).is_empty(),
        "nothing starts before the shell has said"
    );
    assert!(
        out.effects
            .iter()
            .any(|e| matches!(e, Effect::FrameFiles { frames, .. } if frames.len() == 2)),
        "but its frames' files go, for their previews (#409)"
    );
    assert!(
        renders(&ok(act(&mut core, 1, Action::Accept))).is_empty(),
        "nor does an edit's render"
    );
    // Found there: the analysis, and each frame's render once, with it.
    let out = flats_found(&mut core, &["/flats/a.NEF"]);
    let a = Some(std::path::PathBuf::from("/flats/a.NEF"));
    assert_eq!(
        sources(&out, &scan)
            .into_iter()
            .map(|s| s.flat)
            .collect::<Vec<_>>(),
        std::slice::from_ref(&a)
    );
    assert_eq!(
        rendered_with(&out),
        [
            (FrameId::for_index(1), a.clone()),
            (FrameId::for_index(2), a)
        ]
    );
    // How it's exposed, once it's read: nothing renders again.
    let warned = FlatCheck {
        flat: "/flats/a.NEF".into(),
        state: FlatState::Warned {
            warnings: vec![halid_core::FlatWarning::Underexposed { brightest: 0.2 }],
        },
    };
    let out = ok(core.handle(Input::Fact(Fact::FlatsChecked {
        flats: vec![warned.clone()],
    })));
    assert!(sources(&out, &scan).is_empty() && renders(&out).is_empty());
    // Found there again, as when the window gets focus: it keeps its
    // warnings until it's read again, and nothing changes.
    let out = flats_found(&mut core, &["/flats/a.NEF"]);
    assert!(
        out.batch.events.is_empty() && out.effects.is_empty(),
        "{out:?}"
    );
    let out = command(&mut core, Command::Snapshot);
    assert!(out.batch.events.iter().any(
        |e| matches!(e, Event::Library { flats, .. } if flats == std::slice::from_ref(&warned))
    ));
}

/// An import whose flat-field the shell hasn't looked at yet waits to
/// analyse and render (#342), but tells the shell where its frames' files
/// are at once: their embedded previews need no flat-field, and the
/// import's grid asks for them as soon as it hears of the import (#409).
#[test]
fn an_imports_frame_files_go_to_the_shell_before_its_flat_field_is_found() {
    let mut core = opened(1);
    let out = import_with(
        &mut core,
        Some(draft("Copy stand · LED panel", Some("/flats/a.NEF"))),
    );
    let Outcome::Ok(Reply::Imported { scan, .. }) = out.response.outcome.clone() else {
        panic!()
    };
    let folder = out
        .batch
        .events
        .iter()
        .find_map(|e| match e {
            Event::RollsChanged { rolls } => rolls
                .iter()
                .flat_map(|r| &r.scans)
                .find(|s| s.id == scan)
                .map(|s| s.path.clone()),
            _ => None,
        })
        .expect("its roll, changed");
    assert!(
        sources(&out, &scan).is_empty() && renders(&out).is_empty(),
        "its analysis and renders wait"
    );
    let told = out.effects.iter().find_map(|e| match e {
        Effect::FrameFiles {
            scan: s,
            folder,
            frames,
        } if s == &scan => Some((
            folder.clone(),
            frames.iter().map(|f| f.file.as_str()).collect::<Vec<_>>(),
        )),
        _ => None,
    });
    assert_eq!(told, Some((folder, vec!["IMG_0001.CR3", "IMG_0002.CR3"])));
    // Found there: the analysis says where they are itself.
    let out = flats_found(&mut core, &["/flats/a.NEF"]);
    assert!(!sources(&out, &scan).is_empty());
    assert!(!out
        .effects
        .iter()
        .any(|e| matches!(e, Effect::FrameFiles { .. })));
}

/// A scan whose flat-field file is gone renders without it from its first
/// render: none starts with the file, to fail (#342).
#[test]
fn a_scan_whose_flat_field_is_gone_renders_without_it_from_the_first() {
    let mut core = unloaded();
    let scan = ScanId::from(SCAN);
    let out = opened_with_flat(&mut core, "/flats/gone.NEF");
    assert!(
        sources(&out, &scan).is_empty() && renders(&out).is_empty(),
        "nothing starts with it"
    );
    let missing = FlatCheck {
        flat: "/flats/gone.NEF".into(),
        state: FlatState::Missing,
    };
    let out = ok(core.handle(Input::Fact(Fact::FlatsChecked {
        flats: vec![missing.clone()],
    })));
    assert_eq!(
        sources(&out, &scan)
            .into_iter()
            .map(|s| s.flat)
            .collect::<Vec<_>>(),
        [None]
    );
    assert_eq!(
        rendered_with(&out),
        [(FrameId::for_index(1), None), (FrameId::for_index(2), None)],
        "each frame once, without it"
    );
    assert!(
        out.batch.events.iter().any(
            |e| matches!(e, Event::Flats { flats } if flats == std::slice::from_ref(&missing))
        ),
        "FLAT-FIELD MISSING"
    );
}

#[test]
fn setup_names_stay_unique_and_new_setups_come_last() {
    let mut core = opened(1);
    led_scan(&mut core);
    let a = new_setup(&mut core, " New   setup ");
    let b = new_setup(&mut core, "New setup");
    assert_eq!(
        (a.name.as_str(), b.name.as_str()),
        ("New setup", "New setup 2")
    );
    let rename = |core: &mut Core, name: &str| {
        command(
            core,
            Command::UpdateSetup {
                setup: b.id.clone(),
                patch: SetupPatch {
                    name: Some(name.into()),
                    ..Default::default()
                },
            },
        )
    };
    assert_eq!(
        err(&rename(&mut core, "New setup")),
        &CommandError::NameTaken {
            name: "New setup".into()
        }
    );
    assert_eq!(
        err(&command(
            &mut core,
            Command::CreateSetup { name: " ".into() }
        )),
        &CommandError::EmptyName
    );
    ok(rename(&mut core, "Valoi"));
    let views = setup_views(&mut core);
    let names: Vec<&str> = views.iter().map(|s| s.setup.name.as_str()).collect();
    assert_eq!(names, ["Copy stand · LED panel", "New setup", "Valoi"]);
    // How each is used: the stand's one scan, its folder what flats are checked against.
    assert_eq!((views[0].scans, views[1].scans), (1, 0));
    assert!(views[0].folder.is_some() && views[1].folder.is_none() && views[1].last_used.is_none());
    // A magnification of 0 and an empty lens are none.
    ok(command(
        &mut core,
        Command::UpdateSetup {
            setup: a.id.clone(),
            patch: SetupPatch {
                lens: Some(" ".into()),
                magnification: Some(0.0),
                ..Default::default()
            },
        },
    ));
    let a = setup_views(&mut core)
        .into_iter()
        .find(|s| s.setup.id == a.id)
        .unwrap();
    assert_eq!((a.setup.lens, a.setup.magnification), (None, None));
}

#[test]
fn flipping_a_whole_scan_takes_its_side_to_its_setup_and_to_no_other_scan() {
    let mut core = opened(2);
    let other = led_scan(&mut core);
    let id = setup_views(&mut core)[0].setup.id.clone();
    ok(command(
        &mut core,
        Command::SetScanSetup {
            scan: SCAN.into(),
            setup: id,
            apply: true,
        },
    ));
    let out = ok(command(
        &mut core,
        Command::FlipScan {
            frame: FrameId::for_index(1),
        },
    ));
    assert!(
        setup_views(&mut core)[0].setup.mirrored,
        "the next import starts from the side"
    );
    assert!(writes(&out).contains(&DocRef::Setups));
    let copy = written(&core, &out)
        .into_iter()
        .find_map(|d| {
            if let Doc::Scan { file, .. } = d {
                file.scan.setup.clone()
            } else {
                None
            }
        })
        .unwrap();
    assert!(copy.mirrored);
    assert!(
        sources(&out, &other).is_empty(),
        "the other scan made with it keeps its copy"
    );
    let scan = ScanId::from(SCAN);
    assert!(
        !sources(&out, &scan).is_empty() && sources(&out, &scan).iter().all(|s| s.optics.mirrored),
        "the scan renders mirrored"
    );
    // An edit of the setup: the other scan asks about it when it's opened;
    // this one has it, so a new flat-field from an import isn't asked of it.
    assert_eq!(
        reopened(&mut core, &other),
        Some(vec![SetupChange::Mirrored { now: true }])
    );
    import_with(
        &mut core,
        Some(draft("Copy stand · LED panel", Some("/flats/b.NEF"))),
    );
    assert_eq!(reopened(&mut core, &scan), None);
}

/// What opening the scan says of its setup, edited since, if anything.
fn reopened(core: &mut Core, scan: &ScanId) -> Option<Vec<SetupChange>> {
    let out = ok(command(
        core,
        Command::OpenScan {
            scan: scan.clone(),
            variant: VariantId::first(),
        },
    ));
    let Outcome::Ok(Reply::Opened { newer_setup }) = out.response.outcome else {
        panic!("opened")
    };
    newer_setup.map(|n| n.changes)
}

#[test]
fn a_scan_opened_after_its_setup_was_edited_asks_once_for_each_edit() {
    let mut core = opened(2);
    led_scan(&mut core);
    let id = setup_views(&mut core)[0].setup.id.clone();
    let scan = ScanId::from(SCAN);
    ok(command(
        &mut core,
        Command::SetScanSetup {
            scan: scan.clone(),
            setup: id.clone(),
            apply: true,
        },
    ));
    let edit = |core: &mut Core, patch: SetupPatch| {
        ok(command(
            core,
            Command::UpdateSetup {
                setup: id.clone(),
                patch,
            },
        ))
    };
    // A new flat-field an import brings is the newest of the rig, not an
    // edit: each roll keeps the one it was shot with. Nor is a new name.
    import_with(
        &mut core,
        Some(draft("Copy stand · LED panel", Some("/flats/b.NEF"))),
    );
    edit(
        &mut core,
        SetupPatch {
            name: Some("Copy stand".into()),
            lens: Some("Nikkor 60mm".into()),
            ..Default::default()
        },
    );
    assert_eq!(reopened(&mut core, &scan), None);
    // Mirrored: an edit. It asks, and says everything that would change.
    edit(
        &mut core,
        SetupPatch {
            mirrored: Some(true),
            ..Default::default()
        },
    );
    let flat_b = SetupChange::FlatField {
        now: Some("/flats/b.NEF".into()),
    };
    assert_eq!(
        reopened(&mut core, &scan),
        Some(vec![SetupChange::Mirrored { now: true }, flat_b.clone()])
    );
    // Keep: saved, nothing renders, and it isn't asked again...
    let out = ok(command(
        &mut core,
        Command::KeepScanSetup { scan: scan.clone() },
    ));
    assert!(
        writes(&out).contains(&DocRef::Scan { scan: scan.clone() })
            && sources(&out, &scan).is_empty()
    );
    assert_eq!(reopened(&mut core, &scan), None);
    // ...until the next edit.
    edit(
        &mut core,
        SetupPatch {
            k1: Some(0.01),
            ..Default::default()
        },
    );
    assert_eq!(
        reopened(&mut core, &scan),
        Some(vec![
            SetupChange::Mirrored { now: true },
            flat_b,
            SetupChange::Distortion
        ])
    );
    // Use it: the setup as it is now, and nothing more to ask.
    let out = ok(command(
        &mut core,
        Command::SetScanSetup {
            scan: scan.clone(),
            setup: id,
            apply: true,
        },
    ));
    assert!(sources(&out, &scan)
        .iter()
        .all(|s| s.optics.mirrored && s.optics.k1 == 0.01));
    assert_eq!(reopened(&mut core, &scan), None);
}

#[test]
fn change_setup_keeps_the_frames_flipped_by_hand_as_they_look() {
    let mut core = opened(3);
    let f = FrameId::for_index;
    ok(act(&mut core, 1, step(LabControl::D, true)));
    ok(act(&mut core, 2, control(Control::Flip, nudge(true))));
    let mirror = new_setup(&mut core, "Emulsion side");
    ok(command(
        &mut core,
        Command::UpdateSetup {
            setup: mirror.id.clone(),
            patch: SetupPatch {
                mirrored: Some(true),
                ..Default::default()
            },
        },
    ));
    ok(command(
        &mut core,
        Command::SetScanSetup {
            scan: SCAN.into(),
            setup: mirror.id,
            apply: true,
        },
    ));
    assert_eq!(
        shown_flipped(&mut core),
        [true; 3],
        "frame 2 was put right by hand; the rest follow the mirror"
    );
    assert!(frames(&mut core).iter().all(|e| !e.geometry.flip));
    // Undo keeps to how the frames look: frame 1's density, not its flip;
    // frame 2 back as it was before it was flipped by hand.
    ok(command(
        &mut core,
        Command::Undo {
            frame: f(1),
            run: None,
        },
    ));
    ok(command(
        &mut core,
        Command::Undo {
            frame: f(2),
            run: None,
        },
    ));
    assert_eq!(shown_flipped(&mut core), [true, false, true]);
}

#[test]
fn an_import_that_says_the_other_side_is_an_edit_the_older_scans_ask_about() {
    let mut core = opened(2);
    led_scan(&mut core);
    let id = setup_views(&mut core)[0].setup.id.clone();
    let scan = ScanId::from(SCAN);
    ok(command(
        &mut core,
        Command::SetScanSetup {
            scan: scan.clone(),
            setup: id,
            apply: true,
        },
    ));
    // Said again as it is: no edit.
    import_with(
        &mut core,
        Some(SetupDraft {
            mirrored: Some(false),
            ..draft("Copy stand · LED panel", None)
        }),
    );
    assert_eq!(reopened(&mut core, &scan), None);
    import_with(
        &mut core,
        Some(SetupDraft {
            mirrored: Some(true),
            ..draft("Copy stand · LED panel", None)
        }),
    );
    assert_eq!(
        reopened(&mut core, &scan),
        Some(vec![SetupChange::Mirrored { now: true }])
    );
}

#[test]
fn asking_what_a_setup_would_change_changes_nothing() {
    let mut core = opened(2);
    let scan = led_scan(&mut core);
    let id = setup_views(&mut core)[0].setup.id.clone();
    let ask = |core: &mut Core| {
        ok(command(
            core,
            Command::SetScanSetup {
                scan: scan.clone(),
                setup: id.clone(),
                apply: false,
            },
        ))
    };
    // Its own setup, as it is: nothing renders differently.
    let out = ask(&mut core);
    assert_eq!(
        out.response.outcome,
        Outcome::Ok(Reply::SetupChanges {
            changes: Vec::new()
        })
    );
    assert!(out.effects.is_empty() && out.batch.events.is_empty());
    // Its name renders nothing; its flat-field does.
    ok(command(
        &mut core,
        Command::UpdateSetup {
            setup: id.clone(),
            patch: SetupPatch {
                name: Some("Valoi".into()),
                ..Default::default()
            },
        },
    ));
    assert_eq!(
        ask(&mut core).response.outcome,
        Outcome::Ok(Reply::SetupChanges {
            changes: Vec::new()
        })
    );
    ok(command(
        &mut core,
        Command::SetSetupFlat {
            setup: id.clone(),
            flat: Some("/flats/b.NEF".into()),
        },
    ));
    let out = ask(&mut core);
    assert_eq!(
        out.response.outcome,
        Outcome::Ok(Reply::SetupChanges {
            changes: vec![SetupChange::FlatField {
                now: Some("/flats/b.NEF".into()),
            }]
        })
    );
    assert!(out.effects.is_empty() && out.batch.events.is_empty());
    assert!(
        reopened(&mut core, &scan).is_some(),
        "still asked when opened"
    );
}

/// A deleted setup's ID is never given to another: the scans made with it
/// aren't tied to the next setup of its name (#502).
#[test]
fn a_deleted_setups_scans_are_not_tied_to_the_next_setup_of_its_name() {
    let mut core = opened(2);
    // A flat and no name: the import's "Scan setup".
    import_with(&mut core, Some(draft("", Some("/flats/a.NEF"))));
    let old = setup_views(&mut core)[0].setup.id.clone();
    ok(command(
        &mut core,
        Command::SetScanSetup {
            scan: SCAN.into(),
            setup: old.clone(),
            apply: true,
        },
    ));
    ok(command(
        &mut core,
        Command::DeleteSetup { setup: old.clone() },
    ));
    import_with(&mut core, Some(draft("", Some("/flats/b.NEF"))));
    let new = setup_views(&mut core).remove(0);
    assert_eq!(new.setup.name, "Scan setup");
    assert_ne!(new.setup.id, old);
    assert_eq!(new.scans, 1, "only the scan made with it");
    ok(command(
        &mut core,
        Command::FlipScan {
            frame: FrameId::for_index(1),
        },
    ));
    assert!(
        !setup_views(&mut core)[0].setup.mirrored,
        "an old scan's flip leaves the new setup's side as it was"
    );
}

/// A flat-field file kept outside the scans' folders, located on another
/// computer while one scan was read: the scans read later, in this session
/// or the next, find it there too, though their own files still name the
/// old place (#343). Located again, it moves for them again.
#[test]
fn a_located_flat_field_is_where_the_scans_read_later_find_it() {
    const OTHER: &str = "s-000000000ccc";
    let was = r"Z:\flats\LED.RW2";
    let entry = |id: &str, path: &str| ScanEntry {
        id: id.into(),
        path: path.into(),
        summary: None,
    };
    let start = |library: LibraryFile| {
        Core::new(
            Init {
                library,
                ..Default::default()
            },
            Box::new(CountingIds::default()),
        )
    };
    let read = |core: &mut Core, id: &str| {
        let mut file = scan_file(2);
        file.scan.id = id.into();
        file.scan.setup = Some(ScanSetup {
            flat_field: Some(was.into()),
            ..ScanSetup::new("LED panel", None, &mut CountingIds::default())
        });
        let v = variant("default", &file);
        ok(core.handle(Input::Fact(Fact::ScanLoaded {
            kept_at: None,
            scan: id.into(),
            files: present(&file),
            file: Box::new(file),
            variants: vec![v],
        })))
    };
    let flat_of = |core: &mut Core, id: &str| {
        library(core)[0]
            .scans
            .iter()
            .find(|s| s.id == ScanId::from(id))
            .and_then(|s| s.summary.as_ref()?.setup.as_ref()?.flat_field.clone())
    };
    let library_written = |core: &Core, out: &Output| {
        written(core, out).into_iter().find_map(|d| match d {
            Doc::Library { file } => Some(file),
            _ => None,
        })
    };

    let mut core = start(LibraryFile::new(vec![RollEntry {
        meta: meta(),
        scans: vec![
            entry(SCAN, "/scans/portra"),
            entry(OTHER, "/scans/portra-2"),
        ],
        pick: None,
    }]));
    read(&mut core, SCAN);
    let now = "/Volumes/share/flats/LED.RW2";
    let out = ok(command(
        &mut core,
        Command::RelinkFlat {
            scan: SCAN.into(),
            flat: now.into(),
        },
    ));
    let saved = library_written(&core, &out).expect("the library is saved");
    assert_eq!(
        saved.located_flats,
        std::collections::BTreeMap::from([(was.to_owned(), now.to_owned())])
    );

    // The next session, from the library as saved: the other scan, read
    // now, takes the file's new place, and saves it.
    let mut core = start(saved);
    let out = read(&mut core, OTHER);
    assert_eq!(flat_of(&mut core, OTHER).as_deref(), Some(now));
    assert!(out.effects.iter().any(
        |e| matches!(e, Effect::CheckFlats { flats } if flats == &[std::path::PathBuf::from(now)])
    ));
    assert!(writes(&out).contains(&DocRef::Scan { scan: OTHER.into() }));

    // Located again: what was located there is located with it.
    let again = "/Volumes/share-1/flats/LED.RW2";
    let out = ok(command(
        &mut core,
        Command::RelinkFlat {
            scan: OTHER.into(),
            flat: again.into(),
        },
    ));
    assert_eq!(
        library_written(&core, &out).unwrap().located_flats,
        std::collections::BTreeMap::from([
            (now.to_owned(), again.to_owned()),
            (was.to_owned(), again.to_owned()),
        ])
    );
    read(&mut core, SCAN);
    assert_eq!(flat_of(&mut core, SCAN).as_deref(), Some(again));
}
