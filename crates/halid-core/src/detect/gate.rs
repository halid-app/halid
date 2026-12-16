//! Stage 2 and 3: the roll's gate, and each capture's frame in it, all in units (§9.3).

use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use super::lines::sides_of;
use super::observe::{median, Observation, OUTSIDE_FIRST};
use super::sides::{Side, Sides};

/// How far from a line a step still counts for it: about an edge's width, coarser while seeking.
const FINE: f32 = 1.5;
const COARSE: f32 = 3.0;
/// The most a capture's frame turns or a side slopes, radians.
const TURN: f32 = 0.06;
const TURN_STEP: f32 = 0.003;
/// A side sought alone lies this far in from the border, and at most [`OWN_HALF`] of the way.
const BORDER: f32 = 4.0;
const OWN_HALF: f32 = 0.42;
/// The gate lies within the holder's window or covers it, give or take this.
const WINDOW_SLACK: f32 = 40.0;
const FAR: f32 = 0.15;
/// A side's ends aren't read: the corners are round, and the next side's rebate crosses there.
const ENDS: f32 = 0.02;
/// Shares of the strips in view: a side shows at [`SHOWS`], and measures the gate at [`STRONG`].
const SHOWS: f32 = 0.25;
const STRONG: f32 = 0.3;
const STRONG_STRIPS: usize = 16;
/// The most a gate's opposite sides turn apart, [top and bottom, left and right].
const APART: [f32; 2] = [0.02, 0.05];
const SHEAR: f32 = 0.03;
const ASPECT: f32 = 0.06;
const TRIED: usize = 20;
const SAMPLE: usize = 36;
/// Captures that show both sides strongly for the roll to measure a dimension (or all, if fewer).
const MEASURED: usize = 3;
/// A capture's own line is sought within this of the gate's: units, slope.
const OWN: (f32, f32) = (3.0, 0.004);
/// A side whose halves turn apart by more than this, radians, on half the captures, bends: a straight one
/// turns up to 0.010 (a lens's barrel), the gate of a compact camera 0.017 to 0.040 at one end.
const BENT: f32 = 0.015;
/// Below this weight on its two sides, an axis takes the middle of the holder's window.
const PLACED: f32 = 8.0;
pub(super) const LINES: usize = 4;
const APART_LINES: f32 = 4.0;
const FAINT: f32 = 0.1;
/// A capture is off the gate by more than this (units) and less than [`OFF_MOST`] of it.
const OFF: f32 = 3.0;
const OFF_MOST: f32 = 0.04;
const OFF_SHARE: usize = 10;
const OFF_LEAST: usize = 4;
const GAIN: f32 = 0.03;
const GAIN_LEAST: f32 = 20.0;

type P2 = [f32; 2];

/// As the frame lies on the capture, not its long and short sides.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Size {
    pub across: f32,
    pub down: f32,
}

/// From its centre: top and bottom at `down = c + s × across`, sides at `across = c + s × down`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Gate {
    c: Sides<f32>,
    s: Sides<f32>,
}

/// The gate's centre from the capture's, and its turn (radians, clockwise).
#[derive(Clone, Copy, Debug, Default)]
struct Motion {
    tx: f32,
    ty: f32,
    rot: f32,
}

/// Where a line crosses the middle, its slope, its weight, and the strips it was read on.
type Found = (f32, f32, f32, usize);

