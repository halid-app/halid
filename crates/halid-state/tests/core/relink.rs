//! Offline scans and "Locate…" (FR-LIB-11).

use super::*;
use halid_state::query::GonePlace;

/// The shell says which folders are there; the core decides (FR-LIB-11).
#[test]
fn folders_looked_for_again_go_offline_come_back_or_are_read_again() {
    let mut core = unloaded();
    let gone = ok(core.handle(Input::Fact(Fact::FoldersChecked {
        folders: vec![FolderCheck {
            scan: SCAN.into(),
            folder: "/scans/portra".into(),
            gone: Some("/scans/portra".into()),
            holds: None,
            files: None,
        }],
    })));
    assert!(gone.batch.events.contains(&Event::ScanStatus {
        scan: SCAN.into(),
        offline: true
    }));
    assert!(
        gone.batch.events.iter().any(
            |e| matches!(e, Event::LibraryView { view } if view.offline == [RollId::from(ROLL)])
        ),
        "its roll is offline in the library's view"
    );
    let back = ok(core.handle(Input::Fact(Fact::FoldersChecked {
        folders: vec![FolderCheck {
            scan: SCAN.into(),
            folder: "/scans/portra".into(),
            gone: None,
            holds: None,
            files: None,
        }],
    })));
    assert!(
        back.effects.contains(&Effect::ReadScan {
            scan: SCAN.into(),
            folder: "/scans/portra".into(),
            unreadable: None,
        }),
        "its files aren't the core's: read again"
    );
    // Read, it is online: another look changes nothing.
    let file = scan_file(2);
    ok(core.handle(Input::Fact(Fact::ScanLoaded {
        kept_at: None,
        scan: SCAN.into(),
        files: present(&file),
        variants: vec![variant("default", &file)],
        file: Box::new(file),
        stamps: Stamps::default(),
    })));
    let again = ok(core.handle(Input::Fact(Fact::FoldersChecked {
        folders: vec![FolderCheck {
            scan: SCAN.into(),
            folder: "/scans/portra".into(),
            gone: None,
            holds: None,
            files: None,
        }],
    })));
    assert!(again.batch.events.is_empty());
    assert!(
        again.effects.iter().all(|e| matches!(
            e,
            Effect::CheckFlats { .. } | Effect::SaveAgain { .. } | Effect::FindFlats { .. }
        )),
        "nothing read again: only the looks that follow every one"
    );
}

/// A scan gone with its drive is said once, by the drive's name, until it's read again (FR-LIB-11).
#[test]
fn a_drive_not_connected_is_named_in_the_library_view_until_its_scans_are_back() {
    let mut core = unloaded();
    let gone_places = |out: &Output| {
        out.batch.events.iter().find_map(|e| match e {
            Event::LibraryView { view } => Some(view.gone.clone()),
            _ => None,
        })
    };
    let checked = |gone: Option<&str>| {
        Input::Fact(Fact::FoldersChecked {
            folders: vec![FolderCheck {
                scan: SCAN.into(),
                folder: "/scans/portra".into(),
                gone: gone.map(Into::into),
                holds: None,
                files: None,
            }],
        })
    };
    let out = ok(core.handle(checked(Some("/Volumes/ARCHIVE-02"))));
    assert_eq!(
        gone_places(&out),
        Some(vec![GonePlace {
            path: "/Volumes/ARCHIVE-02".into(),
            drive: Some("ARCHIVE-02".into()),
            rolls: vec![ROLL.into()],
        }])
    );
    // Looked for again while gone: the view changes only when where it went does.
    assert_eq!(
        gone_places(&ok(core.handle(checked(Some("/Volumes/ARCHIVE-02"))))),
        None
    );
    // Read meanwhile, as a roll page does, and found gone with it too.
    let read = ok(core.handle(Input::Fact(Fact::ScanUnavailable {
        scan: SCAN.into(),
        gone: Some("/Volumes/ARCHIVE-02".into()),
    })));
    assert_eq!(gone_places(&read), None);
    assert_eq!(
        gone_places(&ok(core.handle(checked(Some("/scans/portra"))))),
        Some(vec![])
    );
    ok(core.handle(checked(None)));
    let file = scan_file(2);
    let back = ok(core.handle(Input::Fact(Fact::ScanLoaded {
        kept_at: None,
        scan: SCAN.into(),
        files: present(&file),
        variants: vec![variant("default", &file)],
        file: Box::new(file),
        stamps: Stamps::default(),
    })));
    assert!(back.batch.events.contains(&Event::ScanStatus {
        scan: SCAN.into(),
        offline: false
    }));
}

