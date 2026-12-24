//! Analysis and rendering: renders, the roll's analysis, detection and where previews render.

use super::*;
use halid_core::model::{ScanSummary, StockAxis, VariantSummary};
use halid_core::neutral::NeutralAxis;

#[test]
fn a_detection_is_written_into_the_frame_and_is_not_a_change_to_undo() {
    let (mut core, rev) = opening(2);
    let out = detected(&mut core, rev, 1, corners(20.0, CornerOrigin::Unsure));
    assert_eq!(
        frames(&mut core)[0].geometry.corners,
        Some(corners(20.0, CornerOrigin::Unsure))
    );
    assert_eq!(
        changed_frames(&out).len(),
        1,
        "the open frame's overlays move"
    );
    assert_eq!(renders(&out).len(), 1, "and it renders again");
    assert!(writes(&out).contains(&DocRef::Variant {
        scan: SCAN.into(),
        variant: VariantId::first()
    }));
    assert_eq!(
        command(
            &mut core,
            Command::Undo {
                frame: FrameId::for_index(1),
                only: None,
            }
        )
        .response
        .outcome,
        Outcome::Ok(Reply::Nothing)
    );
    let out = detected(&mut core, rev, 1, corners(20.0, CornerOrigin::Unsure));
    assert!(
        out.effects.is_empty() && out.batch.events.is_empty(),
        "the same again changes nothing"
    );
}

#[test]
fn an_undo_never_brings_back_an_older_detection() {
    let (mut core, rev) = opening(2);
    detected(&mut core, rev, 1, corners(20.0, CornerOrigin::Unsure));
    ok(act(&mut core, 1, step(LabControl::D, true)));
    // A later analysis places it in its roll's setup.
    detected(&mut core, rev, 1, corners(30.0, CornerOrigin::Detected));
    ok(command(
        &mut core,
        Command::Undo {
            frame: FrameId::for_index(1),
            only: None,
        },
    ));
    let f = &frames(&mut core)[0];
    assert_eq!(
        (f.lab.d, f.geometry.corners),
        (0, Some(corners(30.0, CornerOrigin::Detected)))
    );
}

#[test]
fn a_late_detection_leaves_an_accepted_frame_alone_until_it_changes_again() {
    let (mut core, rev) = opening(2);
    convert(&mut core);
    ok(act(&mut core, 1, Action::Accept));
    // Detection after frame 1 was accepted: its crop stays (§5.3); frame 2 takes the detection.
    let out = detected(&mut core, rev, 1, corners(20.0, CornerOrigin::Detected));
    assert!(
        out.effects.is_empty() && out.batch.events.is_empty(),
        "nothing moves"
    );
    detected(&mut core, rev, 2, corners(20.0, CornerOrigin::Detected));
    let f = frames(&mut core);
    assert_eq!(
        (f[0].state, f[0].geometry.corners),
        (FrameState::Accepted, None)
    );
    assert_eq!(
        f[1].geometry.corners,
        Some(corners(20.0, CornerOrigin::Detected))
    );
    // Changed again, it opens and takes the detection with the change.
    ok(act(&mut core, 1, step(LabControl::D, true)));
    let f = &frames(&mut core)[0];
    assert_eq!(
        (f.state, f.geometry.corners),
        (
            FrameState::Corrected,
            Some(corners(20.0, CornerOrigin::Detected))
        )
    );
}

#[test]
fn placed_corners_stay_until_the_frame_is_detected_again() {
    let placed = Geometry::placed_rect(40.0, 40.0, 480.0, 280.0);
    let (mut core, rev) = opening_with(2, |v| {
        v.frame_mut(&FrameId::for_index(1))
            .unwrap()
            .geometry
            .corners = Some(placed)
    });
    detected(&mut core, rev, 1, corners(20.0, CornerOrigin::Detected));
    assert_eq!(frames(&mut core)[0].geometry.corners, Some(placed));
    // "Detect frame again": back on detection, changing base and levels; one change, undone.
    let out = ok(command(
        &mut core,
        Command::DetectAgain {
            frames: vec![FrameId::for_index(1), FrameId::for_index(2)],
        },
    ));
    assert_eq!(
        out.response.outcome,
        Outcome::Ok(Reply::Changed { frames: 1 }),
        "frame 2 had no placed corners"
    );
    assert_eq!(
        frames(&mut core)[0].geometry.corners,
        Some(corners(20.0, CornerOrigin::Detected))
    );
    assert!(out
        .effects
        .iter()
        .any(|e| matches!(e, Effect::Analyse { .. })));
    ok(command(
        &mut core,
        Command::Undo {
            frame: FrameId::for_index(1),
            only: None,
        },
    ));
    assert_eq!(frames(&mut core)[0].geometry.corners, Some(placed));
}

