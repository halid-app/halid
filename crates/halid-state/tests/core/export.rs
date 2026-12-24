//! Export: file names, the plan (§6.9, FR-LAB-12) and the jobs (FR-EXP-05).

use super::*;

/// The Export tab's preview (FR-EXP-04): the frame on show named; a broken template says why.
#[test]
fn a_frame_is_named_by_the_template() {
    let mut core = opened(12);
    let preview = |core: &mut Core| match ok(command(
        core,
        Command::NamePreview {
            frame: FrameId::for_index(7),
        },
    ))
    .response
    .outcome
    {
        Outcome::Ok(Reply::NamePreview { preview }) => preview,
        other => panic!("{other:?}"),
    };
    let first = preview(&mut core);
    assert_eq!(
        first.name.as_deref(),
        Some("dsc_0007.tif"),
        "{{original}} by default"
    );
    assert_eq!(
        first.destination.as_deref(),
        Some(std::path::Path::new("/scans/portra/export"))
    );
    let set = |core: &mut Core, control, value: ControlValue| {
        ok(command(
            core,
            Command::SetPreference {
                control,
                op: Op::Set { value },
            },
        ))
    };
    set(
        &mut core,
        Control::ExportTemplate,
        ControlValue::Text("{roll}_{frame:02}".into()),
    );
    set(
        &mut core,
        Control::ExportFormat,
        ControlValue::Text("jpeg".into()),
    );
    let p = preview(&mut core);
    assert_eq!(p.name.as_deref(), Some("portra_400_aug_2026_07.jpg"));
    let value = |token| {
        p.tokens
            .iter()
            .find(|t| t.token == token)
            .unwrap()
            .value
            .clone()
    };
    assert_eq!(
        (
            value(Token::Scan),
            value(Token::ShotDate),
            value(Token::Stock)
        ),
        ("1".into(), "2026_08_12".into(), "kodak_portra_400".into())
    );
    set(
        &mut core,
        Control::ExportTemplate,
        ControlValue::Text("{rol}".into()),
    );
    let broken = preview(&mut core);
    assert_eq!(broken.name, None);
    assert!(matches!(
        broken.error.unwrap().problem,
        TemplateProblem::UnknownToken {
            suggestion: Some(Token::Roll),
            ..
        }
    ));
    // The catalog carries every token, with its kind.
    let Outcome::Ok(Reply::Catalog { tokens, .. }) =
        ok(command(&mut core, Command::GetCatalog)).response.outcome
    else {
        panic!()
    };
    assert_eq!(tokens.len(), Token::ALL.len());
    assert!(tokens.iter().any(|t| t.name == "shotDate"));
}

/// The Export tab's preview waits for no test write on a share (#742): its folder is checked after, once (FR-EXP-10).
#[test]
fn the_preview_replies_before_its_folder_is_checked() {
    let mut core = opened(12);
    let folder = std::path::PathBuf::from("/scans/portra/export");
    let ask = |core: &mut Core| {
        let out = core.handle(Input::Command(Command::NamePreview {
            frame: FrameId::for_index(7),
        }));
        assert!(
            matches!(out.response.outcome, Outcome::Ok(Reply::NamePreview { .. })),
            "{:?}",
            out.response.outcome
        );
        out.effects
            .into_iter()
            .filter(|e| matches!(e, Effect::CheckWritable { .. }))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        ask(&mut core),
        [Effect::CheckWritable {
            folder: folder.clone()
        }]
    );
    assert_eq!(ask(&mut core), [], "not again while it's checked");
    let checked = |core: &mut Core, writable| {
        ok(core.handle(Input::Fact(Fact::DestinationChecked {
            folder: folder.clone(),
            writable,
            existing: Vec::new(),
        })))
        .batch
        .events
        .into_iter()
        .filter(|e| matches!(e, Event::Destination { .. }))
        .collect::<Vec<_>>()
    };
    assert_eq!(
        checked(&mut core, false),
        [Event::Destination {
            folder: folder.clone(),
            writable: false
        }]
    );
    assert_eq!(ask(&mut core), [], "once for each folder");
    // An export's own check tells the tab only what changed.
    assert_eq!(checked(&mut core, false), []);
    assert_eq!(
        checked(&mut core, true),
        [Event::Destination {
            folder: folder.clone(),
            writable: true
        }]
    );
    // Offline, its folder isn't checked.
    let mut core = opened(12);
    ok(core.handle(Input::Fact(Fact::ScanUnavailable {
        scan: SCAN.into(),
        gone: None,
    })));
    assert_eq!(ask(&mut core), []);
}

