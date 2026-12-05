//! The open scan: actions, undo, frame controls, crop mode, copy and paste, the samplers.

use super::*;

#[test]
fn an_action_changes_the_frame_and_says_so() {
    let mut core = converted(6);
    let out = ok(act(&mut core, 2, Action::Accept));
    assert_eq!(out.response.seq, out.batch.seq);
    assert_eq!(
        out.response.outcome,
        Outcome::Ok(Reply::Changed { frames: 1 })
    );
    let changed = changed_frames(&out);
    assert_eq!(changed.len(), 1);
    assert_eq!(
        (
            changed[0].id.as_str(),
            changed[0].edit.state,
            changed[0].can_undo
        ),
        ("f002", FrameState::Accepted, true)
    );
    // Saved (the variant, and the library's summary counts), and re-rendered.
    assert_eq!(
        writes(&out),
        [
            DocRef::Library,
            DocRef::Variant {
                scan: SCAN.into(),
                variant: VariantId::first()
            }
        ]
    );
    assert!(out.effects.iter().any(|e| matches!(e, Effect::Render { frames, .. } if frames.len() == 1 && frames[0].rev == changed[0].rev)));
    assert!(
        out.batch
            .events
            .iter()
            .any(|e| matches!(e, Event::RollsChanged { .. })),
        "the accepted count changed"
    );
    // Accepting doesn't change which frames are skipped: no new analysis.
    assert!(!out
        .effects
        .iter()
        .any(|e| matches!(e, Effect::Analyse { .. })));
}

#[test]
fn an_action_that_changes_nothing_has_no_effects() {
    let mut core = converted(3);
    ok(act(&mut core, 1, Action::Accept));
    let out = ok(act(&mut core, 1, Action::Accept));
    assert_eq!(
        out.response.outcome,
        Outcome::Ok(Reply::Changed { frames: 0 })
    );
    assert!(out.batch.events.is_empty() && out.effects.is_empty());
}

#[test]
fn shift_uses_the_preferred_multiplier() {
    let mut core = opened(1);
    ok(act(
        &mut core,
        1,
        Action::Step {
            control: LabControl::Y,
            direction: Direction::Increase,
            coarse: true,
            run: None,
        },
    ));
    assert_eq!(frames(&mut core)[0].lab.y, 4);
}

#[test]
fn skipping_reanalyses_the_roll_levels() {
    let mut core = opened(3);
    let out = ok(act(&mut core, 3, Action::ToggleSkip));
    assert!(
        out.effects
            .iter()
            .any(|e| matches!(e, Effect::Analyse { .. })),
        "FR-LVL-06"
    );
}

#[test]
fn colour_steps_are_refused_on_bw_and_change_nothing() {
    let mut core = opened(2);
    ok(act(&mut core, 1, step(LabControl::C, true)));
    let restock = |core: &mut Core, id: &str| {
        ok(command(
            core,
            Command::UpdateRollMeta {
                roll: ROLL.into(),
                patch: RollPatch {
                    stock: Some(Some(stock(id))),
                    ..Default::default()
                },
            },
        ));
    };
    restock(&mut core, "ilford-hp5-plus");
    let before = frames(&mut core);
    assert_eq!(before[0].lab.c, 1, "kept from C-41");
    for action in [step(LabControl::C, true), Action::ResetColour] {
        let out = act(&mut core, 1, action);
        assert_eq!(
            err(&out),
            &CommandError::Inactive {
                control: LabControl::C
            }
        );
        assert!(out.effects.is_empty());
        assert_eq!(frames(&mut core), before);
    }
    ok(act(&mut core, 1, step(LabControl::D, true)));
    restock(&mut core, "kodak-portra-400");
    assert_eq!(frames(&mut core)[0].lab.c, 1, "back on C-41");
}

#[test]
fn undo_and_redo_per_frame() {
    let mut core = opened(3);
    ok(act(&mut core, 1, step(LabControl::D, true)));
    ok(act(&mut core, 2, step(LabControl::M, false)));
    ok(act(&mut core, 1, step(LabControl::D, true)));
    // Undo on frame 1 undoes frame 1's last change, not the roll's.
    ok(command(
        &mut core,
        Command::Undo {
            frame: FrameId::for_index(1),
            only: None,
        },
    ));
    let f = frames(&mut core);
    assert_eq!((f[0].lab.d, f[1].lab.m), (1, -1));
    let out = ok(command(
        &mut core,
        Command::Redo {
            frame: FrameId::for_index(1),
            only: None,
        },
    ));
    assert_eq!(
        out.response.outcome,
        Outcome::Ok(Reply::Stepped {
            frame: FrameId::for_index(1),
            frames: vec![1],
            change: Change::Steps { by: by_d(1) },
        })
    );
    assert_eq!(frames(&mut core)[0].lab.d, 2);
    let out = ok(command(
        &mut core,
        Command::Redo {
            frame: FrameId::for_index(1),
            only: None,
        },
    ));
    assert_eq!(out.response.outcome, Outcome::Ok(Reply::Nothing));
}

fn by_d(d: i32) -> LabCorrection {
    LabCorrection {
        d,
        ..Default::default()
    }
}

/// As Edit sends an accept or a skip: the cursor moving on to `to` with it.
fn moved(core: &mut Core, frame: u32, action: Action, to: u32) -> Output {
    command(
        core,
        Command::ApplyAction {
            frame: FrameId::for_index(frame),
            action,
            moves_to: Some(FrameId::for_index(to)),
        },
    )
}

fn stepped(core: &mut Core, undo: bool, frame: u32, only: Option<Only>) -> Reply {
    let frame = FrameId::for_index(frame);
    let c = if undo {
        Command::Undo { frame, only }
    } else {
        Command::Redo { frame, only }
    };
    match ok(command(core, c)).response.outcome {
        Outcome::Ok(reply) => reply,
        Outcome::Error(e) => panic!("{e:?}"),
    }
}

fn took(frame: u32, frames: &[u32], change: Change) -> Reply {
    Reply::Stepped {
        frame: FrameId::for_index(frame),
        frames: frames.to_vec(),
        change,
    }
}

#[test]
fn an_undo_right_after_a_decision_takes_it_back_from_the_frame_it_was_made_on() {
    let mut core = converted(4);
    ok(act(&mut core, 2, step(LabControl::D, true)));
    ok(act(&mut core, 3, step(LabControl::D, true)));
    ok(moved(&mut core, 2, Action::Accept, 3));
    // On frame 3, where the accept moved the cursor: the accept, not frame 3's own step.
    assert_eq!(
        stepped(&mut core, true, 3, None),
        took(2, &[2], Change::Accept)
    );
    let f = frames(&mut core);
    assert_eq!((f[1].state, f[2].lab.d), (FrameState::Corrected, 1));
    // Back on frame 2, its own history goes on.
    assert_eq!(
        stepped(&mut core, true, 2, None),
        took(2, &[2], Change::Steps { by: by_d(1) })
    );
    assert_eq!(
        stepped(&mut core, false, 2, None),
        took(2, &[2], Change::Steps { by: by_d(1) })
    );
    assert_eq!(
        stepped(&mut core, false, 2, None),
        took(2, &[2], Change::Accept)
    );
    assert_eq!(frames(&mut core)[1].state, FrameState::Accepted);
    // Redone, it no longer moved the cursor: frame 3's undo is its own again.
    assert_eq!(
        stepped(&mut core, true, 3, None),
        took(3, &[3], Change::Steps { by: by_d(1) })
    );
}