/// One look at a time on focus, and once more after it however often (FR-LIB-11).
#[test]
fn the_folders_are_looked_for_one_look_at_a_time_and_once_more_after() {
    let mut core = unloaded();
    let looks = |out: &Output| {
        out.effects
            .iter()
            .filter(|e| matches!(e, Effect::CheckFolders { .. }))
            .count()
    };
    let checked = || {
        Input::Fact(Fact::FoldersChecked {
            folders: vec![FolderCheck {
                scan: SCAN.into(),
                folder: "/scans/portra".into(),
                gone: None,
                holds: None,
                files: None,
            }],
        })
    };
    let out = core.handle(Input::Command(Command::CheckScans));
    assert_eq!(out.response.outcome, Outcome::Ok(Reply::Done), "no wait");
    assert_eq!(looks(&out), 1);
    for _ in 0..3 {
        let out = core.handle(Input::Command(Command::CheckScans));
        assert_eq!(out.response.outcome, Outcome::Ok(Reply::Done));
        assert_eq!(looks(&out), 0, "one look at a time");
    }
    assert_eq!(looks(&ok(core.handle(checked()))), 1, "once more after it");
    assert_eq!(looks(&ok(core.handle(checked()))), 0, "and only once");
    assert_eq!(looks(&core.handle(Input::Command(Command::CheckScans))), 1);
}

/// A scan relinked or removed while its old folder was looked at isn't put offline by it.
#[test]
fn an_answer_about_a_folder_a_scan_has_left_is_dropped() {
    let mut core = opened(2);
    ok(core.handle(Input::Command(Command::CheckScans)));
    // Relinked meanwhile, as "Locate…" finds it.
    ok(core.handle(Input::Fact(Fact::ScanUnavailable {
        scan: SCAN.into(),
        gone: None,
    })));
    let file = scan_file(2);
    ok(core.handle(Input::Fact(Fact::Relink {
        scan: SCAN.into(),
        chosen: Box::new(FoundFolder {
            path: "/Volumes/B/portra".into(),
            files: present(&file),
            state: saved(Some(ExistingScan {
                variants: vec![variant("default", &file)],
                file,
                stamps: Stamps::default(),
            })),
        }),
        others: Vec::new(),
    })));
    let out = ok(core.handle(Input::Fact(Fact::FoldersChecked {
        folders: vec![
            FolderCheck {
                scan: SCAN.into(),
                folder: "/scans/portra".into(),
                gone: Some("/scans/portra".into()),
                holds: None,
                files: None,
            },
            FolderCheck {
                scan: "s-000000000eee".into(),
                folder: "/scans/removed".into(),
                gone: Some("/scans/removed".into()),
                holds: None,
                files: None,
            },
        ],
    })));
    assert!(
        !out.batch
            .events
            .iter()
            .any(|e| matches!(e, Event::ScanStatus { .. })),
        "{:?}",
        out.batch.events
    );
    // Its own folder's answer counts.
    let out = ok(core.handle(Input::Fact(Fact::FoldersChecked {
        folders: vec![FolderCheck {
            scan: SCAN.into(),
            folder: "/Volumes/B/portra".into(),
            gone: Some("/Volumes/B/portra".into()),
            holds: None,
            files: None,
        }],
    })));
    assert!(out.batch.events.contains(&Event::ScanStatus {
        scan: SCAN.into(),
        offline: true
    }));
}

