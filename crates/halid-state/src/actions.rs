//! Frame actions (§5.3): a variant's frames in scan order go in, the changed frames come out.

use halid_core::geometry::{CornerOrigin, Corners};
use halid_core::model::{FrameEdit, FrameState};
use halid_core::{LabConfig, LabControl, LabCorrection, StepConvention};

use crate::contract::{Action, CommandError, Decision, Direction};
use crate::controls;

#[derive(Clone, Copy, Debug)]
pub struct Context {
    pub rules: controls::Context,
    pub steps: StepConvention,
    /// None until a render has told it.
    pub capture: Option<[u32; 2]>,
    /// The preference: corners placed by hand teach their run of the roll (FR-GEO-11).
    pub teach: bool,
}

/// The frames it changed, by position; none when nothing changed, so no undo entry is left.
pub fn apply(
    frames: &[&FrameEdit],
    at: usize,
    action: Action,
    ctx: &Context,
) -> Result<Vec<(usize, FrameEdit)>, CommandError> {
    let frame = frames[at];
    let open = |lab: &LabCorrection| {
        FrameEdit {
            lab: *lab,
            ..frame.clone()
        }
        .open_state()
    };
    let with = |state: FrameState, lab: LabCorrection| FrameEdit {
        state,
        lab,
        ..frame.clone()
    };
    let one = |next: FrameEdit| {
        if &next == frame {
            Vec::new()
        } else {
            vec![(at, next)]
        }
    };
    Ok(match action {
        Action::Step {
            control,
            direction,
            coarse,
            ..
        } => {
            if !control.is_active(ctx.rules.film) {
                return Err(CommandError::Inactive { control });
            }
            // A key steps in the user's convention; steps are stored in print density.
            let sign = ctx.steps.sign(control)
                * match direction {
                    Direction::Increase => 1,
                    Direction::Decrease => -1,
                };
            let mut lab = frame.lab;
            lab.step(
                control,
                sign * if coarse {
                    ctx.steps.coarse_multiplier
                } else {
                    1
                },
                ctx.rules.film,
            );
            // Accepted means signed off on exactly this, so any edit opens the frame (FR-LAB-07).
            if lab == frame.lab {
                Vec::new()
            } else {
                one(with(open(&lab), lab))
            }
        }
        Action::Accept => one(with(FrameState::Accepted, frame.lab)),
        Action::ToggleAccept => match frame.state {
            FrameState::Accepted | FrameState::Skipped => one(with(open(&frame.lab), frame.lab)),
            FrameState::Auto | FrameState::Corrected => one(with(FrameState::Accepted, frame.lab)),
        },
        Action::ToggleSkip => match frame.state {
            FrameState::Skipped => one(with(open(&frame.lab), frame.lab)),
            FrameState::Auto | FrameState::Corrected | FrameState::Accepted => {
                one(with(FrameState::Skipped, frame.lab))
            }
        },
        Action::CopyPrevious => match at.checked_sub(1) {
            Some(prev) if frames[prev].lab != frame.lab => {
                one(with(open(&frames[prev].lab), frames[prev].lab))
            }
            _ => Vec::new(),
        },
        Action::Reset => one(with(
            open(&LabCorrection::default()),
            LabCorrection::default(),
        )),
        Action::ApplyToRemaining => {
            let lab = frame.lab;
            frames
                .iter()
                .enumerate()
                .filter(|&(j, f)| {
                    j != at && !matches!(f.state, FrameState::Skipped | FrameState::Accepted)
                })
                .map(|(j, f)| {
                    (
                        j,
                        FrameEdit {
                            lab,
                            ..(*f).clone()
                        }
                        .reopen(),
                    )
                })
                .filter(|(j, next)| next != frames[*j])
                .collect()
        }
        Action::Control { control, op, .. } => {
            one(controls::apply(control, &op, frame, &ctx.rules)?)
        }
        Action::ResetCorrections => one(frame.edited(|e| {
            (e.lab, e.levels, e.fine_tune) = (Default::default(), None, Default::default())
        })),
        Action::ResetColour => {
            // B&W keeps a C-41 roll's C M Y unused, for when it goes back (FR-LAB-13).
            if !LabControl::C.is_active(ctx.rules.film) {
                return Err(CommandError::Inactive {
                    control: LabControl::C,
                });
            }
            let lab = LabCorrection {
                c: 0,
                m: 0,
                y: 0,
                ..frame.lab
            };
            one(with(open(&lab), lab))
        }
        Action::ResetFineTune => {
            one(frame.edited(|e| (e.fine_tune.black, e.fine_tune.white) = ([0.0; 3], [0.0; 3])))
        }
        Action::SetCrop { crop } => {
            let capture = ctx.capture.ok_or(CommandError::NoCapture)?;
            let resolved = frame
                .geometry
                .resolve([capture[0] as f64, capture[1] as f64], ctx.rules.optics);
            one(frame.edited(|e| e.geometry.crop = Some(resolved.crop_from_view(crop))))
        }
        Action::ResetCrop => one(frame.edited(|e| e.geometry.crop = None)),
        Action::PlaceCorners { corners } => {
            let [w, h] = ctx
                .capture
                .ok_or(CommandError::NoCapture)?
                .map(|v| v as f32);
            let points = corners.map(|[x, y]| [x.clamp(0.0, 1.0) * w, y.clamp(0.0, 1.0) * h]);
            // The crop was the old frame's: the new one starts at its largest.
            let placed = frame.edited(|e| {
                (e.geometry.corners, e.geometry.crop) = (
                    Some(Corners {
                        points,
                        origin: CornerOrigin::Placed,
                    }),
                    None,
                )
            });
            if ctx.teach {
                teaching(frames, at, placed)
            } else {
                one(placed)
            }
        }
        Action::TeachRoll => {
            let placed = frame
                .geometry
                .corners
                .is_some_and(|c| c.origin == CornerOrigin::Placed);
            if frame.geometry.teaches {
                let mut stop = frame.clone();
                stop.geometry.teaches = false;
                one(stop)
            } else if placed {
                teaching(frames, at, frame.clone())
            } else {
                Vec::new()
            }
        }
    })
}

