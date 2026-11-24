//! How the core takes its inputs (§9.3): the two kinds of request, what a
//! command needs loaded first, sequence numbers, the snapshot and the
//! catalog.

use super::*;

#[test]
fn commands_say_which_scans_they_need_loaded() {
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
    assert_eq!(
        core.needs(&open),
        Needs {
            look_for: vec![portra()],
            scans: vec![portra()],
            writable: None
        }
    );
    assert_eq!(
        err(&command(&mut core, open.clone())),
        &CommandError::NotLoaded { scan: SCAN.into() }
    );
    let file = scan_file(2);
    let v = variant("default", &file);
    ok(core.handle(Input::Fact(Fact::ScanLoaded {
        scan: SCAN.into(),
        files: present(&file),
        file: Box::new(file),
        variants: vec![v],
    })));
    assert_eq!(
        core.needs(&open),
        Needs {
            look_for: vec![portra()],
            ..Needs::default()
        },
        "read: its folder is still looked for"
    );
    // Offline, it isn't: nothing to find out.
    ok(core.handle(Input::Fact(Fact::ScanUnavailable { scan: SCAN.into() })));
    assert!(core.needs(&open).look_for.is_empty());
    let out = ok(command(&mut core, open));
    assert!(
        matches!(&out.batch.events[0], Event::ScanOpened { snapshot } if snapshot.frames.len() == 2 && snapshot.frames_per_strip == 6)
    );
}

/// One union on the wire; the compiler routes them: the shell's commands
/// never reach the core (§9.3).
#[test]
fn a_request_is_the_cores_command_or_the_shells() {
    let read = |json: &str| serde_json::from_str::<Request>(json).unwrap();
    assert_eq!(
        read(r#"{"type":"checkScans"}"#),
        Request::Shell(ShellCommand::CheckScans)
    );
    assert_eq!(
        read(r#"{"type":"snapshot"}"#),
        Request::Core(Command::Snapshot)
    );
    assert_eq!(
        read(r#"{"type":"scanFolder","path":"/x"}"#),
        Request::Shell(ShellCommand::ScanFolder { path: "/x".into() })
    );
    assert!(serde_json::from_str::<Request>(r#"{"type":"noSuchThing"}"#).is_err());
    assert_eq!(
        serde_json::to_string(&Request::from(Command::CloseScan)).unwrap(),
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
    assert_eq!((b, c), (a + 1, a + 2), "refused commands count too");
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

/// #356: a command that needs the shell's I/O asks for it as an effect,
/// and its reply is the core's to the shell's answer.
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
        [Effect::WriteKeyMap {
            path: "/keys.json".into(),
            overrides: vec![]
        }]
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
