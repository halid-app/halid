//! Observe (stage 1): what a capture shows that could bound a frame, before
//! anything is decided about the frame. Once per capture, and kept: its
//! straight lines where the density steps, across the capture and down it,
//! each with what lies either side of it.
//!
//! A line is found from stripes along it: each stripe's density profile
//! across the line steps there, either way, and a Hough vote over a small
//! range of slopes gathers the stripes that agree. Its support is the share
//! of stripes that do. Faint lines, a frame's edge against a picture barely
//! denser than the rebate, are found again with a lower step that must
//! run the same way, denser inside, on most stripes.
//!
//! What lies either side of a line says what it can be:
//!
//! - the holder, opaque, or light (through the sprocket holes, past the
//!   film's edge): the line is where the film starts, never a frame's edge;
//! - clear film just inside it, thinner than outside: it opens onto the
//!   rebate, the edge of a band of clear film, not a frame;
//! - film both sides: a frame's edge, or a line in its picture.
//!
//! And past a line, all the way to the capture's border, there may be no
//! film at all: only the holder, or light. However soft or ragged the
//! holder's edge, the film starts at such a line or inside it, and it
//! bounds what shows of the frame ([`Candidate::bounding`]). Whether
//! film as dense as the holder is the holder is the roll's to say (see
//! [`Observation::in_roll`]). How far in the holder reaches on most of the
//! stripes is kept too, for an edge of it that makes no straight line.
//!
//! Positions are in [`UNITS`] of the capture's short side, so that what a
//! roll's captures show can be compared whatever the size of the image they
//! were found on.

use serde::{Deserialize, Serialize};

use super::classes::{log_density, Class, Levels, HOLDER_OPAQUE, LIGHT_BELOW_BASE};
use crate::pipeline::LinearFrame;

/// A capture's short side in the units detection measures it in: the
/// detail proxy's pixels on the 12 Mpx captures (1296 × 972) the rules were
/// measured on, so a length in units is that many of those pixels.
pub const UNITS: f32 = 972.0;
/// Stripes along a line, across the middle eight tenths of the capture.
const STRIPES: usize = 16;
/// The least density step, either way, a stripe's profile marks
/// (`2 · HALF` pixels apart), and how many of the strongest it keeps.
const STEP: f32 = 0.02;
const STEPS_KEPT: usize = 40;
/// The faint tier's least step and how many it keeps: a picture's dark
/// edge 0.01 or so denser than the rebate (colour-2025-12-04).
const FAINT_STEP: f32 = 0.006;
const FAINT_KEPT: usize = 80;
/// Units either side of a step a profile's step is taken over.
const HALF: f32 = 2.0;
/// The slopes a line may have (units across per unit along) and the step
/// between them: a capture turned up to 3°, and the lens's keystone.
const MAX_SLOPE: f32 = 0.05;
const SLOPE_STEP: f32 = 0.0025;
/// Units from a line within which a stripe's step lies on it.
const ON_LINE: f32 = 1.5;
/// Lines nearer than this (units) are one: the best supported.
const MERGE: f32 = 4.0;
/// A line is a candidate when this share of the stripes support it, and
/// at most this many are kept, the best supported first; of them, those
/// with `STRONG` support are the capture's lines, at most `STRONG_KEPT`.
/// The rest are only looked at again where the roll predicts an edge.
const WEAK: f32 = 0.3;
const KEPT: usize = 80;
const STRONG: f32 = 0.5;
const STRONG_KEPT: usize = 12;
/// A faint line needs this support, with this share of its stripes
/// stepping denser inside; at most `FAINT_LINES` of them.
const FAINT_SUPPORT: f32 = 0.6;
const FAINT_SAME_WAY: f32 = 0.8;
const FAINT_LINES: usize = 10;
/// How far either side of a line (units) the film is read to tell what
/// lies there.
const BESIDE: std::ops::RangeInclusive<f32> = 4.0..=8.0;
/// Units inside a line, just past its step's own width (`HALF`), the film
/// right next to it is read over: whether it opens onto clear film. A
/// strip of clear rebate between a picture's edge and a holder's lip can
/// be narrower than [`BESIDE`] reaches, and the film between a frame's edge
/// and whatever bounds it is clear.
const NEXT_TO: std::ops::RangeInclusive<f32> = 3.0..=5.0;
/// The widest band of clear film between a frame's edge and what bounds it
/// that [`strips`] reads from the two lines either side of it: the lip's
/// reach, 3% of the short side.
const STRIP: f32 = 0.03 * UNITS;
/// The film just inside a line is clear when it is within this of the
/// base on at least `CLEAR_SHARE` of its stripes.
pub(super) const CLEAR: f32 = 0.06;
pub(super) const CLEAR_SHARE: f32 = 0.8;
/// The holder reaches in along an axis as far as where film or light shows
/// on at least this share of the stripes: a holder's edge, straight or
/// ragged, crosses them all, where a picture's highlight as dense as the
/// holder, touching it, crosses a few.
const REACHED: f32 = 0.75;
/// Clipped light, as a density no film reaches.
const CLIPPED: f32 = -1.0;
/// The middle of the capture, as a share of each side from its start, and
/// the cells across and down it is kept in (see [`Observation::middle`]).
const MIDDLE: (f32, f32) = (0.3, 0.7);
const MIDDLE_CELLS: usize = 16;