#[test]
fn only_right_after_the_decision_nothing_changed_since() {
    let mut core = converted(5);
    ok(moved(&mut core, 1, Action::ToggleSkip, 2));
    // A change since, on the frame the cursor moved to: Ctrl+Z there takes that.
    ok(act(&mut core, 2, step(LabControl::D, true)));
    assert_eq!(
        stepped(&mut core, true, 2, None),
        took(2, &[2], Change::Steps { by: by_d(1) })
    );
    assert_eq!(stepped(&mut core, true, 2, None), Reply::Nothing);
    // The variant's settings changed since: the same.
    ok(moved(&mut core, 2, Action::Accept, 3));
    ok(act(&mut core, 1, control(Control::ClipLow, nudge(true))));
    assert_eq!(
        stepped(&mut core, true, 3, None),
        took(3, &[], Change::Variant)
    );
    assert_eq!(stepped(&mut core, true, 3, None), Reply::Nothing);
    assert_eq!(frames(&mut core)[1].state, FrameState::Accepted);
    // Another frame's undo with nothing to take leaves it standing; from elsewhere, the frame's own.
    ok(moved(&mut core, 3, Action::Accept, 4));
    assert_eq!(stepped(&mut core, true, 5, None), Reply::Nothing);
    assert_eq!(
        stepped(&mut core, true, 4, None),
        took(3, &[3], Change::Accept)
    );
}

#[test]
fn a_strip_accept_that_moved_on_undoes_as_one_from_where_it_left_the_cursor() {
    let mut core = converted(12);
    ok(act(&mut core, 2, Action::ToggleSkip));
    ok(command(
        &mut core,
        decide_moving(1..=6, Decision::Accept, 7),
    ));
    assert_eq!(
        stepped(&mut core, true, 7, None),
        took(1, &[1, 3, 4, 5, 6], Change::Accept),
        "the skipped frame stays out of it"
    );
    assert!(frames(&mut core)
        .iter()
        .all(|f| f.state != FrameState::Accepted));
}

#[test]
fn reviews_undo_takes_only_an_accept_or_a_skip() {
    let only = Some(Only::Decision);
    let mut core = converted(3);
    ok(act(&mut core, 1, step(LabControl::D, true)));
    assert_eq!(stepped(&mut core, true, 1, only), Reply::Nothing);
    assert_eq!(frames(&mut core)[0].lab.d, 1, "a step is Edit's to undo");
    for (action, done) in [
        (Action::ToggleSkip, Change::Skip),
        (Action::ToggleSkip, Change::Unskip),
        (Action::ToggleAccept, Change::Accept),
        (Action::ToggleAccept, Change::Unaccept),
    ] {
        ok(act(&mut core, 1, action));
        let state = frames(&mut core)[0].state;
        assert_eq!(
            stepped(&mut core, true, 1, only),
            took(1, &[1], done.clone())
        );
        assert_eq!(
            stepped(&mut core, false, 1, only),
            took(1, &[1], done.clone())
        );
        assert_eq!(frames(&mut core)[0].state, state);
    }
    // A step on an accepted frame opens it, but is no decision.
    ok(act(&mut core, 2, Action::Accept));
    ok(act(&mut core, 2, step(LabControl::D, true)));
    assert_eq!(stepped(&mut core, true, 2, only), Reply::Nothing);
    // Nor is a change to the variant.
    ok(act(&mut core, 3, control(Control::ClipLow, nudge(true))));
    assert_eq!(stepped(&mut core, true, 3, only), Reply::Nothing);
    // Right after a strip accept moved on, from where it left the cursor.
    ok(command(
        &mut core,
        decide_moving(1..=3, Decision::Accept, 3),
    ));
    assert_eq!(
        stepped(&mut core, true, 3, only),
        took(1, &[1, 2, 3], Change::Accept)
    );
}

#[test]
fn an_undos_steps_are_as_the_user_reads_them() {
    let mut core = opened(2);
    ok(command(
        &mut core,
        Command::SetPreferences {
            preferences: Preferences {
                steps: halid_core::StepConvention {
                    invert_density: true,
                    ..Default::default()
                },
                ..Default::default()
            },
        },
    ));
    ok(act(&mut core, 1, step(LabControl::D, true)));
    ok(act(&mut core, 1, step(LabControl::C, true)));
    assert_eq!(frames(&mut core)[0].lab.d, -1, "+D lightens: stored as −1");
    assert_eq!(
        stepped(&mut core, true, 1, None),
        took(
            1,
            &[1],
            Change::Steps {
                by: LabCorrection {
                    c: 1,
                    ..Default::default()
                }
            }
        )
    );
    assert_eq!(
        stepped(&mut core, true, 1, None),
        took(1, &[1], Change::Steps { by: by_d(1) })
    );
    // Any other change is only a change.
    ok(act(&mut core, 2, control(Control::Flip, nudge(true))));
    assert_eq!(
        stepped(&mut core, true, 2, None),
        took(2, &[2], Change::Frames)
    );
}

#[test]
fn the_frame_a_decision_moves_to_is_one_of_the_scans() {
    let mut core = opened(2);
    let out = moved(&mut core, 1, Action::Accept, 9);
    assert!(matches!(err(&out), CommandError::NotFound { .. }));
    assert_eq!(frames(&mut core)[0].state, FrameState::Auto);
}

#[test]
fn a_frame_is_accepted_once_its_conversion_has_come() {
    // §5.3: accepted means seen, and a frame shows the camera's preview until then.
    let mut core = opened(6);
    for f in [1, 2, 5] {
        rendered_capture(&mut core, f);
    }
    let converting = |frames: &[u32]| CommandError::Converting {
        frames: frames.to_vec(),
    };
    assert_eq!(err(&act(&mut core, 3, Action::Accept)), &converting(&[3]));
    assert_eq!(
        err(&act(&mut core, 3, Action::ToggleAccept)),
        &converting(&[3])
    );
    // A strip or a selection waits for all of it.
    for decision in [Decision::Accept, Decision::ToggleAccept] {
        assert_eq!(
            err(&command(&mut core, decide(1..=4, decision))),
            &converting(&[3, 4])
        );
    }
    assert!(frames(&mut core)
        .iter()
        .all(|e| e.state == FrameState::Auto));
    // Skipping doesn't wait, and a skipped frame is left out of the strip's accept.
    ok(act(&mut core, 4, Action::ToggleSkip));
    rendered_capture(&mut core, 3);
    assert_eq!(
        ok(command(&mut core, decide(1..=4, Decision::Accept)))
            .response
            .outcome,
        Outcome::Ok(Reply::Changed { frames: 3 })
    );
    // Its first conversion is what it waits for, not the one a change asks for.
    ok(act(&mut core, 5, step(LabControl::D, true)));
    ok(act(&mut core, 5, Action::Accept));
}

#[test]
fn a_frame_that_cant_convert_doesnt_wait() {
    // Its notes say why it shows no conversion; none is on its way.
    let mut core = opened(2);
    let rev = frame_views(&mut core)[1].rev;
    ok(core.handle(Input::Fact(Fact::RenderFailed {
        scan: SCAN.into(),
        variant: VariantId::first(),
        frame: FrameId::for_index(2),
        rev,
        problem: FileProblem::Other,
    })));
    ok(act(&mut core, 2, Action::Accept));
}

#[test]
fn a_strip_accept_undoes_as_one() {
    let mut core = converted(12);
    ok(act(&mut core, 2, Action::ToggleSkip));
    let out = ok(command(&mut core, decide(1..=3, Decision::Accept)));
    assert_eq!(
        out.response.outcome,
        Outcome::Ok(Reply::Changed { frames: 2 })
    );
    let states = |f: &[FrameEdit]| f.iter().take(7).map(|e| e.state).collect::<Vec<_>>();
    use FrameState::{Accepted as A, Auto as O, Skipped as S};
    assert_eq!(
        states(&frames(&mut core)),
        [A, S, A, O, O, O, O],
        "the frames given, the skipped one left"
    );
    // Undo on any frame it changed reverts them all.
    ok(command(
        &mut core,
        Command::Undo {
            frame: FrameId::for_index(3),
            only: None,
        },
    ));
    assert_eq!(states(&frames(&mut core)), [O, S, O, O, O, O, O]);
}

fn decide(frames: std::ops::RangeInclusive<u32>, decision: Decision) -> Command {
    Command::Decide {
        frames: frames.map(FrameId::for_index).collect(),
        decision,
        moves_to: None,
    }
}