#[test]
fn the_preview_mode_follows_the_gpu_reports_and_the_preference() {
    let mut core = opened(1);
    let modes = |out: &Output| -> Vec<PreviewMode> {
        out.batch
            .events
            .iter()
            .filter_map(|e| {
                if let Event::PreviewMode { mode } = e {
                    Some(mode.clone())
                } else {
                    None
                }
            })
            .collect()
    };
    // Untested: the CPU, without the badge.
    let snap = ok(command(&mut core, Command::Snapshot));
    assert_eq!(
        modes(&snap),
        [PreviewMode {
            gpu: false,
            fallback: false,
            status: GpuStatus::Untested
        }]
    );
    // The fixtures, read back exactly as the CPU renders them: passed.
    let Outcome::Ok(Reply::GpuFixtures { c41, bw }) =
        command(&mut core, Command::GpuFixtures).response.outcome
    else {
        panic!()
    };
    assert_eq!(
        (&c41.density[..4], &bw.look[..4]),
        (&b"FCDN"[..], &b"FCLK"[..])
    );
    let read_back = |film| {
        let cpu = halid_core::gpu::Fixture::new(film).render();
        cpu.data
            .iter()
            .flat_map(|p| {
                [p[0], p[1], p[2]]
                    .map(|v| (v * 255.0).round() as u8)
                    .into_iter()
                    .chain([255])
            })
            .collect::<Vec<u8>>()
    };
    let report = GpuReport::SelfTest {
        renderer: "test".into(),
        ms: 3.0,
        c41: read_back(FilmType::C41),
        bw: read_back(FilmType::Bw),
    };
    let out = ok(command(&mut core, Command::ReportGpu { report }));
    assert!(modes(&out)[0].gpu);
    // Forced to the CPU, then back to Auto.
    let cpu = ok(command(
        &mut core,
        Command::SetPreference {
            control: Control::PreviewRendering,
            op: Op::Set {
                value: ControlValue::Text("cpu".into()),
            },
        },
    ));
    assert_eq!(
        modes(&cpu)
            .iter()
            .map(|m| (m.gpu, m.fallback))
            .collect::<Vec<_>>(),
        [(false, false)]
    );
    ok(command(
        &mut core,
        Command::SetPreference {
            control: Control::PreviewRendering,
            op: Op::Reset,
        },
    ));
    // A lost context: the CPU, with the badge.
    let lost = ok(command(
        &mut core,
        Command::ReportGpu {
            report: GpuReport::Lost,
        },
    ));
    assert_eq!(
        modes(&lost)
            .iter()
            .map(|m| (m.gpu, m.fallback))
            .collect::<Vec<_>>(),
        [(false, true)]
    );
}

#[test]
fn renders_of_the_open_scan_reach_the_ui_and_stale_ones_are_dropped() {
    let mut core = opened(2);
    let out = ok(act(&mut core, 1, step(LabControl::D, true)));
    let rev = changed_frames(&out)[0].rev;
    let rendered = |rev| {
        Input::Fact(Fact::Rendered {
            scan: SCAN.into(),
            variant: VariantId::first(),
            frame: FrameId::for_index(1),
            rev,
            stats: stats(0.5),
            capture: [6000, 4000],
        })
    };
    let out = ok(core.handle(rendered(rev)));
    // The first render tells the capture's size (6000 × 4000, 35mm: 3:2): the frame comes again.
    let [Event::FramesChanged { frames }, last] = out.batch.events.as_slice() else {
        panic!("{:?}", out.batch.events)
    };
    assert_eq!(
        frames[0].layout.as_ref().map(|l| l.output_size),
        Some([6000.0, 4000.0])
    );
    assert_eq!(
        last,
        &Event::FrameRendered {
            frame: FrameId::for_index(1),
            rev,
            stats: stats(0.5),
            verdict: balanced(),
        }
    );
    let out = ok(core.handle(rendered(rev)));
    assert_eq!(
        out.batch.events,
        [Event::FrameRendered {
            frame: FrameId::for_index(1),
            rev,
            stats: stats(0.5),
            verdict: balanced(),
        }],
        "the size is known now"
    );
    // A render of an older revision arrives late: dropped.
    let out = ok(core.handle(rendered(rev - 1)));
    assert!(out.batch.events.is_empty());
    // The latest stats come with the frame from then on.
    let out = ok(command(&mut core, Command::Snapshot));
    let snapshot = event_of(&out, |e| {
        if let Event::ScanOpened { snapshot } = e {
            Some(snapshot.clone())
        } else {
            None
        }
    })
    .unwrap();
    assert_eq!(snapshot.frames[0].stats, Some(stats(0.5)));
    assert_eq!(snapshot.frames[0].verdict, Some(balanced()));
}

#[test]
fn a_verdict_names_its_steps_in_the_users_convention() {
    let mut core = converted(1);
    let out = ok(act(&mut core, 1, Action::Accept));
    let rev = changed_frames(&out)[0].rev;
    ok(core.handle(Input::Fact(Fact::Rendered {
        scan: SCAN.into(),
        variant: VariantId::first(),
        frame: FrameId::for_index(1),
        rev,
        stats: stats(-1.0),
        capture: [6000, 4000],
    })));
    let lighter = |direction| verdict::Remedy {
        control: LabControl::D,
        direction,
        effect: verdict::StepEffect::Lighter,
    };
    let out = ok(command(&mut core, Command::Snapshot));
    let snapshot = event_of(&out, |e| {
        if let Event::ScanOpened { snapshot } = e {
            Some(snapshot.clone())
        } else {
            None
        }
    })
    .unwrap();
    let verdict = snapshot.frames[0].verdict.clone().unwrap();
    assert_eq!(verdict.tone, verdict::Tone::Dark);
    assert_eq!(verdict.remedies, [lighter(Direction::Decrease)]);
    // `+D` lightens now: the frame comes again, its remedy turned round (FR-LAB-05).
    let mut p = Preferences::default();
    p.steps.invert_density = true;
    let out = ok(command(
        &mut core,
        Command::SetPreferences { preferences: p },
    ));
    let verdict = changed_frames(&out)[0].verdict.clone().unwrap();
    assert_eq!(verdict.remedies, [lighter(Direction::Increase)]);
}