/// What one capture shows that could bound a frame.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Observation {
    /// The capture's size across and down, in units.
    pub(super) extent: [f32; 2],
    /// Its lines down the capture (positions across it) and across it
    /// (positions down it).
    pub(super) lines: [Vec<Candidate>; 2],
    /// The middle of the capture as a grid of densities above its base,
    /// row by row: whether a roll's captures show one picture again and
    /// again.
    pub(super) middle: Vec<f32>,
    /// How far in the holder reaches (by its density), across and down,
    /// from the capture's near side and its far side: where film or light
    /// shows on [`REACHED`] of the stripes, whatever the shape of its edge.
    /// `None` with none at the border.
    pub(super) holder: [[Option<f32>; 2]; 2],
    /// Its holder is plainly one (see [`Levels::opaque`]).
    pub(super) opaque: bool,
}

/// A straight line on a capture where the density steps.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Candidate {
    /// Where it crosses the middle of the capture, units along its axis.
    pub(super) at: f32,
    /// Units along its axis per unit along the line.
    pub(super) slope: f32,
    /// The share of stripes whose profile steps on it.
    pub(super) support: f32,
    pub(super) kind: Kind,
    pub(super) tier: Tier,
    /// The density steps up going inwards, towards the capture's middle,
    /// on most of its stripes.
    pub(super) denser_inside: bool,
    /// What lies past it, all the way to the capture's border, on at least
    /// [`CLEAR_SHARE`] of its stripes: only the holder (by its density: see
    /// [`Observation::in_roll`]), only light, or film somewhere.
    pub(super) past: Class,
}

/// What a line can be, by what lies either side of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Kind {
    /// The holder is on one side: the film starts there.
    Holder,
    /// Light is on one side: the film starts there.
    Light,
    /// Clear film just inside it, thinner than outside: it opens onto the
    /// rebate or a gap.
    Clear,
    /// Film both sides: a frame's edge, or a line in the picture.
    Film,
}

impl Kind {
    /// The line bounds what can show of a frame: it is never a frame's
    /// edge.
    pub(super) fn bounds(self) -> bool {
        match self {
            Kind::Holder | Kind::Light | Kind::Clear => true,
            Kind::Film => false,
        }
    }
}

/// How a line was found.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Tier {
    /// Well supported: one of the capture's lines.
    Strong,
    /// Faint, and stepping denser inside: one of the capture's lines, its
    /// vote weighed down (see [`Candidate::weight`]).
    Faint,
    /// Little supported: looked at only where the roll predicts an edge.
    Weak,
}

