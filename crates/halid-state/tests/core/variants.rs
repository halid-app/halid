//! Variants: made, renamed and deleted, the roll page's undo, the pick, and
//! a variant's own settings from Edit or the roll page (FR-LIB-13).

use super::*;

#[test]
fn variants_are_created_renamed_and_deleted() {
    let mut core = opened(3);
    ok(act(&mut core, 1, step(LabControl::D, true)));
    let dup = created(&ok(command(
        &mut core,
        Command::CreateVariant {
            scan: SCAN.into(),
            from: VariantSource::Duplicate {
                variant: VariantId::first(),
            },
            name: Some("warm".into()),
        },
    )));
    let auto = created(&ok(command(
        &mut core,
        Command::CreateVariant {
            scan: SCAN.into(),
            from: VariantSource::Auto,
            name: None,
        },
    )));
    let summary = library(&mut core)[0].scans[0].summary.clone().unwrap();
    assert_eq!(
        summary
            .variants
            .iter()
            .map(|v| v.name.as_str())
            .collect::<Vec<_>>(),
        ["default", "warm", "variant 3"]
    );
    assert_eq!(
        summary.variants[1].counts().corrected,
        1,
        "the duplicate keeps the steps"
    );
    assert_eq!(
        summary.variants[2].counts().auto,
        3,
        "from auto starts over"
    );
    ok(command(
        &mut core,
        Command::RenameVariant {
            scan: SCAN.into(),
            variant: auto.clone(),
            name: "  neutral ".into(),
        },
    ));
    assert_eq!(
        err(&command(
            &mut core,
            Command::RenameVariant {
                scan: SCAN.into(),
                variant: auto.clone(),
                name: " ".into()
            }
        )),
        &CommandError::EmptyName
    );

    // Delete the pick: the pick moves to its neighbour, and the file goes.
    ok(command(
        &mut core,
        Command::SetPick {
            roll: ROLL.into(),
            pick: Pick {
                scan: SCAN.into(),
                variant: dup.clone(),
            },
        },
    ));
    let out = ok(command(
        &mut core,
        Command::DeleteVariant {
            scan: SCAN.into(),
            variant: dup.clone(),
            apply: true,
        },
    ));
    assert!(out
        .effects
        .iter()
        .any(|e| matches!(e, Effect::DeleteVariant { variant, .. } if variant == &dup)));
    assert_eq!(
        library(&mut core)[0].pick,
        Some(Pick {
            scan: SCAN.into(),
            variant: VariantId::first()
        })
    );

    // The roll page's undo brings it back, and the pick with it.
    let out = ok(command(&mut core, Command::LibraryUndo));
    assert_eq!(
        out.response.outcome,
        Outcome::Ok(Reply::VariantRestored {
            scan: SCAN.into(),
            variant: dup.clone()
        })
    );
    assert!(writes(&out).contains(&DocRef::Variant {
        scan: SCAN.into(),
        variant: dup.clone()
    }));
    assert_eq!(
        library(&mut core)[0].pick,
        Some(Pick {
            scan: SCAN.into(),
            variant: dup.clone()
        })
    );
    let names: Vec<String> = library(&mut core)[0].scans[0]
        .summary
        .clone()
        .unwrap()
        .variants
        .iter()
        .map(|v| v.name.clone())
        .collect();
    assert_eq!(names, ["default", "warm", "neutral"], "back in its place");
    let out = ok(command(&mut core, Command::LibraryRedo));
    assert_eq!(
        out.response.outcome,
        Outcome::Ok(Reply::VariantDeleted {
            scan: SCAN.into(),
            variant: dup
        })
    );
    assert_eq!(
        ok(command(&mut core, Command::LibraryRedo))
            .response
            .outcome,
        Outcome::Ok(Reply::Nothing)
    );
}

#[test]
fn a_scan_keeps_its_last_variant() {
    let mut core = opened(2);
    let out = command(
        &mut core,
        Command::DeleteVariant {
            scan: SCAN.into(),
            variant: VariantId::first(),
            apply: true,
        },
    );
    assert_eq!(err(&out), &CommandError::LastVariant);
    assert!(out.effects.is_empty() && out.batch.events.is_empty());
}