#[test]
fn a_render_carries_each_frames_settings_and_look() {
    let mut core = opened(3);
    let out = ok(act(&mut core, 2, step(LabControl::D, true)));
    let Some(Effect::Render {
        source,
        look,
        frames,
        ..
    }) = out
        .effects
        .iter()
        .find(|e| matches!(e, Effect::Render { .. }))
    else {
        panic!()
    };
    assert_eq!(source.folder, std::path::PathBuf::from("/scans/portra"));
    assert_eq!(look.film_type, FilmType::C41);
    assert_eq!(frames.len(), 1);
    assert_eq!((frames[0].index, frames[0].edit.lab.d), (2, 1));
    // The look follows the settings, and names the frame's thumbnail in the library.
    let before = frames[0].look.clone();
    let out = ok(act(&mut core, 2, step(LabControl::D, false)));
    let after = &renders(&out)[0].look;
    assert_ne!(&before, after);
    let roll = library(&mut core).remove(0);
    let summary = roll.scans[0].summary.clone().unwrap();
    assert_eq!(&summary.variants[0].looks[1], after);
}

#[test]
fn an_analysis_sets_the_base_and_levels_and_renders_every_frame_again() {
    let (mut core, rev) = opening(3);
    let levels = halid_core::Levels {
        lo: [0.1; 3],
        hi: [1.2; 3],
    };
    let analysed = |base| {
        Input::Fact(Fact::Analysed {
            scan: SCAN.into(),
            variant: VariantId::first(),
            rev,
            base,
            exposure: Default::default(),
            roll: Some(levels),
            neutral_axis: None,
            stock_axis: None,
            blanks: Vec::new(),
        })
    };
    let out = ok(core.handle(analysed(Some([0.8, 0.5, 0.3]))));
    assert_eq!(renders(&out).len(), 3, "a new look for every frame");
    assert_eq!(
        changed_frames(&out).len(),
        3,
        "the open variant's frames, with new revisions"
    );
    assert!(out.batch.events.iter().any(|e| matches!(e, Event::VariantChanged { variant } if variant.base.rgb == Some([0.8, 0.5, 0.3]) && variant.levels.roll == Some(levels))));
    assert!(writes(&out).contains(&DocRef::Variant {
        scan: SCAN.into(),
        variant: VariantId::first()
    }));
    // The same analysis again changes nothing.
    let out = ok(core.handle(analysed(Some([0.8, 0.5, 0.3]))));
    assert!(out.effects.is_empty() && out.batch.events.is_empty());
}

/// FR-CONV-02, -03: each frame's scan exposure is kept with the base, a manual one too.
#[test]
fn an_analysis_keeps_each_frames_scan_exposure_and_renders_with_it() {
    let (mut core, rev) = opening(3);
    let exposure: std::collections::BTreeMap<FrameId, f32> = [(FrameId::for_index(2), -1.0)].into();
    let analysed = |rev, base, exposure: &std::collections::BTreeMap<FrameId, f32>| {
        Input::Fact(Fact::Analysed {
            scan: SCAN.into(),
            variant: VariantId::first(),
            rev,
            base,
            exposure: exposure.clone(),
            roll: Some(halid_core::Levels {
                lo: [0.1; 3],
                hi: [1.2; 3],
            }),
            neutral_axis: None,
            stock_axis: None,
            blanks: Vec::new(),
        })
    };
    let out = ok(core.handle(analysed(rev, Some([0.8, 0.5, 0.3]), &exposure)));
    assert_eq!(renders(&out).len(), 3);
    assert!(out
        .effects
        .iter()
        .any(|e| matches!(e, Effect::Render { look, .. } if look.base.exposure == exposure)));
    assert_eq!(variant_view(&mut core).base.exposure, exposure);
    // The eyedropper on the second frame: a manual base, at its exposure.
    let out = ok(core.handle(Input::Fact(Fact::BaseSampled {
        scan: SCAN.into(),
        variant: VariantId::first(),
        frame: FrameId::for_index(2),
        on: Surface::Rebate,
        base: Some([0.4, 0.25, 0.15]),
        apply: true,
    })));
    let rev = out
        .effects
        .iter()
        .find_map(|e| match e {
            Effect::Analyse { rev, .. } => Some(*rev),
            _ => None,
        })
        .expect("a manual base asks for new levels");
    let base = variant_view(&mut core).base;
    assert_eq!((base.mode, base.frame), (BaseMode::Manual, Some(2)));
    assert_eq!(base.exposure, exposure, "kept");
    assert_eq!(base.of(&FrameId::for_index(1)), Some([0.8, 0.5, 0.3]));
    // The scan's exposures read again, the same: nothing changes.
    let out = ok(core.handle(analysed(rev, None, &exposure)));
    assert!(renders(&out).is_empty());
    // Read again as one exposure: every frame renders against one base.
    let out = ok(core.handle(analysed(rev, None, &Default::default())));
    assert_eq!(renders(&out).len(), 3);
    assert!(variant_view(&mut core).base.exposure.is_empty());
}

#[test]
fn skipping_asks_for_new_roll_levels_and_keeps_every_frames_steps() {
    let mut core = opened(3);
    ok(act(&mut core, 1, step(LabControl::D, true)));
    let out = ok(act(&mut core, 2, Action::ToggleSkip));
    let Some(Effect::Analyse {
        frames: analysed, ..
    }) = out
        .effects
        .iter()
        .find(|e| matches!(e, Effect::Analyse { .. }))
    else {
        panic!("FR-LVL-06")
    };
    assert_eq!(
        analysed.iter().map(|f| f.skipped).collect::<Vec<_>>(),
        [false, true, false]
    );
    let roll = Some(halid_core::Levels {
        lo: [0.2; 3],
        hi: [1.1; 3],
    });
    ok(core.handle(Input::Fact(Fact::Analysed {
        scan: SCAN.into(),
        variant: VariantId::first(),
        rev: analysis(&out),
        base: None,
        exposure: Default::default(),
        roll,
        neutral_axis: None,
        stock_axis: None,
        blanks: Vec::new(),
    })));
    let edits = frames(&mut core);
    assert_eq!(
        edits.iter().map(|e| e.lab.d).collect::<Vec<_>>(),
        [1, 0, 0],
        "the steps stay (FR-LVL-06)"
    );
}

