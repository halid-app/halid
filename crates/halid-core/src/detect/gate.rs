//! Stage 2 and 3: the roll's gate, and each capture's frame in it.
//!
//! One camera's gate exposed every frame of a roll, and one setup
//! photographed them, so on every capture the frame is the same quad: the
//! [`Gate`], its width, its height and the slope of each side. A capture
//! differs from the next only by how the film lay under the camera: a
//! [`Motion`], a shift across and down and a small turn. So the roll is
//! fitted as a whole: the gate that, moved onto each capture as that
//! capture's steps ask, lies on the most steps of the whole roll
//! ([`Setup::of_roll`]). A frame is then where the gate lies on its capture
//! ([`locate`]), whether or not its own edges all show: a side under the
//! holder, in a fogged gap or lost in a dark picture is where the other
//! sides and the gate put it; one the holder hides on the whole roll, where
//! the captures show more of the frame than the format's aspect makes the
//! gate, where the holder ends. And a line in the picture can't take a
//! side's place, because the gate doesn't bend to it: a side gives only
//! as far as the capture's own line beside it.
//!
//! A roll photographed in two goes, the camera moved in between, has a run
//! of captures a little bigger than the rest: each run gets its own gate.
//!
//! All in units (see [`UNITS`](super::observe::UNITS)).

use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use super::lines::sides_of;
use super::observe::{median, Observation, OUTSIDE_FIRST};
use super::sides::{Side, Sides};

/// How far from a line a step still counts for it, units: finely, about
/// an edge's own width; and coarsely, while a capture's motion is sought.
const FINE: f32 = 1.5;
const COARSE: f32 = 3.0;
/// A capture's frame turns no more than this either way (radians), and a
/// side slopes no more; sought in steps of [`TURN_STEP`].
const TURN: f32 = 0.06;
const TURN_STEP: f32 = 0.003;
/// A side is no nearer the capture's border than this, nor past the
/// capture's middle by more than [`OWN_HALF`] of it, when it is sought
/// alone.
const BORDER: f32 = 4.0;
const OWN_HALF: f32 = 0.42;
/// The gate lies within the holder's window or covers it, give or take
/// this, and no further off than [`FAR`] of the capture.
const WINDOW_SLACK: f32 = 40.0;
const FAR: f32 = 0.15;
/// The gate's ends, [`ENDS`] of a side from each corner, aren't read: the
/// corners are round, and the next side's rebate crosses there.
const ENDS: f32 = 0.02;
/// A capture's side shows when its line weighs this share of the strips
/// in view; and it is strong, fit to measure the gate by, with
/// [`STRONG`] of them, over at least [`STRONG_STRIPS`].
const SHOWS: f32 = 0.25;
const STRONG: f32 = 0.3;
const STRONG_STRIPS: usize = 16;
/// A gate's opposite sides turn apart no more than this (top and bottom,
/// left and right: by the axis they run along), nor lean together by more
/// than [`SHEAR`].
const APART: [f32; 2] = [0.02, 0.05];
const SHEAR: f32 = 0.03;
/// A gate is within this of the format's aspect.
const ASPECT: f32 = 0.06;
/// How many gates are tried, and on how many of the roll's captures.
const TRIED: usize = 20;
const SAMPLE: usize = 36;
/// A dimension is measured by the roll when this many captures show both
/// its sides strongly (all of them, on a shorter roll).
const MEASURED: usize = 3;
/// A capture's own line is sought within this of the gate's, units and
/// slope.
const OWN: (f32, f32) = (3.0, 0.004);
/// An axis with less weight than this on its two sides has nothing to
/// place the gate by: it takes the middle of the holder's window.
const PLACED: f32 = 8.0;
/// A side's lines found for the hand (see [`lines_found`]): the heaviest
/// this many peaks of its vote, each the heaviest within [`APART_LINES`]
/// units, and none weighing less than [`FAINT`] of the strips in view.
pub(super) const LINES: usize = 4;
const APART_LINES: f32 = 4.0;
const FAINT: f32 = 0.1;
/// A capture is off the gate when its own width or height differs by more
/// than this (units) and less than [`OFF_MOST`] of the gate's; a second
/// gate is sought when [`OFF_SHARE`] of the roll is (and [`OFF_LEAST`]
/// captures), and kept when a run of the roll weighs [`GAIN`] of the
/// roll's weight more by it, and [`GAIN_LEAST`] strips.
const OFF: f32 = 3.0;
const OFF_MOST: f32 = 0.04;
const OFF_SHARE: usize = 10;
const OFF_LEAST: usize = 4;
const GAIN: f32 = 0.03;
const GAIN_LEAST: f32 = 20.0;

type P2 = [f32; 2];

/// A frame's size, units: as it lies on the capture, not its long and
/// short sides.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Size {
    pub across: f32,
    pub down: f32,
}

/// The frame's quad in its own space, across and down from its centre: the
/// top and bottom lie at `down = c + s × across`, the left and right at
/// `across = c + s × down`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Gate {
    c: Sides<f32>,
    s: Sides<f32>,
}

/// Where the gate lies on a capture: its centre from the capture's, and
/// its turn (radians, clockwise).
#[derive(Clone, Copy, Debug, Default)]
struct Motion {
    tx: f32,
    ty: f32,
    rot: f32,
}

/// A line on a capture or in the gate's space: where it crosses the
/// middle, its slope, its weight, and the strips it was read on.
type Found = (f32, f32, f32, usize);

