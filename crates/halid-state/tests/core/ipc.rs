//! How the core takes its inputs (§9.3).

use super::*;

#[test]
fn a_command_waits_for_its_folder_looked_for_and_its_scan_read() {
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
    let open = Command::OpenScan {
        scan: SCAN.into(),
        variant: VariantId::first(),
    };
    let portra = || ScanToLoad {
        scan: SCAN.into(),
        folder: "/scans/portra".into(),
    };
    let opened = |out: &Output| {
        out.batch.events.iter().any(|e| {
            matches!(e, Event::ScanOpened { snapshot } if snapshot.frames.len() == 2 && snapshot.frames_per_strip == 6)
        })
    };
    // Its folder is looked for first, then the scan it needs is read.
    let out = core.handle(Input::Command(open.clone()));
    assert_eq!(out.response.outcome, Outcome::Ok(Reply::Pending));
    assert_eq!(
        out.effects,
        [Effect::LookFor {
            folders: vec![portra()]
        }]
    );
    let out = core.handle(Input::Fact(Fact::LookedFor { gone: Vec::new() }));
    assert_eq!(out.response.outcome, Outcome::Ok(Reply::Pending));
    assert_eq!(
        out.effects,
        [Effect::ReadScan {
            scan: SCAN.into(),
            folder: "/scans/portra".into(),
            unreadable: None,
        }]
    );
    // The read's answer runs it, and its reply is the command's.
    let file = scan_file(2);
    let v = variant("default", &file);
    let out = ok(core.handle(Input::Fact(Fact::ScanLoaded {
        kept_at: None,
        scan: SCAN.into(),
        files: present(&file),
        file: Box::new(file),
        variants: vec![v],
        stamps: Stamps::default(),
    })));
    assert!(opened(&out));
    // Read, its folder is still looked for: gone, the scan is offline before the command.
    ok(command(&mut core, Command::CloseScan));
    let out = core.handle(Input::Command(open.clone()));
    assert_eq!(
        out.effects,
        [Effect::LookFor {
            folders: vec![portra()]
        }]
    );
    let out = ok(core.handle(Input::Fact(Fact::LookedFor {
        gone: vec![GoneScan {
            scan: SCAN.into(),
            gone: "/scans/portra".into(),
        }],
    })));
    assert!(out
        .batch
        .events
        .iter()
        .any(|e| matches!(e, Event::ScanStatus { offline: true, .. })));
    assert!(opened(&out));
    // Offline, it isn't: nothing to find out, and the command runs at once.
    let out = ok(core.handle(Input::Command(open)));
    assert!(!out
        .effects
        .iter()
        .any(|e| matches!(e, Effect::LookFor { .. } | Effect::ReadScan { .. })));
    assert!(opened(&out));
}

/// At start every folder is looked for and the library's thumbnails kept (FR-LIB-11).
#[test]
fn start_up_looks_for_every_scans_folder() {
    let mut core = unloaded();
    let out = ok(core.handle(Input::Fact(Fact::Started)));
    assert_eq!(
        out.effects,
        [
            Effect::KeepThumbs {
                scans: vec![SCAN.into()]
            },
            Effect::CheckFolders {
                folders: vec![FolderToCheck {
                    scan: SCAN.into(),
                    folder: "/scans/portra".into(),
                    frames: None,
                }]
            }
        ]
    );
    let out = ok(core.handle(Input::Fact(Fact::FoldersChecked {
        folders: vec![FolderCheck {
            scan: SCAN.into(),
            folder: "/scans/portra".into(),
            gone: Some("/scans/portra".into()),
            holds: None,
            files: None,
        }],
    })));
    assert!(out.batch.events.contains(&Event::ScanStatus {
        scan: SCAN.into(),
        offline: true
    }));
}