impl Candidate {
    /// What the line is as a bound on what shows of a frame: where no film
    /// shows past it, the film starts at it, at the holder or at light,
    /// whatever lies right beside it (a holder's soft edge reads as film).
    /// It may be a frame's edge all the same, hidden just there: its
    /// [`kind`](Self::kind) says what it can be for the roll's frame size.
    pub(super) fn bounding(&self) -> Kind {
        match self.past {
            Class::Holder => Kind::Holder,
            Class::Light => Kind::Light,
            Class::Film => self.kind,
        }
    }

    /// One of the capture's lines, not only a weak one.
    pub(super) fn main(&self) -> bool {
        match self.tier {
            Tier::Strong | Tier::Faint => true,
            Tier::Weak => false,
        }
    }

    /// What it counts for in the roll's votes on the frame's size: its
    /// support, a faint line's less, for faint steps are the picture's
    /// more often.
    pub(super) fn weight(&self) -> f32 {
        match self.tier {
            Tier::Faint => 0.7 * self.support,
            Tier::Strong | Tier::Weak => self.support,
        }
    }
}

impl Observation {
    /// The observation as the capture's roll reads it, its holder plainly
    /// one (`opaque`) or not: one setup holds every frame of a roll, so
    /// what is as dense as the holder all the way to the border is the
    /// holder on every capture of a roll with one, and dense film (the next
    /// frame's picture, a fogged gap) on a roll without.
    pub(super) fn in_roll(&self, opaque: bool) -> Self {
        let mut read = self.clone();
        read.opaque = opaque;
        if !opaque {
            read.holder = [[None; 2]; 2];
            for l in read.lines.iter_mut().flatten() {
                if l.past == Class::Holder {
                    l.past = Class::Film;
                }
            }
        }
        read
    }

    /// The holder's edge along `axis` at the capture's near side (`far`
    /// false) or its far side, as a line where it reaches: one with no
    /// support of its own, so that a line found at the same place stands
    /// for it.
    pub(super) fn holder(&self, axis: usize, far: bool) -> Option<Candidate> {
        Some(Candidate {
            at: self.holder[axis][usize::from(far)]?,
            slope: 0.0,
            support: 0.0,
            kind: Kind::Holder,
            tier: Tier::Strong,
            denser_inside: false,
            past: Class::Holder,
        })
    }

    /// Its lines along `axis` (0: positions across, 1: down) that are among
    /// the capture's own.
    pub(super) fn main(&self, axis: usize) -> impl Iterator<Item = &Candidate> {
        self.lines[axis].iter().filter(|l| l.main())
    }
}

/// Observe a capture: its detail proxy, flat-fielded, with the densities
/// that tell its holder, light and film apart.
pub(super) fn observe(frame: &LinearFrame, levels: &Levels) -> Option<Observation> {
    let detail_short = frame.image.width.min(frame.image.height) as f32;
    // Lines are looked for on an image near the size the rules were
    // measured at.
    let long = frame.image.width.max(frame.image.height);
    let edge = long.div_ceil(((detail_short / UNITS).round() as usize).max(1));
    // The factor `downsample` shrinks by.
    let k = long.div_ceil(edge).max(1);
    let small = frame.downsample(edge);
    let (w, h) = (small.image.width, small.image.height);
    if w < 64 || h < 64 {
        return None;
    }
    let density: Vec<f32> = small
        .image
        .data
        .iter()
        .zip(&small.clipped.data)
        .map(|(&p, &c)| if c { CLIPPED } else { log_density(p) })
        .collect();
    // Pixels of the small image per unit.
    let px = detail_short / UNITS / k as f32;
    let finder = Finder {
        px,
        levels: *levels,
    };
    let (across, holder_across) = finder.lines(&|a, b| density[b * w + a], w, h);
    let (down, holder_down) = finder.lines(&|a, b| density[a * w + b], h, w);
    Some(Observation {
        extent: [w as f32 / px, h as f32 / px],
        lines: [across, down],
        middle: middle(&density, w, h, levels.base),
        holder: [holder_across, holder_down],
        opaque: levels.opaque,
    })
}