/// As accept strip sends it: the cursor moving on to `to` with it.
fn decide_moving(frames: std::ops::RangeInclusive<u32>, decision: Decision, to: u32) -> Command {
    Command::Decide {
        frames: frames.map(FrameId::for_index).collect(),
        decision,
        moves_to: Some(FrameId::for_index(to)),
    }
}

/// §12: over random actions, undoing every change returns to the start; redoing, to the end.
#[test]
fn random_sessions_undo_to_where_they_started() {
    let actions = [
        control(Control::Flip, cycle(true)),
        control(Control::Straighten, nudge(false)),
        control(
            Control::BlackG,
            Op::Set {
                value: ControlValue::Number(0.04),
            },
        ),
        control(Control::ClipLow, nudge(true)),
        control(Control::LevelsFrom, nudge(true)),
        Action::ResetCorrections,
        step(LabControl::D, true),
        step(LabControl::D, false),
        step(LabControl::C, true),
        step(LabControl::K, false),
        Action::Accept,
        Action::ToggleAccept,
        Action::ToggleSkip,
        Action::CopyPrevious,
        Action::Reset,
        Action::ApplyToRemaining,
    ];
    let decisions = [
        Decision::Accept,
        Decision::ToggleAccept,
        Decision::ToggleSkip,
    ];
    let changed = |out: &Output| match &out.response.outcome {
        Outcome::Ok(Reply::Changed { frames }) => *frames,
        Outcome::Ok(Reply::Stepped {
            change: Change::Variant,
            ..
        }) => 1,
        Outcome::Ok(Reply::Stepped { frames, .. }) => frames.len() as u32,
        other => panic!("{other:?}"),
    };
    for seed in 0..20 {
        let mut rng = SplitMix64(seed);
        let mut core = converted(9);
        let start = (frames(&mut core), variant_view(&mut core));
        // The frame each change was made from, when it changed anything.
        let mut done: Vec<u32> = Vec::new();
        for _ in 0..60 {
            let frame = (rng.next_u64() % 9) as u32 + 1;
            let pick = (rng.next_u64() % (actions.len() + decisions.len()) as u64) as usize;
            // Several frames are recorded on the first, as a paste is.
            let out = match actions.get(pick) {
                Some(action) => act(&mut core, frame, action.clone()),
                None => command(
                    &mut core,
                    decide(frame..=(frame + 2).min(9), decisions[pick - actions.len()]),
                ),
            };
            if changed(&out) > 0 {
                done.push(frame);
            }
        }
        let end = (frames(&mut core), variant_view(&mut core));
        for &frame in done.iter().rev() {
            let out = command(
                &mut core,
                Command::Undo {
                    frame: FrameId::for_index(frame),
                    only: None,
                },
            );
            assert!(
                changed(&out) > 0,
                "seed {seed}: every undo undoes something"
            );
        }
        assert_eq!(
            (frames(&mut core), variant_view(&mut core)),
            start,
            "seed {seed}: everything undone"
        );
        for &frame in &done {
            let out = command(
                &mut core,
                Command::Redo {
                    frame: FrameId::for_index(frame),
                    only: None,
                },
            );
            assert!(
                changed(&out) > 0,
                "seed {seed}: every redo redoes something"
            );
        }
        assert_eq!(
            (frames(&mut core), variant_view(&mut core)),
            end,
            "seed {seed}: everything redone"
        );
    }
}

#[test]
fn apply_to_remaining_undoes_from_the_frame_it_was_run_from() {
    let mut core = opened(4);
    ok(act(&mut core, 1, step(LabControl::D, true)));
    let out = ok(act(&mut core, 1, Action::ApplyToRemaining));
    assert_eq!(
        out.response.outcome,
        Outcome::Ok(Reply::Changed { frames: 3 })
    );
    let out = ok(command(
        &mut core,
        Command::Undo {
            frame: FrameId::for_index(1),
            only: None,
        },
    ));
    assert_eq!(
        out.response.outcome,
        Outcome::Ok(Reply::Stepped {
            frame: FrameId::for_index(1),
            frames: vec![2, 3, 4],
            change: Change::Steps { by: by_d(1) },
        }),
        "the batch, not frame 1's own step"
    );
    assert_eq!(
        frames(&mut core)
            .iter()
            .map(|f| f.lab.d)
            .collect::<Vec<_>>(),
        [1, 0, 0, 0]
    );
}

#[test]
fn the_active_frame_is_saved() {
    let mut core = opened(5);
    let out = ok(command(
        &mut core,
        Command::SetActiveFrame {
            frame: FrameId::for_index(4),
        },
    ));
    let saved = written(&core, &out).into_iter().find_map(|d| match d {
        Doc::Variant { variant, .. } => Some(variant.strip.active_frame),
        _ => None,
    });
    assert_eq!(saved, Some(4));
    assert!(out.batch.events.is_empty(), "the UI owns the cursor");
}

#[test]
fn offline_scans_refuse_edits() {
    let mut core = opened(3);
    let out = ok(core.handle(Input::Fact(Fact::ScanUnavailable {
        scan: SCAN.into(),
        gone: None,
    })));
    assert!(out.batch.events.contains(&Event::ScanStatus {
        scan: SCAN.into(),
        offline: true
    }));
    assert_eq!(
        err(&act(&mut core, 1, Action::Accept)),
        &CommandError::Offline { scan: SCAN.into() }
    );
    assert_eq!(
        err(&command(
            &mut core,
            Command::Undo {
                frame: FrameId::for_index(1),
                only: None,
            }
        )),
        &CommandError::Offline { scan: SCAN.into() }
    );
    // Its metadata can still be edited (FR-LIB-11).
    ok(command(
        &mut core,
        Command::UpdateRollMeta {
            roll: ROLL.into(),
            patch: RollPatch {
                notes: Some("drive B".into()),
                ..Default::default()
            },
        },
    ));
}

#[test]
fn a_frames_setting_changes_it_and_opens_it_again() {
    let mut core = converted(2);
    ok(act(&mut core, 1, Action::Accept));
    let out = ok(act(&mut core, 1, control(Control::Rotate, cycle(true))));
    assert_eq!(
        out.response.outcome,
        Outcome::Ok(Reply::Changed { frames: 1 })
    );
    let f = &frames(&mut core)[0];
    assert_eq!(
        (f.geometry.rotate90, f.state),
        (1, FrameState::Corrected),
        "turned, and no longer accepted (FR-LAB-07)"
    );
    assert_eq!(renders(&out).len(), 1);
    // Back at every default: auto again.
    ok(act(&mut core, 1, control(Control::Rotate, Op::Reset)));
    assert_eq!(frames(&mut core)[0].state, FrameState::Auto);
}

#[test]
fn a_drag_is_one_step_to_undo() {
    let mut core = opened(2);
    let set = |x: f32| Op::Set {
        value: ControlValue::Number(x),
    };
    let drag = |control: Control, op: Op| Action::Control {
        control,
        op,
        run: Some(RunId(1)),
    };
    // A frame's black point dragged: its first step, then the rest.
    for x in [0.02, 0.04, 0.06, 0.08] {
        ok(act(&mut core, 1, drag(Control::BlackR, set(x))));
    }
    assert!((frames(&mut core)[0].fine_tune.black[0] - 0.08).abs() < 1e-6);
    ok(command(
        &mut core,
        Command::Undo {
            frame: FrameId::for_index(1),
            only: None,
        },
    ));
    assert_eq!(
        frames(&mut core)[0].fine_tune.black,
        [0.0; 3],
        "the whole drag undone"
    );
    // The variant's clip point dragged.
    ok(act(&mut core, 1, drag(Control::ClipLow, set(0.5))));
    ok(act(&mut core, 2, drag(Control::ClipLow, set(1.0))));
    ok(command(
        &mut core,
        Command::Undo {
            frame: FrameId::for_index(1),
            only: None,
        },
    ));
    assert!((variant_view(&mut core).levels.clip_low - 0.001).abs() < 1e-7);
}