/// A folder holding another scan's state isn't this scan's: nothing taken or written (FR-LIB-11).
#[test]
fn a_folder_holding_another_scans_state_is_not_read_as_this_one() {
    let mut core = unloaded();
    let mut other = scan_file(5);
    other.scan.id = "s-000000000eee".into();
    other.roll = RollMeta::new("r-000000000fff".into(), "Gold 200");
    let out = ok(core.handle(Input::Fact(Fact::ScanLoaded {
        kept_at: None,
        scan: SCAN.into(),
        files: present(&other),
        variants: vec![variant("default", &other)],
        file: Box::new(other),
        stamps: Stamps::default(),
    })));
    assert!(out.batch.events.contains(&Event::ScanStatus {
        scan: SCAN.into(),
        offline: true
    }));
    assert_eq!(writes(&out), [], "nothing written over the other scan's");
    let back = ok(core.handle(Input::Fact(Fact::FoldersChecked {
        folders: vec![FolderCheck {
            scan: SCAN.into(),
            folder: "/scans/portra".into(),
            gone: None,
            holds: None,
            files: None,
        }],
    })));
    assert!(
        back.effects.contains(&Effect::ReadScan {
            scan: SCAN.into(),
            folder: "/scans/portra".into(),
            unreadable: None,
        }),
        "none of it taken: read again"
    );
}

/// #480: a loaded scan's folder holding another scan's state is gone for this scan.
#[test]
fn a_loaded_scans_folder_holding_another_scans_state_is_gone_for_it() {
    let check = |files| {
        Input::Fact(Fact::FoldersChecked {
            folders: vec![FolderCheck {
                scan: SCAN.into(),
                folder: "/scans/portra".into(),
                gone: None,
                holds: Some("s-000000000eee".into()),
                files,
            }],
        })
    };
    let mut core = opened(2);
    let swapped = ok(core.handle(check(Some(raws(["DSC_0001.NEF"])))));
    assert!(swapped.batch.events.contains(&Event::ScanStatus {
        scan: SCAN.into(),
        offline: true
    }));
    assert_eq!(writes(&swapped), [], "its files not matched to the other's");
    let again = ok(core.handle(check(None)));
    assert!(again.batch.events.is_empty(), "not online again");
    assert_eq!(writes(&again), [], "nothing written over the other's");
    // Its own state there again: online, its files written back.
    let back = ok(core.handle(Input::Fact(Fact::FoldersChecked {
        folders: vec![FolderCheck {
            scan: SCAN.into(),
            folder: "/scans/portra".into(),
            gone: None,
            holds: Some(SCAN.into()),
            files: None,
        }],
    })));
    assert!(back.batch.events.contains(&Event::ScanStatus {
        scan: SCAN.into(),
        offline: false
    }));
    assert!(writes(&back).contains(&DocRef::Scan { scan: SCAN.into() }));
}

/// RAW files named `names`, captured at `hour`, a second apart.
fn shot(names: [&str; 2], hour: u8) -> Vec<RawFile> {
    let mut files = raws(names);
    for (i, f) in files.iter_mut().enumerate() {
        f.identity.captured = format!("2026-09-20T{hour:02}:00:{:02}", i + 1).parse().ok();
    }
    files
}

/// A core with the scan loaded from `files`: its frames know when they were captured.
fn loaded_from(files: Vec<RawFile>) -> Core {
    let mut core = unloaded();
    let file = scan_file(2);
    ok(core.handle(Input::Fact(Fact::ScanLoaded {
        kept_at: None,
        scan: SCAN.into(),
        files,
        variants: vec![variant("default", &file)],
        file: Box::new(file),
        stamps: Stamps::default(),
    })));
    core
}

/// #526: with no state, a loaded scan's folder is its folder only when its RAW files are the scan's.
#[test]
fn a_loaded_scans_folder_with_no_state_is_its_only_with_its_raw_files() {
    let check = |files| {
        Input::Fact(Fact::FoldersChecked {
            folders: vec![FolderCheck {
                scan: SCAN.into(),
                folder: "/scans/portra".into(),
                gone: None,
                holds: None,
                files: Some(files),
            }],
        })
    };
    let mine = shot(["DSC_0001.NEF", "DSC_0002.NEF"], 10);
    let mut core = loaded_from(mine.clone());
    // Folders reorganised: a roll never imported where its folder was.
    let swapped = ok(core.handle(check(shot(["IMG_0001.CR3", "IMG_0002.CR3"], 11))));
    assert!(swapped.batch.events.contains(&Event::ScanStatus {
        scan: SCAN.into(),
        offline: true
    }));
    assert_eq!(writes(&swapped), []);
    // Another drive of the same name: the same camera's names, captured at other times.
    let same_names = ok(core.handle(check(shot(["DSC_0001.NEF", "DSC_0002.NEF"], 11))));
    assert!(same_names.batch.events.is_empty(), "not online");
    assert_eq!(
        writes(&same_names),
        [],
        "nothing written there, the other files' identities not taken"
    );
    // Its own RAW files, its state gone from beside them: online, written back.
    let back = ok(core.handle(check(mine)));
    assert!(back.batch.events.contains(&Event::ScanStatus {
        scan: SCAN.into(),
        offline: false
    }));
    assert!(writes(&back).contains(&DocRef::Scan { scan: SCAN.into() }));
}

