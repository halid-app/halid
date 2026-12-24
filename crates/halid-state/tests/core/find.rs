//! Every scan under a folder (FR-LIB-15).

use std::path::{Path, PathBuf};

use super::*;

const NEW_ROLL: &str = "r-000000000ccc";

fn scan_of(roll: &str, scan: &str, name: &str, frames: u32) -> ScanFile {
    let files: Vec<String> = (1..=frames).map(|i| format!("DSC_{i:04}.NEF")).collect();
    let mut m = meta();
    m.id = roll.into();
    m.name = name.into();
    ScanFile::new(Scan::new(scan.into(), &files), m)
}

fn found(path: &str, file: &ScanFile) -> SettingsFound {
    SettingsFound {
        path: path.into(),
        ids: Some(SavedIds {
            roll: file.roll.id.clone(),
            scan: file.scan.id.clone(),
        }),
        settings: FolderSettings::Saved {
            scan: Box::new(ScanBrief::of(file)),
            saved: Some(1_790_000_000),
        },
    }
}

fn read(path: &str, file: &ScanFile) -> FoundFolder {
    FoundFolder {
        path: path.into(),
        files: present(file),
        state: FolderState::Saved {
            scan: Box::new(ExistingScan {
                variants: vec![variant("default", file)],
                file: file.clone(),
                stamps: Stamps::default(),
            }),
        },
    }
}

/// A roll found: its ID, name, whether the library has it, and its scans' folders and verdicts.
type RollSummary<'a> = (Option<RollId>, String, bool, Vec<(&'a str, FoundVerdict)>);

fn find_view(out: &Output) -> Option<FindView> {
    event_of(out, |e| match e {
        Event::FindScans { find } => Some(find.clone()),
        _ => None,
    })
    .expect("the search's view")
}

fn stage(out: &Output) -> FindStage {
    find_view(out).expect("a search").stage
}

fn searching(core: &mut Core) -> u64 {
    let out = ok(command(
        core,
        Command::FindScans {
            path: "/Volumes/NAS".into(),
        },
    ));
    let rev = out
        .effects
        .iter()
        .find_map(|e| match e {
            Effect::FindScans { root, rev } if root == Path::new("/Volumes/NAS") => Some(*rev),
            _ => None,
        })
        .expect("the shell walks the folder");
    assert_eq!(
        stage(&out),
        FindStage::Looking {
            looked: 0,
            found: 0
        }
    );
    rev
}

fn offline(core: &mut Core) {
    ok(core.handle(Input::Fact(Fact::LookedFor {
        gone: vec![GoneScan {
            scan: SCAN.into(),
            gone: "/scans/portra".into(),
        }],
    })));
}

/// What was found is sorted against the library before anything is added (FR-LIB-15).
#[test]
fn what_the_search_finds_is_grouped_by_roll_and_said_what_add_would_do() {
    let mut core = unloaded();
    offline(&mut core);
    let rev = searching(&mut core);
    let progress = ok(core.handle(Input::Fact(Fact::FindProgress {
        rev,
        looked: 40,
        found: 3,
    })));
    assert_eq!(
        stage(&progress),
        FindStage::Looking {
            looked: 40,
            found: 3
        }
    );
    let stale = ok(core.handle(Input::Fact(Fact::FindProgress {
        rev: rev - 1,
        looked: 99,
        found: 99,
    })));
    assert!(stale.batch.events.is_empty(), "an older search's word goes");

    let library_scan = scan_file(3);
    let new_a = scan_of(NEW_ROLL, "s-000000000c01", "HP5 · Sep 2026", 2);
    let new_b = scan_of(NEW_ROLL, "s-000000000c02", "HP5 · Sep 2026", 4);
    let damaged = StateProblem::Damaged {
        file: "/Volumes/NAS/z/.halid/scan.json".into(),
    };
    let out = ok(core.handle(Input::Fact(Fact::ScansFound {
        rev,
        looked: 120,
        found: vec![
            found("/Volumes/NAS/hp5/b", &new_b),
            found("/Volumes/NAS/hp5/a", &new_a),
            found("/Volumes/NAS/copy/hp5-a", &new_a),
            found("/Volumes/NAS/portra", &library_scan),
            SettingsFound {
                path: "/Volumes/NAS/old".into(),
                ids: None,
                settings: FolderSettings::Saved {
                    scan: Box::new(ScanBrief {
                        roll: Some("Roll".into()),
                        scan: None,
                        files: 12,
                        scanned: None,
                    }),
                    saved: None,
                },
            },
            SettingsFound {
                path: "/Volumes/NAS/z".into(),
                ids: None,
                settings: FolderSettings::Unreadable {
                    problem: damaged.clone(),
                },
            },
        ],
    })));
    let FindStage::Found {
        looked,
        rolls,
        unreadable,
        adds,
        relinks,
    } = stage(&out)
    else {
        panic!("found")
    };
    assert_eq!((looked, adds, relinks), (120, 3, 1));
    let summary: Vec<RollSummary> = rolls
        .iter()
        .map(|r| {
            (
                r.roll.clone(),
                r.name.clone(),
                r.in_library,
                r.scans
                    .iter()
                    .map(|s| (s.path.to_str().unwrap(), s.verdict.clone()))
                    .collect(),
            )
        })
        .collect();
    assert_eq!(
        summary,
        [
            (
                Some(NEW_ROLL.into()),
                "HP5 · Sep 2026".into(),
                false,
                vec![
                    ("/Volumes/NAS/copy/hp5-a", FoundVerdict::Add,),
                    (
                        "/Volumes/NAS/hp5/a",
                        FoundVerdict::Copy {
                            of: "/Volumes/NAS/copy/hp5-a".into()
                        }
                    ),
                    ("/Volumes/NAS/hp5/b", FoundVerdict::Add),
                ]
            ),
            (
                None,
                "Roll".into(),
                false,
                vec![("/Volumes/NAS/old", FoundVerdict::Add)]
            ),
            (
                Some(ROLL.into()),
                "Portra 400 · Aug 2026".into(),
                true,
                vec![(
                    "/Volumes/NAS/portra",
                    FoundVerdict::Relink {
                        from: "/scans/portra".into()
                    }
                )]
            ),
        ],
        "in path order, a copy found after its first left out, the offline scan relinked"
    );
    assert_eq!(
        unreadable,
        [UnreadableFound {
            path: "/Volumes/NAS/z".into(),
            problem: damaged
        }]
    );
}

