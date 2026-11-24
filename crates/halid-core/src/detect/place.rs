//! Stage 3: a capture's frame placed, and its crop.
//!
//! The frame is the roll's gate where it lies on this capture (see
//! [`gate`](super::gate)); with no gate, what the holder's window shows.
//! The crop is that quad itself, a little inside its sides; inside the
//! capture; and off the holder and the light where they reach in over a
//! side ([`Mask`]).
//!
//! The frame is sure when every side of it is seen, on a roll that
//! measured its gate: shown by the capture, a line of its own where the
//! gate lies, or hidden under the holder or past the border. A side the
//! gate alone puts there is the roll's word and not the capture's: the
//! frame is unsure, and needs a check (CHECK CROP).

use super::classes::log_density;
use super::classes::Levels;
use super::crop::{within, INSET};
use super::gate::{locate, segments_found, Setup};
use super::lines::{capture_lines, corners_of, lines_of, short_side, sides_of, Line};
use super::mask::Mask;
use super::observe::{Observation, UNITS};
use super::sides::Sides;
use super::Detection;
use crate::geometry::{CornerOrigin, Corners};
use crate::pipeline::LinearFrame;

/// The holder or light that reaches in over a side ends within this of it,
/// as a fraction of the crop's short side: what goes on further in is the
/// picture's, a highlight as dense as the holder that touches it.
const REACH: f32 = 0.03;
/// A holder's lip, out of focus just inside its opening, reads as film far
/// denser than the picture beside it: the density falls by this much where
/// it ends, at the same depth (give or take [`LIP_EVEN`] pixels) on
/// [`LIP_SHARE`] of the places along the side.
const LIP_STEP: f32 = 0.2;
const LIP_EVEN: f32 = 2.0;
const LIP_SHARE: f32 = 0.75;
const LIP_PLACES: usize = 24;
/// The crop keeps at least this far from the holder and light, pixels.
const GUARD: f32 = 1.5;
/// A side this near the capture's border, pixels, is past it.
const AT_BORDER: f32 = 0.5;

pub(super) fn place(
    frame: &LinearFrame,
    levels: &Levels,
    obs: &Observation,
    setup: &Setup,
) -> Detection {
    let full = frame.image.width.min(frame.image.height) as f32 / UNITS / frame.scale;
    let edges = segments_found(obs)
        .map(|side| {
            side.into_iter()
                .map(|s| s.map(|p| [p[0] * full, p[1] * full]))
                .collect()
        })
        .into();
    let (mut corners, mut base) = place_in(frame, levels, obs, setup);
    // A frame the roll's gate doesn't place surely, in a run a frame placed
    // by hand taught (FR-GEO-11): by the taught gate, and still to check.
    if let Some(taught) = setup
        .as_taught()
        .filter(|_| corners.is_none_or(|c| c.origin != CornerOrigin::Detected))
    {
        (corners, base) = place_in(frame, levels, obs, &taught);
        if let Some(c) = corners.as_mut() {
            c.origin = CornerOrigin::Unsure;
        }
    }
    Detection {
        corners,
        base,
        edges,
    }
}