#[test]
fn a_run_of_steps_is_one_step_to_undo() {
    let mut core = opened(2);
    let run = |up: bool| Action::Step {
        control: LabControl::D,
        direction: if up {
            Direction::Increase
        } else {
            Direction::Decrease
        },
        coarse: false,
        run: Some(RunId(1)),
    };
    // W held: its first step, then the rest of the run, S among them.
    for up in [true, true, true, false, true] {
        ok(act(&mut core, 1, run(up)));
    }
    assert_eq!(frames(&mut core)[0].lab.d, 3);
    let undo = |core: &mut Core| {
        ok(command(
            core,
            Command::Undo {
                frame: FrameId::for_index(1),
                only: None,
            },
        ))
    };
    undo(&mut core);
    assert_eq!(frames(&mut core)[0].lab.d, 0, "the whole run undone");
    ok(command(
        &mut core,
        Command::Redo {
            frame: FrameId::for_index(1),
            only: None,
        },
    ));
    assert_eq!(frames(&mut core)[0].lab.d, 3, "and redone");
    // A run after another change is its own: undoing it leaves that change.
    ok(act(&mut core, 1, step(LabControl::C, true)));
    ok(act(&mut core, 1, run(true)));
    ok(act(&mut core, 1, run(true)));
    undo(&mut core);
    assert_eq!(
        (frames(&mut core)[0].lab.d, frames(&mut core)[0].lab.c),
        (3, 1)
    );
}

/// #358: a run's first step that changes nothing leaves its next step a change of its own.
#[test]
fn a_run_amends_only_the_change_it_made() {
    let mut core = opened(1);
    let set = |x: f32| Op::Set {
        value: ControlValue::Number(x),
    };
    let drag = |x: f32| Action::Control {
        control: Control::BlackR,
        op: set(x),
        run: Some(RunId(7)),
    };
    ok(act(&mut core, 1, step(LabControl::C, true)));
    ok(act(&mut core, 1, drag(0.0)));
    ok(act(&mut core, 1, drag(0.02)));
    ok(command(
        &mut core,
        Command::Undo {
            frame: FrameId::for_index(1),
            only: None,
        },
    ));
    let f = &frames(&mut core)[0];
    assert_eq!((f.fine_tune.black[0], f.lab.c), (0.0, 1));
}

/// #358: Edit's modes undo their own step by its run, never a sidebar change made since.
#[test]
fn an_undo_by_run_takes_only_that_runs_change() {
    let mut core = opened(1);
    let run = Some(RunId(3));
    ok(act(
        &mut core,
        1,
        Action::Step {
            control: LabControl::D,
            direction: Direction::Increase,
            coarse: false,
            run,
        },
    ));
    ok(act(&mut core, 1, step(LabControl::C, true)));
    let undo = |core: &mut Core| {
        ok(command(
            core,
            Command::Undo {
                frame: FrameId::for_index(1),
                only: run.map(Only::Run),
            },
        ))
    };
    assert_eq!(
        undo(&mut core).response.outcome,
        Outcome::Ok(Reply::Nothing)
    );
    assert_eq!(
        (frames(&mut core)[0].lab.d, frames(&mut core)[0].lab.c),
        (1, 1)
    );
    ok(command(
        &mut core,
        Command::Undo {
            frame: FrameId::for_index(1),
            only: None,
        },
    ));
    undo(&mut core);
    assert_eq!(
        (frames(&mut core)[0].lab.d, frames(&mut core)[0].lab.c),
        (0, 0)
    );
}

#[test]
fn levels_lock_at_the_last_render() {
    let mut core = opened(1);
    let lock = control(
        Control::Levels,
        Op::Set {
            value: ControlValue::Text("locked".into()),
        },
    );
    assert_eq!(
        err(&act(&mut core, 1, lock.clone())),
        &CommandError::NotRendered
    );
    let levels = Levels {
        lo: [0.1, 0.2, 0.3],
        hi: [1.1, 1.2, 1.3],
    };
    let rev = changed_frames(&ok(act(&mut core, 1, step(LabControl::D, true))))[0].rev;
    let stats = RenderStats {
        levels: Some(levels),
        ..stats(0.0)
    };
    ok(core.handle(Input::Fact(Fact::Rendered {
        scan: SCAN.into(),
        variant: VariantId::first(),
        frame: FrameId::for_index(1),
        rev,
        stats,
        capture: [6000, 4000],
    })));
    ok(act(&mut core, 1, lock));
    assert_eq!(frames(&mut core)[0].levels, Some(levels));
}

#[test]
fn colour_and_the_fine_tune_reset_on_their_own() {
    let mut core = opened(1);
    ok(act(&mut core, 1, step(LabControl::D, true)));
    ok(act(&mut core, 1, step(LabControl::C, true)));
    ok(act(&mut core, 1, step(LabControl::Y, false)));
    ok(act(
        &mut core,
        1,
        control(
            Control::WhiteG,
            Op::Set {
                value: ControlValue::Number(0.2),
            },
        ),
    ));
    ok(act(&mut core, 1, Action::ResetColour));
    let f = &frames(&mut core)[0];
    assert_eq!((f.lab.d, f.lab.c, f.lab.y), (1, 0, 0), "D stays");
    ok(act(&mut core, 1, Action::ResetFineTune));
    assert!(frames(&mut core)[0].fine_tune.is_zero());
    ok(command(
        &mut core,
        Command::Undo {
            frame: FrameId::for_index(1),
            only: None,
        },
    ));
    assert_eq!(
        frames(&mut core)[0].fine_tune.white,
        [0.2; 3],
        "one undo brings the points back"
    );
}

#[test]
fn ctrl_backspace_resets_the_corrections_and_keeps_the_geometry() {
    let mut core = opened(1);
    ok(act(&mut core, 1, step(LabControl::M, true)));
    ok(act(
        &mut core,
        1,
        control(
            Control::WhiteR,
            Op::Set {
                value: ControlValue::Number(-0.05),
            },
        ),
    ));
    ok(act(&mut core, 1, control(Control::Flip, cycle(true))));
    ok(act(&mut core, 1, Action::ResetCorrections));
    let f = &frames(&mut core)[0];
    assert_eq!(
        (f.lab.m, f.fine_tune.is_zero(), f.geometry.flip),
        (0, true, true)
    );
}

/// Whether an input asked for the roll's analysis.
fn analyses(out: &Output) -> bool {
    out.effects
        .iter()
        .any(|e| matches!(e, Effect::Analyse { .. }))
}

/// #470: framing a frame by hand renders it alone; the roll's levels don't follow it (FR-LVL-05).
#[test]
fn framing_a_frame_leaves_the_roll_as_it_is() {
    let mut core = opened(3);
    for c in [
        Control::Straighten,
        Control::Rotate,
        Control::Flip,
        Control::Perspective,
    ] {
        let out = ok(act(&mut core, 2, control(c, nudge(true))));
        assert!(!analyses(&out), "{c:?}");
        let rendered: Vec<FrameId> = out
            .effects
            .iter()
            .flat_map(|e| match e {
                Effect::Render { frames, .. } => frames.iter().map(|f| f.frame.clone()).collect(),
                _ => vec![],
            })
            .collect();
        assert_eq!(rendered, [FrameId::for_index(2)], "{c:?}");
    }
    let framed = frames(&mut core)[1].geometry.clone();
    assert!(framed.straighten != 0.0 && framed.flip && framed.rotate90 != 0);
    // Skipping one still analyses the roll, which sees the framed frame as it lies.
    let out = ok(act(&mut core, 3, Action::ToggleSkip));
    let Some(Effect::Analyse { frames, .. }) = out
        .effects
        .iter()
        .find(|e| matches!(e, Effect::Analyse { .. }))
    else {
        panic!("an analysis")
    };
    assert_eq!(frames[1].geometry, framed.for_roll());
    assert_eq!(frames[1].geometry, Default::default());
}