/// An offline scan's variant files are out of reach (FR-LIB-11): deleted
/// then, a variant's file would stay on the drive, to come back.
#[test]
fn an_offline_scans_variant_isnt_deleted() {
    let mut core = opened(2);
    let other = created(&ok(command(
        &mut core,
        Command::CreateVariant {
            scan: SCAN.into(),
            from: VariantSource::Auto,
            name: None,
        },
    )));
    let delete = Command::DeleteVariant {
        scan: SCAN.into(),
        variant: other.clone(),
        apply: true,
    };
    let checked = |there| {
        Input::Fact(Fact::FoldersChecked {
            folders: vec![FolderCheck {
                scan: SCAN.into(),
                folder: "/scans/portra".into(),
                there,
                holds: None,
                files: None,
            }],
        })
    };
    let offline = CommandError::Offline { scan: SCAN.into() };
    ok(core.handle(checked(false)));
    let out = command(&mut core, delete.clone());
    assert_eq!(err(&out), &offline);
    assert!(out.effects.is_empty());
    // Nor by redoing a delete.
    ok(core.handle(checked(true)));
    ok(command(&mut core, delete));
    ok(command(&mut core, Command::LibraryUndo));
    ok(core.handle(checked(false)));
    assert_eq!(err(&command(&mut core, Command::LibraryRedo)), &offline);
    ok(core.handle(checked(true)));
    assert_eq!(
        ok(command(&mut core, Command::LibraryRedo))
            .response
            .outcome,
        Outcome::Ok(Reply::VariantDeleted {
            scan: SCAN.into(),
            variant: other
        }),
        "still there to redo once it's back"
    );
}

/// A variant whose file the shell couldn't delete (a read-only folder) is
/// still there, and would come back: it's put back, and the user told.
#[test]
fn a_variant_that_couldnt_be_deleted_comes_back() {
    let mut core = opened(2);
    let other = created(&ok(command(
        &mut core,
        Command::CreateVariant {
            scan: SCAN.into(),
            from: VariantSource::Auto,
            name: None,
        },
    )));
    ok(command(
        &mut core,
        Command::DeleteVariant {
            scan: SCAN.into(),
            variant: other.clone(),
            apply: true,
        },
    ));
    let problem = SaveProblem::File {
        problem: FileProblem::ReadOnly,
    };
    let out = ok(core.handle(Input::Fact(Fact::VariantNotDeleted {
        scan: SCAN.into(),
        variant: other.clone(),
        problem: problem.clone(),
    })));
    assert!(out.batch.events.contains(&Event::VariantNotDeleted {
        scan: SCAN.into(),
        variant: other.clone(),
        problem,
    }));
    assert!(core
        .document(&DocRef::Variant {
            scan: SCAN.into(),
            variant: other.clone()
        })
        .is_some());
    assert!(
        writes(&out).contains(&DocRef::Variant {
            scan: SCAN.into(),
            variant: other
        }),
        "what it had to save, saved"
    );
    assert_eq!(
        ok(command(&mut core, Command::LibraryUndo))
            .response
            .outcome,
        Outcome::Ok(Reply::Nothing),
        "no delete to undo"
    );
    // Its folder gone meanwhile: offline too.
    let gone = ok(core.handle(Input::Fact(Fact::VariantNotDeleted {
        scan: SCAN.into(),
        variant: VariantId::first(),
        problem: SaveProblem::FolderGone,
    })));
    assert!(
        gone.batch.events.contains(&Event::ScanStatus {
            scan: SCAN.into(),
            offline: true
        }),
        "{:?}",
        gone.batch.events
    );
}

#[test]
fn deleting_the_open_variant_closes_it() {
    let mut core = opened(2);
    let other = created(&ok(command(
        &mut core,
        Command::CreateVariant {
            scan: SCAN.into(),
            from: VariantSource::Auto,
            name: None,
        },
    )));
    ok(command(
        &mut core,
        Command::OpenScan {
            scan: SCAN.into(),
            variant: other.clone(),
        },
    ));
    let out = ok(command(
        &mut core,
        Command::DeleteVariant {
            scan: SCAN.into(),
            variant: other,
            apply: true,
        },
    ));
    assert!(out.batch.events.contains(&Event::ScanClosed));
    assert_eq!(
        err(&act(&mut core, 1, Action::Accept)),
        &CommandError::NoOpenScan
    );
}