impl Gate {
    fn corners(&self) -> [P2; 4] {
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

fn own_half(o: &Observation, side: Side) -> (f32, f32) {
    let depth = o.depth(side);
    if OUTSIDE_FIRST[side] {
        (BORDER, OWN_HALF * depth)
    } else {
        ((1.0 - OWN_HALF) * depth, depth - BORDER)
    }
}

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

fn line_alone(o: &Observation, side: Side) -> Found {
    let mut best = (own_half(o, side).0, 0.0, -1.0);
    vote(o, side, |_, c, s, v| {
        if v > best.2 {
            best = (c, s, v);
        }
    });
    line_near(o, side, (best.0, best.1), (1.5, TURN_STEP), (0.0, f32::MAX))
}

/// FR-GEO-09: with where the holder ends, when in view; each with the span it was seen over.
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
    // A line within APART_LINES of a kept one is that one, or a part of it fitted on its own.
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

/// As segments on the capture, their ends in units.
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

fn way_round(aspect: f32, w: f32, h: f32) -> f32 {
    let (a, b) = (aspect.max(1.0 / aspect), aspect.min(1.0 / aspect));
    if (w / h / a).ln().abs() <= (w / h / b).ln().abs() {
        a
    } else {
        b
    }
}

fn fits(aspect: Option<f32>, w: f32, h: f32) -> bool {
    aspect.is_none_or(|a| (w / h / way_round(a, w, h) - 1.0).abs() < ASPECT)
}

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

struct Fitted {
    gate: Gate,
    motions: Vec<(Motion, f32)>,
    measured: bool,
    hidden: Sides<bool>,
    bent: Sides<bool>,
}

/// How far each side's far half turns from its near half on the capture, where both show.
fn bends(o: &Observation, q: &Gate, m: Motion) -> Sides<Option<f32>> {
    let p = q.corners().map(|p| m.onto(p, o.extent));
    let lines = lines_of(&p, o.extent);
    let ends = sides_of(p);
    Sides::from_fn(|side| {
        let [a, b] = ends[side];
        let along = side.along();
        let (lo, hi) = (a[along].min(b[along]), a[along].max(b[along]));
        let (pad, mid) = (ENDS * (hi - lo), (lo + hi) / 2.0);
        let near = line_near(o, side, lines[side], (4.0, TURN / 2.0), (lo + pad, mid));
        let far = line_near(o, side, lines[side], (4.0, TURN / 2.0), (mid, hi - pad));
        (shows(&near) && shows(&far)).then_some(far.1 - near.1)
    })
}

/// How far past `across`, the opposite side's own line, the holder ends on `side`, units.
fn shows_to_holder(o: &Observation, m: Motion, across: &Found, side: Side) -> Option<f32> {
    let p = holder_end(o, m, side)?;
    let (j, k) = (side.along(), side.normal());
    let from = p[k] - (across.0 + across.1 * p[j]);
    Some(if OUTSIDE_FIRST[side] { -from } else { from })
}

/// At the capture's middle, in the gate's space.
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

/// From medians of what doesn't move with the film, so a hidden or thin side can't drag the gate.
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
    let mut bent = Sides::default();
    for round in 0..4 {
        let own: Vec<Sides<Found>> = caps
            .par_iter()
            .zip(&motions)
            .map(|(o, m)| own_sides(o, &gate, m.0))
            .collect();
        let middle = |mut v: Vec<f32>| (v.len() >= need).then(|| median(&mut v)).flatten();
        // A length from the aspect is no measure: what shows up to the holder can outdo it.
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
        if round == 0 {
            let seen: Vec<Sides<Option<f32>>> = caps
                .par_iter()
                .zip(&motions)
                .map(|(o, m)| bends(o, &gate, m.0))
                .collect();
            bent = Sides::from_fn(|side| {
                middle(seen.iter().filter_map(|b| b[side]).map(f32::abs).collect())
                    .is_some_and(|b| b > BENT)
            });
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
        // A bent side has no one direction: it takes the straight side's across, as a hidden side does.
        for side in Side::ALL
            .into_iter()
            .filter(|&s| bent[s] && !bent[s.opposite()])
        {
            gate.s[side] = gate.s[side.opposite()];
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
        bent,
    }
}

/// What one setup makes the same on every capture of a roll, or of a run of it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Setup {
    /// `None` when no capture shows a pair of opposite sides.
    pub(super) gate: Option<Gate>,
    /// Width and height both measured; else one is the aspect of the other, and none is sure.
    pub(super) measured: bool,
    /// The roll's median turn, for a capture that shows no side.
    pub(super) turn: f32,
    /// The roll's holder is plainly one: on half its captures (glare lifts its density on a few).
    pub(super) opaque: bool,
    /// Per side: the roll's holder hides it on every capture, and the frame runs on under it.
    pub(super) hidden: Sides<bool>,
    /// Per side: its edge bends on the roll's captures, so it lies as the side across does.
    #[serde(default)]
    pub(super) bent: Sides<bool>,
    /// FR-GEO-11: places the frames the gate isn't sure of instead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) taught: Option<Gate>,
}

impl Setup {
    /// Observations in capture order; `aspect` is long side over short, `None` for no set shape.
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
                bent: f.bent,
                taught: None,
            }
        };
        // Two magnifications: one point along the roll where the captures' size changes.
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

    pub fn size(&self) -> Option<Size> {
        self.gate.map(|g| g.size())
    }

    /// FR-GEO-11: `corners` (TL, TR, BR, BL, normalised) teach capture `at`'s run the frame's size.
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

    pub(super) fn as_taught(&self) -> Option<Setup> {
        Some(Setup {
            gate: Some(self.taught?),
            hidden: Sides::default(),
            taught: None,
            ..self.clone()
        })
    }
}

pub(super) struct Located {
    /// TL, TR, BR, BL, units.
    pub(super) corners: [P2; 4],
    /// Per side: the capture shows a line of its own where the gate lies.
    pub(super) shown: Sides<bool>,
    /// Per side not shown: a strong line further in, where the frame may end instead.
    pub(super) rival: Sides<bool>,
}

/// A side the capture shows is its own line: the film lies a little differently on each capture.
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
    // A bent side shown: its place from the capture, its direction from the side across.
    for side in Side::ALL
        .into_iter()
        .filter(|&s| shown[s] && setup.bent[s] && !setup.bent[s.opposite()])
    {
        frame.s[side] = frame.s[side.opposite()];
    }
    // A hidden side lies as the one across, where the holder ends: its place, not its direction.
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