impl Gate {
    fn corners(&self) -> [P2; 4] {
        // Where a top or bottom side `a` meets a left or right side `b`.
        let x = |a: Side, b: Side| {
            let v = (self.c[a] + self.s[a] * self.c[b]) / (1.0 - self.s[a] * self.s[b]);
            [self.c[b] + self.s[b] * v, v]
        };
        [
            x(Side::Top, Side::Left),
            x(Side::Top, Side::Right),
            x(Side::Bottom, Side::Right),
            x(Side::Bottom, Side::Left),
        ]
    }

    pub(super) fn size(&self) -> Size {
        Size {
            across: self.c.right - self.c.left,
            down: self.c.bottom - self.c.top,
        }
    }

    /// The gate whose sides are these lines on a capture of `extent`, each
    /// crossing the middle of the capture at `.0` with slope `.1`; and
    /// where it lies there.
    fn of_lines(l: Sides<(f32, f32)>, extent: [f32; 2]) -> (Gate, Motion) {
        let [w, h] = extent;
        let x = |a: Side, b: Side| {
            let ((ca, sa), (cb, sb)) = (l[a], l[b]);
            let y = (ca + sa * (cb - sb * h / 2.0 - w / 2.0)) / (1.0 - sa * sb);
            [cb + sb * (y - h / 2.0), y]
        };
        let p = [
            x(Side::Top, Side::Left),
            x(Side::Top, Side::Right),
            x(Side::Bottom, Side::Right),
            x(Side::Bottom, Side::Left),
        ];
        let centre = [0, 1].map(|k| p.iter().map(|q| q[k]).sum::<f32>() / 4.0);
        let angle = |a: P2, b: P2| (b[1] - a[1]).atan2(b[0] - a[0]);
        let quarter = std::f32::consts::FRAC_PI_2;
        let rot = (angle(p[0], p[1]) + angle(p[3], p[2]) + angle(p[0], p[3]) + angle(p[1], p[2])
            - 2.0 * quarter)
            / 4.0;
        let m = Motion {
            tx: centre[0] - w / 2.0,
            ty: centre[1] - h / 2.0,
            rot,
        };
        let g = p.map(|q| m.back(q, extent));
        let tb = |a: P2, b: P2| {
            let s = (b[1] - a[1]) / (b[0] - a[0]);
            (a[1] - s * a[0], s)
        };
        let lr = |a: P2, b: P2| {
            let s = (b[0] - a[0]) / (b[1] - a[1]);
            (a[0] - s * a[1], s)
        };
        let l = Sides {
            top: tb(g[0], g[1]),
            right: lr(g[1], g[2]),
            bottom: tb(g[3], g[2]),
            left: lr(g[0], g[3]),
        };
        (
            Gate {
                c: l.map(|x| x.0),
                s: l.map(|x| x.1),
            },
            m,
        )
    }

    /// The gate again with its centre and turn taken out of it.
    fn centred(&self, extent: [f32; 2]) -> Gate {
        let p = self.corners().map(|p| Motion::default().onto(p, extent));
        Gate::of_lines(lines_of(&p, extent), extent).0
    }
}

impl Motion {
    fn onto(&self, p: P2, extent: [f32; 2]) -> P2 {
        let (sn, cs) = self.rot.sin_cos();
        [
            extent[0] / 2.0 + self.tx + p[0] * cs - p[1] * sn,
            extent[1] / 2.0 + self.ty + p[0] * sn + p[1] * cs,
        ]
    }

    fn back(&self, p: P2, extent: [f32; 2]) -> P2 {
        let (sn, cs) = self.rot.sin_cos();
        let (dx, dy) = (
            p[0] - extent[0] / 2.0 - self.tx,
            p[1] - extent[1] / 2.0 - self.ty,
        );
        [dx * cs + dy * sn, -dx * sn + dy * cs]
    }
}

/// The sides of the quad `p` (TL, TR, BR, BL) as lines on a capture: where
/// each crosses the capture's middle, and its slope.
fn lines_of(p: &[P2; 4], extent: [f32; 2]) -> Sides<(f32, f32)> {
    let [w, h] = extent;
    let tb = |a: P2, b: P2| {
        let s = (b[1] - a[1]) / (b[0] - a[0]);
        (a[1] + s * (w / 2.0 - a[0]), s)
    };
    let lr = |a: P2, b: P2| {
        let s = (b[0] - a[0]) / (b[1] - a[1]);
        (a[0] + s * (h / 2.0 - a[1]), s)
    };
    Sides {
        top: tb(p[0], p[1]),
        right: lr(p[1], p[2]),
        bottom: tb(p[3], p[2]),
        left: lr(p[0], p[3]),
    }
}

/// The strips of a side with a place on a line: each strip's index and
/// the line's place on it, for the strips `on` gives a place.
fn strips<'a>(
    o: &'a Observation,
    side: Side,
    on: impl Fn(f32) -> Option<f32> + 'a,
) -> impl Iterator<Item = (usize, f32)> + 'a {
    let depth = o.depth(side);
    (0..o.steps[side].len()).filter_map(move |i| {
        let at = on((i as f32 + 0.5) * o.strip)?;
        (0.0..=depth).contains(&at).then_some((i, at))
    })
}

/// A line's weight on a side, over the part `span` of it: the sum over
/// its strips, and how many are in view.
fn line_weight(
    o: &Observation,
    side: Side,
    (c, s): (f32, f32),
    span: (f32, f32),
    reach: f32,
) -> (f32, usize) {
    let t0 = o.length(side) / 2.0;
    strips(o, side, |t| {
        (span.0..=span.1).contains(&t).then_some(c + s * (t - t0))
    })
    .fold((0.0, 0), |(sum, n), (i, at)| {
        (sum + o.weight(side, i, at, reach), n + 1)
    })
}