/// The middle of a capture (see [`MIDDLE`]): each cell's median density
/// above the base.
fn middle(density: &[f32], w: usize, h: usize, base: f32) -> Vec<f32> {
    let span = |n: usize, i: usize| {
        let at = |t: f32| (n as f32 * t) as usize;
        let (from, to) = (at(MIDDLE.0), at(MIDDLE.1));
        let cell = (to - from) as f32 / MIDDLE_CELLS as f32;
        from + (i as f32 * cell) as usize..from + ((i + 1) as f32 * cell) as usize
    };
    let mut cells = Vec::with_capacity(MIDDLE_CELLS * MIDDLE_CELLS);
    let mut v = Vec::new();
    for cy in 0..MIDDLE_CELLS {
        for cx in 0..MIDDLE_CELLS {
            v.clear();
            for y in span(h, cy) {
                v.extend(span(w, cx).map(|x| density[y * w + x]));
            }
            cells.push(median(&mut v).map_or(0.0, |m| m - base));
        }
    }
    cells
}

/// The median, the upper of the two middle values.
fn median(v: &mut [f32]) -> Option<f32> {
    if v.is_empty() {
        return None;
    }
    let k = v.len() / 2;
    Some(*v.select_nth_unstable_by(k, f32::total_cmp).1)
}

/// The line finder on one capture.
struct Finder {
    /// Pixels per unit.
    px: f32,
    levels: Levels,
}

/// A step marked on one stripe's profile: where (its sample index, between
/// samples by a parabola) and its size, signed, denser going up the axis.
type Mark = (f32, f32);

/// One stripe across the lines: its range along them and its profile.
struct Stripe {
    middle: f32,
    profile: Vec<f32>,
}

impl Finder {
    /// A density's class, clipped light as [`CLIPPED`].
    fn class(&self, density: f32) -> Class {
        self.levels.class(density, density == CLIPPED)
    }

    /// The lines along one axis of an image of `la` positions by `lb` along
    /// them, `get(a, b)` its density at position `a`, `b` along; and how
    /// far in the holder reaches from its near and its far side.
    fn lines(
        &self,
        get: &dyn Fn(usize, usize) -> f32,
        la: usize,
        lb: usize,
    ) -> (Vec<Candidate>, [Option<f32>; 2]) {
        let half = ((HALF * self.px).round() as usize).max(1);
        let (b0, b1) = (lb / 10, lb * 9 / 10);
        let mut buf = Vec::new();
        let stripes: Vec<Stripe> = (0..STRIPES)
            .map(|s| {
                let (sb0, sb1) = (
                    b0 + (b1 - b0) * s / STRIPES,
                    b0 + (b1 - b0) * (s + 1) / STRIPES,
                );
                let profile = (0..la)
                    .map(|a| {
                        buf.clear();
                        buf.extend((sb0..sb1).map(|b| get(a, b)));
                        median(&mut buf).unwrap_or(CLIPPED)
                    })
                    .collect();
                Stripe {
                    middle: (sb0 + sb1) as f32 / 2.0,
                    profile,
                }
            })
            .collect();
        let steps: Vec<Vec<f32>> = stripes
            .iter()
            .map(|s| {
                let p = &s.profile;
                (0..la)
                    .map(|a| {
                        if a >= half && a + half < la {
                            p[a + half] - p[a - half]
                        } else {
                            0.0
                        }
                    })
                    .collect()
            })
            .collect();
        let marks = |least: f32, kept: usize| -> Vec<Vec<Mark>> {
            steps
                .iter()
                .map(|g| {
                    let mut m: Vec<Mark> = (half + 1..la.saturating_sub(half + 1))
                        .filter_map(|a| {
                            let (l, c, r) = (g[a - 1].abs(), g[a].abs(), g[a + 1].abs());
                            (c >= least && c >= l && c > r).then(|| {
                                let den = l - 2.0 * c + r;
                                let off = if den < 0.0 {
                                    (0.5 * (l - r) / den).clamp(-0.5, 0.5)
                                } else {
                                    0.0
                                };
                                (a as f32 + off, g[a])
                            })
                        })
                        .collect();
                    m.sort_by(|x, y| y.1.abs().total_cmp(&x.1.abs()));
                    m.truncate(kept);
                    m
                })
                .collect()
        };
        let middle = lb as f32 / 2.0;
        let lines = Lines {
            finder: self,
            stripes: &stripes,
            middle,
            la,
        };
        let strong_marks = marks(STEP, STEPS_KEPT);
        let mut found: Vec<Candidate> = Vec::new();
        for (slope, at) in lines.hough(&strong_marks, WEAK, &[], KEPT) {
            found.push(lines.build(slope, at, &strong_marks, Tier::Weak).candidate);
        }
        for l in found
            .iter_mut()
            .filter(|l| l.support >= STRONG)
            .take(STRONG_KEPT)
        {
            l.tier = Tier::Strong;
        }
        let strong: Vec<f32> = found
            .iter()
            .filter(|l| l.tier == Tier::Strong)
            .map(|l| l.at * self.px)
            .collect();
        let faint_marks = marks(FAINT_STEP, FAINT_KEPT);
        let faint: Vec<Candidate> = lines
            .hough(&faint_marks, FAINT_SUPPORT, &strong, 3 * FAINT_LINES)
            .into_iter()
            .map(|(slope, at)| lines.build(slope, at, &faint_marks, Tier::Faint))
            .filter(|l| l.support >= FAINT_SUPPORT && l.denser_inside_share >= FAINT_SAME_WAY)
            .take(FAINT_LINES)
            .collect::<Vec<_>>()
            .into_iter()
            .map(|l| l.candidate)
            .collect();
        found.extend(faint);
        strips(&mut found, self.px, la);
        (
            found,
            [false, true].map(|far| self.holder(&stripes, la, far)),
        )
    }