/// #526: "Locate…" asks the same of a folder with no state.
#[test]
fn a_relink_to_the_same_names_captured_at_other_times_is_refused() {
    let mut core = loaded_from(shot(["DSC_0001.NEF", "DSC_0002.NEF"], 10));
    ok(core.handle(Input::Fact(Fact::ScanUnavailable {
        scan: SCAN.into(),
        gone: None,
    })));
    let out = core.handle(Input::Fact(Fact::Relink {
        scan: SCAN.into(),
        chosen: Box::new(FoundFolder {
            path: "/other-card/portra".into(),
            files: shot(["DSC_0001.NEF", "DSC_0002.NEF"], 11),
            state: FolderState::Fresh,
        }),
        others: Vec::new(),
    }));
    assert!(
        matches!(err(&out), CommandError::NotThisScan { found, .. } if found.files == 2),
        "{:?}",
        out.response.outcome
    );
    assert!(writes(&out).is_empty());
}

/// A second scan of the roll at `path`, loaded.
fn with_second_scan(core: &mut Core, id: &str, path: &str) {
    let Input::Fact(Fact::Import(mut f)) = folder(
        path,
        ImportTarget::ExistingRoll { roll: ROLL.into() },
        2,
        None,
    ) else {
        unreachable!()
    };
    let mut file = scan_file(2);
    file.scan.id = id.into();
    f.state = FolderState::Saved {
        scan: Box::new(ExistingScan {
            variants: vec![variant("default", &file)],
            file,
            stamps: Stamps::default(),
        }),
    };
    f.settings = Some(SettingsChoice::Keep);
    ok(core.handle(Input::Fact(Fact::Import(f))));
}

#[test]
fn the_other_offline_scans_are_looked_for_where_they_would_have_moved() {
    let mut core = opened(2);
    with_second_scan(&mut core, "s-000000000ccc", "/Volumes/A/2026/gold");
    with_second_scan(&mut core, "s-000000000ddd", "/Volumes/B/elsewhere");
    for s in [SCAN, "s-000000000ccc", "s-000000000ddd"] {
        ok(core.handle(Input::Fact(Fact::ScanUnavailable {
            scan: s.into(),
            gone: None,
        })));
    }
    // "Locate…" has the folders read where they'd be, as the shell finds them: none here.
    let looked = |core: &mut Core, path: &str| -> Vec<(ScanId, std::path::PathBuf)> {
        let out = core.handle(Input::Command(Command::RelinkScan {
            scan: SCAN.into(),
            path: path.into(),
        }));
        match &out.effects[..] {
            [Effect::ReadRelink { others, .. }] => others
                .iter()
                .map(|o| (o.scan.clone(), o.folder.clone()))
                .collect(),
            other => panic!("{other:?}"),
        }
    };
    // /scans/portra → /Volumes/A2/scans/portra: what was under / is under /Volumes/A2.
    let found = looked(&mut core, "/Volumes/A2/scans/portra");
    assert_eq!(
        found,
        [
            (
                "s-000000000ccc".into(),
                "/Volumes/A2/Volumes/A/2026/gold".into()
            ),
            (
                "s-000000000ddd".into(),
                "/Volumes/A2/Volumes/B/elsewhere".into()
            )
        ]
    );
    // A drive renamed: only what was on it.
    let mut core2 = opened(2);
    with_second_scan(&mut core2, "s-000000000ccc", "/scans/gold");
    ok(core2.handle(Input::Fact(Fact::ScanUnavailable {
        scan: "s-000000000ccc".into(),
        gone: None,
    })));
    ok(core2.handle(Input::Fact(Fact::ScanUnavailable {
        scan: SCAN.into(),
        gone: None,
    })));
    let found = looked(&mut core2, "/Volumes/X/portra");
    assert_eq!(
        found,
        [("s-000000000ccc".into(), "/Volumes/X/gold".into())],
        "it moved with its parent"
    );
}