fn plan(
    core: &mut Core,
    scope: halid_state::export::ExportScope,
) -> halid_state::export::ExportPlan {
    match ok(command(
        core,
        Command::PlanExport {
            scan: SCAN.into(),
            variant: VariantId::first(),
            scope,
        },
    ))
    .response
    .outcome
    {
        Outcome::Ok(Reply::ExportPlan { plan }) => *plan,
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_plan_offers_what_the_guard_allows_and_names_the_files() {
    use halid_state::export::{ExportOffer, ExportScope};
    let mut core = analysed(6);
    convert(&mut core);
    for f in [1, 2, 4] {
        ok(act(&mut core, f, Action::Accept));
    }
    ok(act(&mut core, 3, Action::ToggleSkip));
    ok(act(&mut core, 5, step(LabControl::D, true)));
    let p = plan(&mut core, ExportScope::Roll);
    assert_eq!(
        (
            p.accepted.clone(),
            p.corrected.clone(),
            p.auto.clone(),
            p.skipped.clone()
        ),
        (vec![1, 2, 4], vec![5], vec![6], vec![3])
    );
    let offers: Vec<(ExportOffer, u32)> = p
        .offers
        .iter()
        .map(|o| (o.offer.clone(), o.count))
        .collect();
    assert_eq!(
        offers,
        [
            (ExportOffer::Accepted, 3),
            (ExportOffer::NotSkipped, 5),
            (ExportOffer::All, 6)
        ],
        "all: the skipped frame too"
    );
    assert_eq!(p.note, None);
    assert_eq!(
        p.names,
        ["dsc_0001.tif", "dsc_0002.tif", "dsc_0004.tif"],
        "the main offer's files"
    );
    // The file name field's preview: the first of them, with its tokens.
    let preview = p.preview.as_ref().unwrap();
    assert_eq!(
        (preview.name.as_deref(), preview.destination.as_deref()),
        (
            Some("dsc_0001.tif"),
            Some(std::path::Path::new("/scans/portra/export"))
        )
    );
    assert!(preview
        .tokens
        .iter()
        .any(|t| t.token == halid_state::template::Token::Frame && t.value == "1"));
    assert_eq!(
        p.destination.as_deref(),
        Some(std::path::Path::new("/scans/portra/export"))
    );
    assert_eq!(
        (p.scan_number, p.pick, p.greyscale, p.blocked.clone()),
        (1, true, false, None)
    );
    // One frame, even a skipped one.
    let one = plan(
        &mut core,
        ExportScope::Frame {
            frame: FrameId::for_index(3),
        },
    );
    assert_eq!(one.offers.len(), 1);
    assert_eq!(one.names, ["dsc_0003.tif"]);
    // The plan changes nothing.
    assert_eq!(frames(&mut core)[2].state, FrameState::Skipped);
}

#[test]
fn the_plan_says_what_stops_an_export() {
    use halid_state::export::{ExportBlock, ExportScope};
    // Not analysed yet: no base, no roll levels.
    let mut fresh = opened(3);
    assert_eq!(
        plan(&mut fresh, ExportScope::Roll).blocked,
        Some(ExportBlock::NotAnalysed)
    );

    let mut core = analysed(3);
    let set = |core: &mut Core, control, value: &str| {
        ok(command(
            core,
            Command::SetPreference {
                control,
                op: Op::Set {
                    value: ControlValue::Text(value.into()),
                },
            },
        ))
    };
    // A broken template.
    set(&mut core, Control::ExportTemplate, "{rol}");
    let p = plan(&mut core, ExportScope::Roll);
    assert!(
        matches!(p.blocked, Some(ExportBlock::Template { .. })) && p.names.is_empty(),
        "{:?}",
        p.blocked
    );
    assert!(
        p.preview.unwrap().error.is_some(),
        "the field shows what's wrong"
    );
    set(&mut core, Control::ExportTemplate, "{roll}_{frame:02}");
    assert_eq!(
        plan(&mut core, ExportScope::Roll).names,
        [
            "portra_400_aug_2026_01.tif",
            "portra_400_aug_2026_02.tif",
            "portra_400_aug_2026_03.tif"
        ]
    );
    // "A folder…" with none chosen.
    set(&mut core, Control::ExportDestination, "folder");
    let p = plan(&mut core, ExportScope::Roll);
    assert_eq!(
        (p.blocked, p.destination),
        (Some(ExportBlock::NoFolder), None)
    );
    set(&mut core, Control::ExportFolder, "/Volumes/Prints");
    // The shell checks the destination before the plan; a read-only one stops it.
    let roll = Command::PlanExport {
        scan: SCAN.into(),
        variant: VariantId::first(),
        scope: ExportScope::Roll,
    };
    let out = core.handle(Input::Command(roll.clone()));
    let out = core.handle(Input::Fact(match &out.effects[..] {
        [Effect::LookFor { .. }] => Fact::LookedFor { gone: Vec::new() },
        other => panic!("{other:?}"),
    }));
    assert!(
        matches!(&out.effects[..], [Effect::CheckDestination { folder, .. }] if folder == std::path::Path::new("/Volumes/Prints")),
        "{:?}",
        out.effects
    );
    let out = ok(answer_first(&mut core, out, false));
    let Outcome::Ok(Reply::ExportPlan { plan: read_only }) = out.response.outcome else {
        panic!("{:?}", out.response.outcome)
    };
    assert_eq!(
        read_only.blocked,
        Some(ExportBlock::NotWritable {
            folder: "/Volumes/Prints".into()
        })
    );
    assert_eq!(plan(&mut core, ExportScope::Roll).blocked, None);
    // An offline scan comes first, and its folder isn't checked.
    ok(core.handle(Input::Fact(Fact::ScanUnavailable {
        scan: SCAN.into(),
        gone: None,
    })));
    assert_eq!(
        plan(&mut core, ExportScope::Roll).blocked,
        Some(ExportBlock::Offline)
    );
    set(&mut core, Control::ExportDestination, "beside");
    let out = ok(core.handle(Input::Command(roll)));
    assert!(out.effects.is_empty(), "{:?}", out.effects);
}

#[test]
fn none_accepted_offers_the_frames_not_skipped_then_all() {
    use halid_state::export::{ExportNote, ExportOffer, ExportScope};
    let mut core = analysed(2);
    let p = plan(&mut core, ExportScope::Roll);
    assert_eq!(
        (p.offers[0].offer.clone(), p.offers[0].count, p.note),
        (ExportOffer::All, 2, Some(ExportNote::NoneAccepted)),
        "none skipped: every frame"
    );
    ok(act(&mut core, 1, Action::ToggleSkip));
    let p = plan(&mut core, ExportScope::Roll);
    let offers: Vec<(ExportOffer, u32)> = p
        .offers
        .iter()
        .map(|o| (o.offer.clone(), o.count))
        .collect();
    assert_eq!(
        offers,
        [(ExportOffer::NotSkipped, 1), (ExportOffer::All, 2)],
        "the skipped frame only with all (FR-LAB-08)"
    );
    assert_eq!(p.names, ["dsc_0002.tif"]);
    ok(act(&mut core, 2, Action::ToggleSkip));
    let p = plan(&mut core, ExportScope::Roll);
    // Every frame skipped: "all" still exports them (#137).
    assert_eq!(
        (p.offers[0].offer.clone(), p.offers[0].count, p.note),
        (ExportOffer::All, 2, Some(ExportNote::NoneAccepted))
    );
    assert_eq!(p.names, ["dsc_0001.tif", "dsc_0002.tif"]);
    assert_eq!(p.preview.unwrap().name.as_deref(), Some("dsc_0001.tif"));
}

/// The library's `Ctrl+E` plans a roll's pick that isn't open: its scan is read first.
#[test]
fn an_unloaded_scan_is_read_before_its_plan() {
    use halid_state::export::ExportScope;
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
            ..Default::default()
        },
        Box::new(CountingIds::default()),
    );
    let cmd = Command::PlanExport {
        scan: SCAN.into(),
        variant: VariantId::first(),
        scope: ExportScope::Roll,
    };
    let out = core.handle(Input::Command(cmd.clone()));
    assert_eq!(out.response.outcome, Outcome::Ok(Reply::Pending));
    assert_eq!(
        out.effects,
        [Effect::LookFor {
            folders: vec![ScanToLoad {
                scan: SCAN.into(),
                folder: "/scans/portra".into(),
            }]
        }]
    );
    let out = core.handle(Input::Fact(Fact::LookedFor { gone: Vec::new() }));
    assert_eq!(
        out.effects,
        [Effect::ReadScan {
            scan: SCAN.into(),
            folder: "/scans/portra".into(),
            unreadable: None,
        }],
        "the destination is checked once the names are known"
    );
    // Its folder gone: offline, not "not loaded".
    let out = core.handle(Input::Fact(Fact::ScanUnavailable {
        scan: SCAN.into(),
        gone: None,
    }));
    assert!(matches!(err(&out), CommandError::Offline { .. }));
    ok(core.handle(Input::Fact(Fact::FoldersChecked {
        folders: vec![FolderCheck {
            scan: SCAN.into(),
            folder: "/scans/portra".into(),
            gone: None,
            holds: None,
            files: None,
        }],
    })));
    let file = scan_file(4);
    let v = variant("default", &file);
    ok(core.handle(Input::Fact(Fact::ScanLoaded {
        kept_at: None,
        scan: SCAN.into(),
        files: present(&file),
        file: Box::new(file),
        variants: vec![v],
        stamps: Stamps::default(),
    })));
    let p = plan(&mut core, ExportScope::Roll);
    assert_eq!(p.auto, [1, 2, 3, 4]);
}