#[test]
fn a_skip_or_an_accept_renders_nothing_until_the_analysis_moves_the_roll() {
    let mut core = analysed(3);
    convert(&mut core);
    let looks = |core: &mut Core| {
        library(core).remove(0).scans[0]
            .summary
            .clone()
            .unwrap()
            .variants[0]
            .looks
            .clone()
    };
    let before = looks(&mut core);
    let out = ok(act(&mut core, 2, Action::ToggleSkip));
    assert_eq!(changed_frames(&out)[0].edit.state, FrameState::Skipped);
    assert!(renders(&out).is_empty(), "skipped, its picture is the same");
    let rev = analysis(&out);
    assert!(renders(&ok(act(&mut core, 1, Action::Accept))).is_empty());
    assert_eq!(looks(&mut core), before, "the thumbnails keep their names");
    // Without frame 2 the roll's base and levels come out where they were: no frame renders.
    let same = Input::Fact(Fact::Analysed {
        scan: SCAN.into(),
        variant: VariantId::first(),
        rev,
        base: Some([0.8, 0.5, 0.3]),
        exposure: Default::default(),
        roll: Some(Levels {
            lo: [0.0; 3],
            hi: [1.2; 3],
        }),
        neutral_axis: None,
        stock_axis: None,
        blanks: Vec::new(),
    });
    assert!(renders(&ok(core.handle(same))).is_empty());
}

#[test]
fn a_frame_that_cant_be_read_or_rendered_says_why() {
    let mut core = opened(2);
    let f = FrameId::for_index;
    let problem = |out: &Output| changed_frames(out).first().map(|v| v.problem);
    let read = |core: &mut Core, problem| {
        ok(core.handle(Input::Fact(Fact::FrameRead {
            scan: SCAN.into(),
            frame: f(1),
            problem,
        })))
    };
    assert_eq!(
        problem(&read(&mut core, Some(FileProblem::NotRaw))),
        Some(Some(FrameProblem::Unreadable {
            problem: FileProblem::NotRaw
        }))
    );
    assert_eq!(
        problem(&read(&mut core, None)),
        Some(None),
        "read again, it's back"
    );
    // A render of frame 2 fails at its revision, then one succeeds.
    let rev = frame_views(&mut core)[1].rev;
    let failed = |core: &mut Core, rev| {
        ok(core.handle(Input::Fact(Fact::RenderFailed {
            scan: SCAN.into(),
            variant: VariantId::first(),
            frame: f(2),
            rev,
            problem: FileProblem::Other,
        })))
    };
    assert_eq!(
        problem(&failed(&mut core, rev)),
        Some(Some(FrameProblem::NotRendered {
            problem: FileProblem::Other
        }))
    );
    let out = ok(act(&mut core, 2, step(LabControl::D, true)));
    let rev = changed_frames(&out)[0].rev;
    assert!(
        failed(&mut core, rev - 1).batch.events.is_empty(),
        "an older revision's failure is superseded"
    );
    let rendered = Fact::Rendered {
        scan: SCAN.into(),
        variant: VariantId::first(),
        frame: f(2),
        rev,
        stats: stats(0.5),
        capture: [6000, 4000],
    };
    assert_eq!(problem(&ok(core.handle(Input::Fact(rendered)))), Some(None));
}

#[test]
fn an_analysis_that_finds_no_base_says_so_until_one_does() {
    let (mut core, rev) = opening(2);
    let variant = |out: &Output| {
        event_of(out, |e| {
            if let Event::VariantChanged { variant } = e {
                Some(variant.problem)
            } else {
                None
            }
        })
    };
    let out = ok(core.handle(Input::Fact(Fact::AnalysisFailed {
        scan: SCAN.into(),
        variant: VariantId::first(),
        rev,
        problem: AnalysisProblem::NoBase,
    })));
    assert_eq!(variant(&out), Some(Some(AnalysisProblem::NoBase)));
    assert_eq!(
        variant_view(&mut core).problem,
        Some(AnalysisProblem::NoBase)
    );
    let out = ok(core.handle(Input::Fact(Fact::Analysed {
        scan: SCAN.into(),
        variant: VariantId::first(),
        rev,
        base: Some([0.8, 0.45, 0.25]),
        exposure: Default::default(),
        roll: None,
        neutral_axis: None,
        stock_axis: None,
        blanks: Vec::new(),
    })));
    assert_eq!(variant(&out), Some(None));
}

#[test]
fn frames_whose_rebate_clips_are_counted_until_detected_without() {
    let (mut core, rev) = opening(2);
    let detected = |core: &mut Core, frame: u32, base_clips: bool| {
        let out = ok(core.handle(Input::Fact(Fact::FrameDetected {
            scan: SCAN.into(),
            variant: VariantId::first(),
            rev,
            frame: FrameId::for_index(frame),
            corners: Some(corners(20.0, CornerOrigin::Detected)),
            edges: Default::default(),
            base_clips,
        })));
        event_of(&out, |e| match e {
            Event::VariantChanged { variant } => Some(variant.base_clips),
            _ => None,
        })
    };
    assert_eq!(detected(&mut core, 1, true), Some(1));
    assert_eq!(detected(&mut core, 2, true), Some(2));
    // Detected again the same way: nothing new to say.
    assert_eq!(detected(&mut core, 2, true), None);
    assert_eq!(detected(&mut core, 1, false), Some(1));
    assert_eq!(variant_view(&mut core).base_clips, 1);
}