/// The heaviest line of a side near `(c0, s0)`, within `dc` units and `ds`
/// of slope: on a grid, then fitted to the steps it lies on.
fn line_near(
    o: &Observation,
    side: Side,
    (c0, s0): (f32, f32),
    (dc, ds): (f32, f32),
    span: (f32, f32),
) -> Found {
    let (nc, ns) = ((dc / 0.5).round() as i32, (ds / 0.001).round() as i32);
    let mut best = (c0, s0, -1.0);
    for a in -ns..=ns {
        for b in -nc..=nc {
            let l = (c0 + b as f32 * 0.5, s0 + a as f32 * 0.001);
            let v = line_weight(o, side, l, span, FINE).0;
            if v > best.2 {
                best = (l.0, l.1, v);
            }
        }
    }
    let t0 = o.length(side) / 2.0;
    let mut l = (best.0, best.1);
    for _ in 0..3 {
        // Least squares through each strip's heaviest step on the line.
        let mut sums = [0f64; 5];
        for (i, at) in strips(o, side, |t| {
            (span.0..=span.1)
                .contains(&t)
                .then_some(l.0 + l.1 * (t - t0))
        }) {
            let near = o.steps[side][i]
                .iter()
                .map(|s| (s.0, s.1 * (1.0 - ((at - s.0) / FINE).powi(2))))
                .max_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((y, w)) = near.filter(|n| n.1 > 0.0) {
                let (t, y, w) = (((i as f32 + 0.5) * o.strip - t0) as f64, y as f64, w as f64);
                sums = [
                    sums[0] + w,
                    sums[1] + w * t,
                    sums[2] + w * t * t,
                    sums[3] + w * y,
                    sums[4] + w * t * y,
                ];
            }
        }
        let det = sums[0] * sums[2] - sums[1] * sums[1];
        if det.abs() < 1e-6 {
            break;
        }
        let fitted = (
            ((sums[2] * sums[3] - sums[1] * sums[4]) / det) as f32,
            ((sums[0] * sums[4] - sums[1] * sums[3]) / det) as f32,
        );
        if line_weight(o, side, fitted, span, FINE).0 < line_weight(o, side, l, span, FINE).0 {
            break;
        }
        l = fitted;
    }
    let (v, n) = line_weight(o, side, l, span, FINE);
    (l.0, l.1, v, n)
}

/// Where a side's lines are sought alone: its half of the capture, units.
fn own_half(o: &Observation, side: Side) -> (f32, f32) {
    let depth = o.depth(side);
    if OUTSIDE_FIRST[side] {
        (BORDER, OWN_HALF * depth)
    } else {
        ((1.0 - OWN_HALF) * depth, depth - BORDER)
    }
}

/// The steps' vote for a side's lines in its half of the capture: `each`
/// gets every line's place (where it crosses the side's middle), slope and
/// weight, a unit apart and a [`TURN_STEP`] apart, a slope at a time.
fn vote(o: &Observation, side: Side, mut each: impl FnMut(usize, f32, f32, f32)) {
    let (lo, hi) = own_half(o, side);
    let t0 = o.length(side) / 2.0;
    let turns = (TURN / TURN_STEP).round() as i32;
    let mut votes = vec![0f32; (hi - lo) as usize + 1];
    for a in -turns..=turns {
        let s = a as f32 * TURN_STEP;
        votes.fill(0.0);
        for (i, strip) in o.steps[side].iter().enumerate() {
            let lean = s * ((i as f32 + 0.5) * o.strip - t0);
            for step in strip {
                let c = step.0 - lean - lo;
                if c >= 0.0 && (c as usize) < votes.len() {
                    votes[c as usize] += step.1;
                }
            }
        }
        for k in 1..votes.len().saturating_sub(1) {
            each(
                k,
                lo + k as f32 + 0.5,
                s,
                votes[k] + 0.5 * (votes[k - 1] + votes[k + 1]),
            );
        }
    }
}

/// The heaviest line of a side anywhere in its half of the capture.
fn line_alone(o: &Observation, side: Side) -> Found {
    let mut best = (own_half(o, side).0, 0.0, -1.0);
    vote(o, side, |_, c, s, v| {
        if v > best.2 {
            best = (c, s, v);
        }
    });
    line_near(o, side, (best.0, best.1), (1.5, TURN_STEP), (0.0, f32::MAX))
}

/// A side's lines that could be the frame's edge (FR-GEO-09): the heaviest
/// few of the vote [`line_alone`] takes the heaviest of, each the heaviest
/// within [`APART_LINES`] of it and none fainter than [`FAINT`] of the
/// strips in view, each fitted as that one is; and where the holder ends on
/// the side, when it is in view: a picture that runs on under it stops
/// there. Each with how far along the side it was seen, units.
pub(super) fn lines_found(o: &Observation, side: Side) -> Vec<(Found, (f32, f32))> {
    let mut best: Vec<(f32, f32, f32)> = Vec::new();
    vote(o, side, |k, c, s, v| {
        if best.len() <= k {
            best.resize(k + 1, (0.0, 0.0, 0.0));
        }
        if v > best[k].2 {
            best[k] = (c, s, v);
        }
    });
    let reach = APART_LINES as usize;
    let mut peaks: Vec<(f32, f32, f32)> = (0..best.len())
        .filter(|&k| {
            let v = best[k].2;
            v > 0.0
                && (k.saturating_sub(reach)..(k + reach + 1).min(best.len()))
                    .all(|j| best[j].2 < v || (best[j].2 == v && j >= k))
        })
        .map(|k| best[k])
        .collect();
    peaks.sort_by(|a, b| b.2.total_cmp(&a.2));
    let t0 = o.length(side) / 2.0;
    // A line within APART_LINES of one kept where it is seen is that one, or
    // a part of it fitted on its own.
    let mut lines: Vec<(Found, (f32, f32))> = Vec::new();
    let mut keep = |f: Found, span: (f32, f32)| {
        let at = |g: &Found, t: f32| g.0 + g.1 * (t - t0);
        if lines.iter().all(|(g, _)| {
            [span.0, span.1]
                .iter()
                .any(|&t| (at(g, t) - at(&f, t)).abs() > APART_LINES)
        }) {
            lines.push((f, span));
        }
    };
    for (c, s, _) in peaks.into_iter().take(LINES) {
        let f = line_near(o, side, (c, s), (1.5, TURN_STEP), (0.0, f32::MAX));
        if f.2 >= FAINT * f.3.max(1) as f32 {
            keep(f, seen_along(o, side, (f.0, f.1)));
        }
    }
    let at = o.window[side];
    if at > 0.0 && at < o.depth(side) {
        keep((at, 0.0, 0.0, 0), (0.0, o.length(side)));
    }
    lines
}