#[test]
fn the_crop_and_the_corners_are_set_in_their_views() {
    let mut core = opened(1);
    let crop = Crop {
        x: 0.1,
        y: 0.1,
        w: 0.5,
        h: 0.5,
    };
    assert_eq!(
        err(&act(&mut core, 1, Action::SetCrop { crop })),
        &CommandError::NoCapture
    );
    let rev = changed_frames(&ok(act(&mut core, 1, step(LabControl::D, true))))[0].rev;
    ok(core.handle(Input::Fact(Fact::Rendered {
        scan: SCAN.into(),
        variant: VariantId::first(),
        frame: FrameId::for_index(1),
        rev,
        stats: stats(0.0),
        capture: [6000, 4000],
    })));
    let out = ok(act(&mut core, 1, Action::SetCrop { crop }));
    assert!(
        !analyses(&out),
        "the roll's levels don't follow the crop (FR-LVL-05)"
    );
    let c = frames(&mut core)[0].geometry.crop.expect("a crop");
    assert!(
        (c.w / c.h - 1.0).abs() < 1e-3 && c.w <= 0.5 + 1e-6,
        "kept at 3:2 in pixels: {c:?}"
    );
    let out = ok(act(
        &mut core,
        1,
        Action::PlaceCorners {
            corners: [[0.1, 0.1], [0.9, 0.1], [0.9, 0.9], [0.1, 0.9]],
        },
    ));
    assert!(analyses(&out), "they follow its corners (FR-LVL-06)");
    let g = frames(&mut core)[0].geometry.clone();
    assert_eq!(
        g.corners.map(|c| (c.origin, c.points[2])),
        Some((CornerOrigin::Placed, [5400.0, 3600.0]))
    );
    assert_eq!(g.crop, None, "a new frame: its largest crop");
}

#[test]
fn opening_a_scan_finds_its_frames_again() {
    let mut core = opened(2);
    ok(command(&mut core, Command::CloseScan));
    let out = ok(command(
        &mut core,
        Command::OpenScan {
            scan: SCAN.into(),
            variant: VariantId::first(),
        },
    ));
    assert!(
        out.effects
            .iter()
            .any(|e| matches!(e, Effect::Analyse { .. })),
        "detection again, from the cache"
    );
}

#[test]
fn a_crop_and_corners_drawn_on_screen_land_where_they_were_drawn() {
    let (mut core, analysed) = opening(1);
    let fit_holding = |core: &mut Core, crop, hold| match command(
        core,
        Command::FitCrop {
            frame: FrameId::for_index(1),
            crop,
            hold,
            drawn_in: None,
        },
    )
    .response
    .outcome
    {
        Outcome::Ok(Reply::Crop { crop, .. }) => crop,
        other => panic!("{other:?}"),
    };
    let fit = |core: &mut Core, crop| fit_holding(core, crop, CropHold::Centre);
    assert_eq!(
        err(&command(
            &mut core,
            Command::FitCrop {
                frame: FrameId::for_index(1),
                crop: None,
                hold: CropHold::Centre,
                drawn_in: None
            }
        )),
        &CommandError::NoCapture
    );
    let rev = changed_frames(&ok(act(&mut core, 1, step(LabControl::D, true))))[0].rev;
    ok(core.handle(Input::Fact(Fact::Rendered {
        scan: SCAN.into(),
        variant: VariantId::first(),
        frame: FrameId::for_index(1),
        rev,
        stats: stats(0.0),
        capture: [6000, 4000],
    })));
    // Detection: the layout says where it found the frame.
    let found = Corners {
        points: [
            [300.0, 200.0],
            [5700.0, 200.0],
            [5700.0, 3800.0],
            [300.0, 3800.0],
        ],
        origin: CornerOrigin::Detected,
    };
    detected(&mut core, analysed, 1, found);
    let layout = frame_views(&mut core)[0].layout.clone().expect("rendered");
    assert_eq!(
        layout.detected,
        Some([[0.05, 0.05], [0.95, 0.05], [0.95, 0.95], [0.05, 0.95]])
    );
    assert_eq!(
        fit(&mut core, None),
        layout.crop,
        "none: the largest, as the frame has it"
    );
    // A draft drawn in the frame view, fitted and set, is where the view shows the crop.
    let draft = fit(
        &mut core,
        Some(Crop {
            x: 0.3,
            y: 0.2,
            w: 0.45,
            h: 0.3,
        }),
    );
    // Moved past the picture's edge, it keeps its size (#68).
    let moved = fit_holding(
        &mut core,
        Some(Crop {
            x: draft.x + 0.5,
            ..draft
        }),
        CropHold::Size,
    );
    assert!(
        (moved.w - draft.w).abs() < 1e-5 && (moved.x + moved.w - 1.0).abs() < 1e-5,
        "{draft:?} → {moved:?}"
    );
    ok(act(&mut core, 1, Action::SetCrop { crop: draft }));
    let shown = frame_views(&mut core)[0]
        .layout
        .clone()
        .expect("rendered")
        .crop;
    for (a, b) in [
        (draft.x, shown.x),
        (draft.y, shown.y),
        (draft.w, shown.w),
        (draft.h, shown.h),
    ] {
        assert!((a - b).abs() < 1e-5, "{draft:?} vs {shown:?}");
    }
    // Corners placed in the capture view are where it shows them; detection is still known.
    let placed = [[0.1, 0.12], [0.88, 0.1], [0.9, 0.9], [0.11, 0.87]];
    ok(act(&mut core, 1, Action::PlaceCorners { corners: placed }));
    let layout = frame_views(&mut core)[0].layout.clone().expect("rendered");
    for (a, b) in layout.corners.iter().flatten().zip(placed.iter().flatten()) {
        assert!((a - b).abs() < 1e-6, "{:?} vs {placed:?}", layout.corners);
    }
    assert!(layout.detected.is_some());
}

/// A frame of a 6000 × 4000 capture, rendered, so its layout is known.
fn rendered_capture(core: &mut Core, frame: u32) {
    let rev = frame_views(core)[frame as usize - 1].rev;
    ok(core.handle(Input::Fact(Fact::Rendered {
        scan: SCAN.into(),
        variant: VariantId::first(),
        frame: FrameId::for_index(frame),
        rev,
        stats: stats(0.0),
        capture: [6000, 4000],
    })));
}

#[test]
fn the_edges_detection_found_show_in_the_capture_view() {
    // FR-GEO-09: where corners moved by hand can be fitted, as the UI draws them.
    let (mut core, analysed) = opening(1);
    rendered_capture(&mut core, 1);
    let found = Corners {
        points: [
            [300.0, 200.0],
            [5700.0, 200.0],
            [5700.0, 3800.0],
            [300.0, 3800.0],
        ],
        origin: CornerOrigin::Detected,
    };
    let mut edges: Edges = Default::default();
    edges[0] = vec![
        [[0.0, 200.0], [6000.0, 200.0]],
        [[0.0, 80.0], [6000.0, 40.0]],
    ];
    edges[3] = vec![[[300.0, 0.0], [300.0, 4000.0]]];
    detected_with(&mut core, analysed, 1, found, edges.clone());
    let shown = frame_views(&mut core)[0]
        .layout
        .clone()
        .expect("rendered")
        .edges;
    assert_eq!(
        shown[0],
        vec![[[0.0, 0.05], [1.0, 0.05]], [[0.0, 0.02], [1.0, 0.01]]]
    );
    assert_eq!(shown[3], vec![[[0.05, 0.0], [0.05, 1.0]]]);
    assert!(shown[1].is_empty() && shown[2].is_empty());
    // New edges alone, the corners as they were: the frame shows them.
    edges[1] = vec![[[5700.0, 0.0], [5700.0, 4000.0]]];
    let out = detected_with(&mut core, analysed, 1, found, edges);
    assert_eq!(
        changed_frames(&out)[0]
            .layout
            .as_ref()
            .expect("rendered")
            .edges[1],
        vec![[[0.95, 0.0], [0.95, 1.0]]]
    );
}

