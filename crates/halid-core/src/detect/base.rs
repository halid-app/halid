//! The film base (FR-CONV-02): sampled from the film just outside a frame,
//! or from a region of the capture by the base eyedropper.

use serde::{Deserialize, Serialize};

use super::classes::{log_density, mode, Class, Levels, Plane};
use super::lines::{lines_of, short_side, Line};
use super::sides::Sides;
use crate::image::{median_rgb, RgbImage};
use crate::pipeline::LinearFrame;

/// Pixels within this of the base's density are sampled for its colour.
const AT_BASE: f32 = 0.02;

/// What a region of a capture lies on (FR-GEO-05; the base eyedropper,
/// FR-CONV-03).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum Surface {
    /// The unexposed film around the frame: the film base.
    Rebate,
    /// The frame's picture.
    Image,
    /// A sprocket hole, or other light.
    Hole,
    /// The film holder.
    Holder,
}

/// The base eyedropper's sample of a region of a capture (`[x, y, w, h]`,
/// full-resolution pixels) whose frame lies inside `quad` (or fills the
/// capture): what the region lies on (the holder or light when most of it
/// is, else the rebate outside the frame or the picture inside it), and
/// the base there as [`base_outside`] takes it, when there is film.
pub fn sample_region(
    frame: &LinearFrame,
    quad: Option<[[f32; 2]; 4]>,
    region: [f32; 4],
) -> Option<(Surface, Option<[f32; 3]>)> {
    let plane = Plane::new(frame)?;
    let s = frame.scale;
    let img = &frame.image;
    let [x, y, w, h] = region.map(|v| v * s);
    let (x0, y0) = ((x.max(0.0)) as usize, (y.max(0.0)) as usize);
    let (x1, y1) = (
        ((x + w).ceil() as usize).min(img.width),
        ((y + h).ceil() as usize).min(img.height),
    );
    let (mut holder, mut light, mut film) = (0, 0, Vec::new());
    for py in y0..y1 {
        for px in x0..x1 {
            let i = py * img.width + px;
            let l = log_density(img.data[i]);
            match plane.levels.class(l, frame.clipped.data[i]) {
                Class::Holder => holder += 1,
                Class::Light => light += 1,
                _ => film.push((l, img.data[i])),
            }
        }
    }
    let total = holder + light + film.len();
    if total == 0 {
        return None;
    }
    let centre = [(x + w / 2.0), (y + h / 2.0)];
    let inside = quad.is_none_or(|q| {
        lines_of(q.map(|p| [p[0] * s, p[1] * s]))
            .iter()
            .all(|l| l.inside(centre) >= 0.0)
    });
    let on = if holder * 2 > total {
        Surface::Holder
    } else if light * 2 > total {
        Surface::Hole
    } else if inside {
        Surface::Image
    } else {
        Surface::Rebate
    };
    // The base: the region's most common film density, as a rebate's.
    Some((on, base_of(&film, 1)))
}

/// A frame's film base sample from outside `quad` (full-resolution
/// pixels): its corners placed by hand, say.
pub fn base_outside(frame: &LinearFrame, quad: [[f32; 2]; 4]) -> Option<[f32; 3]> {
    let plane = Plane::new(frame)?;
    let q = quad.map(|p| [p[0] * frame.scale, p[1] * frame.scale]);
    let lines = lines_of(q);
    rebate_base(frame, &plane.levels, &lines).or_else(|| plane.levels.thinnest(frame))
}

/// The base from the film just outside a frame's edges (detail pixels): the
/// most common density there, and the median colour of the pixels at it.
pub(super) fn rebate_base(
    frame: &LinearFrame,
    levels: &Levels,
    lines: &Sides<Line>,
) -> Option<[f32; 3]> {
    let short = short_side(lines);
    if !short.is_finite() {
        return None;
    }
    let (near, far) = (0.01 * short + 2.0, 0.12 * short);
    let img = &frame.image;
    let stride = detail_stride(img);
    let mut found: Vec<(f32, [f32; 3])> = Vec::new();
    for y in (0..img.height).step_by(stride) {
        for x in (0..img.width).step_by(stride) {
            let p = [x as f32 + 0.5, y as f32 + 0.5];
            let out = lines
                .iter()
                .map(|l| -l.inside(p))
                .fold(f32::NEG_INFINITY, f32::max);
            if !(near..=far).contains(&out) {
                continue;
            }
            let i = y * img.width + x;
            let l = log_density(img.data[i]);
            if levels.class(l, frame.clipped.data[i]) == Class::Film {
                found.push((l, img.data[i]));
            }
        }
    }
    if found.len() < 64 {
        return None;
    }
    base_of(&found, 32)
}