    /// How far in (units) the holder reaches from the near side of the
    /// stripes' profiles (`far` false) or their far side: to where film or
    /// light shows on [`REACHED`] of them.
    fn holder(&self, stripes: &[Stripe], la: usize, far: bool) -> Option<f32> {
        let at = |i: usize| if far { la - 1 - i } else { i };
        let mut reaches: Vec<usize> = stripes
            .iter()
            .map(|s| {
                (0..la)
                    .position(|i| self.class(s.profile[at(i)]) != Class::Holder)
                    .unwrap_or(la)
            })
            .collect();
        reaches.sort_unstable();
        let reached = ((reaches.len() as f32 * REACHED).ceil() as usize).checked_sub(1)?;
        let n = *reaches.get(reached)?;
        (n > 0 && n < la).then(|| at(n - 1).max(at(n)) as f32 / self.px)
    }
}

/// Lines with a narrow band of clear film just inside them, found from the
/// lines themselves: one stepping thinner going inwards, and within
/// [`STRIP`] inside it one stepping denser, the film between them the
/// thinnest. The outer opens onto clear film (a strip of rebate between a
/// picture's edge and a holder's lip, or between a picture and a fogged
/// gap); the inner is the frame's edge. Narrower than [`NEXT_TO`] reaches,
/// the band can't be read beside the outer line itself.
fn strips(lines: &mut [Candidate], px: f32, la: usize) {
    let extent = la as f32 / px;
    let middle = extent / 2.0;
    let inwards = |l: &Candidate| if l.at < middle { 1.0 } else { -1.0 };
    // Where a frame's bounds can lie: the outer three tenths each side.
    let outside = |at: f32| at < 0.3 * extent || at > 0.7 * extent;
    let outer: Vec<usize> = (0..lines.len())
        .filter(|&i| {
            let l = &lines[i];
            outside(l.at)
                && l.main()
                && l.kind == Kind::Film
                && !l.denser_inside
                && lines.iter().any(|m| {
                    let d = (m.at - l.at) * inwards(l);
                    m.main() && m.kind == Kind::Film && m.denser_inside && d > 0.0 && d <= STRIP
                })
        })
        .collect();
    for i in outer {
        lines[i].kind = Kind::Clear;
    }
}

