//! Frame detection (FR-GEO-01, -05, -06; FR-CONV-02): where a frame lies on
//! its capture, and its film base, from the flat-fielded detail proxy.
//!
//! A capture shows the frame with whatever is around it: the holder,
//! opaque; light through sprocket holes and past the film's edge; the
//! rebate and the gaps between frames, film with no picture, at its base
//! or fogged; and slivers of the neighbouring frames. One camera's gate
//! exposed every frame of a roll and one setup photographed them, so the
//! frame is the same quad on every capture, and only the film's place
//! under the camera differs. Detection reads each capture as log density,
//! `L = −log10(mean RGB)`, and finds that quad before it places any one
//! frame:
//!
//! ```text
//! 1. observe   per capture, once: along each side, the places where the
//!              density steps up into the picture from an even band of
//!              film near the base, each with a weight; nothing is decided
//!              about the frame
//! 2. the gate  per roll, from every capture's steps: the one quad that,
//!              moved onto each capture, lies on the most of them; a
//!              second for a run of the roll photographed a little bigger
//!              or smaller
//! 3. place     per capture: the gate where this capture's steps put it,
//!              each side the capture shows on its own line there; the
//!              crop is that quad, just inside its sides, inside the
//!              capture, and off the holder and light
//! ```
//!
//! The frame is sure when the capture shows every side of it that isn't
//! hidden, on a roll that measured its gate (see [`place`](place::place));
//! otherwise it is unsure, and needs a check (CHECK CROP).
//!
//! Where the picture runs on under the holder or past the capture's
//! border, the frame's edge is hidden: the gate still lies where the
//! sides that show put it, and the crop stops at the holder or the border.
//!
//! The base is sampled from the film just outside the frame: the most
//! common density there is the base's, whatever edge print, light or
//! neighbouring frame is there too. With no film outside the frame in view,
//! it is the film's thinnest common density, or failing that its thinnest
//! half percent, on a small image of the capture.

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

/// Bumped when detection changes, so cached observations and detections
/// are made again.
pub const VERSION: u32 = 14;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Detection {
    /// The frame's corners on the capture, inset a little from its edges:
    /// `Detected`, or `Unsure` when the capture doesn't show every side of
    /// the frame that isn't hidden. `None` when no film was found, or when
    /// the frame fills the capture.
    pub corners: Option<Corners>,
    /// The frame's film base sample (FR-CONV-02).
    pub base: Option<[f32; 3]>,
    /// The lines on the capture that could be the frame's sides, in
    /// full-resolution pixels: what corners moved by hand are fitted to
    /// (FR-GEO-09).
    pub edges: Edges,
}

/// Observe a capture (its flat-fielded proxy, ideally the detail one): what
/// it shows that could bound a frame, for its roll's [`Setup`]. `None` when
/// it is too small, or shows no film.
pub fn observe(frame: &LinearFrame) -> Option<Observation> {
    observe::observe(frame, &Levels::of_frame(frame)?)
}

/// Place the frame on a capture, the one `observation` was made of, in its
/// roll's setup.
pub fn place(frame: &LinearFrame, observation: &Observation, setup: &Setup) -> Detection {
    match Levels::of_frame(frame) {
        Some(levels) => place::place(frame, &levels, observation, setup),
        None => Detection::default(),
    }
}

/// How many of a capture's pixels inside a crop's `corners` (TL, TR, BR, BL,
/// full-resolution pixels) show no film: those of the holder or light that
/// reaches in over one of the crop's sides, which no crop detection makes
/// holds at detail size, and the rest (a pinhole, a scratch, or a hole the
/// crop holds whole). `None` when the capture shows no film.
pub fn off_film(frame: &LinearFrame, corners: [[f32; 2]; 4]) -> Option<[usize; 2]> {
    let levels = Levels::of_frame(frame)?;
    let corners = corners.map(|p| [p[0] * frame.scale, p[1] * frame.scale]);
    Some(mask::Mask::of(frame, &levels).count(corners))
}