/// The frame placed on a capture in a setup: its corners, and its base.
fn place_in(
    frame: &LinearFrame,
    levels: &Levels,
    obs: &Observation,
    setup: &Setup,
) -> (Option<Corners>, Option<[f32; 3]>) {
    let levels = levels.in_roll(setup.opaque);
    let px = frame.image.width.min(frame.image.height) as f32 / UNITS;
    let located = locate(obs, setup);
    let Sides {
        top,
        right,
        bottom,
        left,
    } = obs.window;
    let quad = located.as_ref().map_or(
        [[left, top], [right, top], [right, bottom], [left, bottom]],
        |l| l.corners,
    );
    let quad = quad.map(|p| [p[0] * px, p[1] * px]);
    let lines = lines_of(quad);
    let base = super::base::rebate_base(frame, &levels, &lines).or_else(|| levels.thinnest(frame));
    // The frame fills the capture: every side at its border, or past it.
    let capture = capture_lines(frame);
    if sides_of(quad)
        .zip(capture)
        .iter()
        .all(|([a, b], border)| border.inside(*a).max(border.inside(*b)) <= AT_BORDER)
    {
        return (None, base);
    }
    let short = short_side(&lines);
    let inset = lines.map(|l| l.moved(INSET * short));
    let placed = within(inset, &capture);
    let crop = placed;
    // A side under the holder, or out on the light past the film, comes
    // back to where the film starts; and off what still reaches in over it.
    let mask = Mask::of(frame, &levels);
    let Sides {
        top: t,
        right: r,
        bottom: b,
        left: l,
    } = mask.window();
    let window = lines_of([[l, t], [r, t], [r, b], [l, b]]);
    // By its middle: a holder turned on the capture is cleared row by row
    // below, as far in as the side's ends still lie under it.
    let mut turned = 0f32;
    let crop = crop
        .zip(sides_of(corners_of(&crop)))
        .zip(window)
        .map(|((line, [a, b]), film)| {
            let out = -film.inside([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]);
            if out > 0.0 {
                turned = turned.max(-film.inside(a).min(film.inside(b)) - out);
            }
            line.moved(out.max(0.0))
        });
    let guard = (INSET * short).max(GUARD);
    // Again where a side moved in: that brings what lay along it within
    // reach.
    let clear = |crop| mask.clear(crop, guard, REACH * short + turned);
    let crop = clear(crop).map_or(crop, |moved| clear(moved).unwrap_or(moved));
    // A side that came in off the holder may lie on its lip.
    let ends = sides_of(corners_of(&crop));
    let crop = crop.zip(placed).zip(ends).map(|((line, placed), [a, b])| {
        if line.d - placed.d > AT_BORDER {
            line.moved(past_lip(frame, line, a, b, REACH * short))
        } else {
            line
        }
    });
    let points = corners_of(&crop).map(|p| [p[0] / frame.scale, p[1] / frame.scale]);
    // Sure with every side seen, on a roll that measured its gate: shown
    // by the capture itself; or hidden, the crop's side come in off the
    // holder, the light or the border, with no line further in that could
    // be the frame's.
    let hidden = crop
        .zip(inset)
        .map(|(line, gate)| line.d - gate.d > AT_BORDER);
    let sure = setup.measured
        && located.as_ref().is_some_and(|l| {
            hidden
                .iter()
                .zip(l.shown.iter().zip(l.rival.iter()))
                .all(|(&hidden, (&shown, &rival))| shown || hidden && !rival)
        });
    let origin = if sure {
        CornerOrigin::Detected
    } else {
        CornerOrigin::Unsure
    };
    (Some(Corners { points, origin }), base)
}

/// How far in from `line`, a side of the crop from `a` to `b` that the
/// holder hides, the holder's lip ends, within `reach` pixels: 0 with no
/// lip. A picture that thins beside the holder does so at a depth of its
/// own from place to place; a lip ends at one depth all along the side.
fn past_lip(frame: &LinearFrame, line: Line, a: [f32; 2], b: [f32; 2], reach: f32) -> f32 {
    let (w, h) = (frame.image.width, frame.image.height);
    let density = |p: [f32; 2]| {
        let (x, y) = (p[0].floor(), p[1].floor());
        (x >= 0.0 && y >= 0.0 && (x as usize) < w && (y as usize) < h)
            .then(|| log_density(frame.image.data[y as usize * w + x as usize]))
    };
    let reach = reach.ceil() as usize;
    let mut ends: Vec<f32> = (0..LIP_PLACES)
        .filter_map(|k| {
            let t = 0.1 + 0.8 * (k as f32 + 0.5) / LIP_PLACES as f32;
            let at = |d: usize| {
                density([0, 1].map(|i| a[i] + t * (b[i] - a[i]) + line.n[i] * (d as f32 + 0.5)))
            };
            let lip = at(0)?;
            let fell = (1..reach).find(|&d| at(d).is_some_and(|l| l <= lip - LIP_STEP))?;
            // On down the ramp, to where it levels.
            (fell..reach)
                .find(|&d| {
                    !at(d + 1)
                        .zip(at(d))
                        .is_some_and(|(next, here)| next < here - 0.02)
                })
                .map(|d| d as f32 + 1.0)
        })
        .collect();
    if (ends.len() as f32) < LIP_SHARE * LIP_PLACES as f32 {
        return 0.0;
    }
    ends.sort_by(f32::total_cmp);
    let (lo, hi) = (ends[ends.len() / 4], ends[3 * ends.len() / 4]);
    if hi - lo <= LIP_EVEN {
        ends[ends.len() / 2]
    } else {
        0.0
    }
}