/// Several frames at once (§5.3): the changed ones, by their place in `frames`.
pub fn decide(frames: &[&FrameEdit], decision: Decision) -> Vec<(usize, FrameEdit)> {
    let open = frames.iter().filter(|f| !f.is_skipped());
    let all_accepted = open.clone().all(|f| f.state == FrameState::Accepted);
    let all_skipped = frames.iter().all(|f| f.is_skipped());
    let next: fn(&FrameEdit) -> FrameState = match decision {
        Decision::ToggleAccept if all_accepted => |f| match f.state {
            FrameState::Skipped => f.state,
            _ => f.open_state(),
        },
        Decision::Accept | Decision::ToggleAccept => |f| match f.state {
            FrameState::Skipped => f.state,
            _ => FrameState::Accepted,
        },
        Decision::ToggleSkip if all_skipped => FrameEdit::open_state,
        Decision::ToggleSkip => |_| FrameState::Skipped,
    };
    frames
        .iter()
        .enumerate()
        .filter_map(|(j, f)| {
            let state = next(f);
            (state != f.state).then(|| {
                (
                    j,
                    FrameEdit {
                        state,
                        ..(*f).clone()
                    },
                )
            })
        })
        .collect()
}

/// One frame of a variant teaches its run (FR-GEO-11); teaching leaves a frame's state alone.
fn teaching(frames: &[&FrameEdit], at: usize, mut next: FrameEdit) -> Vec<(usize, FrameEdit)> {
    next.geometry.teaches = true;
    let before = frames
        .iter()
        .enumerate()
        .filter(|&(j, f)| j != at && f.geometry.teaches);
    let stopped = before.map(|(j, f)| {
        let mut f = (*f).clone();
        f.geometry.teaches = false;
        (j, f)
    });
    stopped
        .chain((next != *frames[at]).then_some((at, next)))
        .collect()
}

/// Pick neutral (FR-LAB-18): whole C/M/Y steps that meet the channels at their mean `N` (§8).
pub fn neutral(
    lab: LabCorrection,
    under: LabCorrection,
    n: [f32; 3],
    cfg: &LabConfig,
) -> LabCorrection {
    let gain = halid_core::print::PrintCurve::default().mid_grey_gain() as f32;
    let target = n.iter().sum::<f32>() / 3.0;
    let k = |c: usize, under: i32| ((n[c] - target) * gain / cfg.step_color).round() as i32 - under;
    LabCorrection {
        c: k(0, under.c),
        m: k(1, under.m),
        y: k(2, under.y),
        ..lab
    }
}

#[cfg(test)]
mod tests {
    use halid_core::geometry::ScanOptics;
    use halid_core::model::FilmType;
    use halid_core::Levels;