/// What the analysis at `rev` found of frames it was to decide the skip of.
fn found(core: &mut Core, rev: u64, blanks: &[(u32, Option<Blank>)]) -> Output {
    let blanks = blanks
        .iter()
        .map(|&(i, blank)| FoundBlank {
            frame: FrameId::for_index(i),
            blank,
        })
        .collect();
    ok(core.handle(Input::Fact(Fact::Analysed {
        scan: SCAN.into(),
        variant: VariantId::first(),
        rev,
        base: None,
        exposure: Default::default(),
        roll: None,
        neutral_axis: None,
        stock_axis: None,
        blanks,
    })))
}

/// Which frames the next analysis is to decide the skip of.
fn finds(out: &Output) -> Vec<bool> {
    let Some(Effect::Analyse { frames, .. }) = out
        .effects
        .iter()
        .find(|e| matches!(e, Effect::Analyse { .. }))
    else {
        panic!("an analysis")
    };
    frames.iter().map(|f| f.find_blank).collect()
}

#[test]
fn blank_frames_start_skipped_by_the_app_and_the_operator_wins() {
    let (mut core, rev) = opening(4);
    // Frames 2 and 3 corrected: the operator's, never the analysis's.
    ok(act(&mut core, 2, step(LabControl::D, true)));
    ok(act(&mut core, 3, step(LabControl::D, true)));
    ok(act(&mut core, 3, step(LabControl::D, false)));
    // The analysis found frame 1 blank and frame 4 fogged leader.
    let out = found(
        &mut core,
        rev,
        &[(1, Some(Blank::Unexposed)), (4, Some(Blank::Leader))],
    );
    let edits = frames(&mut core);
    assert_eq!(
        (edits[0].state, edits[0].skip_by),
        (FrameState::Skipped, SkipBy::App(Blank::Unexposed))
    );
    assert_eq!(
        (edits[3].state, edits[3].skip_by),
        (FrameState::Skipped, SkipBy::App(Blank::Leader))
    );
    assert_eq!(changed_frames(&out).len(), 2, "the UI hears of them");
    assert!(writes(&out).contains(&DocRef::Variant {
        scan: SCAN.into(),
        variant: VariantId::first()
    }));
    // Not a change to undo: undo takes back the operator's last step (frame 3 at D+1 again).
    ok(command(
        &mut core,
        Command::Undo {
            frame: FrameId::for_index(3),
            only: None,
        },
    ));
    assert_eq!(frames(&mut core)[0].state, FrameState::Skipped);
    // X brings frame 1 back, and it's the operator's from then on.
    let out = ok(act(&mut core, 1, Action::ToggleSkip));
    assert_eq!(
        (frames(&mut core)[0].state, frames(&mut core)[0].skip_by),
        (FrameState::Auto, SkipBy::Operator)
    );
    assert_eq!(
        finds(&out),
        [false, false, false, true],
        "the operator's, the corrected ones, then the analysis's"
    );
    let rev = analysis(&out);
    found(&mut core, rev, &[(1, Some(Blank::Unexposed))]);
    assert_eq!(
        frames(&mut core)[0].state,
        FrameState::Auto,
        "an analysis that still finds it blank leaves it be"
    );
    // Frame 4, found not blank after all, opens again.
    found(&mut core, rev, &[(4, None)]);
    assert_eq!(
        (frames(&mut core)[3].state, frames(&mut core)[3].skip_by),
        (FrameState::Auto, SkipBy::Nobody)
    );
}

#[test]
fn the_operators_skip_is_theirs_and_an_undo_puts_back_who_decided() {
    let (mut core, rev) = opening(2);
    found(&mut core, rev, &[(1, Some(Blank::Unexposed))]);
    ok(act(&mut core, 1, Action::ToggleSkip));
    ok(command(
        &mut core,
        Command::Undo {
            frame: FrameId::for_index(1),
            only: None,
        },
    ));
    assert_eq!(
        frames(&mut core)[0].skip_by,
        SkipBy::App(Blank::Unexposed),
        "skipped by the app again"
    );
    // A frame the operator skips is theirs too.
    ok(act(&mut core, 2, Action::ToggleSkip));
    assert_eq!(
        (frames(&mut core)[1].state, frames(&mut core)[1].skip_by),
        (FrameState::Skipped, SkipBy::Operator)
    );
}

#[test]
fn turned_off_the_frames_the_app_skipped_open_again() {
    let (mut core, rev) = opening(2);
    found(&mut core, rev, &[(1, Some(Blank::Unexposed))]);
    let mut p = Preferences::default();
    assert!(p.skip_blanks, "on unless turned off");
    p.skip_blanks = false;
    let out = ok(command(
        &mut core,
        Command::SetPreferences { preferences: p },
    ));
    assert_eq!(
        (frames(&mut core)[0].state, frames(&mut core)[0].skip_by),
        (FrameState::Auto, SkipBy::Nobody)
    );
    assert_eq!(
        finds(&out),
        [false, false],
        "and analysed again, finding none"
    );
}

/// The `default` variant's roll levels, with this white point.
fn roll(hi: f32) -> Option<Levels> {
    Some(Levels {
        lo: [0.1; 3],
        hi: [hi; 3],
    })
}

/// The base and the roll levels the analysis at `rev` found.
fn analysed_at(rev: u64, base: [f32; 3], hi: f32) -> Input {
    Input::Fact(Fact::Analysed {
        scan: SCAN.into(),
        variant: VariantId::first(),
        rev,
        base: Some(base),
        exposure: Default::default(),
        roll: roll(hi),
        neutral_axis: None,
        stock_axis: None,
        blanks: Vec::new(),
    })
}