/// [`lines_found`] on every side, as segments on the capture, their ends
/// in units.
pub(super) fn segments_found(o: &Observation) -> Sides<Vec<[P2; 2]>> {
    Sides::from_fn(|side| {
        let t0 = o.length(side) / 2.0;
        lines_found(o, side)
            .into_iter()
            .map(|((c, s, _, _), (a, b))| {
                [a, b].map(|t| {
                    let at = c + s * (t - t0);
                    match side {
                        Side::Top | Side::Bottom => [t, at],
                        Side::Right | Side::Left => [at, t],
                    }
                })
            })
            .collect()
    })
}

/// How far along a side a line of it is seen: from the first strip its
/// steps carry to the last, units; the whole side when none does.
fn seen_along(o: &Observation, side: Side, (c, s): (f32, f32)) -> (f32, f32) {
    let t0 = o.length(side) / 2.0;
    let carried: Vec<usize> = strips(o, side, |t| Some(c + s * (t - t0)))
        .filter(|&(i, at)| o.weight(side, i, at, FINE) >= SHOWS)
        .map(|(i, _)| i)
        .collect();
    match (carried.first(), carried.last()) {
        (Some(&a), Some(&b)) => (a as f32 * o.strip, (b + 1) as f32 * o.strip),
        _ => (0.0, o.length(side)),
    }
}

/// The gate's weight on a capture under a motion, per side: the sum over
/// the strips its sides cross, and how many are in view.
fn weigh(
    o: &Observation,
    q: &Gate,
    m: Motion,
    reach: f32,
    sides: Sides<bool>,
) -> Sides<(f32, usize)> {
    Sides::from_fn(|side| {
        if !sides[side] {
            return (0.0, 0);
        }
        strips(o, side, |t| crossing(o, q, m, side, t)).fold((0.0, 0), |(sum, n), (i, at)| {
            (sum + o.weight(side, i, at, reach), n + 1)
        })
    })
}

/// Where the gate's side crosses the strip centred `t` along it, on a
/// capture under a motion: `None` past the side's ends.
fn crossing(o: &Observation, q: &Gate, m: Motion, side: Side, t: f32) -> Option<f32> {
    let (sn, cs) = m.rot.sin_cos();
    let (x0, y0) = (o.extent[0] / 2.0 + m.tx, o.extent[1] / 2.0 + m.ty);
    let (c, s) = (q.c[side], q.s[side]);
    let Size { across: w, down: h } = q.size();
    match side {
        Side::Top | Side::Bottom => {
            let u = (t - x0 + c * sn) / (cs - s * sn);
            (q.c.left + ENDS * w..=q.c.right - ENDS * w)
                .contains(&u)
                .then_some(y0 + u * sn + (c + s * u) * cs)
        }
        Side::Right | Side::Left => {
            let v = (t - y0 - c * sn) / (cs + s * sn);
            (q.c.top + ENDS * h..=q.c.bottom - ENDS * h)
                .contains(&v)
                .then_some(x0 + (c + s * v) * cs - v * sn)
        }
    }
}

fn total(e: &Sides<(f32, usize)>) -> f32 {
    e.iter().map(|x| x.0).sum()
}

const ALL: Sides<bool> = Sides {
    top: true,
    right: true,
    bottom: true,
    left: true,
};

fn window_centre(o: &Observation) -> P2 {
    [
        (o.window.right + o.window.left - o.extent[0]) / 2.0,
        (o.window.top + o.window.bottom - o.extent[1]) / 2.0,
    ]
}

