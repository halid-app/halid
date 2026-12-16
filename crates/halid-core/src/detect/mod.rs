//! Frame detection: observe each capture, fit its roll's gate, place each frame in it (§9.3).

mod base;
mod classes;
mod crop;
mod gate;
mod lines;
mod mask;
mod observe;
mod place;
mod sides;

pub use base::{base_outside, sample_region, Surface};
pub use crop::{inset, INSET};
pub use gate::{Setup, Size};
pub use observe::{Observation, UNITS};

use serde::{Deserialize, Serialize};

use crate::edges::Edges;
use crate::geometry::Corners;
use crate::pipeline::LinearFrame;
use classes::Levels;

/// Bump on any change to detection, so cached observations and detections are made again.
pub const VERSION: u32 = 15;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Detection {
    /// Inset a little; `None` when no film was found or the frame fills the capture.
    pub corners: Option<Corners>,
    pub base: Option<[f32; 3]>,
    /// The rebate right outside the frame clips in the RAW: `base` is a lower bound there (§4).
    #[serde(default)]
    pub base_clips: bool,
    /// Lines that could be the frame's sides, in full-resolution pixels (FR-GEO-09).
    pub edges: Edges,
}

/// Best on the detail proxy; `None` when the capture is too small or shows no film.
pub fn observe(frame: &LinearFrame) -> Option<Observation> {
    observe::observe(frame, &Levels::of_frame(frame)?)
}

/// On the capture `observation` was made of.
pub fn place(frame: &LinearFrame, observation: &Observation, setup: &Setup) -> Detection {
    match Levels::of_frame(frame) {
        Some(levels) => place::place(frame, &levels, observation, setup),
        None => Detection::default(),
    }
}

/// Off-film pixels inside `corners` (full-resolution): [holder or light reaching in, the rest].
pub fn off_film(frame: &LinearFrame, corners: [[f32; 2]; 4]) -> Option<[usize; 2]> {
    let levels = Levels::of_frame(frame)?;
    let corners = corners.map(|p| [p[0] * frame.scale, p[1] * frame.scale]);
    Some(mask::Mask::of(frame, &levels).count(corners))
}