    use super::*;

    const RULES: controls::Context = controls::Context {
        film: FilmType::C41,
        rendered_levels: None,
        optics: ScanOptics {
            k1: 0.0,
            aspect: Some(1.5),
            mirrored: false,
            upside_down: false,
        },
    };
    const CTX: Context = Context {
        rules: RULES,
        steps: STEPS,
        capture: Some([6000, 4000]),
        teach: false,
    };
    const STEPS: StepConvention = StepConvention {
        coarse_multiplier: 4,
        invert_density: false,
        invert_color: false,
    };

    fn frame(state: FrameState, d: i32) -> FrameEdit {
        FrameEdit {
            state,
            lab: LabCorrection {
                d,
                ..Default::default()
            },
            ..Default::default()
        }
    }

    fn roll(states: &[FrameState]) -> Vec<FrameEdit> {
        states.iter().map(|&s| frame(s, 0)).collect()
    }

    fn run(
        frames: &[FrameEdit],
        at: usize,
        action: Action,
        ctx: &Context,
    ) -> Result<Vec<FrameEdit>, CommandError> {
        let refs: Vec<&FrameEdit> = frames.iter().collect();
        let mut out = frames.to_vec();
        for (j, f) in apply(&refs, at, action, ctx)? {
            out[j] = f;
        }
        Ok(out)
    }

    fn changed(frames: &[FrameEdit], at: usize, action: Action) -> usize {
        let refs: Vec<&FrameEdit> = frames.iter().collect();
        apply(&refs, at, action, &CTX).unwrap().len()
    }

    fn step(control: LabControl, direction: Direction, coarse: bool) -> Action {
        Action::Step {
            control,
            direction,
            coarse,
            run: None,
        }
    }

    fn states(frames: &[FrameEdit]) -> Vec<FrameState> {
        frames.iter().map(|f| f.state).collect()
    }

    use FrameState::{Accepted as ACC, Auto as AUTO, Corrected as COR, Skipped as SKIP};

    #[test]
    fn steps_mark_the_frame_corrected_and_auto_again_at_zero() {
        let fr = run(
            &roll(&[AUTO]),
            0,
            step(LabControl::D, Direction::Increase, false),
            &CTX,
        )
        .unwrap();
        assert_eq!((fr[0].lab.d, fr[0].state), (1, COR));
        let fr = run(
            &fr,
            0,
            step(LabControl::D, Direction::Decrease, false),
            &CTX,
        )
        .unwrap();
        assert_eq!((fr[0].lab.d, fr[0].state), (0, AUTO));
    }

    #[test]
    fn shift_steps_by_the_configured_multiplier() {
        let fr = run(
            &roll(&[AUTO]),
            0,
            step(LabControl::M, Direction::Decrease, true),
            &CTX,
        )
        .unwrap();
        assert_eq!(fr[0].lab.m, -4);
        let ctx = Context {
            steps: StepConvention {
                coarse_multiplier: 5,
                ..STEPS
            },
            ..CTX
        };
        assert_eq!(
            run(
                &roll(&[AUTO]),
                0,
                step(LabControl::M, Direction::Decrease, true),
                &ctx
            )
            .unwrap()[0]
                .lab
                .m,
            -5
        );
    }

    #[test]
    fn an_inverted_convention_steps_the_other_way() {
        let ctx = Context {
            steps: StepConvention {
                invert_density: true,
                ..STEPS
            },
            ..CTX
        };
        // +D lightens: stored as −1 in print density (FR-LAB-05).
        assert_eq!(
            run(
                &roll(&[AUTO]),
                0,
                step(LabControl::D, Direction::Increase, false),
                &ctx
            )
            .unwrap()[0]
                .lab
                .d,
            -1
        );
        assert_eq!(
            run(
                &roll(&[AUTO]),
                0,
                step(LabControl::C, Direction::Increase, false),
                &ctx
            )
            .unwrap()[0]
                .lab
                .c,
            1,
            "colour keeps its own"
        );
    }