/// The gate's best motion on a capture, and its weight there: for each
/// turn, the shift down, across and down again that the most steps of the
/// two sides vote for; then finely.
fn motion(o: &Observation, q: &Gate) -> (Motion, f32) {
    let centre = window_centre(o);
    let Size { across: w, down: h } = q.size();
    let range = [
        ((w - (o.window.right - o.window.left)).abs() / 2.0 + WINDOW_SLACK).min(FAR * o.extent[0]),
        ((h - (o.window.bottom - o.window.top)).abs() / 2.0 + WINDOW_SLACK).min(FAR * o.extent[1]),
    ];
    let turns = (TURN / TURN_STEP).round() as i32;
    let mut best = (Motion::default(), -1.0);
    for a in -turns..=turns {
        let mut m = Motion {
            tx: centre[0],
            ty: centre[1],
            rot: a as f32 * TURN_STEP,
        };
        for axis in [1, 0, 1] {
            let r = range[axis];
            let mut votes = vec![0f32; 2 * r.ceil() as usize + 3];
            let mut at = m;
            if axis == 1 {
                at.ty = centre[1];
            } else {
                at.tx = centre[0];
            }
            for side in Side::ALL.into_iter().filter(|s| s.normal() == axis) {
                for (i, c) in strips(o, side, |t| crossing(o, q, at, side, t)) {
                    for step in &o.steps[side][i] {
                        let d = step.0 - c + r.ceil() + 1.0;
                        if d >= 0.0 && (d.round() as usize) < votes.len() {
                            votes[d.round() as usize] += step.1;
                        }
                    }
                }
            }
            let k = (1..votes.len() - 1)
                .max_by(|&a, &b| {
                    (votes[a] + 0.5 * (votes[a - 1] + votes[a + 1]))
                        .total_cmp(&(votes[b] + 0.5 * (votes[b - 1] + votes[b + 1])))
                })
                .unwrap_or(0);
            let d = k as f32 - r.ceil() - 1.0;
            if axis == 1 {
                m.ty = centre[1] + d;
            } else {
                m.tx = centre[0] + d;
            }
        }
        let v = total(&weigh(o, q, m, COARSE, ALL));
        if v > best.1 {
            best = (m, v);
        }
    }
    settle(o, q, best.0, [1.0, 1.0, 0.002])
}

/// A motion moved, a step at a time, to where the gate weighs the most.
fn settle(o: &Observation, q: &Gate, start: Motion, mut step: [f32; 3]) -> (Motion, f32) {
    let mut m = start;
    let mut v = total(&weigh(o, q, m, FINE, ALL));
    while step[0] >= 0.03 {
        for _ in 0..40 {
            let mut moved = false;
            for (axis, by) in step.iter().enumerate() {
                for dir in [-1.0, 1.0] {
                    let mut t = m;
                    match axis {
                        0 => t.tx += dir * by,
                        1 => t.ty += dir * by,
                        _ => t.rot += dir * by,
                    }
                    let tv = total(&weigh(o, q, t, FINE, ALL));
                    if tv > v + 1e-5 {
                        (m, v, moved) = (t, tv, true);
                    }
                }
            }
            if !moved {
                break;
            }
        }
        step = step.map(|s| s / 2.0);
    }
    (m, v)
}

/// The capture's own line near each of the gate's sides, in the gate's
/// space.
fn own_sides(o: &Observation, q: &Gate, m: Motion) -> Sides<Found> {
    let p = q.corners().map(|p| m.onto(p, o.extent));
    let lines = lines_of(&p, o.extent);
    let ends = sides_of(p);
    Sides::from_fn(|side| {
        let [a, b] = ends[side];
        let along = side.along();
        let (lo, hi) = (a[along].min(b[along]), a[along].max(b[along]));
        let pad = ENDS * (hi - lo);
        let (c, s, v, n) = line_near(o, side, lines[side], OWN, (lo + pad, hi - pad));
        // Back into the gate's space, through two of its points.
        let [w, h] = o.extent;
        let (p1, p2) = match side {
            Side::Top | Side::Bottom => {
                ([w * 0.25, c - s * w * 0.25], [w * 0.75, c + s * w * 0.25])
            }
            Side::Right | Side::Left => {
                ([c - s * h * 0.25, h * 0.25], [c + s * h * 0.25, h * 0.75])
            }
        };
        let (g1, g2) = (m.back(p1, o.extent), m.back(p2, o.extent));
        let (j, k) = (side.along(), side.normal());
        let gs = (g2[k] - g1[k]) / (g2[j] - g1[j]);
        (g1[k] - gs * g1[j], gs, v, n)
    })
}

fn shows(f: &Found) -> bool {
    f.2 >= SHOWS * f.3.max(1) as f32
}

fn strong(f: &Found) -> bool {
    f.3 >= STRONG_STRIPS && f.2 >= STRONG * f.3 as f32
}

/// The aspect a gate of `w` × `h` should have: the format's, the way
/// round that is nearer.
fn way_round(aspect: f32, w: f32, h: f32) -> f32 {
    let (a, b) = (aspect.max(1.0 / aspect), aspect.min(1.0 / aspect));
    if (w / h / a).ln().abs() <= (w / h / b).ln().abs() {
        a
    } else {
        b
    }
}

/// Whether a gate of `w` × `h` has the format's shape.
fn fits(aspect: Option<f32>, w: f32, h: f32) -> bool {
    aspect.is_none_or(|a| (w / h / way_round(a, w, h) - 1.0).abs() < ASPECT)
}