/// A library scan found where the library has it, or found again while its own folder is there.
#[test]
fn a_scan_the_library_has_online_is_left_where_it_is() {
    let mut core = unloaded();
    let rev = searching(&mut core);
    let file = scan_file(3);
    let out = ok(core.handle(Input::Fact(Fact::ScansFound {
        rev,
        looked: 3,
        found: vec![
            found("/scans/portra", &file),
            found("/Volumes/NAS/portra", &file),
        ],
    })));
    let FindStage::Found {
        rolls,
        adds,
        relinks,
        ..
    } = stage(&out)
    else {
        panic!("found")
    };
    assert_eq!((adds, relinks), (0, 0));
    let verdicts: Vec<_> = rolls[0].scans.iter().map(|s| s.verdict.clone()).collect();
    assert_eq!(
        verdicts,
        [
            FoundVerdict::ElsewhereInLibrary {
                at: "/scans/portra".into()
            },
            FoundVerdict::InLibrary,
        ]
    );
    assert_eq!(
        err(&command(&mut core, Command::AddFoundScans)),
        &CommandError::NothingFound,
        "nothing to add"
    );
}

/// Add reads what can be added or relinked, decides each again, and says what it did.
#[test]
fn add_brings_in_new_rolls_and_relinks_the_offline_scan() {
    let mut core = unloaded();
    offline(&mut core);
    assert_eq!(
        err(&command(&mut core, Command::AddFoundScans)),
        &CommandError::NothingFound,
        "no search"
    );
    let rev = searching(&mut core);
    assert_eq!(
        err(&command(&mut core, Command::AddFoundScans)),
        &CommandError::NothingFound,
        "still looking"
    );
    let library_scan = scan_file(3);
    let new_a = scan_of(NEW_ROLL, "s-000000000c01", "HP5 · Sep 2026", 2);
    let new_b = scan_of(NEW_ROLL, "s-000000000c02", "HP5 · Sep 2026", 4);
    let gone = scan_of("r-000000000ddd", "s-000000000d01", "Gone", 1);
    ok(core.handle(Input::Fact(Fact::ScansFound {
        rev,
        looked: 9,
        found: vec![
            found("/Volumes/NAS/hp5/a", &new_a),
            found("/Volumes/NAS/hp5/b", &new_b),
            found("/Volumes/NAS/portra", &library_scan),
            found("/Volumes/NAS/gone", &gone),
        ],
    })));
    let out = ok(command(&mut core, Command::AddFoundScans));
    let (read_rev, folders) = out
        .effects
        .iter()
        .find_map(|e| match e {
            Effect::ReadFound { rev, folders } => Some((*rev, folders.clone())),
            _ => None,
        })
        .expect("the shell reads them");
    assert_eq!(
        folders,
        [
            PathBuf::from("/Volumes/NAS/gone"),
            "/Volumes/NAS/hp5/a".into(),
            "/Volumes/NAS/hp5/b".into(),
            "/Volumes/NAS/portra".into(),
        ]
    );
    assert_eq!(stage(&out), FindStage::Adding { folders: 4 });

    let restored = vec![PathBuf::from("/Volumes/NAS/hp5/a/.halid/scan.json")];
    let out = ok(core.handle(Input::Fact(Fact::FoundRead {
        rev: read_rev,
        folders: vec![
            // Emptied since it was found.
            FoundFolder {
                path: "/Volumes/NAS/gone".into(),
                files: Vec::new(),
                state: FolderState::Fresh,
            },
            read("/Volumes/NAS/hp5/a", &new_a),
            read("/Volumes/NAS/hp5/b", &new_b),
            read("/Volumes/NAS/portra", &library_scan),
        ],
        restored: restored.clone(),
    })));
    assert_eq!(
        stage(&out),
        FindStage::Added {
            added: 2,
            relinked: 1,
            rolls: 1,
            left: 1
        }
    );
    assert!(out
        .batch
        .events
        .contains(&Event::Restored { files: restored }));
    assert!(out.batch.events.contains(&Event::ScanStatus {
        scan: SCAN.into(),
        offline: false
    }));
    assert!(
        !out.batch
            .events
            .iter()
            .any(|e| matches!(e, Event::ImportProgress { .. })),
        "not an import: its page doesn't follow them"
    );
    let rolls = library(&mut core);
    let hp5 = rolls
        .iter()
        .find(|r| r.meta.id == RollId::from(NEW_ROLL))
        .expect("the new roll");
    let scans: Vec<_> = hp5.scans.iter().map(|s| s.path.to_str().unwrap()).collect();
    assert_eq!(scans, ["/Volumes/NAS/hp5/a", "/Volumes/NAS/hp5/b"]);
    assert!(hp5.pick.is_some());
    let portra = rolls
        .iter()
        .find(|r| r.meta.id == RollId::from(ROLL))
        .unwrap();
    assert_eq!(portra.scans[0].path, PathBuf::from("/Volumes/NAS/portra"));

    let closed = ok(command(&mut core, Command::CloseFindScans));
    assert_eq!(find_view(&closed), None);
    assert!(
        !closed.effects.contains(&Effect::StopFindingScans),
        "nothing under way to stop"
    );
}