    #[test]
    fn steps_clamp_and_a_step_at_the_limit_changes_nothing() {
        let at_limit = vec![FrameEdit {
            lab: LabCorrection {
                d: 40,
                k: -10,
                ..Default::default()
            },
            state: COR,
            ..Default::default()
        }];
        assert_eq!(
            changed(&at_limit, 0, step(LabControl::D, Direction::Increase, true)),
            0
        );
        assert_eq!(
            changed(
                &at_limit,
                0,
                step(LabControl::K, Direction::Decrease, false)
            ),
            0
        );
        let fr = run(
            &roll(&[AUTO]),
            0,
            step(LabControl::K, Direction::Increase, true),
            &CTX,
        )
        .unwrap();
        let fr = run(&fr, 0, step(LabControl::K, Direction::Increase, true), &CTX).unwrap();
        let fr = run(&fr, 0, step(LabControl::K, Direction::Increase, true), &CTX).unwrap();
        assert_eq!(fr[0].lab.k, 10);
    }

    #[test]
    fn editing_an_accepted_or_skipped_frame_opens_it() {
        let fr = run(
            &[frame(ACC, 1)],
            0,
            step(LabControl::C, Direction::Increase, false),
            &CTX,
        )
        .unwrap();
        assert_eq!(fr[0].state, COR, "FR-LAB-07");
        let fr = run(
            &[frame(SKIP, 0)],
            0,
            step(LabControl::D, Direction::Increase, false),
            &CTX,
        )
        .unwrap();
        assert_eq!(fr[0].state, COR);
    }

    #[test]
    fn color_steps_are_refused_on_bw() {
        let bw = Context {
            rules: controls::Context {
                film: FilmType::Bw,
                ..RULES
            },
            ..CTX
        };
        for c in [LabControl::C, LabControl::M, LabControl::Y, LabControl::S] {
            assert_eq!(
                run(&roll(&[AUTO]), 0, step(c, Direction::Increase, false), &bw),
                Err(CommandError::Inactive { control: c })
            );
        }
        assert_eq!(
            run(&roll(&[AUTO]), 0, Action::ResetColour, &bw),
            Err(CommandError::Inactive {
                control: LabControl::C
            }),
            "a C-41 roll's C M Y stay"
        );
        assert_eq!(
            run(
                &roll(&[AUTO]),
                0,
                step(LabControl::K, Direction::Increase, false),
                &bw
            )
            .unwrap()[0]
                .lab
                .k,
            1
        );
    }

    #[test]
    fn accept_works_from_any_state_in_place() {
        assert_eq!(
            states(&run(&roll(&[AUTO]), 0, Action::Accept, &CTX).unwrap()),
            [ACC]
        );
        assert_eq!(
            states(&run(&roll(&[SKIP]), 0, Action::Accept, &CTX).unwrap()),
            [ACC],
            "unskips (FR-LAB-06)"
        );
        assert_eq!(changed(&roll(&[ACC]), 0, Action::Accept), 0);
    }

    #[test]
    fn toggle_accept_and_skip() {
        assert_eq!(
            states(&run(&roll(&[AUTO]), 0, Action::ToggleAccept, &CTX).unwrap()),
            [ACC]
        );
        assert_eq!(
            states(&run(&roll(&[ACC]), 0, Action::ToggleAccept, &CTX).unwrap()),
            [AUTO]
        );
        assert_eq!(
            states(&run(&roll(&[SKIP]), 0, Action::ToggleAccept, &CTX).unwrap()),
            [AUTO]
        );
        assert_eq!(
            states(&run(&[frame(SKIP, 2)], 0, Action::ToggleAccept, &CTX).unwrap()),
            [COR]
        );
        let skipped = run(&[frame(COR, 1)], 0, Action::ToggleSkip, &CTX).unwrap();
        assert_eq!(states(&skipped), [SKIP]);
        assert_eq!(
            states(&run(&skipped, 0, Action::ToggleSkip, &CTX).unwrap()),
            [COR]
        );
    }

    #[test]
    fn copy_previous() {
        let fr = vec![frame(COR, 2), frame(AUTO, 0)];
        assert_eq!(
            run(&fr, 1, Action::CopyPrevious, &CTX).unwrap()[1],
            frame(COR, 2)
        );
        assert_eq!(
            changed(&fr, 0, Action::CopyPrevious),
            0,
            "nothing before the first frame"
        );
        // The same steps already: nothing changes, so an accepted frame stays accepted.
        assert_eq!(
            changed(&[frame(COR, 2), frame(ACC, 2)], 1, Action::CopyPrevious),
            0
        );
    }

    #[test]
    fn reset() {
        assert_eq!(
            run(&[frame(ACC, 5)], 0, Action::Reset, &CTX).unwrap()[0],
            frame(AUTO, 0)
        );
        assert_eq!(
            run(&[frame(SKIP, 0)], 0, Action::Reset, &CTX).unwrap()[0],
            frame(AUTO, 0)
        );
        assert_eq!(changed(&[frame(AUTO, 0)], 0, Action::Reset), 0);
    }