/// A command on the wire is its type and fields, camelCase.
#[test]
fn a_command_on_the_wire() {
    let read = |json: &str| serde_json::from_str::<Command>(json).unwrap();
    assert_eq!(read(r#"{"type":"checkScans"}"#), Command::CheckScans);
    assert_eq!(
        read(r#"{"type":"scanFolder","path":"/x"}"#),
        Command::ScanFolder { path: "/x".into() }
    );
    assert!(serde_json::from_str::<Command>(r#"{"type":"noSuchThing"}"#).is_err());
    assert_eq!(
        serde_json::to_string(&Command::CloseScan).unwrap(),
        r#"{"type":"closeScan"}"#
    );
}

#[test]
fn a_snapshot_has_everything() {
    let mut core = opened(2);
    let out = ok(command(&mut core, Command::Snapshot));
    let kinds: Vec<&str> = out
        .batch
        .events
        .iter()
        .map(|e| match e {
            Event::Library { .. } => "library",
            Event::Preferences { .. } => "preferences",
            Event::KeyMap { .. } => "keymap",
            Event::Recipes { .. } => "recipes",
            Event::ExportPresets { .. } => "presets",
            Event::PreviewMode { .. } => "previews",
            Event::LibraryView { .. } => "view",
            Event::ScanOpened { .. } => "scan",
            Event::Exports { .. } => "exports",
            Event::FolderReading { .. } => "folder reading",
            Event::FolderListed { .. } => "folder listed",
            Event::FindScans { .. } => "find scans",
            Event::ChangedElsewhere { .. } => "changed elsewhere",
            Event::Import { .. } => "import",
            _ => "other",
        })
        .collect();
    assert_eq!(
        kinds,
        [
            "library",
            "preferences",
            "keymap",
            "recipes",
            "presets",
            "previews",
            "scan",
            "exports",
            "folder reading",
            "folder listed",
            "find scans",
            "changed elsewhere",
            "view",
            "import"
        ]
    );
}

#[test]
fn sequence_numbers_count_inputs() {
    let mut core = opened(1);
    let a = command(&mut core, Command::GetCatalog).response.seq;
    let b = act(&mut core, 1, Action::Accept).response.seq;
    let c = command(
        &mut core,
        Command::DeleteVariant {
            scan: SCAN.into(),
            variant: VariantId::first(),
            apply: true,
        },
    )
    .response
    .seq;
    // Each command, and the look before one that acts on its scan's folder at once.
    assert_eq!((b, c), (a + 1, a + 3), "refused commands count too");
}

#[test]
fn the_catalog_declares_every_control() {
    let out = ok(command(&mut opened(1), Command::GetCatalog));
    let Outcome::Ok(Reply::Catalog { controls, .. }) = out.response.outcome else {
        panic!()
    };
    assert_eq!(
        controls.iter().map(|c| c.control).collect::<Vec<_>>(),
        Control::ALL
    );
}

/// #356: a command needing the shell's I/O replies with the core's answer to the shell's.
#[test]
fn a_command_that_needs_io_asks_the_shell_and_replies_with_its_answer() {
    let mut core = opened(1);
    let out = ok(command(
        &mut core,
        Command::ExportKeyMap {
            path: "/keys.json".into(),
        },
    ));
    assert_eq!(out.response.outcome, Outcome::Ok(Reply::Pending));
    assert_eq!(
        out.effects,
        [
            Effect::LookAfter {
                scan: SCAN.into(),
                folder: "/scans/portra".into(),
            },
            Effect::WriteKeyMap {
                path: "/keys.json".into(),
                overrides: vec![]
            }
        ]
    );
    let answered = core.handle(Input::Fact(Fact::KeyMapWritten {
        path: "/keys.json".into(),
        problem: Some(FileProblem::NotFound),
    }));
    assert_eq!(
        err(&answered),
        &CommandError::NotWritten {
            file: "/keys.json".into(),
            problem: FileProblem::NotFound
        }
    );
    // The open scan's camera: its first frame's file is read.
    let out = ok(command(&mut core, Command::ScanCamera));
    assert!(
        matches!(&out.effects[..], [Effect::ReadCamera { raw }] if raw.ends_with("DSC_0001.NEF"))
    );
    let answered = ok(core.handle(Input::Fact(Fact::CameraRead {
        camera: Some("Nikon Z 6II".into()),
    })));
    assert_eq!(
        answered.response.outcome,
        Outcome::Ok(Reply::ScanCamera {
            camera: Some("Nikon Z 6II".into())
        })
    );
    // None open: nothing to read.
    ok(command(&mut core, Command::CloseScan));
    assert_eq!(
        ok(command(&mut core, Command::ScanCamera)).response.outcome,
        Outcome::Ok(Reply::ScanCamera { camera: None })
    );
}

/// #713: a key waits for no look at its scan's folder, kept on a share; it's looked for after (FR-LIB-11).
#[test]
fn a_key_runs_at_once_and_its_scans_folder_is_looked_for_after_it() {
    let mut core = opened(2);
    let after = Effect::LookAfter {
        scan: SCAN.into(),
        folder: "/scans/portra".into(),
    };
    let looked = |folder: &str, gone: Option<&str>| {
        Input::Fact(Fact::LookedAfter {
            scan: SCAN.into(),
            folder: folder.into(),
            gone: gone.map(Into::into),
        })
    };
    let offline = |out: &Output| {
        out.batch
            .events
            .iter()
            .any(|e| matches!(e, Event::ScanStatus { offline: true, .. }))
    };
    let out = ok(act(&mut core, 1, step(LabControl::D, true)));
    assert!(!out
        .effects
        .iter()
        .any(|e| matches!(e, Effect::LookFor { .. })));
    assert_eq!(out.effects.iter().filter(|e| **e == after).count(), 1);
    // One look at a time, and one more after it for the keys meanwhile.
    let out = ok(act(&mut core, 2, step(LabControl::D, true)));
    assert!(!out.effects.contains(&after));
    assert_eq!(
        ok(core.handle(looked("/scans/portra", None))).effects,
        std::slice::from_ref(&after)
    );
    // A look at a folder the scan has left since says nothing of it.
    assert!(!offline(&ok(
        core.handle(looked("/elsewhere", Some("/elsewhere")))
    )));
    // Gone: offline, and the next edit is refused.
    ok(act(&mut core, 1, step(LabControl::D, true)));
    assert!(offline(&ok(
        core.handle(looked("/scans/portra", Some("/scans")))
    )));
    assert!(matches!(
        err(&act(&mut core, 1, step(LabControl::D, true))),
        CommandError::Offline { .. }
    ));
}