/// The base of film (log densities, and colours) around a frame: its most
/// common density, a rebate's, and the median colour at it, from at least
/// `min` pixels.
fn base_of(film: &[(f32, [f32; 3])], min: usize) -> Option<[f32; 3]> {
    let m = mode(&film.iter().map(|f| f.0).collect::<Vec<_>>())?;
    colour_at(film.iter().copied(), m, min)
}

/// The median colour of the film within [`AT_BASE`] of a density, from at
/// least `min` pixels.
pub(super) fn colour_at(
    film: impl IntoIterator<Item = (f32, [f32; 3])>,
    density: f32,
    min: usize,
) -> Option<[f32; 3]> {
    let at: Vec<[f32; 3]> = film
        .into_iter()
        .filter(|f| (f.0 - density).abs() <= AT_BASE)
        .map(|f| f.1)
        .collect();
    if at.len() < min {
        return None;
    }
    median_rgb(&at)
}

/// The step between the pixels of a detail image the base is sampled
/// from: about 1.5 Mpx of them.
pub(super) fn detail_stride(img: &RgbImage) -> usize {
    ((img.width * img.height) as f32 / 1_500_000.0)
        .sqrt()
        .floor()
        .max(1.0) as usize
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detect::tests::proxy;
    use crate::synth::{CaptureSpec, SyntheticFilm};

    #[test]
    fn a_placed_frames_base_comes_from_outside_it() {
        let film = SyntheticFilm::c41();
        let spec = CaptureSpec::mm35(1260, 900);
        let (frame, truth) = proxy(&spec, &film);
        let quad = truth.corners.map(|p| [p[0] * 2.0, p[1] * 2.0]);
        let base = base_outside(&frame, quad).expect("a base");
        assert!(
            base.iter()
                .zip(truth.base)
                .all(|(b, t)| (b / t - 1.0).abs() < 0.005),
            "{base:?} vs {:?}",
            truth.base
        );
    }

    #[test]
    fn the_eyedropper_tells_what_its_region_lies_on() {
        let film = SyntheticFilm::c41();
        let spec = CaptureSpec {
            holder_mm: Some([41.0, 34.0]),
            ..CaptureSpec::mm35(1260, 900)
        };
        let (frame, truth) = proxy(&spec, &film);
        let quad = Some(truth.corners.map(|p| [p[0] * 2.0, p[1] * 2.0]));
        // Full-resolution pixels: the capture is this proxy at twice the size.
        let at = |mm: [f32; 2]| {
            let ppm = spec.px_per_mm * 2.0;
            [
                1260.0 + mm[0] * ppm - 20.0,
                900.0 + mm[1] * ppm - 20.0,
                40.0,
                40.0,
            ]
        };
        let (on, base) = sample_region(&frame, quad, at([0.0, -12.7])).unwrap();
        assert_eq!(on, Surface::Rebate);
        let base = base.expect("film there");
        assert!(
            base.iter()
                .zip(truth.base)
                .all(|(b, t)| (b / t - 1.0).abs() < 0.005),
            "{base:?} vs {:?}",
            truth.base
        );
        assert_eq!(
            sample_region(&frame, quad, at([5.0, 3.0])).unwrap().0,
            Surface::Image
        );
        // The holder shows past the strip's ends (its opening is 41 mm long).
        assert_eq!(
            sample_region(&frame, quad, at([20.8, 0.0])).unwrap().0,
            Surface::Holder
        );
        // A hole, 2.01 mm in from the film's edge, centred on a 4.75 mm pitch.
        assert_eq!(
            sample_region(
                &frame,
                quad,
                [
                    1260.0 - 30.0 + 4.75 * spec.px_per_mm * 2.0,
                    900.0 + 14.5 * spec.px_per_mm * 2.0 - 15.0,
                    30.0,
                    30.0
                ]
            )
            .map(|s| s.0),
            Some(Surface::Hole)
        );
    }
}
