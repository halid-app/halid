//! Stage 3: a capture's frame placed in its roll's gate, its crop, and whether it is sure (§9.3).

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

/// Of the crop's short side: what reaches in further is a highlight touching the holder.
const REACH: f32 = 0.03;
/// A holder's lip reads as film far denser than the picture, falling by this where it ends.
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
    let (mut corners, mut base, mut base_clips) = place_in(frame, levels, obs, setup);
    // FR-GEO-11: a frame the gate isn't sure of, in a taught run, is placed by the taught gate.
    if let Some(taught) = setup
        .as_taught()
        .filter(|_| corners.is_none_or(|c| c.origin != CornerOrigin::Detected))
    {
        (corners, base, base_clips) = place_in(frame, levels, obs, &taught);
        if let Some(c) = corners.as_mut() {
            c.origin = CornerOrigin::Unsure;
        }
    }
    Detection {
        corners,
        base,
        base_clips,
        edges,
    }
}

fn place_in(
    frame: &LinearFrame,
    levels: &Levels,
    obs: &Observation,
    setup: &Setup,
) -> (Option<Corners>, Option<[f32; 3]>, bool) {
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
    let opening = located.is_none() && levels.holder.is_finite();
    let (base, base_clips) = super::base::base_near(frame, &levels, &lines, opening);
    let capture = capture_lines(frame);
    if sides_of(quad)
        .zip(capture)
        .iter()
        .all(|([a, b], border)| border.inside(*a).max(border.inside(*b)) <= AT_BORDER)
    {
        return (None, base, base_clips);
    }
    let short = short_side(&lines);
    let inset = lines.map(|l| l.moved(INSET * short));
    let placed = within(inset, &capture);
    let crop = placed;
    let mask = Mask::of(frame, &levels);
    let Sides {
        top: t,
        right: r,
        bottom: b,
        left: l,
    } = mask.window();
    let window = lines_of([[l, t], [r, t], [r, b], [l, b]]);
    // By its middle: a turned holder is cleared row by row below, as far as the ends lie under it.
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
    // Again where a side moved in: that brings what lay along it within reach.
    let clear = |crop| mask.clear(crop, guard, REACH * short + turned);
    let crop = clear(crop).map_or(crop, |moved| clear(moved).unwrap_or(moved));
    let ends = sides_of(corners_of(&crop));
    let crop = crop.zip(placed).zip(ends).map(|((line, placed), [a, b])| {
        if line.d - placed.d > AT_BORDER {
            line.moved(past_lip(frame, line, a, b, REACH * short))
        } else {
            line
        }
    });
    let points = corners_of(&crop).map(|p| [p[0] / frame.scale, p[1] / frame.scale]);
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
    (Some(Corners { points, origin }), base, base_clips)
}

/// A picture thins beside the holder at a depth of its own from place to place; a lip at one.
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
