//! Frame detection (FR-GEO-01, -05, -06; FR-CONV-02): where a frame lies on
//! its capture, and its film base, from the flat-fielded detail proxy.
//!
//! A capture shows the frame with whatever is around it: the holder,
//! opaque; light through sprocket holes and past the film's edge; the
//! rebate and the gaps between frames, film with no picture, at its base;
//! and slivers of the neighbouring frames. Detection reads the capture as
//! log density, `L = −log10(mean RGB)`:
//!
//! ```text
//! 1. classes    the holder (dense, from the border in), light (clipped,
//!               or well below the base) and film, on a ~640 px image; the
//!               base is the thinnest of the film's common densities, once
//!               light the exposure didn't clip is set apart from them
//! 2. angle      the turn that makes the density profiles sharpest
//! 3. rectangle  four edges, each from the evidence along it: a step from
//!               thinner film outside to denser inside, or the film starting
//!               there; the format's aspect is the prior, and the scan's
//!               frame size, and which way round, once its other frames
//!               have told it; of rectangles the evidence scores alike, the
//!               one with the thinner film outside it, the rebate
//! 4. refine     each edge at detail size: its steps found along it, the
//!               line most of them support, and a robust line through
//!               those; the corners where lines meet
//! ```
//!
//! An edge's evidence is the t-statistic of the steps along it: a faint
//! edge that holds along the whole side (an underexposed frame) counts for
//! more than a strong one along part of it (the picture's own). The frame
//! is sure when every edge has evidence and the aspect fits; otherwise it
//! is unsure, and needs a check (CHECK CROP). An unsure frame with nothing
//! around it but film to the capture's border keeps only its edges against
//! the rebate, with the sprocket holes' light beyond: the others go to the
//! border, which can't cut the picture.
//!
//! Where the picture runs right up to the holder or the capture's border,
//! the frame's edge is hidden, and it shows less of itself that way. Its
//! crop is then the format's aspect inside what shows ([`crop`]): a strip
//! of the picture is lost, and no holder, rebate or hole is in it. At the
//! holder, the edge leaves out the holder's lip, which reads as film.
//!
//! One setup photographs a whole scan, so its frames are all the same size
//! on their captures, and the same way round ([`roll_size`]). A frame whose
//! edges are hard to see (a night frame) is found again with that size
//! ([`Detection::needs_size`]): its clear edges then place the faint ones.
//!
//! The base is sampled from the film just outside the frame: the most
//! common density there is the base's, whatever edge print, light or
//! neighbouring frame is there too. With no film outside the frame in view,
//! it is the film's thinnest common density, or failing that its thinnest
//! half percent, on the work image.

mod angle;
mod base;
mod classes;
mod crop;
mod evidence;
mod lines;
mod rectangle;
mod refine;
mod sides;

pub use base::{base_outside, sample_region, Surface};
pub use crop::{crop, inset, Bound, INSET};

use serde::{Deserialize, Serialize};

use crate::geometry::{CornerOrigin, Corners, ScanOptics};
use crate::pipeline::LinearFrame;
use base::rebate_base;
use classes::Plane;
use evidence::Outside;
use lines::Line;
use rectangle::SIZE_TOLERANCE;
use refine::refine;
use sides::Sides;

/// Bumped when detection changes, so cached detections are made again.
pub const VERSION: u32 = 5;

/// What detection knows of a frame's roll.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Prior {
    /// The format's aspect, width over height of a frame in a horizontal
    /// strip (FR-LIB-04). A frame may lie either way on its capture.
    pub aspect: Option<f32>,
    /// The frame's size on the capture, across it and down, in
    /// full-resolution pixels: the same for every frame of a scan, and the
    /// same way round, for one setup photographs them all (see
    /// [`roll_size`]).
    pub size: Option<[f32; 2]>,
}