/// The corners mode's draft fitted (FR-GEO-09), or why not.
fn fit_corners(
    core: &mut Core,
    corners: [[f32; 2]; 4],
    hold: CornersHold,
    how: CornersFit,
) -> Output {
    command(
        core,
        Command::FitCorners {
            frame: FrameId::for_index(1),
            corners,
            hold,
            how,
        },
    )
}

fn fitted(out: &Output) -> [[f32; 2]; 4] {
    match &out.response.outcome {
        Outcome::Ok(Reply::Corners { corners }) => *corners,
        other => panic!("{other:?}"),
    }
}

fn near(a: [[f32; 2]; 4], b: [[f32; 2]; 4]) -> bool {
    a.iter()
        .flatten()
        .zip(b.iter().flatten())
        .all(|(x, y)| (x - y).abs() < 1e-4)
}

#[test]
fn corners_let_go_near_an_edge_go_onto_it_and_nowhere_else() {
    let (mut core, analysed) = opening(1);
    // The frame's sides on lines at 600 and 5400 across, 400 and 3600 down; the rebate's at 200.
    let frame = [[0.1, 0.1], [0.9, 0.1], [0.9, 0.9], [0.1, 0.9]];
    let snap = CornersFit::Snap { tolerance: 0.001 };
    let top = CornersHold::Side { side: 0 };
    assert_eq!(
        err(&fit_corners(&mut core, frame, top, snap)),
        &CommandError::NoCapture
    );
    rendered_capture(&mut core, 1);
    let found = Corners {
        points: [
            [600.0, 400.0],
            [5400.0, 400.0],
            [5400.0, 3600.0],
            [600.0, 3600.0],
        ],
        origin: CornerOrigin::Unsure,
    };
    let edges: Edges = [
        vec![
            [[0.0, 400.0], [6000.0, 400.0]],
            [[0.0, 200.0], [6000.0, 200.0]],
        ],
        vec![[[5400.0, 0.0], [5400.0, 4000.0]]],
        vec![[[0.0, 3600.0], [6000.0, 3600.0]]],
        vec![[[600.0, 0.0], [600.0, 4000.0]]],
    ];
    detected_with(&mut core, analysed, 1, found, edges);
    let before = frames(&mut core);
    // The top let go 4 px below its edge (4000 px down: 0.001): onto it.
    let dropped = [[0.1, 0.101], [0.9, 0.101], [0.9, 0.9], [0.1, 0.9]];
    let out = fit_corners(&mut core, dropped, top, snap);
    assert!(near(fitted(&out), frame), "{:?}", fitted(&out));
    // 8 px below it, past the tolerance (6 px of 6000): where the hand let go.
    let far = [[0.1, 0.102], [0.9, 0.102], [0.9, 0.9], [0.1, 0.9]];
    assert_eq!(fitted(&fit_corners(&mut core, far, top, snap)), far);
    // A corner: both its sides onto their edges.
    let corner = [[0.1, 0.1], [0.9, 0.1], [0.9006, 0.9008], [0.1, 0.9]];
    let out = fit_corners(&mut core, corner, CornersHold::Corner { corner: 2 }, snap);
    assert!(near(fitted(&out), frame), "{:?}", fitted(&out));
    // Free: where the hand put them, inside the capture.
    let past = [[-0.2, 0.1], [0.9, 0.1], [0.9, 0.9], [0.1, 0.9]];
    assert_eq!(
        fitted(&fit_corners(
            &mut core,
            past,
            CornersHold::Corner { corner: 0 },
            CornersFit::Free
        ))[0],
        [0.0, 0.1]
    );
    // The top steps out to the rebate's edge, then no further; in again, back.
    let next = |core: &mut Core, q, outward| {
        fitted(&fit_corners(core, q, top, CornersFit::Next { outward }))
    };
    let out = next(&mut core, frame, true);
    assert!(
        near(out, [[0.1, 0.05], [0.9, 0.05], [0.9, 0.9], [0.1, 0.9]]),
        "{out:?}"
    );
    assert_eq!(next(&mut core, out, true), out);
    assert!(near(next(&mut core, out, false), frame));
    assert_eq!(next(&mut core, frame, false), frame, "no edge inside it");
    // A dry run: the frame is as it was, and nothing renders.
    let out = fit_corners(&mut core, dropped, top, snap);
    assert!(out.effects.is_empty() && out.batch.events.is_empty());
    assert_eq!(frames(&mut core), before);
}

#[test]
fn corners_fit_in_the_capture_view_however_the_frame_is_turned() {
    // The capture view shows the RAW as captured: turns, flip and mirror change nothing there.
    let (mut core, analysed) = opening(1);
    rendered_capture(&mut core, 1);
    let found = Corners {
        points: [
            [600.0, 400.0],
            [5400.0, 400.0],
            [5400.0, 3600.0],
            [600.0, 3600.0],
        ],
        origin: CornerOrigin::Detected,
    };
    let mut edges: Edges = Default::default();
    edges[1] = vec![
        [[5400.0, 0.0], [5400.0, 4000.0]],
        [[5700.0, 0.0], [5700.0, 4000.0]],
    ];
    detected_with(&mut core, analysed, 1, found, edges);
    let frame = [[0.1, 0.1], [0.9, 0.1], [0.9, 0.9], [0.1, 0.9]];
    let right = CornersHold::Side { side: 1 };
    let out = CornersFit::Next { outward: true };
    let plain = fitted(&fit_corners(&mut core, frame, right, out));
    assert!(
        near(plain, [[0.1, 0.1], [0.95, 0.1], [0.95, 0.9], [0.1, 0.9]]),
        "{plain:?}"
    );
    ok(act(&mut core, 1, control(Control::Rotate, cycle(true))));
    ok(act(&mut core, 1, control(Control::Flip, cycle(true))));
    rendered_capture(&mut core, 1);
    assert_eq!(fitted(&fit_corners(&mut core, frame, right, out)), plain);
    ok(command(
        &mut core,
        Command::FlipScan {
            frame: FrameId::for_index(1),
        },
    ));
    rendered_capture(&mut core, 1);
    assert_eq!(fitted(&fit_corners(&mut core, frame, right, out)), plain);
}

#[test]
fn copy_and_paste_by_group() {
    let mut core = opened(3);
    assert_eq!(
        err(&command(
            &mut core,
            Command::Paste {
                frames: vec![FrameId::for_index(2)],
                groups: None
            }
        )),
        &CommandError::NothingCopied
    );
    ok(act(&mut core, 1, step(LabControl::Y, true)));
    ok(act(&mut core, 1, control(Control::Straighten, nudge(true))));
    let copied = |out: &Output| {
        event_of(out, |e| {
            if let Event::Clipboard { copied } = e {
                Some((copied.index, copied.steps.y, copied.groups.clone()))
            } else {
                None
            }
        })
    };
    let out = ok(command(
        &mut core,
        Command::CopySettings {
            frame: FrameId::for_index(1),
        },
    ));
    assert_eq!(
        copied(&out),
        Some((1, 1, PasteGroup::ALL.to_vec())),
        "what the paste dialog shows"
    );
    let two_three = vec![FrameId::for_index(2), FrameId::for_index(3)];
    let out = ok(command(
        &mut core,
        Command::Paste {
            frames: two_three.clone(),
            groups: Some(vec![PasteGroup::Lab]),
        },
    ));
    assert_eq!(
        out.response.outcome,
        Outcome::Ok(Reply::Changed { frames: 2 })
    );
    assert_eq!(
        copied(&out),
        Some((1, 1, vec![PasteGroup::Lab])),
        "the groups a plain paste takes now"
    );
    let f = frames(&mut core);
    assert_eq!(
        (f[1].lab.y, f[1].geometry.straighten),
        (1, 0.0),
        "the Lab steps only"
    );
    // The next paste takes the last choice of groups; undo takes it back from both.
    ok(command(
        &mut core,
        Command::Undo {
            frame: FrameId::for_index(3),
            only: None,
        },
    ));
    assert!(frames(&mut core)[1..].iter().all(|f| f.lab.y == 0));
    ok(command(
        &mut core,
        Command::Paste {
            frames: two_three,
            groups: None,
        },
    ));
    assert!(frames(&mut core)[1..]
        .iter()
        .all(|f| f.lab.y == 1 && f.geometry.straighten == 0.0));
}