#[test]
fn a_scan_back_online_keeps_the_files_the_core_has_and_writes_them_back() {
    let mut core = opened(2);
    act(&mut core, 1, step(LabControl::D, true));
    ok(core.handle(Input::Fact(Fact::ScanUnavailable {
        scan: SCAN.into(),
        gone: None,
    })));
    let out = ok(core.handle(Input::Fact(Fact::FoldersChecked {
        folders: vec![FolderCheck {
            scan: SCAN.into(),
            folder: "/scans/portra".into(),
            gone: None,
            holds: None,
            files: None,
        }],
    })));
    assert!(out.batch.events.contains(&Event::ScanStatus {
        scan: SCAN.into(),
        offline: false
    }));
    assert!(
        writes(&out).contains(&DocRef::Variant {
            scan: SCAN.into(),
            variant: VariantId::first()
        }),
        "written back"
    );
    assert_eq!(
        frames(&mut core)[0].lab.d,
        1,
        "not the folder's older files"
    );
    assert!(
        out.effects
            .iter()
            .any(|e| matches!(e, Effect::Analyse { .. })),
        "frames it couldn't read while gone are read now"
    );
}

#[test]
fn a_relink_decides_from_what_the_folder_holds() {
    let brief_files = |e: &CommandError| match e {
        CommandError::NotThisScan { expected, found } => {
            (expected.files, found.files, found.scan.clone())
        }
        other => panic!("{other:?}"),
    };
    let relink = |core: &mut Core, path: &str, files: &[&str], existing: Option<ExistingScan>| {
        let chosen = FoundFolder {
            path: path.into(),
            files: raws(files),
            state: saved(existing),
        };
        core.handle(Input::Fact(Fact::Relink {
            scan: SCAN.into(),
            chosen: Box::new(chosen),
            others: Vec::new(),
        }))
    };
    let mut core = opened(2);
    ok(core.handle(Input::Fact(Fact::ScanUnavailable {
        scan: SCAN.into(),
        gone: None,
    })));
    // Another scan's state: refused, saying which.
    let mut other = scan_file(5);
    other.scan.id = "s-000000000eee".into();
    let out = relink(
        &mut core,
        "/x",
        &["IMG_0001.CR3"],
        Some(ExistingScan {
            variants: vec![],
            file: other,
            stamps: Stamps::default(),
        }),
    );
    assert_eq!(
        brief_files(err(&out)),
        (2, 5, Some("s-000000000eee".into()))
    );
    // Other RAW files, without state: refused too.
    let out = relink(
        &mut core,
        "/y",
        &["DSC_0001.NEF", "IMG_0002.CR3", "IMG_0003.CR3"],
        None,
    );
    assert_eq!(brief_files(err(&out)), (2, 3, None));
    // State that can't be read: refused, and nothing written there (NFR-REL-02).
    let chosen = FoundFolder {
        path: "/z".into(),
        files: raws(["DSC_0001.NEF", "DSC_0002.NEF"]),
        state: FolderState::Unreadable { problem: newer() },
    };
    let out = core.handle(Input::Fact(Fact::Relink {
        scan: SCAN.into(),
        chosen: Box::new(chosen),
        others: Vec::new(),
    }));
    assert_eq!(
        err(&out),
        &CommandError::UnreadableState { problem: newer() }
    );
    assert!(writes(&out).is_empty());
    // Its RAW files (and its flat-field): relinked, and its state written there.
    let out = ok(relink(
        &mut core,
        "/usb/portra",
        &["DSC_0001.NEF", "DSC_0002.NEF", "flat.NEF"],
        None,
    ));
    assert_eq!(
        out.response.outcome,
        Outcome::Ok(Reply::Relinked {
            scan: SCAN.into(),
            others: vec![],
            wrote_state: true
        })
    );
    assert!(writes(&out).contains(&DocRef::Scan { scan: SCAN.into() }));
    assert!(writes(&out).contains(&DocRef::Library), "its new place");
    assert_eq!(
        library(&mut core)[0].scans[0].path,
        std::path::PathBuf::from("/usb/portra")
    );
    assert!(
        out.effects
            .iter()
            .any(|e| matches!(e, Effect::Analyse { scan, .. } if scan == &ScanId::from(SCAN))),
        "analysed where it is now"
    );
}
