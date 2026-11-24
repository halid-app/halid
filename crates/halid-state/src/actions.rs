//! Frame actions (§5.3, FR-LAB-03…14, FR-GEO-01–04): what each one does to
//! the frames of a variant. Pure: frames in scan order go in, the changed
//! frames come out. A setting's control works through the registry
//! ([`crate::controls`]); a variant's settings are the core's to change.
//! The steps pick neutral sets are worked out here too (FR-LAB-18).

use halid_core::geometry::{CornerOrigin, Corners};
use halid_core::model::{FrameEdit, FrameState};
use halid_core::{LabConfig, LabCorrection, StepConvention};

use crate::contract::{Action, CommandError, Direction};
use crate::controls;

/// What an action needs besides the frames.
#[derive(Clone, Copy, Debug)]
pub struct Context {
    /// What the frame's settings read and change by: its film, its last
    /// render's levels and its scan's optics.
    pub rules: controls::Context,
    /// What a key's step is: Shift's multiplier and the sign conventions.
    pub steps: StepConvention,
    /// Frames per strip, from the roll's format (§5.1).
    pub frames_per_strip: u32,
    /// The frame's capture size, once a render has told it: what the crop
    /// and the corners are placed on, with the scan's optics.
    pub capture: Option<[u32; 2]>,
    /// Corners placed by hand teach their run of the roll as they are
    /// placed (FR-GEO-11): the preference.
    pub teach: bool,
}

/// Apply `action` to the frame at `at`. Returns the frames it changed, by
/// position, with their new settings; an action that changes nothing
/// returns nothing, so it leaves no undo entry.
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
            // Any edit leaves the frame open, even an accepted or skipped one
            // (FR-LAB-07): accepted means signed off on exactly this.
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
        Action::AcceptStrip => {
            let per = ctx.frames_per_strip.max(1) as usize;
            let start = at / per * per;
            (start..(start + per).min(frames.len()))
                .filter(|&j| !matches!(frames[j].state, FrameState::Skipped | FrameState::Accepted))
                .map(|j| {
                    (
                        j,
                        FrameEdit {
                            state: FrameState::Accepted,
                            ..frames[j].clone()
                        },
                    )
                })
                .collect()
        }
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
        Action::ResetColour => one(with(
            open(&LabCorrection {
                c: 0,
                m: 0,
                y: 0,
                ..frame.lab
            }),
            LabCorrection {
                c: 0,
                m: 0,
                y: 0,
                ..frame.lab
            },
        )),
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

/// `next`, the frame at `at`, teaching its run of the roll (FR-GEO-11), and
/// the frame that taught it before stopping: one frame of a variant does.
/// What teaches is no setting of the frame's: it stays as it was, accepted
/// or not.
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

/// Pick neutral (FR-LAB-18): whole C, M and Y steps that make a region
/// sampled at `n` (its mean `N` per channel with no Lab steps) neutral,
/// keeping its density. A C/M/Y step moves its channel's `N` by `s_col / g`
/// (§8, stage 7), the same in every channel, so the region's channels meet
/// at the mean of their `N`s. The frame's own steps sit on `under`, the
/// variant's recipe (FR-ADJ-06), so they make up what it leaves.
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
    use halid_core::{LabControl, Levels};

    use super::*;

    const RULES: controls::Context = controls::Context {
        film: FilmType::C41,
        rendered_levels: None,
        optics: ScanOptics {
            k1: 0.0,
            aspect: Some(1.5),
            mirrored: false,
        },
    };
    const CTX: Context = Context {
        rules: RULES,
        steps: STEPS,
        frames_per_strip: 3,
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

    /// Apply an action and return every frame afterwards.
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

    #[test]
    fn accept_strip_leaves_skipped_frames() {
        let fr = roll(&[AUTO, AUTO, SKIP, COR, AUTO, AUTO, AUTO]);
        assert_eq!(
            states(&run(&fr, 4, Action::AcceptStrip, &CTX).unwrap()),
            [AUTO, AUTO, SKIP, ACC, ACC, ACC, AUTO]
        );
        assert_eq!(
            states(&run(&fr, 1, Action::AcceptStrip, &CTX).unwrap()),
            [ACC, ACC, SKIP, COR, AUTO, AUTO, AUTO]
        );
        // The last strip may be short.
        assert_eq!(
            states(&run(&fr, 6, Action::AcceptStrip, &CTX).unwrap())[6],
            ACC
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

    /// Each frame's state comes from its own settings, not the frame the
    /// steps came from (#499).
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
