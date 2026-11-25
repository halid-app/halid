//! Stage 1: what one capture shows of its frame's edges, in [`UNITS`], nothing decided (§9.3).

use serde::{Deserialize, Serialize};

use super::classes::{log_density, Levels};
use super::sides::{Side, Sides};
use crate::pipeline::LinearFrame;

/// The capture's short side: a unit is a 4:3 capture's detail pixel, about four sensor pixels.
pub const UNITS: f32 = 972.0;

/// A strip is two halves, pixels: the film outside an edge reads the same in both.
const HALF: usize = 6;
const STEP: usize = 2;
/// The band outside a place starts `OUT_GAP` out, past the edge's own ramp.
const OUT_BAND: usize = 2;
const OUT_GAP: usize = 1;
const IN_BAND: usize = 8;
const IN_GAP: usize = 1;
/// A step this deep (log density) weighs all it can.
const DEEP: f32 = 0.08;
/// The band outside lies this far below the base to this far above it.
const OUTSIDE: (f32, f32) = (-0.08, 0.35);
/// How fast the weight falls past [`OUTSIDE`], and with the band's unevenness (log density).
const OFF_LEVEL: f32 = 0.05;
const UNEVEN: f32 = 0.04;
const LEAST: f32 = 0.1;
const CLEAR_RUN: usize = 2;

/// Whether a side's outside is at the start of its strips' profiles.
pub(super) const OUTSIDE_FIRST: Sides<bool> = Sides {
    top: true,
    right: false,
    bottom: false,
    left: true,
};

/// Where along the strip's profile (units), and its weight, 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Step(pub(super) f32, pub(super) f32);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Observation {
    /// Across and down, units.
    pub(super) extent: [f32; 2],
    /// Units; strip `i` of a side is centred `(i + 0.5) * strip` along it.
    pub(super) strip: f32,
    /// Per side and strip, in order along the profile.
    pub(super) steps: Sides<Vec<Vec<Step>>>,
    /// Where the holder ends on each side, on half its strips; the capture's border with none.
    pub(super) window: Sides<f32>,
    pub(super) opaque: bool,
}

impl Observation {
    /// How long a side's strips' profiles are, units.
    pub(super) fn depth(&self, side: Side) -> f32 {
        self.extent[side.normal()]
    }

    /// How long a side's direction is, units.
    pub(super) fn length(&self, side: Side) -> f32 {
        self.extent[side.along()]
    }

    /// The strip's heaviest step at `at`, falling to nothing `reach` units away.
    pub(super) fn weight(&self, side: Side, strip: usize, at: f32, reach: f32) -> f32 {
        self.steps[side][strip]
            .iter()
            .map(|s| s.1 * (1.0 - ((at - s.0) / reach).powi(2)))
            .fold(0.0, f32::max)
    }
}

pub(super) fn observe(frame: &LinearFrame, levels: &Levels) -> Option<Observation> {
    // About a pixel to the unit, whatever the proxy's size: the bands are so many pixels wide.
    let (w, h) = (frame.image.width, frame.image.height);
    let k = ((w.min(h) as f32 / UNITS).round() as usize).max(1);
    let small;
    let frame = if k > 1 {
        small = frame.downsample(w.max(h).div_ceil(k));
        &small
    } else {
        frame
    };
    let (w, h) = (frame.image.width, frame.image.height);
    if w.min(h) < 64 {
        return None;
    }
    let unit = UNITS / w.min(h) as f32;
    let l: Vec<f32> = frame
        .image
        .data
        .iter()
        .zip(&frame.clipped.data)
        .map(|(&p, &c)| if c { 0.0 } else { log_density(p).min(3.0) })
        .collect();
    let mut down = vec![vec![0f32; h]; w / HALF];
    let mut across = vec![vec![0f32; w]; h / HALF];
    for y in 0..h {
        for x in 0..w {
            let d = l[y * w + x] / HALF as f32;
            if let Some(p) = down.get_mut(x / HALF) {
                p[y] += d;
            }
            if let Some(p) = across.get_mut(y / HALF) {
                p[x] += d;
            }
        }
    }
    let mut window = Sides::default();
    let steps = Sides::from_fn(|side| {
        let halves = match side {
            Side::Top | Side::Bottom => &down,
            Side::Right | Side::Left => &across,
        };
        let rev = !OUTSIDE_FIRST[side];
        let mut ends: Vec<f32> = Vec::new();
        let strips = halves
            .as_chunks::<2>()
            .0
            .iter()
            .map(|[a, b]| {
                let p = Profile::of(a, b, rev);
                ends.extend(p.holder_end(levels.holder));
                let mut steps = p.steps(levels.base);
                steps.iter_mut().for_each(|s| s.0 *= unit);
                steps
            })
            .collect();
        let len = halves[0].len() as f32;
        window[side] = unit
            * match median(&mut ends) {
                Some(e) if rev => len - e,
                Some(e) => e,
                None if rev => len,
                None => 0.0,
            };
        strips
    });
    Some(Observation {
        extent: [w as f32 * unit, h as f32 * unit],
        strip: (2 * HALF) as f32 * unit,
        steps,
        window,
        opaque: levels.opaque,
    })
}