/// What happens to files already in the folder shows before Export is pressed (FR-EXP-04).
#[test]
fn the_plan_counts_each_offers_files_already_there() {
    use halid_state::export::{ExportOffer, ExportScope};
    let mut core = analysed(4);
    convert(&mut core);
    ok(act(&mut core, 1, Action::Accept));
    ok(act(&mut core, 4, Action::ToggleSkip));
    let mut out = core.handle(Input::Command(Command::PlanExport {
        scan: SCAN.into(),
        variant: VariantId::first(),
        scope: ExportScope::Roll,
    }));
    let mut asked = Vec::new();
    while out.response.outcome == Outcome::Ok(Reply::Pending) {
        let answer = match &out.effects[..] {
            [Effect::LookFor { .. }] => Fact::LookedFor { gone: Vec::new() },
            [Effect::CheckDestination { folder, names }] => {
                asked = names.clone();
                Fact::DestinationChecked {
                    folder: folder.clone(),
                    writable: true,
                    existing: vec!["dsc_0001.tif".into(), "dsc_0004.tif".into()],
                }
            }
            other => panic!("{other:?}"),
        };
        out = core.handle(Input::Fact(answer));
    }
    assert_eq!(
        asked,
        [
            "dsc_0001.tif",
            "dsc_0002.tif",
            "dsc_0003.tif",
            "dsc_0004.tif"
        ],
        "every offer's names"
    );
    let Outcome::Ok(Reply::ExportPlan { plan }) = ok(out).response.outcome else {
        panic!()
    };
    let existing: Vec<(ExportOffer, u32, u32)> = plan
        .offers
        .iter()
        .map(|o| (o.offer.clone(), o.count, o.existing))
        .collect();
    assert_eq!(
        existing,
        [
            (ExportOffer::Accepted, 1, 1),
            (ExportOffer::NotSkipped, 3, 1),
            (ExportOffer::All, 4, 2)
        ]
    );
}