/// #246: an analysis superseded by a change is dropped whichever finishes first.
#[test]
fn an_analysis_a_change_superseded_is_dropped_whichever_finishes_first() {
    // The colour analysis opening the scan asked for, then a B&W one.
    let racing = || {
        let (mut core, colour) = opening(3);
        let bw = Command::VariantControl {
            scan: SCAN.into(),
            variant: VariantId::first(),
            control: Control::Process,
            op: Op::Set {
                value: ControlValue::named(FilmType::Bw),
            },
        };
        let bw = analysis(&ok(command(&mut core, bw)));
        assert!(bw > colour, "a newer revision");
        (
            core,
            analysed_at(colour, [0.8, 0.5, 0.3], 1.3),
            analysed_at(bw, [0.6; 3], 1.1),
        )
    };
    let dropped = |out: Output| {
        assert!(
            out.effects.is_empty() && out.batch.events.is_empty(),
            "superseded: nothing renders again"
        )
    };
    let bws = |core: &mut Core| {
        let v = variant_view(core);
        assert_eq!(
            (v.base.rgb, v.levels.roll),
            (Some([0.6; 3]), roll(1.1)),
            "the B&W analysis's"
        );
    };
    // The B&W analysis finishes first, the colour one last.
    let (mut core, colour, bw) = racing();
    ok(core.handle(bw));
    dropped(ok(core.handle(colour)));
    bws(&mut core);
    // The colour one first: it waits for the B&W one all the same.
    let (mut core, colour, bw) = racing();
    dropped(ok(core.handle(colour)));
    ok(core.handle(bw));
    bws(&mut core);
}

/// Everything a superseded analysis reports is dropped; the newer one reports it again.
#[test]
fn nothing_a_superseded_analysis_found_is_kept() {
    let (mut core, old) = opening(2);
    let new = analysis(&ok(act(&mut core, 1, Action::ToggleSkip)));
    let late = [
        Fact::Analysed {
            scan: SCAN.into(),
            variant: VariantId::first(),
            rev: old,
            base: None,
            exposure: Default::default(),
            roll: None,
            neutral_axis: None,
            stock_axis: None,
            blanks: vec![FoundBlank {
                frame: FrameId::for_index(2),
                blank: Some(Blank::Unexposed),
            }],
        },
        Fact::AnalysisFailed {
            scan: SCAN.into(),
            variant: VariantId::first(),
            rev: old,
            problem: AnalysisProblem::NoBase,
        },
        Fact::FrameDetected {
            scan: SCAN.into(),
            variant: VariantId::first(),
            rev: old,
            frame: FrameId::for_index(2),
            corners: Some(corners(20.0, CornerOrigin::Detected)),
            edges: Default::default(),
            base_clips: false,
        },
    ];
    for fact in late {
        let out = ok(core.handle(Input::Fact(fact)));
        assert!(
            out.effects.is_empty() && out.batch.events.is_empty(),
            "dropped"
        );
    }
    let f = frames(&mut core);
    assert_eq!(
        (
            f[1].state,
            f[1].geometry.corners,
            variant_view(&mut core).problem
        ),
        (FrameState::Auto, None, None)
    );
    // The newer one's are taken.
    detected(&mut core, new, 2, corners(20.0, CornerOrigin::Detected));
    assert_eq!(
        frames(&mut core)[1].geometry.corners,
        Some(corners(20.0, CornerOrigin::Detected))
    );
}

/// #246: the first of two edits' analyses, finishing last, leaves both edits' levels.
#[test]
fn the_last_edits_analysis_sets_the_roll_levels() {
    let (mut core, _) = opening(2);
    let skip = |core: &mut Core, frame| analysis(&ok(act(core, frame, Action::ToggleSkip)));
    let first = skip(&mut core, 1);
    let second = skip(&mut core, 2);
    ok(core.handle(analysed_at(second, [0.8, 0.5, 0.3], 1.1)));
    ok(core.handle(analysed_at(first, [0.8, 0.5, 0.3], 1.3)));
    assert_eq!(variant_view(&mut core).levels.roll, roll(1.1));
}

/// Whether each frame of the open variant teaches its run (FR-GEO-11).
fn teaching(core: &mut Core) -> Vec<bool> {
    frames(core).iter().map(|f| f.geometry.teaches).collect()
}

/// The frames an analysis asked for teach, as the shell gets them.
fn taught_in(out: &Output) -> Vec<bool> {
    out.effects
        .iter()
        .find_map(|e| match e {
            Effect::Analyse { frames, .. } => {
                Some(frames.iter().map(|f| f.geometry.teaches).collect())
            }
            _ => None,
        })
        .expect("an analysis")
}

const PLACED: [[f32; 2]; 4] = [[0.1, 0.12], [0.88, 0.1], [0.9, 0.9], [0.11, 0.87]];