#[test]
fn sync_takes_a_frames_settings_to_others_as_one_change_and_leaves_the_clipboard() {
    let mut core = opened(4);
    ok(act(&mut core, 1, step(LabControl::D, true)));
    ok(act(&mut core, 1, step(LabControl::C, false)));
    let others: Vec<FrameId> = (2..=4).map(FrameId::for_index).collect();
    let out = ok(command(
        &mut core,
        Command::Sync {
            from: FrameId::for_index(1),
            frames: others.clone(),
            groups: None,
        },
    ));
    assert_eq!(
        out.response.outcome,
        Outcome::Ok(Reply::Changed { frames: 3 })
    );
    assert!(
        !out.batch
            .events
            .iter()
            .any(|e| matches!(e, Event::Clipboard { .. })),
        "nothing copied"
    );
    assert!(frames(&mut core)
        .iter()
        .all(|f| (f.lab.d, f.lab.c, f.state) == (1, -1, FrameState::Corrected)));
    assert_eq!(
        err(&command(
            &mut core,
            Command::Paste {
                frames: others,
                groups: None
            }
        )),
        &CommandError::NothingCopied
    );
    ok(command(
        &mut core,
        Command::Undo {
            frame: FrameId::for_index(4),
            only: None,
        },
    ));
    assert!(
        frames(&mut core)[1..]
            .iter()
            .all(|f| f.lab == LabCorrection::default()),
        "one undo for the three"
    );
}

#[test]
fn crop_and_rotation_go_to_the_frames_asked_and_land_on_each_ones_picture() {
    // Frames 2 and 3 found elsewhere on their captures; frame 1 cropped, turned and flipped.
    let crop = halid_core::geometry::Crop {
        x: 0.1,
        y: 0.05,
        w: 0.7,
        h: 0.8,
    };
    let (mut core, rev) = opening_with(3, |v| {
        let g = &mut v.frame_mut(&FrameId::for_index(1)).unwrap().geometry;
        (g.crop, g.straighten, g.rotate90, g.flip) = (Some(crop), 1.5, 1, true);
    });
    detected(&mut core, rev, 2, corners(40.0, CornerOrigin::Detected));
    detected(&mut core, rev, 3, corners(80.0, CornerOrigin::Detected));
    let out = ok(command(
        &mut core,
        Command::ApplyGeometry {
            from: FrameId::for_index(1),
            frames: (2..=3).map(FrameId::for_index).collect(),
        },
    ));
    assert_eq!(
        out.response.outcome,
        Outcome::Ok(Reply::Changed { frames: 2 })
    );
    let f = frames(&mut core);
    for (i, x) in [(1, 40.0), (2, 80.0)] {
        let g = &f[i].geometry;
        assert_eq!(
            (g.crop, g.straighten, g.rotate90, g.flip),
            (Some(crop), 1.5, 1, true),
            "frame {}",
            i + 1
        );
        assert_eq!(
            g.corners.map(|c| c.points[0][0]),
            Some(x),
            "its own corners: the crop is a share of its own frame"
        );
        assert_eq!(f[i].state, FrameState::Corrected);
    }
    // Undone from the frame it was made from, as from any of them.
    ok(command(
        &mut core,
        Command::Undo {
            frame: FrameId::for_index(1),
            only: None,
        },
    ));
    assert!(
        frames(&mut core)[1..]
            .iter()
            .all(|f| f.geometry.crop.is_none() && f.geometry.straighten == 0.0),
        "one undo"
    );
    assert_eq!(
        frames(&mut core)[0].geometry.crop,
        Some(crop),
        "the source keeps its own"
    );
}

#[test]
fn pick_neutral_sets_whole_colour_steps_and_keeps_the_density() {
    let mut core = opened(1);
    // Red reads 0.1 above the others: +C to bring it down.
    let sampled = |core: &mut Core| {
        core.handle(Input::Fact(Fact::NeutralSampled {
            scan: SCAN.into(),
            variant: VariantId::first(),
            frame: FrameId::for_index(1),
            n: [0.6, 0.5, 0.5],
            apply: true,
        }))
    };
    ok(sampled(&mut core));
    let lab = frames(&mut core)[0].lab;
    // n − mean: +0.067 on red, −0.033 on green and blue; a step moves N by 0.02/g = 0.0064.
    assert_eq!((lab.c, lab.m, lab.y, lab.d), (10, -5, -5, 0));
    ok(command(
        &mut core,
        Command::Undo {
            frame: FrameId::for_index(1),
            only: None,
        },
    ));
    assert_eq!(
        frames(&mut core)[0].lab,
        LabCorrection::default(),
        "one undo"
    );
    ok(command(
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
        err(&sampled(&mut core)),
        &CommandError::Inactive {
            control: LabControl::C
        },
        "not on B&W"
    );
}

#[test]
fn a_neutral_picked_on_another_variant_changes_it_without_a_word_to_the_view() {
    let mut core = opened(1);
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
            variant: other,
        },
    ));
    let out = ok(core.handle(Input::Fact(Fact::NeutralSampled {
        scan: SCAN.into(),
        variant: VariantId::first(),
        frame: FrameId::for_index(1),
        n: [0.6, 0.5, 0.5],
        apply: true,
    })));
    assert_eq!(
        out.response.outcome,
        Outcome::Ok(Reply::Changed { frames: 1 })
    );
    assert!(
        changed_frames(&out).is_empty(),
        "the view shows the open variant's frames"
    );
    ok(command(
        &mut core,
        Command::OpenScan {
            scan: SCAN.into(),
            variant: VariantId::first(),
        },
    ));
    assert_eq!(
        frames(&mut core)[0].lab.c,
        10,
        "the variant it was picked on changed"
    );
}

#[test]
fn the_base_eyedropper_takes_the_rebate_only() {
    let mut core = opened(3);
    let sampled = |core: &mut Core, on| {
        core.handle(Input::Fact(Fact::BaseSampled {
            scan: SCAN.into(),
            variant: VariantId::first(),
            frame: FrameId::for_index(2),
            on,
            base: Some([0.8, 0.45, 0.25]),
            apply: true,
        }))
    };
    assert_eq!(
        err(&sampled(&mut core, Surface::Image)),
        &CommandError::NotOnRebate { on: Surface::Image }
    );
    let out = ok(sampled(&mut core, Surface::Rebate));
    assert_eq!(renders(&out).len(), 3, "every frame's base");
    let base = variant_view(&mut core).base;
    assert_eq!(
        (base.mode, base.rgb, base.frame),
        (BaseMode::Manual, Some([0.8, 0.45, 0.25]), Some(2))
    );
    ok(command(
        &mut core,
        Command::Undo {
            frame: FrameId::for_index(1),
            only: None,
        },
    ));
    assert_eq!(variant_view(&mut core).base.mode, BaseMode::Auto);
}

