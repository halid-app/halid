//! The library: roll metadata, custom stocks, the query, preferences, key map and removal.

use super::*;

#[test]
fn loading_brings_the_scans_copy_of_the_roll_up_to_date() {
    let mut core = Core::new(
        Init {
            library: LibraryFile::new(vec![RollEntry {
                meta: meta(),
                scans: vec![ScanEntry {
                    id: SCAN.into(),
                    path: "/scans/portra".into(),
                    summary: None,
                }],
                pick: None,
            }]),
            ..Default::default()
        },
        Box::new(CountingIds::default()),
    );
    // The folder's copy is older: edited while the scan was offline (§9.6).
    let mut file = scan_file(2);
    file.roll.name = "old name".into();
    let v = variant("default", &file);
    let out = ok(core.handle(Input::Fact(Fact::ScanLoaded {
        kept_at: None,
        scan: SCAN.into(),
        files: present(&file),
        file: Box::new(file),
        variants: vec![v],
        stamps: Stamps::default(),
    })));
    let scan_doc = written(&core, &out).into_iter().find_map(|d| match d {
        Doc::Scan { file, folder, .. } => Some((file.roll.name.clone(), folder.clone())),
        _ => None,
    });
    assert_eq!(
        scan_doc,
        Some(("Portra 400 · Aug 2026".into(), "/scans/portra".into())),
        "the library's copy wins"
    );
    // And the library caches the scan's summary.
    let summary = library(&mut core)[0].scans[0].summary.clone().unwrap();
    assert_eq!((summary.frames.len(), summary.variants.len()), (2, 1));
}

#[test]
fn a_pick_naming_a_variant_the_folder_no_longer_holds_moves_to_one_it_has() {
    // The library's pick says "default"; the folder holds only "warm" (#189).
    let entry = |variant: &str| RollEntry {
        meta: meta(),
        scans: vec![ScanEntry {
            id: SCAN.into(),
            path: "/scans/portra".into(),
            summary: None,
        }],
        pick: Some(Pick {
            scan: SCAN.into(),
            variant: variant.into(),
        }),
    };
    let mut core = Core::new(
        Init {
            library: LibraryFile::new(vec![entry("default")]),
            ..Default::default()
        },
        Box::new(CountingIds::default()),
    );
    let file = scan_file(2);
    let warm = variant("v-0000beef", &file);
    let out = ok(core.handle(Input::Fact(Fact::ScanLoaded {
        kept_at: None,
        scan: SCAN.into(),
        files: present(&file),
        file: Box::new(file),
        variants: vec![warm],
        stamps: Stamps::default(),
    })));
    assert_eq!(
        library(&mut core)[0].pick,
        Some(Pick {
            scan: SCAN.into(),
            variant: "v-0000beef".into()
        })
    );
    assert!(writes(&out).contains(&DocRef::Library), "saved");
    assert!(
        out.batch
            .events
            .iter()
            .any(|e| matches!(e, Event::RollsChanged { .. })),
        "and the library told"
    );
    // A pick that's there stays.
    let mut core = Core::new(
        Init {
            library: LibraryFile::new(vec![entry("v-0000beef")]),
            ..Default::default()
        },
        Box::new(CountingIds::default()),
    );
    let file = scan_file(2);
    let variants = vec![variant("default", &file), variant("v-0000beef", &file)];
    ok(core.handle(Input::Fact(Fact::ScanLoaded {
        kept_at: None,
        scan: SCAN.into(),
        files: present(&file),
        file: Box::new(file),
        variants,
        stamps: Stamps::default(),
    })));
    assert_eq!(
        library(&mut core)[0].pick,
        Some(Pick {
            scan: SCAN.into(),
            variant: "v-0000beef".into()
        })
    );
}