#[test]
fn a_frame_placed_by_hand_teaches_its_run_one_frame_at_a_time() {
    let (mut core, _) = opening(3);
    for i in 1..=3 {
        let rev = frame_views(&mut core)[i - 1].rev;
        ok(core.handle(Input::Fact(Fact::Rendered {
            scan: SCAN.into(),
            variant: VariantId::first(),
            frame: FrameId::for_index(i as u32),
            rev,
            stats: stats(0.0),
            capture: [6000, 4000],
        })));
    }
    // Corners not placed by hand teach nothing.
    let out = ok(act(&mut core, 1, Action::TeachRoll));
    assert_eq!(
        out.response.outcome,
        Outcome::Ok(Reply::Changed { frames: 0 })
    );
    // Placed, the frame teaches, and the roll is analysed again with it.
    ok(act(&mut core, 1, Action::PlaceCorners { corners: PLACED }));
    ok(act(&mut core, 1, Action::Accept));
    let out = ok(act(&mut core, 1, Action::TeachRoll));
    assert_eq!(taught_in(&out), [true, false, false]);
    assert_eq!(
        frames(&mut core)[0].state,
        FrameState::Accepted,
        "what teaches is no setting of the frame's"
    );
    // Another frame teaches instead: the first stops, in the same change.
    ok(act(&mut core, 2, Action::PlaceCorners { corners: PLACED }));
    ok(act(&mut core, 2, Action::TeachRoll));
    assert_eq!(teaching(&mut core), [false, true, false]);
    ok(command(
        &mut core,
        Command::Undo {
            frame: FrameId::for_index(2),
            only: None,
        },
    ));
    assert_eq!(teaching(&mut core), [true, false, false], "one undo");
    // Pressed again, it stops.
    ok(act(&mut core, 1, Action::TeachRoll));
    assert_eq!(teaching(&mut core), [false, false, false]);
    ok(act(&mut core, 1, Action::TeachRoll));
    // Back on detection's corners, it teaches no more.
    ok(command(
        &mut core,
        Command::DetectAgain {
            frames: vec![FrameId::for_index(1)],
        },
    ));
    assert_eq!(teaching(&mut core), [false, false, false]);
}

#[test]
fn with_the_preference_on_corners_placed_teach_as_they_are_placed() {
    let (mut core, _) = opening(2);
    for i in 1..=2 {
        let rev = frame_views(&mut core)[i - 1].rev;
        ok(core.handle(Input::Fact(Fact::Rendered {
            scan: SCAN.into(),
            variant: VariantId::first(),
            frame: FrameId::for_index(i as u32),
            rev,
            stats: stats(0.0),
            capture: [6000, 4000],
        })));
    }
    ok(act(&mut core, 1, Action::PlaceCorners { corners: PLACED }));
    assert_eq!(teaching(&mut core), [false, false], "off unless turned on");
    ok(command(
        &mut core,
        Command::SetPreference {
            control: Control::TeachFromPlaced,
            op: Op::Set {
                value: ControlValue::Toggle(true),
            },
        },
    ));
    ok(act(&mut core, 2, Action::PlaceCorners { corners: PLACED }));
    assert_eq!(teaching(&mut core), [false, true]);
    // The corners and their teaching are one change.
    ok(command(
        &mut core,
        Command::Undo {
            frame: FrameId::for_index(2),
            only: None,
        },
    ));
    let f = &frames(&mut core)[1];
    assert!(
        !f.geometry.teaches
            && f.geometry
                .corners
                .is_none_or(|c| c.origin != CornerOrigin::Placed)
    );
}

#[test]
fn the_analysis_after_a_frame_teaches_says_how_many_frames_to_check_it_placed_again() {
    let (mut core, _) = opening(3);
    let rev = frame_views(&mut core)[0].rev;
    ok(core.handle(Input::Fact(Fact::Rendered {
        scan: SCAN.into(),
        variant: VariantId::first(),
        frame: FrameId::for_index(1),
        rev,
        stats: stats(0.0),
        capture: [6000, 4000],
    })));
    ok(act(&mut core, 1, Action::PlaceCorners { corners: PLACED }));
    let out = ok(act(&mut core, 1, Action::TeachRoll));
    let rev = analysis(&out);
    // Frame 2 placed again, to check; frame 3 as it was.
    detected(&mut core, rev, 2, corners(30.0, CornerOrigin::Unsure));
    detected(&mut core, rev, 3, corners(20.0, CornerOrigin::Detected));
    let out = ok(core.handle(Input::Fact(Fact::Analysed {
        scan: SCAN.into(),
        variant: VariantId::first(),
        rev,
        base: None,
        exposure: Default::default(),
        roll: None,
        neutral_axis: None,
        stock_axis: None,
        blanks: Vec::new(),
    })));
    assert_eq!(
        event_of(&out, |e| match e {
            Event::Taught { frame, frames } => Some((*frame, *frames)),
            _ => None,
        }),
        Some((1, 1))
    );
    // Said once.
    let again = ok(core.handle(Input::Fact(Fact::Analysed {
        scan: SCAN.into(),
        variant: VariantId::first(),
        rev,
        base: None,
        exposure: Default::default(),
        roll: None,
        neutral_axis: None,
        stock_axis: None,
        blanks: Vec::new(),
    })));
    assert!(event_of(&again, |e| matches!(e, Event::Taught { .. }).then_some(())).is_none());
}

fn axis(red: f32, blue: f32) -> NeutralAxis {
    NeutralAxis {
        offset: [0.01, 0.0, -0.01],
        slope: [red, 1.0, blue],
    }
}

/// Another roll of `stock`, scanned once with `setup`, whose own axis is `axis`.
fn other_roll(n: u32, stock_id: &str, setup: &str, axis: NeutralAxis) -> RollEntry {
    let mut meta = RollMeta::new(format!("r-00000000c{n:03}").as_str().into(), "other");
    meta.stock = Some(stock(stock_id));
    RollEntry {
        meta,
        scans: vec![ScanEntry {
            id: format!("s-00000000d{n:03}").as_str().into(),
            path: format!("/scans/other-{n}").into(),
            summary: Some(ScanSummary {
                scan_date: None,
                scan_setup_id: Some(setup.into()),
                setup: None,
                frames: Vec::new(),
                variants: vec![VariantSummary {
                    id: VariantId::first(),
                    name: "default".into(),
                    film_type: FilmType::C41,
                    states: Vec::new(),
                    looks: Vec::new(),
                    neutral_axis: Some(axis),
                }],
            }),
        }],
        pick: None,
    }
}