/// A lone capture, as a roll of one; `aspect` is width over height in a horizontal strip.
pub fn detect(frame: &LinearFrame, aspect: Option<f32>) -> Detection {
    let Some(levels) = Levels::of_frame(frame) else {
        return Detection::default();
    };
    match observe::observe(frame, &levels) {
        Some(o) => place::place(frame, &levels, &o, &Setup::of_roll(&[&o], aspect)[0]),
        None => Detection {
            base: levels.thinnest(frame),
            ..Detection::default()
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::CornerOrigin;
    use crate::image::RgbImage;
    use crate::synth::{CaptureSpec, SyntheticFilm};
    use classes::log_density;
    use gate::LINES;

    /// A synthetic capture as a detail proxy of a capture twice its size.
    pub(super) fn proxy(
        spec: &CaptureSpec,
        film: &SyntheticFilm,
    ) -> (LinearFrame, crate::synth::SynthCapture) {
        let c = spec.render(film);
        (
            LinearFrame::new(c.image.clone(), Some(c.clipped.clone()), 0.5),
            c,
        )
    }

    fn worst_corner(d: &Detection, c: &crate::synth::SynthCapture) -> f32 {
        let found = d
            .corners
            .expect("corners")
            .points
            .map(|p| [p[0] * 0.5, p[1] * 0.5]);
        found
            .iter()
            .zip(c.crop)
            .map(|(a, b)| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt())
            .fold(0.0, f32::max)
    }

    fn assert_found(spec: CaptureSpec, aspect: f32) {
        assert_found_with(spec, aspect, true);
    }

    fn assert_found_with(spec: CaptureSpec, aspect: f32, base_in_view: bool) {
        let film = SyntheticFilm::c41();
        let (frame, truth) = proxy(&spec, &film);
        let spec = &spec;
        let d = detect(&frame, Some(aspect));
        let worst = worst_corner(&d, &truth);
        assert!(
            worst <= 2.0,
            "corners off by {worst:.2} px: {:?} vs {:?}",
            d.corners,
            truth.corners
        );
        assert_eq!(d.corners.unwrap().origin, CornerOrigin::Detected, "sure");
        let base = d.base.expect("a base");
        if base_in_view {
            assert!(
                base.iter()
                    .zip(truth.base)
                    .all(|(b, t)| (b / t - 1.0).abs() < 0.005),
                "{base:?} vs {:?}",
                truth.base
            );
        } else {
            // The thinnest film: the picture's deepest shadows.
            let shadow =
                SyntheticFilm::c41().signal([spec.n_centre - spec.n_spread; 3], spec.light);
            assert!(
                (log_density(base) - log_density(shadow)).abs() < 0.08,
                "{base:?} vs {shadow:?}"
            );
        }
    }

    #[test]
    fn a_35mm_frame_in_its_holder() {
        assert_found(CaptureSpec::mm35(1260, 900), 1.5);
    }

    #[test]
    fn a_turned_keystoned_35mm_frame() {
        assert_found(
            CaptureSpec {
                angle: 1.7,
                keystone: 0.015,
                offset: [12.0, -9.0],
                ..CaptureSpec::mm35(1260, 900)
            },
            1.5,
        );
        assert_found(
            CaptureSpec {
                angle: -2.0,
                ..CaptureSpec::mm35(1260, 900)
            },
            1.5,
        );
    }

    #[test]
    fn a_35mm_strip_down_the_capture_with_its_holes_in_view() {
        let spec = CaptureSpec {
            vertical: true,
            holder_mm: Some([41.0, 34.0]),
            px_per_mm: 900.0 / 42.0,
            ..CaptureSpec::mm35(900, 1260)
        };
        assert_found(spec, 1.5);
    }

    #[test]
    fn medium_format_frames() {
        assert_found(
            CaptureSpec {
                angle: 0.8,
                ..CaptureSpec::mm120(1100, 1100, [56.0, 56.0])
            },
            1.0,
        );
        assert_found(
            CaptureSpec {
                angle: -1.2,
                keystone: 0.01,
                ..CaptureSpec::mm120(1300, 1040, [69.5, 56.0])
            },
            69.5 / 56.0,
        );
    }

    #[test]
    fn a_holder_tight_on_the_frame_shows_its_window_unsure() {
        let spec = CaptureSpec {
            holder_mm: Some([36.0, 24.0]),
            n_centre: 0.6,
            ..CaptureSpec::mm35(1260, 900)
        };
        let (frame, truth) = proxy(&spec, &SyntheticFilm::c41());
        let d = detect(&frame, Some(1.5));
        assert_eq!(d.corners.expect("corners").origin, CornerOrigin::Unsure);
        assert!(
            worst_corner(&d, &truth) <= 2.0,
            "{:?} vs {:?}",
            d.corners,
            truth.crop
        );
    }

    #[test]
    fn a_roll_whose_holder_hides_every_edge_shows_its_window_unsure() {
        let specs: Vec<CaptureSpec> = (0..8)
            .map(|i| CaptureSpec {
                seed: 21 + i,
                holder_mm: Some([36.0, 24.0]),
                n_centre: 0.6,
                ..CaptureSpec::mm35(1260, 900)
            })
            .collect();
        let (setups, placed) = detect_roll(&specs, &SyntheticFilm::c41(), 1.5);
        assert_eq!(setups[0].size(), None);
        for (i, (d, truth)) in placed.iter().enumerate() {
            assert_eq!(d.corners.unwrap().origin, CornerOrigin::Unsure, "{i}");
            assert!(
                worst_corner(d, truth) <= 2.0,
                "{i}: {:?} vs {:?}",
                d.corners,
                truth.crop
            );
        }
    }

    #[test]
    fn a_thin_dark_frame_with_faint_edges() {
        // Shadows 0.03 above the base, and a picture barely above that.
        let film = SyntheticFilm {
            lo: [0.03; 3],
            ..SyntheticFilm::c41()
        };
        let spec = CaptureSpec {
            n_centre: 0.05,
            n_spread: 0.05,
            ..CaptureSpec::mm35(1260, 900)
        };
        let (frame, truth) = proxy(&spec, &film);
        let d = detect(&frame, Some(1.5));
        assert!(
            worst_corner(&d, &truth) <= 2.0,
            "{:?} vs {:?}",
            d.corners,
            truth.corners
        );
    }

    #[test]
    fn a_night_frame_with_no_edge_needs_a_check() {
        let film = SyntheticFilm {
            lo: [0.0; 3],
            ..SyntheticFilm::c41()
        };
        let spec = CaptureSpec {
            n_centre: 0.0,
            n_spread: 0.0,
            ..CaptureSpec::mm35(1260, 900)
        };
        let (frame, truth) = proxy(&spec, &film);
        let d = detect(&frame, Some(1.5));
        assert_eq!(
            d.corners.expect("still corners: the film").origin,
            CornerOrigin::Unsure
        );
        let base = d.base.expect("a base");
        assert!(
            base.iter()
                .zip(truth.base)
                .all(|(b, t)| (b / t - 1.0).abs() < 0.01),
            "{base:?} vs {:?}",
            truth.base
        );
    }

    /// One setup, the film pushed along a little between captures.
    fn roll(n: u64) -> Vec<CaptureSpec> {
        (0..n)
            .map(|i| CaptureSpec {
                seed: 7 + i,
                offset: [(i % 5) as f32 * 9.0 - 18.0, 4.0 - (i % 3) as f32 * 3.0],
                ..CaptureSpec::mm35(1260, 900)
            })
            .collect()
    }

    fn detect_roll(
        specs: &[CaptureSpec],
        film: &SyntheticFilm,
        aspect: f32,
    ) -> (Vec<Setup>, Vec<(Detection, crate::synth::SynthCapture)>) {
        let frames: Vec<_> = specs.iter().map(|s| proxy(s, film)).collect();
        let observed: Vec<Observation> = frames
            .iter()
            .map(|(f, _)| observe(f).expect("film"))
            .collect();
        let setups = Setup::of_roll(&observed.iter().collect::<Vec<_>>(), Some(aspect));
        let placed = frames
            .into_iter()
            .zip(observed.iter().zip(&setups))
            .map(|((f, truth), (o, setup))| (place(&f, o, setup), truth))
            .collect();
        (setups, placed)
    }

    #[test]
    fn a_rolls_gate_is_its_frames_size_and_every_crop_has_it() {
        let (setup, placed) = detect_roll(&roll(8), &SyntheticFilm::c41(), 1.5);
        let ppm = CaptureSpec::mm35(1260, 900).px_per_mm;
        let units = UNITS_PER_PX_900;
        let Size { across, down } = setup[0].size().expect("a size");
        assert!(
            (across / (36.0 * ppm * units) - 1.0).abs() < 0.01
                && (down / (24.0 * ppm * units) - 1.0).abs() < 0.01,
            "{across} × {down}"
        );
        let first = crop_size(&placed[0].0);
        for (d, truth) in &placed {
            assert_eq!(d.corners.expect("corners").origin, CornerOrigin::Detected);
            assert!(
                worst_corner(d, truth) <= 2.0,
                "{:?} vs {:?}",
                d.corners,
                truth.crop
            );
            let size = crop_size(d);
            assert!(
                (size.across - first.across).abs() < 0.5 && (size.down - first.down).abs() < 0.5,
                "{size:?} vs {first:?}"
            );
        }
    }

    #[test]
    fn a_roll_photographed_in_two_goes_has_a_gate_for_each() {
        let specs: Vec<CaptureSpec> = roll(12)
            .into_iter()
            .enumerate()
            .map(|(i, s)| CaptureSpec {
                px_per_mm: s.px_per_mm * if i < 5 { 1.012 } else { 1.0 },
                ..s
            })
            .collect();
        let (setups, placed) = detect_roll(&specs, &SyntheticFilm::c41(), 1.5);
        let width = |i: usize| setups[i].size().expect("a gate").across;
        assert!(setups[..5].iter().all(|s| *s == setups[0]));
        assert!(setups[5..].iter().all(|s| *s == setups[5]));
        assert!(
            (width(0) / width(5) - 1.012).abs() < 0.002,
            "{} vs {}",
            width(0),
            width(5)
        );
        assert_roll_found(&placed, 2.0, 12);
    }

    fn by_hand(spec: &CaptureSpec, truth: &crate::synth::SynthCapture) -> [[f32; 2]; 4] {
        truth
            .corners
            .map(|p| [p[0] / spec.width as f32, p[1] / spec.height as f32])
    }

    #[test]
    fn a_frame_placed_by_hand_teaches_only_its_run_and_only_the_frames_to_check() {
        // FR-GEO-11: frame 7, a night frame with a blank end, is unsure; frame 5 teaches its run.
        let film = SyntheticFilm {
            lo: [0.0; 3],
            ..SyntheticFilm::c41()
        };
        let mut specs = roll(8);
        specs[7] = CaptureSpec {
            blank: 0.4,
            n_centre: 0.15,
            n_spread: 0.15,
            ..specs[7].clone()
        };
        let frames: Vec<_> = specs.iter().map(|s| proxy(s, &film)).collect();
        let observed: Vec<Observation> = frames.iter().map(|(f, _)| observe(f).unwrap()).collect();
        let runs: Vec<&Observation> = observed.iter().collect();
        let mut setups = Setup::of_roll(&runs[..4], Some(1.5));
        setups.extend(Setup::of_roll(&runs[4..], Some(1.5)));
        let placed = |setups: &[Setup]| -> Vec<Detection> {
            frames
                .iter()
                .zip(observed.iter().zip(setups))
                .map(|((f, _), (o, s))| place(f, o, s))
                .collect()
        };
        let before = placed(&setups);
        assert_eq!(before[7].corners.unwrap().origin, CornerOrigin::Unsure);
        Setup::teach(
            &mut setups,
            5,
            &observed[5],
            by_hand(&specs[5], &frames[5].1),
        );
        assert!(
            setups[..4].iter().all(|s| s.taught.is_none()),
            "the other run"
        );
        let after = placed(&setups);
        for i in (0..7).filter(|&i| i != 5) {
            assert_eq!(after[i], before[i], "{i}: sure, or another run's");
        }
        let (night, truth) = (&after[7], &frames[7].1);
        assert_eq!(night.corners.unwrap().origin, CornerOrigin::Unsure);
        assert!(worst_corner(night, truth) <= 2.0, "{:?}", night.corners);
    }

    #[test]
    fn a_size_taught_by_hand_places_frames_a_roll_cant_measure() {
        // FR-GEO-11: cut on both sides in a squarer format, the gate is too narrow until taught.
        let specs: Vec<CaptureSpec> = (0..4)
            .map(|i| CaptureSpec {
                seed: 31 + i,
                height: 1186,
                px_per_mm: 1260.0 / 34.0,
                offset: [0.0, (i % 3) as f32 * 4.0 - 4.0],
                ..tight(1260)
            })
            .collect();
        let frames: Vec<_> = specs.iter().map(|s| proxy(s, &dense_mask())).collect();
        let observed: Vec<Observation> = frames.iter().map(|(f, _)| observe(f).unwrap()).collect();
        let mut setups = Setup::of_roll(&observed.iter().collect::<Vec<_>>(), Some(1.3));
        let worst = |setups: &[Setup]| {
            (1..4)
                .map(|i| {
                    let d = place(&frames[i].0, &observed[i], &setups[i]);
                    assert_eq!(d.corners.unwrap().origin, CornerOrigin::Unsure, "{i}");
                    worst_corner(&d, &frames[i].1)
                })
                .fold(0.0, f32::max)
        };
        assert!(
            worst(&setups) > 20.0,
            "the format's width: {}",
            worst(&setups)
        );
        Setup::teach(
            &mut setups,
            0,
            &observed[0],
            by_hand(&specs[0], &frames[0].1),
        );
        assert!(worst(&setups) <= 2.0, "taught: {}", worst(&setups));
    }

    const UNITS_PER_PX_900: f32 = observe::UNITS / 900.0;

    /// Every crop within `within` detail pixels of the truth, and at least `sure` frames sure.
    fn assert_roll_found(
        placed: &[(Detection, crate::synth::SynthCapture)],
        within: f32,
        sure: usize,
    ) {
        for (i, (d, truth)) in placed.iter().enumerate() {
            let worst = worst_corner(d, truth);
            assert!(
                worst <= within,
                "{i}: off by {worst:.2}: {:?} vs {:?}",
                d.corners,
                truth.crop
            );
        }
        let found = placed
            .iter()
            .filter(|(d, _)| d.corners.unwrap().origin == CornerOrigin::Detected)
            .count();
        assert!(found >= sure, "{found} sure");
    }

    #[test]
    fn a_roll_whose_frames_edges_turn_apart_is_found() {
        let specs: Vec<CaptureSpec> = roll(8)
            .into_iter()
            .map(|s| CaptureSpec {
                keystone: 0.045,
                ..s
            })
            .collect();
        let (setup, placed) = detect_roll(&specs, &SyntheticFilm::c41(), 1.5);
        assert!(setup[0].size().is_some(), "a frame size");
        assert_roll_found(&placed, 3.0, 8);
    }

    /// #774: a gate bent at a corner; the crop's side lies as the one across, the bend left out.
    #[test]
    fn a_frame_end_that_bends_leaves_the_crop_square() {
        let specs: Vec<CaptureSpec> = roll(8)
            .into_iter()
            .map(|s| CaptureSpec { bend: 0.6, ..s })
            .collect();
        let (setup, placed) = detect_roll(&specs, &SyntheticFilm::c41(), 1.5);
        assert!(setup
            .iter()
            .all(|s| s.bent.iter().filter(|&&b| b).count() == 1));
        let lean = |a: [f32; 2], b: [f32; 2]| (b[0] - a[0]) / (b[1] - a[1]);
        for (i, (d, truth)) in placed.iter().enumerate() {
            let c = d.corners.expect("corners").points;
            let apart = (lean(c[0], c[3]) - lean(c[1], c[2])).abs();
            assert!(apart < 0.002, "{i}: its sides turn {apart} apart");
            let worst = worst_corner(d, truth);
            assert!(worst <= 3.0, "{i}: off by {worst:.2}");
        }
    }

    #[test]
    fn a_strip_of_rebate_inside_a_holders_window_is_left_out_of_the_crop() {
        // #433: on two of the eight the strip is too thin to read as base: placed by the roll.
        let specs: Vec<CaptureSpec> = roll(8)
            .into_iter()
            .map(|s| CaptureSpec {
                holder_mm: Some([38.0, 25.6]),
                lip_mm: 0.4,
                ..s
            })
            .collect();
        let (setup, placed) = detect_roll(&specs, &SyntheticFilm::c41(), 1.5);
        assert!(setup[0].size().is_some(), "a frame size");
        assert_roll_found(&placed, 10.0, 6);
    }

    #[test]
    fn a_frame_with_a_blank_end_lies_where_its_rolls_frames_do_in_the_holder() {
        let film = SyntheticFilm {
            lo: [0.0; 3],
            ..SyntheticFilm::c41()
        };
        let mut specs = roll(8);
        specs[3] = CaptureSpec {
            blank: 0.4,
            n_centre: 0.15,
            n_spread: 0.15,
            ..specs[3].clone()
        };
        let (_, placed) = detect_roll(&specs, &film, 1.5);
        let (night, truth) = &placed[3];
        assert_eq!(night.corners.unwrap().origin, CornerOrigin::Unsure);
        assert!(
            worst_corner(night, truth) <= 2.0,
            "{:?} vs {:?}",
            night.corners,
            truth.crop
        );
        for (i, (d, truth)) in placed.iter().enumerate().filter(|(i, _)| *i != 3) {
            assert_eq!(d.corners.unwrap().origin, CornerOrigin::Detected, "{i}");
            assert!(worst_corner(d, truth) <= 2.0, "{i}: {:?}", d.corners);
        }
    }

    #[test]
    fn a_frame_that_fills_the_capture_is_the_whole_capture() {
        let spec = CaptureSpec {
            holder_mm: None,
            px_per_mm: 1260.0 / 32.0,
            ..CaptureSpec::mm35(1260, 900)
        };
        let d = detect(&proxy(&spec, &SyntheticFilm::c41()).0, Some(1.5));
        assert_eq!(d.corners, None);
        assert!(d.base.is_some());
    }

    /// No holder, the strip border to border, the light through its holes unclipped (#277).
    fn tight(width: usize) -> CaptureSpec {
        CaptureSpec {
            holder_mm: None,
            px_per_mm: width as f32 / 40.0,
            light: 0.9,
            ..CaptureSpec::mm35(width, (width as f32 * 33.0 / 40.0) as usize)
        }
    }

    /// As dense as a real roll's mask under its light, far denser than the light through the holes.
    fn dense_mask() -> SyntheticFilm {
        SyntheticFilm {
            base: [0.45, 0.15, 0.05],
            ..SyntheticFilm::c41()
        }
    }

    /// The crop's size, in detail pixels.
    fn crop_size(d: &Detection) -> Size {
        let c = d.corners.expect("corners").points;
        let len = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).hypot(a[1] - b[1]) * 0.5;
        Size {
            across: (len(c[0], c[1]) + len(c[3], c[2])) / 2.0,
            down: (len(c[0], c[3]) + len(c[1], c[2])) / 2.0,
        }
    }

    #[test]
    fn a_frame_the_capture_cuts_on_both_sides_is_cropped_inside_the_picture_unsure() {
        // #414: 34 of the frame's 36 mm across: the gate's width is the aspect of its height.
        let spec = CaptureSpec {
            height: 1186,
            px_per_mm: 1260.0 / 34.0,
            ..tight(1260)
        };
        let (frame, truth) = proxy(&spec, &dense_mask());
        let d = detect(&frame, Some(1.5));
        assert_eq!(d.corners.expect("corners").origin, CornerOrigin::Unsure);
        assert!(
            worst_corner(&d, &truth) <= 2.0,
            "{:?} vs {:?}",
            d.corners,
            truth.crop
        );
    }

    /// Eight captures of `spec`, the film pushed along between them: every crop within 2 px.
    fn assert_hidden_roll(spec: CaptureSpec, aspect: f32) {
        let specs: Vec<CaptureSpec> = (0..8)
            .map(|i| CaptureSpec {
                seed: 11 + i,
                offset: [(i % 4) as f32 * 6.0 - 9.0, 0.0],
                ..spec.clone()
            })
            .collect();
        let (_, placed) = detect_roll(&specs, &SyntheticFilm::c41(), aspect);
        for (i, (d, truth)) in placed.iter().enumerate() {
            assert!(
                worst_corner(d, truth) <= 2.0,
                "{i}: {:?} vs {:?}",
                d.corners,
                truth.crop
            );
        }
    }

    /// Whether side `a`–`b` (synthetic pixels) lies within `px` of an edge found on it.
    fn among_edges(d: &Detection, side: usize, a: [f32; 2], b: [f32; 2], px: f32) -> bool {
        d.edges[side].iter().any(|[p, q]| {
            let [p, q] = [p, q].map(|e| [e[0] * 0.5, e[1] * 0.5]);
            let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
            let len = (dx * dx + dy * dy).sqrt();
            let off = |r: [f32; 2]| ((r[0] - p[0]) * dy - (r[1] - p[1]) * dx).abs() / len;
            off(a) <= px && off(b) <= px
        })
    }

    #[test]
    fn every_edge_of_a_frame_is_among_the_few_found_on_its_side() {
        // FR-GEO-09: what corners moved by hand snap to.
        for spec in [
            CaptureSpec {
                angle: 1.7,
                keystone: 0.015,
                offset: [12.0, -9.0],
                ..CaptureSpec::mm35(1260, 900)
            },
            CaptureSpec {
                angle: -1.2,
                ..CaptureSpec::mm120(1300, 1040, [69.5, 56.0])
            },
        ] {
            let (frame, truth) = proxy(&spec, &SyntheticFilm::c41());
            let d = detect(&frame, Some(1.5));
            for side in 0..4 {
                let (a, b) = (truth.corners[side], truth.corners[(side + 1) % 4]);
                assert!(
                    (1..=LINES + 1).contains(&d.edges[side].len()),
                    "{side}: {:?}",
                    d.edges[side]
                );
                assert!(
                    among_edges(&d, side, a, b, 1.5),
                    "{side}: {a:?}–{b:?} not in {:?}",
                    d.edges[side]
                );
            }
        }
    }

    #[test]
    fn where_the_holder_hides_a_frames_edge_its_end_is_found() {
        let spec = CaptureSpec {
            holder_mm: Some([41.0, 25.0]),
            holder_offset_mm: [0.0, -1.5],
            ..CaptureSpec::mm35(1260, 900)
        };
        let (frame, truth) = proxy(&spec, &SyntheticFilm::c41());
        let d = detect(&frame, Some(1.5));
        let [_, _, br, bl] = truth.crop;
        assert!(among_edges(&d, 2, br, bl, 2.0), "{:?}", d.edges[2]);
    }

    #[test]
    fn a_frame_whose_bottom_the_holder_hides_is_cropped_to_what_shows() {
        // #414: an older holder, its opening 1 mm short of the frame's bottom edge.
        assert_hidden_roll(
            CaptureSpec {
                holder_mm: Some([41.0, 25.0]),
                holder_offset_mm: [0.0, -1.5],
                ..CaptureSpec::mm35(1260, 900)
            },
            1.5,
        );
    }

    /// A 6×7 frame, 67 × 56 mm, the holder's opening 1 mm short of its bottom, turned `turn`°.
    fn under_the_holder(turn: f32) -> CaptureSpec {
        CaptureSpec {
            holder_mm: Some([72.0, 56.5]),
            holder_offset_mm: [0.0, -1.25],
            holder_turn: turn,
            ..CaptureSpec::mm120(1300, 1040, [67.0, 56.0])
        }
    }

    #[test]
    fn a_frame_that_runs_on_under_the_holder_keeps_all_of_the_picture_that_shows() {
        assert_hidden_roll(under_the_holder(0.0), 69.5 / 56.0);
    }

    #[test]
    fn a_turned_holder_gives_a_hidden_side_its_place_and_not_its_direction() {
        assert_hidden_roll(under_the_holder(1.0), 69.5 / 56.0);
    }

    #[test]
    fn a_holders_lip_is_left_out_of_the_crop() {
        // #413: a lip 0.4 mm wide reads as film, yet the crop stops inside it.
        assert_hidden_roll(
            CaptureSpec {
                holder_mm: Some([41.0, 26.0]),
                holder_offset_mm: [0.0, -2.0],
                lip_mm: 0.4,
                ..CaptureSpec::mm35(1260, 900)
            },
            1.5,
        );
    }

    #[test]
    fn unclipped_light_through_the_holes_is_not_the_base() {
        let spec = tight(1260);
        let (frame, truth) = proxy(&spec, &dense_mask());
        let d = detect(&frame, Some(1.5));
        assert_eq!(
            d.corners.expect("corners").origin,
            CornerOrigin::Detected,
            "{:?}",
            d.corners
        );
        assert!(
            worst_corner(&d, &truth) <= 2.0,
            "{:?} vs {:?}",
            d.corners,
            truth.crop
        );
        let base = d.base.expect("a base");
        assert!(
            base.iter()
                .zip(truth.base)
                .all(|(b, t)| (b / t - 1.0).abs() < 0.005),
            "{base:?} vs {:?}",
            truth.base
        );
    }

    #[test]
    fn a_line_in_the_picture_inside_the_frames_edge_doesnt_take_its_place() {
        // #393: a joint 30 px inside the right edge; alone nothing tells them apart, the roll does.
        let (w, h) = (1280, 960);
        // Each picture its own: soft bands of a period of its own.
        let capture = |shift: usize, joint: bool| {
            let period = 40.0 + shift as f32;
            let density = move |x: usize, y: usize| {
                let x = x as i64 + 40 - shift as i64;
                match (x, y) {
                    (184..1066, 180..780) => {
                        0.9 + 0.05 * (std::f32::consts::TAU * (x as f32 + y as f32) / period).sin()
                    }
                    (1066..1096, 180..780) if joint => 0.5,
                    (1066..1096, 180..780) => 0.9,
                    _ => 0.3,
                }
            };
            let data = (0..h)
                .flat_map(|y| (0..w).map(move |x| (x, y)))
                .map(|(x, y)| [10f32.powf(-density(x, y)); 3])
                .collect();
            LinearFrame::new(RgbImage::from_vec(w, h, data), None, 1.0)
        };
        let frames: Vec<LinearFrame> = (0..8).map(|i| capture(30 + 7 * i, i == 3)).collect();
        let observed: Vec<Observation> = frames.iter().map(|f| observe(f).unwrap()).collect();
        let setups = Setup::of_roll(&observed.iter().collect::<Vec<_>>(), Some(1.5));
        let d = place(&frames[3], &observed[3], &setups[3]);
        let corners = d.corners.expect("corners");
        assert_eq!(corners.origin, CornerOrigin::Detected);
        let shift = 51.0 - 40.0;
        let frame = [
            [184.0 + shift, 180.0],
            [1096.0 + shift, 180.0],
            [1096.0 + shift, 780.0],
            [184.0 + shift, 780.0],
        ];
        let worst = corners
            .points
            .iter()
            .zip(inset(frame, [false; 4]))
            .map(|(a, b)| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt())
            .fold(0.0, f32::max);
        assert!(
            worst <= 2.0,
            "corners off by {worst:.1} px: {:?}",
            corners.points
        );
    }
}