#[test]
fn a_new_stock_moves_variants_on_its_old_film_type() {
    let mut core = opened(2);
    let warm = created(&ok(command(
        &mut core,
        Command::CreateVariant {
            scan: SCAN.into(),
            from: VariantSource::Auto,
            name: None,
        },
    )));
    let out = ok(command(
        &mut core,
        Command::UpdateRollMeta {
            roll: ROLL.into(),
            patch: RollPatch {
                stock: Some(Some(stock("ilford-hp5-plus"))),
                ..Default::default()
            },
        },
    ));
    assert_eq!(
        out.response.outcome,
        Outcome::Ok(Reply::RollUpdated {
            reformatted: false,
            moved: 2,
            film_type: FilmType::Bw
        }),
        "the reply counts them"
    );
    // Both variants were C-41, the old stock's film type: both become B&W.
    let films: Vec<(String, FilmType)> = written(&core, &out)
        .into_iter()
        .filter_map(|d| match d {
            Doc::Variant { variant, .. } => {
                Some((variant.meta.id.to_string(), variant.meta.film_type))
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        films,
        [
            ("default".into(), FilmType::Bw),
            (warm.to_string(), FilmType::Bw)
        ]
    );
    assert!(
        out.effects
            .iter()
            .filter(|e| matches!(e, Effect::Analyse { .. }))
            .count()
            == 2
    );
    assert!(out.batch.events.iter().any(|e| matches!(e, Event::VariantChanged { variant } if variant.meta.film_type == FilmType::Bw)), "the open one");
    assert!(
        writes(&out).contains(&DocRef::Scan { scan: SCAN.into() }),
        "the scan's copy follows"
    );
}

#[test]
fn a_new_format_renders_every_frame_at_its_aspect_and_changes_no_frames_settings() {
    // FR-LIB-13: the format reaches the frames without being a change to them.
    let mut core = opened(2);
    let rev = changed_frames(&ok(act(&mut core, 1, step(LabControl::D, true))))[0].rev;
    ok(core.handle(Input::Fact(Fact::Rendered {
        scan: SCAN.into(),
        variant: VariantId::first(),
        frame: FrameId::for_index(1),
        rev,
        stats: stats(0.0),
        capture: [6000, 4000],
    })));
    ok(act(
        &mut core,
        1,
        Action::SetCrop {
            crop: Crop {
                x: 0.1,
                y: 0.1,
                w: 0.5,
                h: 0.5,
            },
        },
    ));
    let before = frames(&mut core);
    let reformat = |core: &mut Core, format| {
        ok(command(
            core,
            Command::UpdateRollMeta {
                roll: ROLL.into(),
                patch: RollPatch {
                    format: Some(format),
                    ..Default::default()
                },
            },
        ))
    };
    let aspects = |out: &Output| -> Vec<Option<f32>> {
        out.effects
            .iter()
            .filter_map(|e| match e {
                Effect::Render { source, frames, .. } => {
                    Some(vec![source.optics.aspect; frames.len()])
                }
                _ => None,
            })
            .flatten()
            .collect()
    };
    let out = reformat(&mut core, Format::M66);
    assert!(matches!(
        out.response.outcome,
        Outcome::Ok(Reply::RollUpdated {
            reformatted: true,
            ..
        })
    ));
    assert_eq!(
        aspects(&out),
        [Some(1.0); 2],
        "every frame, its crop at 1:1"
    );
    assert!(
        out.effects
            .iter()
            .any(|e| matches!(e, Effect::Analyse { .. })),
        "and found again"
    );
    assert_eq!(frames(&mut core), before, "the crop kept as it was set");
    // The old format gives back the crops it had.
    let out = reformat(&mut core, Format::Mm35);
    assert_eq!(aspects(&out), [Some(1.5); 2], "at 3:2 again");
    assert_eq!(frames(&mut core), before);
    // A frame's undo takes back its own last change, not the roll's.
    ok(command(
        &mut core,
        Command::Undo {
            frame: FrameId::for_index(1),
            only: None,
        },
    ));
    assert_eq!(frames(&mut core)[0].geometry.crop, None);
}

#[test]
fn a_new_stock_reads_the_rolls_scans_first_to_count_what_moves() {
    let mut core = unloaded();
    let out = core.handle(Input::Command(Command::UpdateRollMeta {
        roll: ROLL.into(),
        patch: RollPatch {
            stock: Some(Some(stock("ilford-hp5-plus"))),
            ..Default::default()
        },
    }));
    assert_eq!(out.response.outcome, Outcome::Ok(Reply::Pending));
    assert!(out
        .effects
        .iter()
        .any(|e| matches!(e, Effect::ReadScan { scan, .. } if scan.as_str() == SCAN)));
    // A name needs none.
    let out = core.handle(Input::Command(Command::UpdateRollMeta {
        roll: ROLL.into(),
        patch: RollPatch {
            name: Some("Harbour".into()),
            ..Default::default()
        },
    }));
    assert!(matches!(
        out.response.outcome,
        Outcome::Ok(Reply::RollUpdated {
            reformatted: false,
            moved: 0,
            ..
        })
    ));
}

#[test]
fn the_roll_pages_variant_arrives_again_whenever_it_changes() {
    let mut core = opened(2);
    let warm = created(&ok(command(
        &mut core,
        Command::CreateVariant {
            scan: SCAN.into(),
            from: VariantSource::Auto,
            name: None,
        },
    )));
    let shown = |out: &Output| {
        out.batch.events.iter().find_map(|e| match e {
            Event::RollVariant { variant } => Some(variant.clone()),
            _ => None,
        })
    };
    let out = ok(command(
        &mut core,
        Command::SetRollVariant {
            variant: Some(Pick {
                scan: SCAN.into(),
                variant: warm.clone(),
            }),
        },
    ));
    let view = shown(&out).flatten().expect("its view");
    assert_eq!(
        (view.meta.id.clone(), view.meta.film_type),
        (warm.clone(), FilmType::C41)
    );
    // Not the open variant, but the roll page's: a new stock's film type reaches it.
    let out = ok(command(
        &mut core,
        Command::UpdateRollMeta {
            roll: ROLL.into(),
            patch: RollPatch {
                stock: Some(Some(stock("ilford-hp5-plus"))),
                ..Default::default()
            },
        },
    ));
    assert_eq!(
        shown(&out).flatten().map(|v| v.meta.film_type),
        Some(FilmType::Bw)
    );
    // Nothing of it changed: not sent again.
    let out = ok(command(
        &mut core,
        Command::UpdateRollMeta {
            roll: ROLL.into(),
            patch: RollPatch {
                notes: Some("coast".into()),
                ..Default::default()
            },
        },
    ));
    assert_eq!(shown(&out), None);
    let out = ok(command(
        &mut core,
        Command::SetRollVariant { variant: None },
    ));
    assert_eq!(shown(&out), Some(None));
}

#[test]
fn a_scans_number_is_its_place_by_scan_date_the_undated_last() {
    let scan = |id: &str, date: Option<&str>| ScanEntry {
        id: id.into(),
        path: id.into(),
        summary: date.map(|d| halid_core::model::ScanSummary {
            scan_date: Some(d.parse().unwrap()),
            scan_setup_id: None,
            setup: None,
            frames: Vec::new(),
            variants: Vec::new(),
        }),
    };
    let mut core = Core::new(
        Init {
            library: LibraryFile::new(vec![RollEntry {
                meta: meta(),
                scans: vec![
                    scan("undated", None),
                    scan("later", Some("2026-09-02")),
                    scan("earlier", Some("2026-08-21")),
                    scan("also-undated", None),
                ],
                pick: None,
            }]),
            ..Default::default()
        },
        Box::new(CountingIds::default()),
    );
    let ids: Vec<String> = library(&mut core)[0]
        .scans
        .iter()
        .map(|s| s.id.to_string())
        .collect();
    assert_eq!(ids, ["earlier", "later", "undated", "also-undated"]);
}

#[test]
fn custom_stocks_are_remembered() {
    let mut core = opened(1);
    let custom = Stock::custom("Rollei Retro 80S", Process::Bw, Some(80));
    let out = ok(command(
        &mut core,
        Command::UpdateRollMeta {
            roll: ROLL.into(),
            patch: RollPatch {
                stock: Some(Some(custom.clone())),
                ..Default::default()
            },
        },
    ));
    assert!(out.batch.events.contains(&Event::CustomStocks {
        stocks: vec![custom.clone()]
    }));
    assert!(writes(&out).contains(&DocRef::CustomStocks));
    // Once.
    let out = ok(command(
        &mut core,
        Command::UpdateRollMeta {
            roll: ROLL.into(),
            patch: RollPatch {
                notes: Some("x".into()),
                ..Default::default()
            },
        },
    ));
    assert!(!writes(&out).contains(&DocRef::CustomStocks));
}

#[test]
fn adding_a_custom_stock_names_and_saves_it() {
    let mut core = opened(1);
    let add = |name: &str| Command::AddCustomStock {
        name: name.into(),
        process: Process::Bw,
        iso: Some(80),
    };
    let out = ok(command(&mut core, add("  Rollei  Retro 80S ")));
    let stock = Stock::custom("Rollei Retro 80S", Process::Bw, Some(80));
    assert_eq!(
        out.response.outcome,
        Outcome::Ok(Reply::Stock {
            stock: stock.clone()
        })
    );
    assert!(out.batch.events.contains(&Event::CustomStocks {
        stocks: vec![stock.clone()]
    }));
    assert_eq!(writes(&out), vec![DocRef::CustomStocks]);
    // The same name is the same stock: nothing new to save.
    let out = ok(command(&mut core, add("Rollei Retro 80S")));
    assert_eq!(out.response.outcome, Outcome::Ok(Reply::Stock { stock }));
    assert!(out.effects.is_empty());
    assert_eq!(err(&command(&mut core, add(" "))), &CommandError::EmptyName);
    // Entered again with another speed, the saved one is replaced.
    let out = ok(command(
        &mut core,
        Command::AddCustomStock {
            name: "Rollei Retro 80S".into(),
            process: Process::Bw,
            iso: Some(100),
        },
    ));
    let pushed = Stock::custom("Rollei Retro 80S", Process::Bw, Some(100));
    assert!(out.batch.events.contains(&Event::CustomStocks {
        stocks: vec![pushed]
    }));
    assert_eq!(writes(&out), vec![DocRef::CustomStocks]);
}

#[test]
fn metadata_edits_are_validated() {
    let mut core = opened(1);
    let out = command(
        &mut core,
        Command::UpdateRollMeta {
            roll: ROLL.into(),
            patch: RollPatch {
                name: Some("  ".into()),
                ..Default::default()
            },
        },
    );
    assert_eq!(err(&out), &CommandError::EmptyName);
    let out = command(
        &mut core,
        Command::UpdateRollMeta {
            roll: "r-nope".into(),
            patch: RollPatch::default(),
        },
    );
    assert!(matches!(
        err(&out),
        CommandError::NotFound {
            what: Thing::Roll,
            ..
        }
    ));
    // Shot dates are put in order.
    let (a, b) = ("2026-08-19".parse().unwrap(), "2026-08-12".parse().unwrap());
    ok(command(
        &mut core,
        Command::UpdateRollMeta {
            roll: ROLL.into(),
            patch: RollPatch {
                shot: Some(ShotDates {
                    start: Some(a),
                    end: Some(b),
                }),
                ..Default::default()
            },
        },
    ));
    assert_eq!(
        library(&mut core)[0].meta.shot,
        ShotDates {
            start: Some(b),
            end: Some(a)
        }
    );
}

#[test]
fn removing_a_roll_never_deletes_files() {
    let mut core = opened(2);
    let out = ok(command(
        &mut core,
        Command::RemoveFromLibrary {
            target: RemoveTarget::Roll { roll: ROLL.into() },
            apply: true,
        },
    ));
    assert!(out.batch.events.contains(&Event::RollsRemoved {
        rolls: vec![ROLL.into()]
    }));
    assert!(out.batch.events.contains(&Event::ScanClosed));
    assert!(!out
        .effects
        .iter()
        .any(|e| matches!(e, Effect::DeleteVariant { .. })));
    assert_eq!(writes(&out), [DocRef::Library]);
    assert!(library(&mut core).is_empty());
    // Only its previews go, from the cache (§9.4).
    let files = vec!["DSC_0001.NEF".to_owned(), "DSC_0002.NEF".to_owned()];
    assert!(out.effects.contains(&Effect::DropPreviews {
        scan: SCAN.into(),
        folder: "/scans/portra".into(),
        files
    }));
}

#[test]
fn a_scan_removed_and_added_back_starts_afresh() {
    // What the core learned of its frames goes with the scan: undo, renders, capture sizes.
    let mut core = opened(2);
    let out = ok(act(&mut core, 1, step(LabControl::D, true)));
    let rev = changed_frames(&out)[0].rev;
    ok(core.handle(Input::Fact(Fact::Rendered {
        scan: SCAN.into(),
        variant: VariantId::first(),
        frame: FrameId::for_index(1),
        rev,
        stats: stats(0.5),
        capture: [6000, 4000],
    })));
    let before = frame_views(&mut core).remove(0);
    assert!(before.can_undo && before.stats.is_some() && before.layout.is_some());
    let Some(Doc::Scan { file, .. }) = core.document(&DocRef::Scan { scan: SCAN.into() }) else {
        panic!("loaded")
    };
    let Some(Doc::Variant { variant, .. }) = core.document(&DocRef::Variant {
        scan: SCAN.into(),
        variant: VariantId::first(),
    }) else {
        panic!("loaded")
    };
    ok(command(
        &mut core,
        Command::RemoveFromLibrary {
            target: RemoveTarget::Roll { roll: ROLL.into() },
            apply: true,
        },
    ));
    // Its folder, imported again: the same scan, as it was saved.
    let state = FolderState::Saved {
        scan: Box::new(ExistingScan {
            file: (*file).clone(),
            variants: vec![*variant],
            stamps: Stamps::default(),
        }),
    };
    let import = FolderImport {
        path: "/scans/portra".into(),
        files: present(&file),
        target: ImportTarget::NewRoll { meta: meta() },
        setup: None,
        recipe: None,
        scan_date: None,
        state,
        settings: Some(SettingsChoice::Keep),
        aside: None,
        upside_down: false,
    };
    ok(core.handle(Input::Fact(Fact::Import(Box::new(import)))));
    ok(command(
        &mut core,
        Command::OpenScan {
            scan: SCAN.into(),
            variant: VariantId::first(),
        },
    ));
    let after = frame_views(&mut core).remove(0);
    assert_eq!(after.edit, before.edit, "its settings, as saved");
    assert!(!after.can_undo, "no history");
    assert_eq!(after.stats, None, "no render yet");
    assert!(after.layout.is_none(), "nor its capture's size");
}

#[test]
fn the_query_result_follows_the_query_and_the_library() {
    let mut core = opened(1);
    let view = |out: &Output| {
        event_of(out, |e| {
            if let Event::LibraryView { view } = e {
                Some(view.clone())
            } else {
                None
            }
        })
    };
    let q = query::LibraryQuery {
        search: "portra".into(),
        ..Default::default()
    };
    let out = ok(command(
        &mut core,
        Command::SetLibraryQuery { query: q.clone() },
    ));
    assert_eq!(view(&out).unwrap().rolls, [RollId::from(ROLL)]);
    // The same query again: nothing new to say.
    assert!(view(&ok(command(
        &mut core,
        Command::SetLibraryQuery { query: q }
    )))
    .is_none());
    // A change to the library that changes the result is sent.
    let out = ok(command(
        &mut core,
        Command::UpdateRollMeta {
            roll: ROLL.into(),
            patch: RollPatch {
                name: Some("HP5 test".into()),
                stock: Some(None),
                ..Default::default()
            },
        },
    ));
    assert_eq!(view(&out).unwrap().rolls, Vec::<RollId>::new());
}

#[test]
fn preferences_are_set_whole_and_clamped() {
    let mut core = opened(1);
    let out = act(&mut core, 1, control(Control::StepDensity, nudge(true)));
    assert_eq!(
        err(&out),
        &CommandError::WrongScope {
            control: Control::StepDensity,
            scope: Scope::Preferences
        }
    );
    let mut p = Preferences::default();
    p.lab.step_density = 9.0;
    let out = ok(command(
        &mut core,
        Command::SetPreferences { preferences: p },
    ));
    let saved = event_of(&out, |e| {
        if let Event::Preferences { preferences, .. } = e {
            Some(preferences.clone())
        } else {
            None
        }
    })
    .unwrap();
    assert_eq!(saved.lab.step_density, 0.2);
}

fn set_prefs(core: &mut Core, f: impl FnOnce(&mut Preferences)) -> Output {
    let mut p = Preferences::default();
    f(&mut p);
    ok(command(core, Command::SetPreferences { preferences: p }))
}

#[test]
fn preferences_are_saved_and_sent_with_the_snapshot() {
    let mut core = opened(2);
    let out = set_prefs(&mut core, |p| p.keys = KeyPreset::Numpad);
    assert!(writes(&out).contains(&DocRef::Preferences));
    assert!(renders(&out).is_empty(), "a key preset changes no render");
    let snap = command(&mut core, Command::Snapshot);
    assert!(snap.batch.events.iter().any(|e| matches!(e, Event::Preferences { preferences, .. } if preferences.keys == KeyPreset::Numpad)));
    // The same again: nothing to save.
    assert!(set_prefs(&mut core, |p| p.keys = KeyPreset::Numpad)
        .effects
        .is_empty());
}

#[test]
fn the_key_map_is_kept_as_sent_saved_and_sent_with_the_snapshot() {
    let mut core = opened(1);
    let overrides = vec![halid_core::model::KeyOverride {
        preset: KeyPreset::Letters,
        scope: "edit".into(),
        command: "edit.crop".into(),
        args: None,
        keys: vec!["Shift+C".into()],
    }];
    let out = ok(command(
        &mut core,
        Command::SetKeyMap {
            overrides: overrides.clone(),
        },
    ));
    assert!(out
        .batch
        .events
        .iter()
        .any(|e| matches!(e, Event::KeyMap { overrides: o } if *o == overrides)));
    let saved = written(&core, &out).into_iter().find_map(|d| {
        if let Doc::KeyMap { file } = d {
            Some(file.overrides)
        } else {
            None
        }
    });
    assert_eq!(
        saved,
        Some(overrides.clone()),
        "the core keeps what it's sent: the UI's key map reads it"
    );
    let snap = command(&mut core, Command::Snapshot);
    assert!(snap
        .batch
        .events
        .iter()
        .any(|e| matches!(e, Event::KeyMap { overrides: o } if *o == overrides)));
    // The same again: nothing to save or say.
    let again = ok(command(&mut core, Command::SetKeyMap { overrides }));
    assert!(again.effects.is_empty() && again.batch.events.is_empty());
    // And back to the preset's.
    assert!(writes(&ok(command(
        &mut core,
        Command::SetKeyMap { overrides: vec![] }
    )))
    .contains(&DocRef::KeyMap));
}

#[test]
fn an_inverted_convention_turns_the_keys_round_but_not_the_steps() {
    let mut core = opened(2);
    ok(act(&mut core, 2, step(LabControl::D, true)));
    let out = set_prefs(&mut core, |p| p.steps.invert_density = true);
    assert!(
        renders(&out).is_empty(),
        "the stored steps render as they did"
    );
    // Frame 2's D+1 reads D−1 now.
    let f2 = changed_frames(&out)
        .into_iter()
        .find(|f| f.index == 2)
        .unwrap();
    assert_eq!((f2.edit.lab.d, f2.steps.d), (1, -1));
    // +D now lightens: stored as −1 in print density, read as +1 (FR-LAB-05).
    let out = ok(act(&mut core, 1, step(LabControl::D, true)));
    assert_eq!(
        (
            changed_frames(&out)[0].edit.lab.d,
            changed_frames(&out)[0].steps.d
        ),
        (-1, 1)
    );
    let out = ok(act(&mut core, 1, step(LabControl::C, true)));
    assert_eq!(
        changed_frames(&out)[0].edit.lab.c,
        1,
        "colour keeps its convention"
    );
}

#[test]
fn new_step_sizes_render_every_loaded_frame_again_under_new_looks() {
    let mut core = opened(3);
    let looks = |core: &mut Core| {
        library(core)[0].scans[0].summary.as_ref().unwrap().variants[0]
            .looks
            .clone()
    };
    let before = looks(&mut core);
    let out = set_prefs(&mut core, |p| p.lab.step_density = 0.04);
    assert_eq!(renders(&out).len(), 3);
    assert_eq!(
        changed_frames(&out).len(),
        3,
        "the open frames' new revisions"
    );
    let after = looks(&mut core);
    assert!(
        before.iter().zip(&after).all(|(a, b)| a != b),
        "new thumbnails"
    );
}

#[test]
fn removing_a_scan_with_the_pick_moves_it_to_another_scans_first_variant() {
    let mut core = opened(2);
    let Outcome::Ok(Reply::Imported { scan: second, .. }) =
        import_with(&mut core, None).response.outcome
    else {
        panic!("imported")
    };
    let first = Pick {
        scan: SCAN.into(),
        variant: VariantId::first(),
    };
    ok(command(
        &mut core,
        Command::SetPick {
            roll: ROLL.into(),
            pick: first.clone(),
        },
    ));
    let remove = |core: &mut Core, target, apply| {
        ok(command(core, Command::RemoveFromLibrary { target, apply }))
    };
    let moved = Pick {
        scan: second.clone(),
        variant: VariantId::first(),
    };
    let out = remove(&mut core, RemoveTarget::Scan { scan: SCAN.into() }, false);
    assert_eq!(
        out.response.outcome,
        Outcome::Ok(Reply::Removal {
            pick: Some(moved.clone())
        })
    );
    assert!(out.effects.is_empty() && out.batch.events.is_empty());
    assert_eq!(library(&mut core)[0].pick, Some(first));
    // Not the pick's scan, or the whole roll: no pick moves.
    for target in [
        RemoveTarget::Scan {
            scan: second.clone(),
        },
        RemoveTarget::Roll { roll: ROLL.into() },
    ] {
        assert_eq!(
            remove(&mut core, target, false).response.outcome,
            Outcome::Ok(Reply::Removal { pick: None })
        );
    }
    // Removing does what asking said.
    let out = remove(&mut core, RemoveTarget::Scan { scan: SCAN.into() }, true);
    assert_eq!(
        out.response.outcome,
        Outcome::Ok(Reply::Removal {
            pick: Some(moved.clone())
        })
    );
    assert_eq!(library(&mut core)[0].pick, Some(moved));
}