#[test]
fn the_views_carry_each_controls_value() {
    let mut core = opened(1);
    let out = ok(act(&mut core, 1, control(Control::Flip, cycle(true))));
    assert_eq!(
        changed_frames(&out)[0].controls.get(&Control::Flip),
        Some(&ControlValue::Toggle(true))
    );
    assert_eq!(
        variant_view(&mut core).controls.get(&Control::LevelsFrom),
        Some(&ControlValue::Text("roll".into()))
    );
    // A preference, changed by its control.
    let out = ok(command(
        &mut core,
        Command::SetPreference {
            control: Control::CoarseMultiplier,
            op: nudge(true),
        },
    ));
    let controls = event_of(&out, |e| {
        if let Event::Preferences { controls, .. } = e {
            Some(controls.clone())
        } else {
            None
        }
    })
    .unwrap();
    assert_eq!(
        controls.get(&Control::CoarseMultiplier),
        Some(&ControlValue::Text("8".into()))
    );
    assert_eq!(
        err(&command(
            &mut core,
            Command::SetPreference {
                control: Control::Flip,
                op: Op::Reset
            }
        )),
        &CommandError::WrongScope {
            control: Control::Flip,
            scope: Scope::Frame
        }
    );
}

#[test]
fn the_samplers_can_look_without_changing_anything() {
    let mut core = opened(1);
    let before = frames(&mut core);
    let out = ok(core.handle(Input::Fact(Fact::NeutralSampled {
        scan: SCAN.into(),
        variant: VariantId::first(),
        frame: FrameId::for_index(1),
        n: [0.6, 0.5, 0.5],
        apply: false,
    })));
    assert_eq!(
        out.response.outcome,
        Outcome::Ok(Reply::NeutralPicked {
            steps: LabCorrection {
                c: 10,
                m: -5,
                y: -5,
                ..Default::default()
            }
        })
    );
    let out = ok(core.handle(Input::Fact(Fact::BaseSampled {
        scan: SCAN.into(),
        variant: VariantId::first(),
        frame: FrameId::for_index(1),
        on: Surface::Image,
        base: Some([0.5; 3]),
        apply: false,
    })));
    assert_eq!(
        out.response.outcome,
        Outcome::Ok(Reply::BaseProbed {
            on: Surface::Image,
            base: Some([0.5; 3])
        }),
        "not used: no refusal"
    );
    assert!(out.effects.is_empty());
    assert_eq!(frames(&mut core), before);
    assert_eq!(variant_view(&mut core).base.mode, BaseMode::Auto);
}

fn offers_flip(out: &Output) -> bool {
    out.batch.events.iter().any(|e| {
        matches!(
            e,
            Event::Suggested {
                suggestion: Suggestion::FlipScan { .. }
            }
        )
    })
}

/// Each frame's turns as its view shows them, the scan's half turn in them (FR-GEO-12).
fn shown_turns(core: &mut Core) -> Vec<i32> {
    for view in frame_views(core) {
        ok(core.handle(Input::Fact(Fact::Rendered {
            scan: SCAN.into(),
            variant: VariantId::first(),
            frame: view.id,
            rev: view.rev,
            stats: stats(0.0),
            capture: [6000, 4000],
        })));
    }
    frame_views(core)
        .iter()
        .map(|f| f.layout.as_ref().expect("rendered").turn.rotate90)
        .collect()
}

fn upside_down(core: &mut Core) -> bool {
    let out = command(core, Command::Snapshot);
    event_of(&out, |e| match e {
        Event::ScanOpened { snapshot } => Some(snapshot.scan.upside_down),
        _ => None,
    })
    .expect("a scan is open")
}

fn looks(out: &Output) -> Vec<(FrameId, String)> {
    renders(out)
        .iter()
        .map(|r| (r.frame.clone(), r.look.clone()))
        .collect()
}

#[test]
fn turning_the_whole_scan_turns_every_frame_keeps_its_own_turns_and_undoes_as_one() {
    let mut core = opened(3);
    let f = FrameId::for_index;
    // Frame 2 turned by hand, frame 3 flipped.
    ok(act(&mut core, 2, control(Control::Rotate, cycle(true))));
    ok(act(&mut core, 3, control(Control::Flip, cycle(true))));
    let before = frames(&mut core);
    assert_eq!(shown_turns(&mut core), [0, 1, 0]);
    let out = ok(command(&mut core, Command::TurnScan { frame: f(1) }));
    assert!(matches!(
        out.response.outcome,
        Outcome::Ok(Reply::Changed { frames: 3 })
    ));
    assert!(writes(&out).contains(&DocRef::Scan { scan: SCAN.into() }));
    assert_eq!(looks(&out).len(), 3, "every frame renders again");
    assert!(upside_down(&mut core));
    assert_eq!(
        shown_turns(&mut core),
        [2, 3, 2],
        "every frame turns, on top of its own turns"
    );
    assert_eq!(shown_flipped(&mut core), [false, false, true]);
    assert_eq!(
        frames(&mut core),
        before,
        "each frame keeps its own turns, flip, crop, corners and state"
    );
    // One undo takes it back, from the frame it was made on; redo brings it again.
    let undo = |frame| Command::Undo { frame, only: None };
    ok(command(&mut core, undo(f(1))));
    assert_eq!(shown_turns(&mut core), [0, 1, 0]);
    ok(command(
        &mut core,
        Command::Redo {
            frame: f(1),
            only: None,
        },
    ));
    assert_eq!(shown_turns(&mut core), [2, 3, 2]);
    // Turned twice, it is exactly as it was, down to the renders.
    ok(command(&mut core, Command::TurnScan { frame: f(2) }));
    assert!(!upside_down(&mut core));
    assert_eq!(frames(&mut core), before);
    assert_eq!(shown_turns(&mut core), [0, 1, 0]);
    let again = ok(command(&mut core, Command::TurnScan { frame: f(2) }));
    assert_eq!(looks(&again), looks(&out));
    // Each turn undoes, and then the turn by hand before them, in the new terms.
    for _ in 0..3 {
        ok(command(&mut core, undo(f(2))));
    }
    assert_eq!(shown_turns(&mut core), [0, 1, 0]);
    ok(command(&mut core, undo(f(2))));
    assert_eq!(shown_turns(&mut core), [0, 0, 0]);
}

#[test]
fn flipping_the_whole_scan_keeps_the_frames_flipped_by_hand_and_undoes_as_one() {
    let mut core = opened(4);
    let f = FrameId::for_index;
    // One frame flipped by hand is one loaded the other way; a second offers to flip the scan.
    assert!(!offers_flip(&ok(act(
        &mut core,
        1,
        control(Control::Flip, cycle(true))
    ))));
    assert!(offers_flip(&ok(act(
        &mut core,
        2,
        control(Control::Flip, cycle(true))
    ))));
    assert_eq!(shown_flipped(&mut core), [true, true, false, false]);
    let states: Vec<FrameState> = frames(&mut core).iter().map(|e| e.state).collect();
    let out = ok(command(&mut core, Command::FlipScan { frame: f(3) }));
    assert!(matches!(
        out.response.outcome,
        Outcome::Ok(Reply::Changed { frames: 2 })
    ));
    assert!(!offers_flip(&out));
    assert_eq!(
        shown_flipped(&mut core),
        [true; 4],
        "the frames flipped by hand keep how they look, and the rest flip"
    );
    assert!(
        frames(&mut core).iter().all(|e| !e.geometry.flip),
        "the scan's mirror does it now"
    );
    assert_eq!(
        frames(&mut core)
            .iter()
            .map(|e| e.state)
            .collect::<Vec<_>>(),
        states,
        "no frame's state changes"
    );
    // One undo takes it back, from the frame it was made on; redo brings it again.
    ok(command(
        &mut core,
        Command::Undo {
            frame: f(3),
            only: None,
        },
    ));
    assert_eq!(shown_flipped(&mut core), [true, true, false, false]);
    ok(command(
        &mut core,
        Command::Redo {
            frame: f(3),
            only: None,
        },
    ));
    assert_eq!(shown_flipped(&mut core), [true; 4]);
    // The flips by hand before it still undo, in the new terms.
    ok(command(
        &mut core,
        Command::Undo {
            frame: f(3),
            only: None,
        },
    ));
    ok(command(
        &mut core,
        Command::Undo {
            frame: f(2),
            only: None,
        },
    ));
    assert_eq!(shown_flipped(&mut core), [true, false, false, false]);
}