/// Detect the frame on a lone capture: a roll of one, in a format of
/// `aspect` (width over height in a horizontal strip).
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
        // The holder hides every edge: no line tells the frame's size, so
        // the window it shows is the crop, and unsure.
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
        // The holder hides every edge, on every capture of the roll: no
        // step tells the gate's size, so each crop is the window its
        // capture shows, and unsure.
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

    /// A roll's captures: one setup, the film pushed along a little between
    /// them, each frame its own picture.
    fn roll(n: u64) -> Vec<CaptureSpec> {
        (0..n)
            .map(|i| CaptureSpec {
                seed: 7 + i,
                offset: [(i % 5) as f32 * 9.0 - 18.0, 4.0 - (i % 3) as f32 * 3.0],
                ..CaptureSpec::mm35(1260, 900)
            })
            .collect()
    }

    /// Each capture of a roll observed, the roll's gate fitted, and each
    /// placed in its setup.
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
        // Eight captures, the film pushed along between them: the gate is
        // the frame, 36 × 24 mm in detail pixels, wherever the film lies,
        // and every crop is that size, on the capture's own lines.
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
        // The camera moved after five captures: the frames 1.2% bigger on
        // those than on the seven that follow.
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

    /// A capture's frame as a person placed it, its true corners
    /// normalised to the capture.
    fn by_hand(spec: &CaptureSpec, truth: &crate::synth::SynthCapture) -> [[f32; 2]; 4] {
        truth
            .corners
            .map(|p| [p[0] / spec.width as f32, p[1] / spec.height as f32])
    }

    #[test]
    fn a_frame_placed_by_hand_teaches_only_its_run_and_only_the_frames_to_check() {
        // FR-GEO-11: two runs, each its own setup; the second's fourth
        // frame a night frame with a blank end, which its gate places
        // unsure. A sure frame of the second run placed by hand teaches it:
        // the night frame is placed by the taught gate, where it is and
        // still to check; the sure frames, and the first run, as before.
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
        // FR-GEO-11: a roll shot tight, every frame cut by the capture on
        // both sides, in a format squarer than its frames: the roll measures
        // their height, and its gate's width, from the format's aspect, is
        // too narrow. A frame placed by hand at its true size teaches the
        // rest theirs: each crop the picture its capture shows, unsure.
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

    /// Units per detail pixel on a capture 900 pixels down.
    const UNITS_PER_PX_900: f32 = observe::UNITS / 900.0;

    /// Every frame of a roll placed with its corners within `within` detail
    /// pixels of the truth's, and at least `sure` of them sure.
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
        // A keystone of 0.045 turns a frame's top and bottom 0.03 apart on
        // every capture: the gate is that quad, no rectangle.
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

    #[test]
    fn a_strip_of_rebate_inside_a_holders_window_is_left_out_of_the_crop() {
        // The window a millimetre wider than the frame and 0.8 mm taller
        // each side, its lip in view: a strip of rebate shows between the
        // lip and the picture all round, and the crop is the picture, not
        // the window 12 detail pixels outside it. (#433: the strip is too
        // thin to be read as the base on two of the eight, which are placed
        // by the roll, unsure.)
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
        // A night frame whose left part has nothing on it: alone, the gap
        // and the sliver beside it could pass for the frame. The roll's
        // gate lies by the three sides that show; the fourth is the roll's
        // word and not the capture's: unsure.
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
        // No edge, holder or light in view: nothing cuts the film off.
        let spec = CaptureSpec {
            holder_mm: None,
            px_per_mm: 1260.0 / 32.0,
            ..CaptureSpec::mm35(1260, 900)
        };
        let d = detect(&proxy(&spec, &SyntheticFilm::c41()).0, Some(1.5));
        assert_eq!(d.corners, None);
        assert!(d.base.is_some());
    }

    /// A 35 mm frame shot tight, with no holder: the strip fills the capture
    /// from border to border, its holes in view along the top and bottom,
    /// with the light through them left unclipped (#277).
    fn tight(width: usize) -> CaptureSpec {
        CaptureSpec {
            holder_mm: None,
            px_per_mm: width as f32 / 40.0,
            light: 0.9,
            ..CaptureSpec::mm35(width, (width as f32 * 33.0 / 40.0) as usize)
        }
    }

    /// A C-41 mask as dense as a real roll's under its light: 0.66 above it
    /// in mean density, where the light through the holes is far thinner
    /// than any film.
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
        // #414: shot tight, 34 mm of the frame's 36 across, the holes in
        // view above and below. Its sides are out of view, its top and bottom
        // against the rebate: the gate's height is measured and its width
        // is the format's aspect of it, so the frame is unsure, and the crop
        // is what the capture shows of it. No rebate and no hole.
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

    /// A roll of `spec`'s captures in a format of `aspect`, the film pushed
    /// along a little between them: each frame's crop within 2 px of the
    /// truth.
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

    /// Whether a quad's side, from `a` to `b` (pixels of the synthetic
    /// capture), lies within `px` of one of the edges found on its side.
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
        // The picture runs on under the holder at the bottom: the crop stops
        // where the holder starts, and so does a line found there.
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
        // #414: an older holder, its opening 1 mm short of the frame's bottom
        // edge. The rebate and the holes show above the frame, and the gaps
        // either side; below, the picture runs on under the holder. The
        // roll's frames tell its height from their width; the crop is the
        // gate down to the holder. No holder.
        assert_hidden_roll(
            CaptureSpec {
                holder_mm: Some([41.0, 25.0]),
                holder_offset_mm: [0.0, -1.5],
                ..CaptureSpec::mm35(1260, 900)
            },
            1.5,
        );
    }

    /// A 6×7 frame a little squarer than the format, 67 × 56 mm, in a
    /// holder whose opening ends 1 mm short of its bottom edge (at the
    /// opening's middle), turned `turn` degrees against it.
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
        // The roll's frames show 55 mm down to the holder, and the format's
        // aspect makes them 54 mm: they run on under the holder, and the
        // crop is the frame down to where the holder starts.
        assert_hidden_roll(under_the_holder(0.0), 69.5 / 56.0);
    }

    #[test]
    fn a_turned_holder_gives_a_hidden_side_its_place_and_not_its_direction() {
        // The opening turned 1° on the frame: its edge 1.2 mm further in at
        // one end of the bottom than at the other. The crop's bottom lies as
        // its top does, where the holder reaches furthest in.
        assert_hidden_roll(under_the_holder(1.0), 69.5 / 56.0);
    }

    #[test]
    fn a_holders_lip_is_left_out_of_the_crop() {
        // #413: a holder like the last test's, with a lip 0.4 mm wide around
        // its opening, far thinner than the holder: it reads as film, yet
        // the crop stops inside it.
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
        // #393: on one capture of a roll, 30 px inside the frame's right
        // edge, a line in the picture (a wall's joint), the film between
        // them only a little denser than the rebate. Both are full steps,
        // and either makes a frame of the format's aspect; alone, nothing
        // tells them apart. On its roll, the gate is as wide as the others'
        // frames.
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