pub(super) fn median(v: &mut [f32]) -> Option<f32> {
    v.sort_by(f32::total_cmp);
    v.get(v.len() / 2).copied()
}

/// Running sums from the outside in: of the halves' mean, of its square, and of their difference.
struct Profile {
    sum: Vec<f64>,
    squares: Vec<f64>,
    apart: Vec<f64>,
    rev: bool,
}

impl Profile {
    fn of(a: &[f32], b: &[f32], rev: bool) -> Self {
        let n = a.len();
        let mut p = Profile {
            sum: vec![0.0; n + 1],
            squares: vec![0.0; n + 1],
            apart: vec![0.0; n + 1],
            rev,
        };
        for k in 0..n {
            let j = if rev { n - 1 - k } else { k };
            let m = ((a[j] + b[j]) / 2.0) as f64;
            p.sum[k + 1] = p.sum[k] + m;
            p.squares[k + 1] = p.squares[k] + m * m;
            p.apart[k + 1] = p.apart[k] + (a[j] - b[j]).abs() as f64;
        }
        p
    }

    fn len(&self) -> usize {
        self.sum.len() - 1
    }

    fn mean(of: &[f64], lo: usize, hi: usize) -> f32 {
        ((of[hi] - of[lo]) / (hi - lo) as f64) as f32
    }

    fn step(&self, p: usize) -> f32 {
        Self::mean(&self.sum, p, p + STEP) - Self::mean(&self.sum, p - STEP, p)
    }

    fn weight(&self, p: usize, base: f32) -> f32 {
        let (lo, hi) = (p - OUT_GAP - OUT_BAND, p - OUT_GAP);
        let out = Self::mean(&self.sum, lo, hi);
        let inside = Self::mean(
            &self.sum,
            p + IN_GAP,
            (p + IN_GAP + IN_BAND).min(self.len()),
        );
        let (step, deeper) = (self.step(p), inside - out);
        if step <= 0.0 || deeper <= 0.0 {
            return 0.0;
        }
        let spread = (Self::mean(&self.squares, lo, hi) - out * out)
            .max(0.0)
            .sqrt();
        let apart = Self::mean(&self.apart, lo, hi);
        let o = out - base;
        let off = (OUTSIDE.0 - o).max(o - OUTSIDE.1).max(0.0);
        (step / DEEP).min(1.0)
            * (deeper / DEEP).min(1.0)
            * (-(spread / UNEVEN).powi(2) - (apart / UNEVEN).powi(2) - (off / OFF_LEVEL).powi(2))
                .exp()
    }

    /// In pixels from the capture's near border.
    fn steps(&self, base: f32) -> Vec<Step> {
        let n = self.len();
        let (lo, hi) = (OUT_GAP + OUT_BAND, n.saturating_sub(IN_GAP + STEP));
        let weights: Vec<f32> = (0..=n)
            .map(|p| {
                if (lo..=hi).contains(&p) {
                    self.weight(p, base)
                } else {
                    0.0
                }
            })
            .collect();
        let mut steps: Vec<Step> = (lo + 1..hi)
            .filter(|&p| {
                weights[p] >= LEAST && weights[p] >= weights[p - 1] && weights[p] > weights[p + 1]
            })
            .map(|p| {
                let (a, b, c) = (self.step(p - 1), self.step(p), self.step(p + 1));
                let bend = a - 2.0 * b + c;
                let fine = if bend < 0.0 {
                    (0.5 * (a - c) / bend).clamp(-1.0, 1.0)
                } else {
                    0.0
                };
                let at = p as f32 + fine;
                Step(if self.rev { n as f32 - at } else { at }, weights[p])
            })
            .collect();
        steps.sort_by(|a, b| a.0.total_cmp(&b.0));
        steps
    }

    /// Pixels in from the outside.
    fn holder_end(&self, holder: f32) -> Option<f32> {
        (0..self.len().saturating_sub(CLEAR_RUN))
            .find(|&j| (j..j + CLEAR_RUN).all(|k| Self::mean(&self.sum, k, k + 1) < holder))
            .map(|j| j as f32)
    }
}