#[test]
fn a_deleted_variant_comes_back_with_its_frames_undo() {
    let mut core = opened(2);
    let other = created(&ok(command(
        &mut core,
        Command::CreateVariant {
            scan: SCAN.into(),
            from: VariantSource::Auto,
            name: None,
        },
    )));
    ok(command(
        &mut core,
        Command::OpenScan {
            scan: SCAN.into(),
            variant: other.clone(),
        },
    ));
    ok(act(&mut core, 1, step(LabControl::D, true)));
    ok(command(
        &mut core,
        Command::DeleteVariant {
            scan: SCAN.into(),
            variant: other.clone(),
            apply: true,
        },
    ));
    ok(command(&mut core, Command::LibraryUndo));
    ok(command(
        &mut core,
        Command::OpenScan {
            scan: SCAN.into(),
            variant: other,
        },
    ));
    assert!(frame_views(&mut core)[0].can_undo);
    let out = ok(command(
        &mut core,
        Command::Undo {
            frame: FrameId::for_index(1),
            run: None,
        },
    ));
    assert_eq!(
        out.response.outcome,
        Outcome::Ok(Reply::Changed { frames: 1 })
    );
}

#[test]
fn the_pick_must_exist() {
    let mut core = opened(2);
    let out = command(
        &mut core,
        Command::SetPick {
            roll: ROLL.into(),
            pick: Pick {
                scan: SCAN.into(),
                variant: "v-nope".into(),
            },
        },
    );
    assert!(matches!(
        err(&out),
        CommandError::NotFound {
            what: Thing::Variant,
            ..
        }
    ));
}

#[test]
fn a_variants_setting_renders_every_frame_and_keeps_their_states() {
    let mut core = opened(3);
    ok(act(&mut core, 2, Action::Accept));
    let out = ok(act(
        &mut core,
        1,
        control(
            Control::ClipHigh,
            Op::Set {
                value: ControlValue::Number(0.5),
            },
        ),
    ));
    assert_eq!(
        out.response.outcome,
        Outcome::Ok(Reply::Changed { frames: 3 })
    );
    assert!(
        (variant_view(&mut core).levels.clip_high - 0.005).abs() < 1e-7,
        "0.5%"
    );
    assert_eq!(renders(&out).len(), 3, "every frame renders again");
    assert!(
        out.effects
            .iter()
            .any(|e| matches!(e, Effect::Analyse { .. })),
        "with the roll's levels"
    );
    assert_eq!(frames(&mut core)[1].state, FrameState::Accepted);
    // Any frame undoes it: it touched them all.
    ok(command(
        &mut core,
        Command::Undo {
            frame: FrameId::for_index(3),
            run: None,
        },
    ));
    assert!((variant_view(&mut core).levels.clip_high - 0.001).abs() < 1e-7);
}