impl Prior {
    pub fn of(optics: ScanOptics) -> Self {
        Self {
            aspect: optics.aspect,
            size: None,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Detection {
    /// The frame's corners on the capture, inset a little from its edges:
    /// `Detected`, or `Unsure` when an edge had little evidence or the
    /// aspect didn't fit. `None` when no film was found, or when the frame
    /// fills the capture.
    pub corners: Option<Corners>,
    /// The frame's size across the capture and down as found, edge to edge,
    /// in full-resolution pixels: at the holder to where the film starts,
    /// its lip included, and to the capture's border where that hides an
    /// edge. Its corners are a crop inside it, so they don't tell it.
    pub size: Option<[f32; 2]>,
    /// The frame's film base sample (FR-CONV-02).
    pub base: Option<[f32; 3]>,
}

impl Detection {
    /// Whether the frame is to be found again with its roll's frame size:
    /// detection was unsure, or found a frame of another size.
    pub fn needs_size(&self, size: [f32; 2]) -> bool {
        match (self.corners, self.size) {
            (Some(c), Some(own)) => {
                c.origin != CornerOrigin::Detected || size_error(own, size) > SIZE_TOLERANCE
            }
            _ => true,
        }
    }
}

/// A scan's frame size across the capture and down, from its sure
/// detections, once at least two agree on it: the median of their long
/// sides and of their short, to the pixel, the way round most of them lie.
/// Each holds where a sure detection or two is wrong.
pub fn roll_size<'a>(detections: impl IntoIterator<Item = &'a Detection>) -> Option<[f32; 2]> {
    let sizes: Vec<[f32; 2]> = detections
        .into_iter()
        .filter(|d| {
            d.corners
                .is_some_and(|c| c.origin == CornerOrigin::Detected)
        })
        .filter_map(|d| d.size)
        .collect();
    if sizes.len() < 2 {
        return None;
    }
    let median = |side: fn(f32, f32) -> f32| {
        crate::image::median_in_place(
            &mut sizes.iter().map(|s| side(s[0], s[1])).collect::<Vec<_>>(),
        )
        .map(f32::round)
    };
    let (long, short) = (median(f32::max)?, median(f32::min)?);
    let across = 2 * sizes.iter().filter(|s| s[0] >= s[1]).count() >= sizes.len();
    Some(if across { [long, short] } else { [short, long] })
}

/// How far a frame's size (across, down) is from another's, as the larger
/// of the log ratios of their sides.
fn size_error(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] / b[0]).ln().abs().max((a[1] / b[1]).ln().abs())
}

/// Detect the frame on a capture (its flat-fielded proxy, ideally the
/// detail one).
pub fn detect(frame: &LinearFrame, prior: Prior) -> Detection {
    let Some(plane) = Plane::new(frame) else {
        return Detection::default();
    };
    let Some(found) = plane.find(prior) else {
        return Detection {
            base: plane.levels.thinnest(frame),
            ..Detection::default()
        };
    };
    let quad = refine(frame, &plane, &found);
    let base = rebate_base(frame, &plane.levels, &crop::kept_lines(frame, &quad))
        .or_else(|| plane.levels.thinnest(frame));
    Detection {
        corners: crop::corners(frame, &quad),
        size: Some(crop::size(frame, &quad)),
        base,
    }
}

/// A frame as detection finds it: its four edges in detail pixels, and
/// whether detection is sure of it.
struct Quad {
    edges: Sides<Edge>,
    /// Every edge had evidence and held at detail size, and the aspect (and
    /// the roll's frame size) fit.
    sure: bool,
    /// The film reaches the capture's border on every side: nothing around
    /// the frame tells its edges.
    film_to_border: bool,
    /// The format's aspect, across over down, the way round the frame lies:
    /// the crop's, where an edge is hidden.
    aspect: Option<f32>,
}