/// The Portra 400 roll opened beside `others`, its scan made with `setup`.
fn opening_among(
    others: Vec<RollEntry>,
    setup: Option<&str>,
    edit: impl FnOnce(&mut Variant),
) -> (Core, Output) {
    let ours = RollEntry {
        meta: meta(),
        scans: vec![ScanEntry {
            id: SCAN.into(),
            path: "/scans/portra".into(),
            summary: None,
        }],
        pick: None,
    };
    let mut core = Core::new(
        Init {
            library: LibraryFile::new([vec![ours], others].concat()),
            ..Init::default()
        },
        Box::new(CountingIds::default()),
    );
    let mut file = scan_file(3);
    file.scan.scan_setup_id = setup.map(Into::into);
    let mut v = variant("default", &file);
    edit(&mut v);
    ok(core.handle(Input::Fact(Fact::ScanLoaded {
        kept_at: None,
        scan: SCAN.into(),
        files: present(&file),
        file: Box::new(file),
        variants: vec![v],
        stamps: Stamps::default(),
    })));
    let out = ok(command(
        &mut core,
        Command::OpenScan {
            scan: SCAN.into(),
            variant: VariantId::first(),
        },
    ));
    (core, out)
}

fn stock_axis_asked(out: &Output) -> Option<StockAxis> {
    out.effects
        .iter()
        .find_map(|e| match e {
            Effect::Analyse { stock_axis, .. } => Some(stock_axis.clone()),
            _ => None,
        })
        .expect("an analysis")
}

fn analysed_with(rev: u64, own: Option<NeutralAxis>, stock: Option<StockAxis>) -> Input {
    Input::Fact(Fact::Analysed {
        scan: SCAN.into(),
        variant: VariantId::first(),
        rev,
        base: None,
        exposure: Default::default(),
        roll: Some(Levels {
            lo: [0.0; 3],
            hi: [1.1, 1.2, 1.3],
        }),
        neutral_axis: own,
        stock_axis: stock,
        blanks: Vec::new(),
    })
}

fn portra_on_rig(axis: NeutralAxis) -> StockAxis {
    StockAxis {
        stock: "kodak-portra-400".into(),
        setup: "rig".into(),
        axis,
    }
}

#[test]
fn an_analysis_is_given_the_axis_of_its_stocks_rolls_scanned_with_its_setup() {
    let others = vec![
        other_roll(1, "kodak-portra-400", "rig", axis(0.8, 1.1)),
        other_roll(2, "kodak-portra-400", "rig", axis(0.9, 1.3)),
        other_roll(3, "kodak-portra-400", "rig", axis(0.7, 1.2)),
        other_roll(4, "kodak-portra-400", "another rig", axis(0.2, 2.0)),
        other_roll(5, "kodak-ektar-100", "rig", axis(0.2, 2.0)),
    ];
    let (_, out) = opening_among(others, Some("rig"), |_| {});
    assert_eq!(stock_axis_asked(&out), Some(portra_on_rig(axis(0.8, 1.2))));
}

#[test]
fn with_nothing_to_learn_from_an_analysis_is_given_no_stock_axis() {
    let one = || vec![other_roll(1, "kodak-portra-400", "rig", axis(0.8, 1.1))];
    for (others, setup, film) in [
        (one(), None, FilmType::C41),
        (one(), Some("rig"), FilmType::Bw),
        (Vec::new(), Some("rig"), FilmType::C41),
    ] {
        let (_, out) = opening_among(others, setup, |v| v.meta.film_type = film);
        assert_eq!(stock_axis_asked(&out), None, "{setup:?} {film:?}");
    }
}

#[test]
fn the_stock_axis_an_analysis_took_is_kept_over_the_librarys() {
    let kept = portra_on_rig(axis(0.75, 1.25));
    let others = || vec![other_roll(1, "kodak-portra-400", "rig", axis(0.8, 1.1))];
    let (mut core, out) = opening_among(others(), Some("rig"), |_| {});
    let out = ok(core.handle(analysed_with(analysis(&out), None, Some(kept.clone()))));
    let saved = written(&core, &out).into_iter().find_map(|d| match d {
        Doc::Variant { variant, .. } => Some(variant),
        _ => None,
    });
    assert_eq!(saved.and_then(|v| v.stock_axis), Some(kept.clone()));
    let out = ok(act(&mut core, 2, Action::ToggleSkip));
    assert_eq!(stock_axis_asked(&out), Some(kept.clone()));
    // Kept for another stock, it's passed over for this one's.
    let (_, out) = opening_among(others(), Some("rig"), |v| {
        v.stock_axis = Some(StockAxis {
            stock: "kodak-ektar-100".into(),
            ..kept
        })
    });
    assert_eq!(stock_axis_asked(&out), Some(portra_on_rig(axis(0.8, 1.1))));
}

#[test]
fn a_rolls_own_axis_goes_in_the_library_for_its_stocks_other_rolls() {
    let (mut core, out) = opening_among(Vec::new(), Some("rig"), |_| {});
    ok(core.handle(analysed_with(analysis(&out), Some(axis(0.8, 1.1)), None)));
    let ours = library(&mut core)
        .into_iter()
        .find(|r| r.meta.id == ROLL.into())
        .unwrap();
    let summary = ours.scans[0].summary.clone().unwrap();
    assert_eq!(summary.variants[0].neutral_axis, Some(axis(0.8, 1.1)));
}

#[test]
fn a_roll_given_another_stock_is_analysed_again() {
    let (mut core, _) = opening_among(Vec::new(), Some("rig"), |_| {});
    let out = ok(command(
        &mut core,
        Command::UpdateRollMeta {
            roll: ROLL.into(),
            patch: RollPatch {
                stock: Some(Some(stock("kodak-ektar-100"))),
                ..Default::default()
            },
        },
    ));
    assert!(out
        .effects
        .iter()
        .any(|e| matches!(e, Effect::Analyse { .. })));
}
