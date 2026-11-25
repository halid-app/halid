//! Offline scans and "Locate…" (FR-LIB-11).

use super::*;

/// The shell says which folders are there; the core decides (FR-LIB-11).
#[test]
fn folders_looked_for_again_go_offline_come_back_or_are_read_again() {
    let mut core = unloaded();
    let gone = ok(core.handle(Input::Fact(Fact::FoldersChecked {
        folders: vec![FolderCheck {
            scan: SCAN.into(),
            folder: "/scans/portra".into(),
            there: false,
            holds: None,
            files: None,
        }],
    })));
    assert!(gone.batch.events.contains(&Event::ScanStatus {
        scan: SCAN.into(),
        offline: true
    }));
    let back = ok(core.handle(Input::Fact(Fact::FoldersChecked {
        folders: vec![FolderCheck {
            scan: SCAN.into(),
            folder: "/scans/portra".into(),
            there: true,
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
    })));
    let again = ok(core.handle(Input::Fact(Fact::FoldersChecked {
        folders: vec![FolderCheck {
            scan: SCAN.into(),
            folder: "/scans/portra".into(),
            there: true,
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

/// The window's focus has the folders looked for off the shell's thread,
/// one look at a time: on a share that doesn't answer each waits for its
/// timeout. Focus again meanwhile, and once more after it, however often:
/// a drive may have come or gone since the look started (FR-LIB-11).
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
                there: true,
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

/// A scan relinked while its old folder was being looked at isn't put
/// offline by that folder's answer, nor one removed from the library
/// (FR-LIB-11).
#[test]
fn an_answer_about_a_folder_a_scan_has_left_is_dropped() {
    let mut core = opened(2);
    ok(core.handle(Input::Command(Command::CheckScans)));
    // Relinked meanwhile, as "Locate…" finds it.
    ok(core.handle(Input::Fact(Fact::ScanUnavailable { scan: SCAN.into() })));
    let file = scan_file(2);
    ok(core.handle(Input::Fact(Fact::Relink {
        scan: SCAN.into(),
        chosen: Box::new(FoundFolder {
            path: "/Volumes/B/portra".into(),
            files: present(&file),
            state: saved(Some(ExistingScan {
                variants: vec![variant("default", &file)],
                file,
            })),
        }),
        others: Vec::new(),
    })));
    let out = ok(core.handle(Input::Fact(Fact::FoldersChecked {
        folders: vec![
            FolderCheck {
                scan: SCAN.into(),
                folder: "/scans/portra".into(),
                there: false,
                holds: None,
                files: None,
            },
            FolderCheck {
                scan: "s-000000000eee".into(),
                folder: "/scans/removed".into(),
                there: false,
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
            there: false,
            holds: None,
            files: None,
        }],
    })));
    assert!(out.batch.events.contains(&Event::ScanStatus {
        scan: SCAN.into(),
        offline: true
    }));
}

/// A folder holding another scan's state isn't this scan's folder any more
/// (folders reorganised, or another drive of the same name): nothing of it
/// is taken, and nothing written over it. The scan is offline, for
/// "Locate…" to find (FR-LIB-11).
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
            there: true,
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

/// A loaded scan's folder that holds another scan's state when it's looked
/// for (another drive of the same name, folders swapped) is gone, for this
/// scan: it goes offline, or stays so, nothing of the folder is taken and
/// nothing is written there (#480).
#[test]
fn a_loaded_scans_folder_holding_another_scans_state_is_gone_for_it() {
    let check = |files| {
        Input::Fact(Fact::FoldersChecked {
            folders: vec![FolderCheck {
                scan: SCAN.into(),
                folder: "/scans/portra".into(),
                there: true,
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
            there: true,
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
        ok(core.handle(Input::Fact(Fact::ScanUnavailable { scan: s.into() })));
    }
    // "Locate…" has the folders read where they would be, as the shell
    // finds them: none read here.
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
    })));
    ok(core2.handle(Input::Fact(Fact::ScanUnavailable { scan: SCAN.into() })));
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
    ok(core.handle(Input::Fact(Fact::ScanUnavailable { scan: SCAN.into() })));
    let out = ok(core.handle(Input::Fact(Fact::FoldersChecked {
        folders: vec![FolderCheck {
            scan: SCAN.into(),
            folder: "/scans/portra".into(),
            there: true,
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
    ok(core.handle(Input::Fact(Fact::ScanUnavailable { scan: SCAN.into() })));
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