#[test]
fn the_roll_page_reads_and_changes_any_variant() {
    let mut core = opened(2);
    let Outcome::Ok(Reply::VariantCreated { variant }) = command(
        &mut core,
        Command::CreateVariant {
            scan: SCAN.into(),
            from: VariantSource::Auto,
            name: None,
        },
    )
    .response
    .outcome
    else {
        panic!()
    };
    let Outcome::Ok(Reply::Variant { variant: v }) = command(
        &mut core,
        Command::GetVariant {
            scan: SCAN.into(),
            variant: variant.clone(),
        },
    )
    .response
    .outcome
    else {
        panic!()
    };
    assert_eq!(
        v.controls.get(&Control::Process),
        Some(&ControlValue::Text("c41".into()))
    );
    // Not the open variant: it changes, is saved and analysed, and says so.
    let set = |control, value: &str| Command::VariantControl {
        scan: SCAN.into(),
        variant: variant.clone(),
        control,
        op: Op::Set {
            value: ControlValue::Text(value.into()),
        },
    };
    let out = ok(command(&mut core, set(Control::Process, "bw")));
    let Outcome::Ok(Reply::Variant { variant: v }) = &out.response.outcome else {
        panic!()
    };
    assert_eq!(v.meta.film_type, FilmType::Bw);
    assert!(writes(&out).contains(&DocRef::Variant {
        scan: SCAN.into(),
        variant: variant.clone()
    }));
    assert!(out
        .effects
        .iter()
        .any(|e| matches!(e, Effect::Analyse { variant: w, .. } if w == &variant)));
    ok(command(&mut core, set(Control::LevelsFrom, "frame")));
    // A frame's setting isn't the roll page's.
    let frame_control = Command::VariantControl {
        scan: SCAN.into(),
        variant: variant.clone(),
        control: Control::Rotate,
        op: Op::Reset,
    };
    assert!(matches!(
        err(&command(&mut core, frame_control)),
        CommandError::WrongScope { .. }
    ));
    // The open variant is as it was.
    let Outcome::Ok(Reply::Variant { variant: open }) = command(
        &mut core,
        Command::GetVariant {
            scan: SCAN.into(),
            variant: VariantId::first(),
        },
    )
    .response
    .outcome
    else {
        panic!()
    };
    assert_eq!(open.meta.film_type, FilmType::C41);
    // Offline, its files are out of reach.
    ok(core.handle(Input::Fact(Fact::ScanUnavailable { scan: SCAN.into() })));
    assert_eq!(
        err(&command(&mut core, set(Control::Process, "c41"))),
        &CommandError::Offline { scan: SCAN.into() }
    );
}

#[test]
fn a_duplicate_is_named_after_its_source() {
    let mut core = opened(1);
    let dup = |core: &mut Core| {
        let Outcome::Ok(Reply::VariantCreated { variant }) = command(
            core,
            Command::CreateVariant {
                scan: SCAN.into(),
                from: VariantSource::Duplicate {
                    variant: VariantId::first(),
                },
                name: None,
            },
        )
        .response
        .outcome
        else {
            panic!()
        };
        let Outcome::Ok(Reply::Variant { variant: v }) = command(
            core,
            Command::GetVariant {
                scan: SCAN.into(),
                variant,
            },
        )
        .response
        .outcome
        else {
            panic!()
        };
        v.meta.name
    };
    assert_eq!(dup(&mut core), "default copy");
    assert_eq!(dup(&mut core), "default copy 2");
}

#[test]
fn deleting_says_where_the_pick_moves_and_asking_changes_nothing() {
    let mut core = opened(2);
    let warm = created(&ok(command(
        &mut core,
        Command::CreateVariant {
            scan: SCAN.into(),
            from: VariantSource::Auto,
            name: Some("warm".into()),
        },
    )));
    let pick = |variant: &VariantId| Pick {
        scan: SCAN.into(),
        variant: variant.clone(),
    };
    let delete = |core: &mut Core, variant: &VariantId, apply| {
        ok(command(
            core,
            Command::DeleteVariant {
                scan: SCAN.into(),
                variant: variant.clone(),
                apply,
            },
        ))
    };
    let set_pick = |core: &mut Core, variant: &VariantId| {
        ok(command(
            core,
            Command::SetPick {
                roll: ROLL.into(),
                pick: pick(variant),
            },
        ))
    };
    let first = VariantId::first();
    // The pick moves to the one before it, else the one after.
    set_pick(&mut core, &warm);
    let out = delete(&mut core, &warm, false);
    assert_eq!(
        out.response.outcome,
        Outcome::Ok(Reply::Removal {
            pick: Some(pick(&first))
        })
    );
    assert!(out.effects.is_empty() && out.batch.events.is_empty());
    set_pick(&mut core, &first);
    assert_eq!(
        delete(&mut core, &first, false).response.outcome,
        Outcome::Ok(Reply::Removal {
            pick: Some(pick(&warm))
        })
    );
    // Not the pick: it stays.
    assert_eq!(
        delete(&mut core, &warm, false).response.outcome,
        Outcome::Ok(Reply::Removal { pick: None })
    );
    // Deleting does what asking said.
    let out = delete(&mut core, &first, true);
    assert_eq!(
        out.response.outcome,
        Outcome::Ok(Reply::Removal {
            pick: Some(pick(&warm))
        })
    );
    assert_eq!(library(&mut core)[0].pick, Some(pick(&warm)));
}