#[derive(Clone, Copy)]
struct Edge {
    /// Found again at detail size, or where the coarse search put it when
    /// it couldn't be; the capture's border when the frame goes on past it.
    line: Line,
    /// Where the film starts outside it at the holder, past the holder's
    /// lip, as the rectangle search finds an edge there; the edge's own
    /// line elsewhere. The frame's size is measured to it, so that a roll's
    /// size is what that search measures its frames by.
    start: Line,
    outside: Outside,
    /// It can't cut the picture: the capture's border, or a step with a
    /// sure frame's evidence from the rebate, with its sprocket holes'
    /// light beyond.
    safe: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image::RgbImage;
    use crate::synth::{CaptureSpec, SyntheticFilm};
    use classes::log_density;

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
        let d = detect(
            &frame,
            Prior {
                aspect: Some(aspect),
                size: None,
            },
        );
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
    fn a_holder_tight_on_the_frame() {
        // (A picture dark and even all along an edge would be unsure: it
        // can't be told from the rebate.)
        let spec = CaptureSpec {
            holder_mm: Some([36.0, 24.0]),
            n_centre: 0.6,
            ..CaptureSpec::mm35(1260, 900)
        };
        assert_found_with(spec, 1.5, false);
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
        let d = detect(
            &frame,
            Prior {
                aspect: Some(1.5),
                size: None,
            },
        );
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
        let d = detect(
            &frame,
            Prior {
                aspect: Some(1.5),
                size: None,
            },
        );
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

    #[test]
    fn a_rolls_frame_size_lies_the_way_most_of_its_frames_do() {
        let sure = |w: f32, h: f32| Detection {
            corners: Some(Corners {
                points: [[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]],
                origin: CornerOrigin::Detected,
            }),
            size: Some([w, h]),
            base: None,
        };
        // Four sure frames, two of them wrong: one with the holes in, one the
        // other way round (a dark frame's window taken for it). Medians across
        // and down would make the frames too tall; the long and short sides'
        // hold, and the roll lies the way most of its frames do.
        let [across, down] = roll_size(&[
            sure(4860.0, 3200.0),
            sure(4900.0, 3180.0),
            sure(5130.0, 3640.0),
            sure(2490.0, 3640.0),
        ])
        .unwrap();
        assert!(
            (across / 4900.0 - 1.0).abs() < 0.01 && (down / 3210.0 - 1.0).abs() < 0.01,
            "{across} × {down}"
        );
        let [across, down] = roll_size(&[
            sure(3200.0, 4860.0),
            sure(3180.0, 4900.0),
            sure(3640.0, 5130.0),
            sure(3640.0, 2490.0),
        ])
        .unwrap();
        assert!(
            (across / 3210.0 - 1.0).abs() < 0.01 && (down / 4900.0 - 1.0).abs() < 0.01,
            "down the capture: {across} × {down}"
        );
    }

    #[test]
    fn a_frame_with_two_blank_edges_is_found_from_its_rolls_frame_size() {
        // A night frame whose left part has nothing on it: on its own, the
        // gap and the sliver beside it pass for the frame.
        let film = SyntheticFilm {
            lo: [0.0; 3],
            ..SyntheticFilm::c41()
        };
        let roll: Vec<CaptureSpec> = (0..4)
            .map(|i| CaptureSpec {
                seed: 7 + i,
                offset: [i as f32 * 9.0 - 12.0, 4.0 - i as f32 * 3.0],
                ..CaptureSpec::mm35(1260, 900)
            })
            .collect();
        let night = CaptureSpec {
            blank: 0.4,
            n_centre: 0.15,
            n_spread: 0.15,
            ..roll[1].clone()
        };
        let prior = Prior {
            aspect: Some(1.5),
            size: None,
        };
        let found: Vec<Detection> = roll
            .iter()
            .map(|spec| detect(&proxy(spec, &film).0, prior))
            .collect();
        let size = roll_size(&found).expect("the roll's sure frames agree");
        let (frame, truth) = proxy(&night, &film);
        let alone = detect(&frame, prior);
        assert!(alone.needs_size(size), "{alone:?}");
        let again = detect(
            &frame,
            Prior {
                size: Some(size),
                ..prior
            },
        );
        // Its blank edge is placed by the size alone: to within a work pixel.
        assert!(
            worst_corner(&again, &truth) <= 4.0,
            "{:?} vs {:?}",
            again.corners,
            truth.corners
        );
        assert!(!again.needs_size(size) || again.corners.unwrap().origin == CornerOrigin::Unsure);
    }

    #[test]
    fn a_frame_that_fills_the_capture_is_the_whole_capture() {
        let spec = CaptureSpec {
            holder_mm: None,
            px_per_mm: 1260.0 / 32.0,
            ..CaptureSpec::mm35(1260, 900)
        };
        let d = detect(
            &proxy(&spec, &SyntheticFilm::c41()).0,
            Prior {
                aspect: Some(1.5),
                size: None,
            },
        );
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

    /// The crop's size across and down, in detail pixels.
    fn crop_size(d: &Detection) -> [f32; 2] {
        let c = d.corners.expect("corners").points;
        let len = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).hypot(a[1] - b[1]) * 0.5;
        [
            (len(c[0], c[1]) + len(c[3], c[2])) / 2.0,
            (len(c[0], c[3]) + len(c[1], c[2])) / 2.0,
        ]
    }

    #[test]
    fn a_frame_the_capture_cuts_on_both_sides_is_cropped_to_its_aspect_inside_the_picture() {
        // #414: shot tight, 34 mm of the frame's 36 across, the holes in
        // view above and below. Its sides are out of view, its top and bottom
        // against the rebate: the crop is the format's aspect inside what
        // shows, its top and bottom trimmed alike. No rebate and no hole.
        let spec = CaptureSpec {
            height: 1186,
            px_per_mm: 1260.0 / 34.0,
            ..tight(1260)
        };
        let (frame, truth) = proxy(&spec, &dense_mask());
        let d = detect(
            &frame,
            Prior {
                aspect: Some(1.5),
                size: None,
            },
        );
        assert_eq!(d.corners.expect("corners").origin, CornerOrigin::Detected);
        assert!(
            worst_corner(&d, &truth) <= 2.0,
            "{:?} vs {:?}",
            d.corners,
            truth.crop
        );
        let [across, down] = crop_size(&d);
        assert!(
            (across / down / 1.5 - 1.0).abs() < 0.002,
            "{across} × {down}"
        );
    }

    #[test]
    fn a_frame_whose_bottom_the_holder_hides_is_cropped_to_its_aspect_inside_the_picture() {
        // #414: an older holder, its opening 1 mm short of the frame's bottom
        // edge. The rebate and the holes show above the frame, and the gaps
        // either side; below, the picture runs on under the holder. The
        // crop: the format's aspect inside what shows, its sides trimmed
        // alike. No holder.
        let spec = CaptureSpec {
            holder_mm: Some([41.0, 25.0]),
            holder_offset_mm: [0.0, -1.5],
            ..CaptureSpec::mm35(1260, 900)
        };
        assert_found(spec.clone(), 1.5);
        let d = detect(
            &proxy(&spec, &SyntheticFilm::c41()).0,
            Prior {
                aspect: Some(1.5),
                size: None,
            },
        );
        let [across, down] = crop_size(&d);
        assert!(
            (across / down / 1.5 - 1.0).abs() < 0.002,
            "{across} × {down}"
        );
    }

    #[test]
    fn a_holders_lip_is_left_out_of_the_crop() {
        // #413: a holder like the last test's, with a lip 0.4 mm wide around
        // its opening, far thinner than the holder: it reads as film, yet
        // the crop stops inside it.
        let spec = CaptureSpec {
            holder_mm: Some([41.0, 26.0]),
            holder_offset_mm: [0.0, -2.0],
            lip_mm: 0.4,
            ..CaptureSpec::mm35(1260, 900)
        };
        assert_found(spec, 1.5);
    }

    #[test]
    fn a_frame_found_again_with_its_own_size_is_found_the_same() {
        // #414: the holder hides the frame's top and bottom, its lip inside
        // both. The rectangle search finds an edge at the holder where the
        // film starts, outside the lip, so the frame's size is measured
        // there too: measured inside the lips, the frame between the holder
        // seemed too tall for its own size, and on a real roll a line in
        // the picture won instead.
        let spec = CaptureSpec {
            holder_mm: Some([41.0, 22.0]),
            lip_mm: 0.6,
            ..CaptureSpec::mm35(1260, 900)
        };
        let frame = proxy(&spec, &SyntheticFilm::c41()).0;
        let prior = Prior {
            aspect: Some(1.5),
            size: None,
        };
        let first = detect(&frame, prior);
        let size = first.size.expect("a size");
        let again = detect(
            &frame,
            Prior {
                size: Some(size),
                ..prior
            },
        );
        let (a, b) = (
            first.corners.expect("corners"),
            again.corners.expect("corners"),
        );
        assert_eq!(a.origin, CornerOrigin::Detected, "{first:?}");
        assert_eq!(b.origin, CornerOrigin::Detected, "{again:?}");
        assert!(
            a.points
                .iter()
                .zip(b.points)
                .all(|(p, q)| (p[0] - q[0]).abs() < 1.0 && (p[1] - q[1]).abs() < 1.0),
            "{a:?} vs {b:?}"
        );
    }

    #[test]
    fn unclipped_light_through_the_holes_is_not_the_base() {
        let spec = tight(1260);
        let (frame, truth) = proxy(&spec, &dense_mask());
        let d = detect(
            &frame,
            Prior {
                aspect: Some(1.5),
                size: None,
            },
        );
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
    fn an_unsure_frame_with_film_to_the_border_keeps_its_edges_along_the_holes() {
        // A frame 3% smaller than its roll's frames: unsure. With nothing
        // around it but film to the capture's border, its top and bottom stay
        // where they were found, against the rebate and its holes; its sides,
        // against the gaps, which a picture's dark part could pass for, go to
        // the border, and the crop is the format's aspect between them,
        // centred. Not the whole capture, holes and all.
        let spec = tight(1260);
        let (frame, truth) = proxy(&spec, &dense_mask());
        // Full-resolution pixels: the capture is this proxy at twice the size.
        let roll = [36.0, 24.0].map(|mm| mm * spec.px_per_mm * 2.0 * 1.03);
        let d = detect(
            &frame,
            Prior {
                aspect: Some(1.5),
                size: Some(roll),
            },
        );
        let corners = d.corners.expect("corners");
        assert_eq!(corners.origin, CornerOrigin::Unsure);
        let c = corners.points.map(|p| [p[0] * 0.5, p[1] * 0.5]);
        assert!(
            (0..4).all(|i| (c[i][1] - truth.crop[i][1]).abs() <= 2.0),
            "the frame's top and bottom: {c:?} vs {:?}",
            truth.crop
        );
        let [across, down] = crop_size(&d);
        assert!(
            (across / down / 1.5 - 1.0).abs() < 0.002,
            "{across} × {down}"
        );
        assert!(
            (c[0][0] + c[1][0] - 1260.0).abs() <= 1.0,
            "centred on the capture: {c:?}"
        );
    }

    #[test]
    fn a_line_in_the_picture_inside_the_frames_edge_doesnt_take_its_place() {
        // #393: 30 px inside the frame's right edge, a line in the picture (a
        // wall's joint), the film between them only a little denser than
        // the rebate. Both are full steps, and either makes a frame of the
        // format's aspect: the frame's edge is the one with the rebate
        // outside it.
        let (w, h) = (1280, 960);
        let frame = [
            [184.0, 180.0],
            [1096.0, 180.0],
            [1096.0, 780.0],
            [184.0, 780.0],
        ];
        let density = |x: usize, y: usize| match (x, y) {
            (184..1066, 180..780) => 0.9,
            (1066..1096, 180..780) => 0.5,
            _ => 0.3,
        };
        let data = (0..h)
            .flat_map(|y| (0..w).map(move |x| (x, y)))
            .map(|(x, y)| [10f32.powf(-density(x, y)); 3])
            .collect();
        let d = detect(
            &LinearFrame::new(RgbImage::from_vec(w, h, data), None, 1.0),
            Prior {
                aspect: Some(1.5),
                size: None,
            },
        );
        let corners = d.corners.expect("corners");
        assert_eq!(corners.origin, CornerOrigin::Detected);
        let worst = corners
            .points
            .iter()
            .zip(crop(frame, [Bound::Edge; 4], Some(1.5)))
            .map(|(a, b)| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt())
            .fold(0.0, f32::max);
        assert!(
            worst <= 2.0,
            "corners off by {worst:.1} px: {:?}",
            corners.points
        );
    }
}