/// Gates to try, from the captures' own lines (each side's heaviest line,
/// alone): the quads of captures that show all four sides, parallel
/// enough and of the format's aspect, the heaviest first; and one put
/// together from the roll's medians, its width from the captures that show
/// a left and a right, its height from those that show a top and a
/// bottom, and a dimension none show from the other and the aspect.
fn candidates(alone: &[Sides<Found>], aspect: Option<f32>, extent: [f32; 2]) -> Vec<Gate> {
    let fits = |w: f32, h: f32| fits(aspect, w, h);
    let mut whole: Vec<(f32, Gate)> = alone
        .iter()
        .filter(|f| f.iter().all(shows))
        .filter_map(|f| {
            let q = Gate::of_lines(f.map(|s| (s.0, s.1)), extent).0;
            let Size { across: w, down: h } = q.size();
            let parallel = (q.s.top - q.s.bottom).abs() < APART[0]
                && (q.s.right - q.s.left).abs() < APART[1]
                && (q.s.top + q.s.bottom).abs() < SHEAR;
            (parallel && fits(w, h)).then(|| (f.iter().map(|s| s.2).sum(), q))
        })
        .collect();
    whole.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut gates: Vec<Gate> = whole.iter().take(TRIED).map(|c| c.1).collect();
    let need = alone.len().min(2);
    let middle = |mut v: Vec<f32>| (v.len() >= need).then(|| median(&mut v)).flatten();
    let apart = |f: &Sides<Found>, a: Side, b: Side| {
        (shows(&f[a]) && shows(&f[b]) && (f[b].1 - f[a].1).abs() < APART[a.along()])
            .then(|| f[b].0 - f[a].0)
    };
    let gw = middle(
        alone
            .iter()
            .filter_map(|f| apart(f, Side::Left, Side::Right))
            .collect(),
    );
    let gh = middle(
        alone
            .iter()
            .filter_map(|f| apart(f, Side::Top, Side::Bottom))
            .collect(),
    );
    // A side no capture shows lies as the side across from it does.
    let slope = |s: Side| {
        middle(
            alone
                .iter()
                .filter(|f| shows(&f[s]))
                .map(|f| f[s].1)
                .collect(),
        )
    };
    let slope = Sides::from_fn(|s| slope(s).or(slope(s.opposite())).unwrap_or(0.0));
    let [w, h] = extent;
    let size = match (gw, gh, aspect) {
        (Some(a), Some(b), _) if fits(a, b) => Some((a, b)),
        (Some(a), _, Some(aspect)) => Some((a, a / way_round(aspect, w, h))),
        (None, Some(b), Some(aspect)) => Some((b * way_round(aspect, w, h), b)),
        _ => None,
    };
    if let Some((gw, gh)) = size {
        let lines = Sides {
            top: (h / 2.0 - gh / 2.0, slope.top),
            right: (w / 2.0 + gw / 2.0, slope.right),
            bottom: (h / 2.0 + gh / 2.0, slope.bottom),
            left: (w / 2.0 - gw / 2.0, slope.left),
        };
        gates.push(Gate::of_lines(lines, extent).0);
    }
    gates
}

/// A roll's (or a run's) gate fitted.
struct Fitted {
    gate: Gate,
    /// Each capture's motion, and the gate's weight there.
    motions: Vec<(Motion, f32)>,
    /// The roll measured both its width and its height.
    measured: bool,
    /// Per side: the roll's holder hides it (see [`Setup::hidden`]).
    hidden: Sides<bool>,
}

/// How far past the side across from it (its own line there, `across`) a
/// capture's holder ends on `side`, units: what the capture shows of the
/// frame that way. `None` with no holder in view on that side.
fn shows_to_holder(o: &Observation, m: Motion, across: &Found, side: Side) -> Option<f32> {
    let p = holder_end(o, m, side)?;
    let (j, k) = (side.along(), side.normal());
    let from = p[k] - (across.0 + across.1 * p[j]);
    Some(if OUTSIDE_FIRST[side] { -from } else { from })
}

/// Where a capture's holder ends on a side, at the capture's middle, in
/// the gate's space under a motion: `None` with no holder in view there.
fn holder_end(o: &Observation, m: Motion, side: Side) -> Option<P2> {
    let at = o.window[side];
    let [w, h] = o.extent;
    (at > 0.0 && at < o.depth(side)).then(|| {
        let on_capture = match side {
            Side::Top | Side::Bottom => [w / 2.0, at],
            Side::Right | Side::Left => [at, h / 2.0],
        };
        m.back(on_capture, o.extent)
    })
}

/// The gate of `tried` that weighs the most over the captures, each under
/// its own best motion; then the gate and the motions in turn, the gate
/// from the medians of what doesn't move with the film, the captures' own
/// widths, heights and slopes, so that a hidden or thin side doesn't drag
/// it. And the sides the roll's holder hides, of a gate shorter than what
/// shows of a format of `aspect`.
fn fit(caps: &[&Observation], tried: &[Gate], aspect: Option<f32>) -> Fitted {
    let extent = caps[0].extent;
    let sample: Vec<&Observation> = caps
        .iter()
        .step_by((caps.len() / SAMPLE).max(1))
        .copied()
        .collect();
    let weights: Vec<f32> = tried
        .par_iter()
        .map(|q| sample.iter().map(|o| motion(o, q).1).sum())
        .collect();
    let best = (0..tried.len())
        .max_by(|&a, &b| weights[a].total_cmp(&weights[b]))
        .expect("a gate to try");
    let mut gate = tried[best];
    let mut motions: Vec<(Motion, f32)> = caps.par_iter().map(|o| motion(o, &gate)).collect();
    let need = caps.len().min(MEASURED);
    let mut measured = false;
    let mut hidden = Sides::default();
    for _ in 0..4 {
        let own: Vec<Sides<Found>> = caps
            .par_iter()
            .zip(&motions)
            .map(|(o, m)| own_sides(o, &gate, m.0))
            .collect();
        let middle = |mut v: Vec<f32>| (v.len() >= need).then(|| median(&mut v)).flatten();
        // A side no capture shows, across from one the roll does show:
        // the holder hides it on every capture when they show more of the
        // frame, up to the holder, than the gate is long. The gate's
        // length that way is the format's aspect of the other, not a
        // measure, and what shows says it is too short.
        hidden = Sides::from_fn(|side| {
            let across = side.opposite();
            if own.iter().any(|f| strong(&f[side])) {
                return false;
            }
            let shows = middle(
                caps.iter()
                    .zip(&motions)
                    .zip(&own)
                    .filter(|(_, f)| strong(&f[across]))
                    .filter_map(|((o, m), f)| shows_to_holder(o, m.0, &f[across], side))
                    .collect(),
            );
            shows.is_some_and(|shows| {
                let Size { across, down } = gate.size();
                match side {
                    Side::Top | Side::Bottom => shows > down && fits(aspect, across, shows),
                    Side::Right | Side::Left => shows > across && fits(aspect, shows, down),
                }
            })
        });
        let between = |a: Side, b: Side| {
            middle(
                own.iter()
                    .filter(|f| strong(&f[a]) && strong(&f[b]))
                    .map(|f| f[b].0 - f[a].0)
                    .collect(),
            )
        };
        let (w, h) = (
            between(Side::Left, Side::Right),
            between(Side::Top, Side::Bottom),
        );
        measured = w.is_some() && h.is_some();
        if let Some(w) = w {
            (gate.c.right, gate.c.left) = (w / 2.0, -w / 2.0);
        }
        if let Some(h) = h {
            (gate.c.bottom, gate.c.top) = (h / 2.0, -h / 2.0);
        }
        for side in Side::ALL {
            let slopes = own
                .iter()
                .filter(|f| strong(&f[side]))
                .map(|f| f[side].1)
                .collect();
            if let Some(s) = middle(slopes) {
                gate.s[side] = s;
            }
        }
        gate = gate.centred(extent);
        motions = caps
            .par_iter()
            .zip(&motions)
            .map(|(o, m)| settle(o, &gate, m.0, [1.0, 1.0, 0.001]))
            .collect();
    }
    Fitted {
        gate,
        motions,
        measured,
        hidden,
    }
}