fn export_effects(out: &Output) -> Vec<halid_state::jobs::ExportJob> {
    out.effects
        .iter()
        .filter_map(|e| {
            if let Effect::Export { job } = e {
                Some((**job).clone())
            } else {
                None
            }
        })
        .collect()
}

fn jobs_event(out: &Output) -> Vec<halid_state::jobs::JobView> {
    out.batch
        .events
        .iter()
        .rev()
        .find_map(|e| {
            if let Event::Exports { jobs } = e {
                Some(jobs.clone())
            } else {
                None
            }
        })
        .expect("an exports event")
}

#[test]
fn an_export_is_a_snapshot_that_waits_its_turn() {
    use halid_state::export::ExportOffer;
    use halid_state::jobs::{ExportFailure, FrameOutcome, JobState};
    let mut core = analysed(4);
    convert(&mut core);
    for f in [1, 2] {
        ok(act(&mut core, f, Action::Accept));
    }
    ok(act(&mut core, 3, step(LabControl::D, true)));
    let export = |core: &mut Core, offer| {
        ok(command(
            core,
            Command::Export {
                scan: SCAN.into(),
                variant: VariantId::first(),
                offer,
            },
        ))
    };
    let out = export(&mut core, ExportOffer::Accepted);
    let Outcome::Ok(Reply::ExportStarted { job: a }) = out.response.outcome else {
        panic!()
    };
    let started = export_effects(&out);
    assert_eq!(started.len(), 1, "it runs at once");
    let job = &started[0];
    assert_eq!(job.job, a);
    assert_eq!(
        job.frames
            .iter()
            .map(|f| (f.render.index, f.name.as_str()))
            .collect::<Vec<_>>(),
        [(1, "dsc_0001.tif"), (2, "dsc_0002.tif")]
    );
    assert_eq!(
        job.destination,
        std::path::PathBuf::from("/scans/portra/export")
    );
    assert_eq!(jobs_event(&out)[0].state, JobState::Running);

    // A second waits; a change made meanwhile doesn't alter it.
    let out = export(&mut core, ExportOffer::All);
    let Outcome::Ok(Reply::ExportStarted { job: b }) = out.response.outcome else {
        panic!()
    };
    assert!(export_effects(&out).is_empty(), "it waits");
    assert_eq!(jobs_event(&out)[1].state, JobState::Waiting { place: 1 });
    ok(act(&mut core, 3, step(LabControl::D, true)));

    // The shell reports the first job's frames; finishing it starts the second.
    let fact = |core: &mut Core, f: Fact| ok(core.handle(Input::Fact(f)));
    let disk_full = ExportFailure::NotWritten {
        problem: FileProblem::DiskFull,
    };
    let out = fact(
        &mut core,
        Fact::ExportFrameStarted {
            job: a,
            frame: FrameId::for_index(1),
        },
    );
    assert_eq!(jobs_event(&out)[0].writing.len(), 1);
    let written = |n: u32| FrameOutcome::Written {
        path: format!("/scans/portra/export/dsc_{n:04}.tif").into(),
        renamed: false,
    };
    fact(
        &mut core,
        Fact::ExportFrameEnded {
            job: a,
            frame: FrameId::for_index(1),
            outcome: written(1),
        },
    );
    let out = fact(
        &mut core,
        Fact::ExportFrameEnded {
            job: a,
            frame: FrameId::for_index(2),
            outcome: FrameOutcome::Failed {
                reason: disk_full.clone(),
            },
        },
    );
    let next = export_effects(&out);
    assert_eq!(next.iter().map(|j| j.job).collect::<Vec<_>>(), [b]);
    let f3 = next[0].frames.iter().find(|f| f.render.index == 3).unwrap();
    assert_eq!(
        f3.render.edit.lab.d, 1,
        "taken when Export was pressed, before the second step"
    );
    let jobs = jobs_event(&out);
    assert_eq!(
        (jobs[0].state, jobs[0].written, jobs[0].failed.len()),
        (JobState::Running, 0, 0),
        "the second, now running, comes first"
    );
    assert_eq!(
        (jobs[1].state, jobs[1].written, &jobs[1].failed[0].reason),
        (JobState::Done, 1, &disk_full)
    );
}