    fn decided(frames: &[FrameEdit], decision: Decision) -> Vec<FrameState> {
        let refs: Vec<&FrameEdit> = frames.iter().collect();
        let mut out = states(frames);
        for (j, f) in decide(&refs, decision) {
            out[j] = f.state;
        }
        out
    }

    #[test]
    fn several_frames_accept_but_the_skipped_ones() {
        let fr = roll(&[AUTO, SKIP, COR, ACC]);
        assert_eq!(decided(&fr, Decision::Accept), [ACC, SKIP, ACC, ACC]);
        assert_eq!(decided(&fr, Decision::ToggleAccept), [ACC, SKIP, ACC, ACC]);
        let refs: Vec<&FrameEdit> = fr.iter().collect();
        assert_eq!(
            decide(&refs, Decision::Accept).len(),
            2,
            "only those it changed"
        );
    }

    #[test]
    fn several_frames_toggle_together() {
        let all = roll(&[ACC, SKIP, ACC]);
        assert_eq!(
            decided(&all, Decision::ToggleAccept),
            [AUTO, SKIP, AUTO],
            "all accepted: they open, the skipped one stays"
        );
        assert_eq!(
            decided(&roll(&[SKIP, SKIP]), Decision::ToggleAccept),
            [SKIP, SKIP]
        );
        let mixed = vec![frame(SKIP, 0), frame(ACC, 2), frame(AUTO, 0)];
        assert_eq!(decided(&mixed, Decision::ToggleSkip), [SKIP, SKIP, SKIP]);
        let skipped = vec![frame(SKIP, 0), frame(SKIP, 2)];
        assert_eq!(
            decided(&skipped, Decision::ToggleSkip),
            [AUTO, COR],
            "each opens by its own steps"
        );
    }

    #[test]
    fn corrections_reset_but_the_geometry_stays() {
        let mut e = FrameEdit {
            levels: Some(Levels {
                lo: [0.0; 3],
                hi: [1.0; 3],
            }),
            ..Default::default()
        };
        e.lab.d = 3;
        e.fine_tune.black = [0.1; 3];
        e.geometry.straighten = 1.5;
        let r = &run(&[e.clone()], 0, Action::ResetCorrections, &CTX).unwrap()[0];
        assert_eq!(
            (r.lab, r.levels, r.fine_tune),
            (Default::default(), None, Default::default())
        );
        assert_eq!(r.geometry, e.geometry);
        assert_eq!(r.state, COR, "it is still straightened");
    }

    #[test]
    fn apply_to_remaining_skips_accepted_and_skipped_frames() {
        let fr = vec![
            frame(COR, 3),
            frame(AUTO, 0),
            frame(ACC, 0),
            frame(SKIP, 0),
            frame(COR, 1),
            frame(COR, 3),
        ];
        let out = run(&fr, 0, Action::ApplyToRemaining, &CTX).unwrap();
        assert_eq!(
            out.iter().map(|f| f.lab.d).collect::<Vec<_>>(),
            [3, 3, 0, 0, 3, 3]
        );
        assert_eq!(states(&out), [COR, COR, ACC, SKIP, COR, COR]);
        assert_eq!(
            changed(&fr, 0, Action::ApplyToRemaining),
            2,
            "frame 6 already has the steps"
        );
    }

    /// #499: each frame's state comes from its own settings, not the source frame's.
    #[test]
    fn apply_to_remaining_opens_each_frame_by_its_own_settings() {
        let turned = |state, d| {
            let mut f = frame(state, d);
            f.geometry.rotate90 = 1;
            f
        };
        let fr = vec![turned(COR, 0), frame(AUTO, 0), turned(COR, 2)];
        assert_eq!(
            changed(&fr, 0, Action::ApplyToRemaining),
            1,
            "an untouched frame stays Auto"
        );
        let out = run(&fr, 0, Action::ApplyToRemaining, &CTX).unwrap();
        assert_eq!(
            states(&out),
            [COR, AUTO, COR],
            "a turned frame stays Corrected"
        );

        let fr = vec![frame(AUTO, 0), turned(COR, 2)];
        let out = run(&fr, 0, Action::ApplyToRemaining, &CTX).unwrap();
        assert_eq!(states(&out), [AUTO, COR], "a turned frame stays Corrected");
    }
}