/// What one setup makes the same on every capture of a roll, or of a run
/// of it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Setup {
    /// The frame's quad. `None` when no capture shows a pair of opposite
    /// sides: there is nothing to measure it by.
    pub(super) gate: Option<Gate>,
    /// The roll's captures measured the gate's width and its height. Not
    /// so, one of them is the format's aspect of the other, and no frame
    /// is sure.
    pub(super) measured: bool,
    /// The frames' turn, the median of the roll's: a capture that shows
    /// no side takes it.
    pub(super) turn: f32,
    /// The roll's holder is plainly one: it is on at least half the
    /// captures (see [`Levels::opaque`](super::classes::Levels)). A capture
    /// or two of a roll in a holder read otherwise, where a thin picture's
    /// glare lifts the holder's density.
    pub(super) opaque: bool,
    /// Per side: the roll's holder hides it on every capture. No capture
    /// shows it, and they show more of the frame, up to the holder, than
    /// the format's aspect makes the gate: the frame runs on under the
    /// holder there.
    pub(super) hidden: Sides<bool>,
    /// The gate a frame placed by hand on a capture of the run teaches it
    /// (see [`Setup::teach`]): what a frame the gate doesn't place surely
    /// is placed by instead, still to be checked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) taught: Option<Gate>,
}

impl Setup {
    /// Each capture's setup, from the roll's observations in the order
    /// they were captured, in a format of `aspect` (the frame's long side
    /// over its short one; `None` for a format with no set shape).
    pub fn of_roll(observations: &[&Observation], aspect: Option<f32>) -> Vec<Setup> {
        let Some(first) = observations.first() else {
            return Vec::new();
        };
        let n = observations.len();
        let opaque = 2 * observations.iter().filter(|o| o.opaque).count() >= n;
        let alone: Vec<Sides<Found>> = observations
            .par_iter()
            .map(|o| Sides::from_fn(|side| line_alone(o, side)))
            .collect();
        let tried = candidates(&alone, aspect, first.extent);
        if tried.is_empty() {
            return vec![
                Setup {
                    opaque,
                    ..Setup::default()
                };
                n
            ];
        }
        let whole = fit(observations, &tried, aspect);
        let setup = |f: &Fitted| {
            let mut turns: Vec<f32> = f.motions.iter().map(|m| m.0.rot).collect();
            Setup {
                gate: Some(f.gate),
                measured: f.measured,
                turn: median(&mut turns).unwrap_or(0.0),
                opaque,
                hidden: f.hidden.map(|hidden| hidden && opaque),
                taught: None,
            }
        };
        // Two magnifications: captures whose own width or height is off
        // the gate's, and one point along the roll where it changes.
        let Size { across: w, down: h } = whole.gate.size();
        let off: Vec<usize> = (0..n)
            .filter(|&i| {
                let f = &alone[i];
                let apart = |a: Side, b: Side, of: f32| {
                    (shows(&f[a]) && shows(&f[b])).then(|| (f[b].0 - f[a].0 - of).abs())
                };
                [
                    apart(Side::Left, Side::Right, w),
                    apart(Side::Top, Side::Bottom, h),
                ]
                .iter()
                .flatten()
                .any(|&d| d > OFF && d < OFF_MOST * w)
            })
            .collect();
        if off.len() >= OFF_LEAST.max(n / OFF_SHARE) {
            let of = |ix: &[usize]| ix.iter().map(|&i| observations[i]).collect::<Vec<_>>();
            let off_alone: Vec<Sides<Found>> = off.iter().map(|&i| alone[i]).collect();
            let tried = candidates(&off_alone, aspect, first.extent);
            if !tried.is_empty() {
                let other = fit(&of(&off), &tried, aspect).gate;
                let gain: Vec<f32> = observations
                    .par_iter()
                    .zip(&whole.motions)
                    .map(|(o, m)| motion(o, &other).1 - m.1)
                    .collect();
                let all: f32 = gain.iter().sum();
                // The run that gains the most: the roll up to `k`, or from it.
                let (mut best, mut run) = ((0.0, 0, true), 0.0);
                for k in 1..n {
                    run += gain[k - 1];
                    if run > best.0 {
                        best = (run, k, true);
                    }
                    if all - run > best.0 {
                        best = (all - run, k, false);
                    }
                }
                let weight: f32 = whole.motions.iter().map(|m| m.1).sum();
                if best.0 > GAIN * weight && best.0 > GAIN_LEAST {
                    let (b, a): (Vec<usize>, Vec<usize>) =
                        (0..n).partition(|&i| (i < best.1) == best.2);
                    let (sa, sb) = (
                        setup(&fit(&of(&a), &[whole.gate], aspect)),
                        setup(&fit(&of(&b), &[other], aspect)),
                    );
                    return (0..n)
                        .map(|i| {
                            if (i < best.1) == best.2 {
                                sb.clone()
                            } else {
                                sa.clone()
                            }
                        })
                        .collect();
                }
            }
        }
        vec![setup(&whole); n]
    }