/// The lines along one axis, as their stripes show them.
struct Lines<'a> {
    finder: &'a Finder,
    stripes: &'a [Stripe],
    /// The middle of the capture along the lines, pixels.
    middle: f32,
    la: usize,
}

/// A line as built, with the share of its stripes that step denser inside.
struct Built {
    candidate: Candidate,
    denser_inside_share: f32,
}

impl std::ops::Deref for Built {
    type Target = Candidate;
    fn deref(&self) -> &Candidate {
        &self.candidate
    }
}

impl Lines<'_> {
    fn slopes() -> impl Iterator<Item = f32> {
        let n = (2.0 * MAX_SLOPE / SLOPE_STEP).round() as usize;
        (0..=n).map(|i| -MAX_SLOPE + SLOPE_STEP * i as f32)
    }

    /// The best supported lines through the stripes' marks, at least
    /// `least` of the stripes each, none within [`MERGE`] of another or of
    /// `taken` (pixels): their slopes and where they cross the middle
    /// (whole pixels).
    fn hough(
        &self,
        marks: &[Vec<Mark>],
        least: f32,
        taken: &[f32],
        kept: usize,
    ) -> Vec<(f32, f32)> {
        let px = self.finder.px;
        let tol = ON_LINE * px;
        let pad = (MAX_SLOPE * self.middle).ceil() as i64 + 2;
        let bins = self.la as i64 + 2 * pad;
        let mut found: Vec<(u32, f32, f32, i64)> = Vec::new();
        for slope in Self::slopes() {
            let mut support = vec![0u32; bins as usize];
            let mut size = vec![0f32; bins as usize];
            let mut last = vec![usize::MAX; bins as usize];
            for (s, stripe) in self.stripes.iter().enumerate() {
                let dy = stripe.middle - self.middle;
                for &(pos, g) in &marks[s] {
                    let c = pos - slope * dy;
                    for at in (c - tol).ceil() as i64..=(c + tol).floor() as i64 {
                        let i = at + pad;
                        if !(0..bins).contains(&i) {
                            continue;
                        }
                        let i = i as usize;
                        if last[i] != s {
                            last[i] = s;
                            support[i] += 1;
                            size[i] += g.abs();
                        }
                    }
                }
            }
            for i in 0..bins as usize {
                if support[i] as f32 >= least * STRIPES as f32 {
                    found.push((support[i], size[i], slope, i as i64 - pad));
                }
            }
        }
        found.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.total_cmp(&a.1)));
        let merge = MERGE * px;
        let mut kept_at: Vec<(f32, f32)> = Vec::new();
        for (_, _, slope, at) in found {
            let at = at as f32;
            if kept_at.iter().any(|k| (k.1 - at).abs() <= merge)
                || taken.iter().any(|&t| (t - at).abs() <= merge)
            {
                continue;
            }
            kept_at.push((slope, at));
            if kept_at.len() == kept {
                break;
            }
        }
        kept_at
    }

    /// What lies past `from` on a stripe's profile going `dir`, from just
    /// past the step's own width to the capture's border: the holder or
    /// light when no film shows there at all (the class nearest the line),
    /// else film.
    fn past(&self, profile: &[f32], from: f32, dir: f32) -> Class {
        let first = from + dir * (BESIDE.start() * self.finder.px).round();
        let mut classes = (0..)
            .map(|d| (first + dir * d as f32).round() as i64)
            .take_while(|&i| (0..self.la as i64).contains(&i))
            .map(|i| self.finder.class(profile[i as usize]));
        let Some(nearest) = classes.next() else {
            return Class::Film;
        };
        if nearest != Class::Film && classes.all(|c| c != Class::Film) {
            nearest
        } else {
            Class::Film
        }
    }

    /// The line of `slope` crossing the middle at `at` (pixels): its
    /// support from `marks`, and what lies either side of it.
    fn build(&self, slope: f32, at: f32, marks: &[Vec<Mark>], tier: Tier) -> Built {
        let px = self.finder.px;
        let base = self.finder.levels.base;
        let tol = ON_LINE * px;
        // Positions grow inwards on the near half of the capture.
        let near_half = at < self.la as f32 / 2.0;
        let inwards = if near_half { 1.0 } else { -1.0 };
        let (mut steps, mut inside, mut outside) = (Vec::new(), Vec::new(), Vec::new());
        // Per stripe stepping on it, what lies past it to the border.
        let mut past: Vec<Class> = Vec::new();
        // Per stripe stepping on it, the film right next to it inside, and
        // just outside.
        let mut sides: Vec<(f32, f32)> = Vec::new();
        let read = |profile: &[f32], from: f32, dir: f32, range: &std::ops::RangeInclusive<f32>| {
            let (lo, hi) = (
                (range.start() * px).round() as i64,
                (range.end() * px).round().max(range.start() * px) as i64,
            );
            (lo..=hi)
                .map(|d| (from + dir * d as f32).round() as i64)
                .filter(|&i| (0..self.la as i64).contains(&i))
                .map(|i| profile[i as usize])
                .collect::<Vec<f32>>()
        };
        let beside = |profile: &[f32], from: f32, dir: f32| read(profile, from, dir, &BESIDE);
        for (s, stripe) in self.stripes.iter().enumerate() {
            let on = at + slope * (stripe.middle - self.middle);
            let Some(&(_, g)) = marks[s]
                .iter()
                .filter(|m| (m.0 - on).abs() <= tol)
                .min_by(|a, b| (a.0 - on).abs().total_cmp(&(b.0 - on).abs()))
            else {
                continue;
            };
            steps.push(g);
            let (i, mut o) = (
                beside(&stripe.profile, on, inwards),
                beside(&stripe.profile, on, -inwards),
            );
            inside.extend_from_slice(&i);
            outside.extend_from_slice(&o);
            past.push(self.past(&stripe.profile, on, -inwards));
            // The film right next to it inside: a narrow clear strip too.
            let mut next = read(&stripe.profile, on, inwards, &NEXT_TO);
            if let (Some(n), Some(o)) = (median(&mut next), median(&mut o)) {
                sides.push((n, o));
            }
        }
        let level = |v: &mut Vec<f32>| median(v).unwrap_or(f32::NAN);
        let (inside, outside) = (level(&mut inside), level(&mut outside));
        let holder = |v: f32| v >= base + HOLDER_OPAQUE;
        let light = |v: f32| v < base - LIGHT_BELOW_BASE;
        let clear = !sides.is_empty() && {
            let n = sides.len() as f32;
            let at_base = sides.iter().filter(|s| (s.0 - base).abs() <= CLEAR).count() as f32;
            let (i, o) = sides
                .iter()
                .fold((0.0, 0.0), |(i, o), s| (i + s.0, o + s.1));
            at_base >= CLEAR_SHARE * n && i < o
        };
        let kind = if holder(inside) || holder(outside) {
            Kind::Holder
        } else if light(inside) || light(outside) {
            Kind::Light
        } else if clear {
            Kind::Clear
        } else {
            Kind::Film
        };
        let n = steps.len().max(1) as f32;
        let denser_inside_share = steps.iter().filter(|g| **g * inwards > 0.0).count() as f32 / n;
        Built {
            candidate: Candidate {
                // From the profile's sample index to the pixel's middle.
                at: (at + 0.5) / px,
                slope,
                support: steps.len() as f32 / STRIPES as f32,
                kind,
                tier,
                denser_inside: denser_inside_share >= 0.5,
                past: [Class::Holder, Class::Light]
                    .into_iter()
                    .find(|c| {
                        past.iter().filter(|p| *p == c).count() as f32
                            >= CLEAR_SHARE * past.len().max(1) as f32
                    })
                    .unwrap_or(Class::Film),
            },
            denser_inside_share,
        }
    }
}