#[test]
fn cancelling_an_export_stops_it_and_clearing_forgets_it() {
    use halid_state::export::ExportOffer;
    use halid_state::jobs::JobState;
    let mut core = analysed(3);
    let out = ok(command(
        &mut core,
        Command::Export {
            scan: SCAN.into(),
            variant: VariantId::first(),
            offer: ExportOffer::All,
        },
    ));
    let Outcome::Ok(Reply::ExportStarted { job }) = out.response.outcome else {
        panic!()
    };
    ok(core.handle(Input::Fact(Fact::ExportFrameStarted {
        job,
        frame: FrameId::for_index(1),
    })));
    let out = ok(command(&mut core, Command::CancelJob { job }));
    assert!(out.effects.contains(&Effect::CancelExport { job }));
    assert_eq!(
        jobs_event(&out)[0].state,
        JobState::Running,
        "until the frame being written ends"
    );
    let out = (1..=3)
        .map(|i| {
            ok(core.handle(Input::Fact(Fact::ExportFrameEnded {
                job,
                frame: FrameId::for_index(i),
                outcome: halid_state::jobs::FrameOutcome::Cancelled,
            })))
        })
        .last()
        .unwrap();
    assert_eq!(
        jobs_event(&out)[0].state,
        JobState::Cancelled,
        "once the shell has said how each frame ended, those it never started too"
    );
    let out = ok(command(&mut core, Command::ClearJobs));
    assert!(jobs_event(&out).is_empty());
    assert!(matches!(
        err(&command(&mut core, Command::CancelJob { job })),
        CommandError::NotFound {
            what: Thing::Job,
            ..
        }
    ));
}

#[test]
fn an_export_that_cant_start_is_refused() {
    use halid_state::export::{ExportBlock, ExportOffer};
    let mut core = analysed(2);
    // Nothing accepted: there's no "accepted" offer.
    assert_eq!(
        err(&command(
            &mut core,
            Command::Export {
                scan: SCAN.into(),
                variant: VariantId::first(),
                offer: ExportOffer::Accepted
            }
        )),
        &CommandError::NothingToExport
    );
    ok(command(
        &mut core,
        Command::SetPreference {
            control: Control::ExportTemplate,
            op: Op::Set {
                value: ControlValue::Text("{rol}".into()),
            },
        },
    ));
    let out = command(
        &mut core,
        Command::Export {
            scan: SCAN.into(),
            variant: VariantId::first(),
            offer: ExportOffer::All,
        },
    );
    assert!(matches!(
        err(&out),
        CommandError::ExportBlocked {
            block: ExportBlock::Template { .. }
        }
    ));
    assert!(out.effects.is_empty() && out.batch.events.is_empty());
}