/// Closed while it looks, the search stops, and what it reports after goes.
#[test]
fn a_search_closed_stops_and_its_findings_go() {
    let mut core = unloaded();
    let rev = searching(&mut core);
    let out = ok(command(&mut core, Command::CloseFindScans));
    assert!(out.effects.contains(&Effect::StopFindingScans));
    assert_eq!(find_view(&out), None);
    let late = ok(core.handle(Input::Fact(Fact::ScansFound {
        rev,
        looked: 1,
        found: vec![found(
            "/Volumes/NAS/hp5",
            &scan_of(NEW_ROLL, "s-000000000c01", "HP5", 2),
        )],
    })));
    assert!(late.batch.events.is_empty());
}

/// Closed while it adds, the add still happens: the person asked for it.
#[test]
fn an_add_goes_on_when_the_search_is_closed() {
    let mut core = unloaded();
    let rev = searching(&mut core);
    let new = scan_of(NEW_ROLL, "s-000000000c01", "HP5", 2);
    ok(core.handle(Input::Fact(Fact::ScansFound {
        rev,
        looked: 1,
        found: vec![found("/Volumes/NAS/hp5", &new)],
    })));
    let out = ok(command(&mut core, Command::AddFoundScans));
    let read_rev = out
        .effects
        .iter()
        .find_map(|e| match e {
            Effect::ReadFound { rev, .. } => Some(*rev),
            _ => None,
        })
        .unwrap();
    ok(command(&mut core, Command::CloseFindScans));
    let out = ok(core.handle(Input::Fact(Fact::FoundRead {
        rev: read_rev,
        folders: vec![read("/Volumes/NAS/hp5", &new)],
        restored: Vec::new(),
    })));
    assert!(
        !out.batch
            .events
            .iter()
            .any(|e| matches!(e, Event::FindScans { .. })),
        "no search on show to tell"
    );
    assert!(library(&mut core)
        .iter()
        .any(|r| r.meta.id == RollId::from(NEW_ROLL)));
}

/// What Add would do follows the library: a scan gone offline meanwhile is to relink.
#[test]
fn what_add_would_do_follows_the_library() {
    let mut core = unloaded();
    let rev = searching(&mut core);
    ok(core.handle(Input::Fact(Fact::ScansFound {
        rev,
        looked: 1,
        found: vec![found("/Volumes/NAS/portra", &scan_file(3))],
    })));
    let out = ok(core.handle(Input::Fact(Fact::LookedFor {
        gone: vec![GoneScan {
            scan: SCAN.into(),
            gone: "/scans/portra".into(),
        }],
    })));
    let FindStage::Found { relinks, .. } = stage(&out) else {
        panic!("found")
    };
    assert_eq!(relinks, 1);
}