    /// The gate's size, units.
    pub fn size(&self) -> Option<Size> {
        self.gate.map(|g| g.size())
    }

    /// A frame placed by hand on capture `at` of a roll whose setups these
    /// are (`observation` the capture's, `corners` TL, TR, BR, BL
    /// normalised to it) teaches the run of the roll it is in the frame's
    /// size (FR-GEO-11): the run's gate at the frame's width and height, its
    /// sides' slopes the run's own; or, with none, the frame's quad. Each
    /// frame of the run the run's gate doesn't place surely is placed by
    /// it, and is still to be checked: the frame's edges may lie elsewhere
    /// on its capture.
    pub fn teach(setups: &mut [Setup], at: usize, observation: &Observation, corners: [P2; 4]) {
        let Some(run) = setups.get(at).cloned() else {
            return;
        };
        let extent = observation.extent;
        let quad = corners.map(|p| [p[0] * extent[0], p[1] * extent[1]]);
        let own = Gate::of_lines(lines_of(&quad, extent), extent).0;
        let taught = run.gate.map_or(own, |mut gate| {
            let Size { across: w, down: h } = own.size();
            (gate.c.right, gate.c.left) = (w / 2.0, -w / 2.0);
            (gate.c.bottom, gate.c.top) = (h / 2.0, -h / 2.0);
            gate.centred(extent)
        });
        for s in setups.iter_mut().filter(|s| **s == run) {
            s.taught = Some(taught);
        }
    }

    /// The setup a frame [`Setup::teach`] taught is placed in: the taught
    /// gate, every side of it where the gate puts it. `None` untaught.
    pub(super) fn as_taught(&self) -> Option<Setup> {
        Some(Setup {
            gate: Some(self.taught?),
            hidden: Sides::default(),
            taught: None,
            ..self.clone()
        })
    }
}

/// A frame on its capture.
pub(super) struct Located {
    /// The frame's corners there (TL, TR, BR, BL), units.
    pub(super) corners: [P2; 4],
    /// Per side: the capture shows the side, a line of its own where the
    /// gate lies.
    pub(super) shown: Sides<bool>,
    /// Per side: the capture shows a strong line further in than a side
    /// it doesn't show. The frame may end there, and not where the gate
    /// puts the side.
    pub(super) rival: Sides<bool>,
}

/// Where a setup's gate lies on a capture: `None` with no gate. A side the
/// capture shows is its own line there, not the gate's: the film doesn't
/// lie the same under the camera from capture to capture, and a frame is a
/// little bigger or smaller on its capture than the roll's gate.
pub(super) fn locate(o: &Observation, setup: &Setup) -> Option<Located> {
    let q = setup.gate?;
    let (mut m, _) = motion(o, &q);
    let own = own_sides(o, &q, m);
    let placed = [
        own.right.2 + own.left.2 >= PLACED,
        own.top.2 + own.bottom.2 >= PLACED,
    ];
    let centre = window_centre(o);
    if !placed[0] {
        m.tx = centre[0];
    }
    if !placed[1] {
        m.ty = centre[1];
    }
    if !placed[0] && !placed[1] {
        m.rot = setup.turn;
    }
    let shown = own.map(|f| shows(&f));
    let mut frame = q;
    for side in Side::ALL {
        if shown[side] {
            (frame.c[side], frame.s[side]) = (own[side].0, own[side].1);
        }
    }
    // A side the roll's holder hides lies as the side across from it does,
    // where the holder ends on this capture: the holder gives its place,
    // never its direction.
    for side in Side::ALL
        .into_iter()
        .filter(|&side| setup.hidden[side] && !shown[side])
    {
        frame.s[side] = frame.s[side.opposite()];
        if let Some(p) = holder_end(o, m, side) {
            frame.c[side] = p[side.normal()] - frame.s[side] * p[side.along()];
            // Under the holder all along: out until neither end shows.
            let c = frame.corners().map(|p| m.onto(p, o.extent));
            let inside = |p: P2| {
                let from = p[side.normal()] - o.window[side];
                if OUTSIDE_FIRST[side] {
                    from
                } else {
                    -from
                }
            };
            let [a, b] = sides_of(c)[side];
            let out = inside(a).max(inside(b)).max(0.0);
            frame.c[side] += if OUTSIDE_FIRST[side] { -out } else { out };
        }
    }
    let corners = frame.corners().map(|p| m.onto(p, o.extent));
    let lines = lines_of(&corners, o.extent);
    let rival = Sides::from_fn(|side| {
        if shown[side] {
            return false;
        }
        let alone = line_alone(o, side);
        let inside = if OUTSIDE_FIRST[side] {
            alone.0 - lines[side].0
        } else {
            lines[side].0 - alone.0
        };
        strong(&alone) && inside > OWN.0
    });
    Some(Located {
        corners,
        shown,
        rival,
    })
}
