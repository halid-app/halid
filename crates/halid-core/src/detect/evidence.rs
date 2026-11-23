//! The evidence for a frame's edge on the work image: a step from thinner
//! film outside to denser inside, or the film starting there.

use super::classes::{Class, Levels};

/// Pixels either side of an edge its step is taken over, on the work image.
pub(super) const STEP: usize = 2;
/// The t-statistic of an edge's steps that counts as full evidence.
const T_FULL: f64 = 12.0;
/// Density noise below which steps are not told apart (keeps the
/// t-statistic finite on clean edges).
pub(super) const NOISE: f64 = 0.003;
/// How much evidence the film starting at an edge is worth: a little less
/// than a step, which is the frame's own edge.
const BOUNDARY: f32 = 0.9;
/// Film outside an edge this much denser than the base is a picture, not
/// the rebate or a gap: no edge (the band to `OUTSIDE_LIMIT` fades it out).
/// Generous: unclipped light can pass for the base, 0.3 below the rebate.
pub(super) const OUTSIDE_EXCESS: f32 = 0.3;
const OUTSIDE_LIMIT: f32 = 0.4;
/// Film outside an edge with densities spread wider than this (between
/// its quartiles) is a picture: no edge (fading out to `OUTSIDE_SPREAD_LIMIT`).
const OUTSIDE_SPREAD: f32 = 0.08;
const OUTSIDE_SPREAD_LIMIT: f32 = 0.15;
/// Film within this of the base, and as even, is the rebate.
pub(super) const REBATE: f32 = 0.05;
/// The share of the film outside an edge, out to the capture's border,
/// that is light, past which its rebate is the rebate: sprocket holes.
const LIGHT_BEYOND_REBATE: f32 = 0.05;
/// What film starting at an edge is worth when the rebate is inside it:
/// below sure, for that is the rebate's edge (or a frame with no picture).
const REBATE_BOUNDARY: f32 = 0.5;
/// Evidence below which an edge is not a candidate, and below which a
/// frame's edge is unsure.
const CANDIDATE: f32 = 0.2;
pub(super) const SURE: f32 = 0.5;
/// An edge's steps are at least this many times those a little either side.
const PROMINENCE: f32 = 2.0;
/// Edge positions kept per side.
const CANDIDATES: usize = 6;

/// What lies just outside an edge, across the band, by the strongest of its
/// evidence: what makes it an edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Outside {
    /// Thinner film, and a step from it to denser inside: the rebate or a
    /// gap, as far as the film is at the base and even. `holes`: it is the
    /// rebate, with its sprocket holes beyond (see
    /// [`Evidence::rebate_outside`]).
    Film { holes: bool },
    /// The holder: the film starts there, from the holder at least as
    /// often as from light. `hides`: with the picture right up to it, and
    /// no rebate or gap between, so the holder hides the frame's edge; and
    /// the holder is plainly one (see `Levels::opaque`).
    Holder { hides: bool },
    /// Light, through the sprocket holes or past the film's edge: the film
    /// starts there.
    Light,
    /// The capture's border: the film goes on past it, so the frame's edge
    /// is out of view, and the border stands for it.
    Border,
}

impl Outside {
    /// The frame's edge is out of view: the holder or the capture's border
    /// may hide part of the frame past it.
    pub(super) fn hidden(self) -> bool {
        match self {
            Outside::Holder { hides } => hides,
            Outside::Border => true,
            Outside::Film { .. } | Outside::Light => false,
        }
    }
}

/// An edge position worth trying: what lies outside it, and its evidence
/// across the middle band.
#[derive(Clone, Copy, Debug)]
pub(super) struct Candidate {
    pub(super) e: usize,
    pub(super) outside: Outside,
    /// Its evidence: a step there, and the film starting there from the
    /// holder or light (`boundary`) or from the capture's border (`border`).
    step: f32,
    boundary: f32,
    pub(super) border: f32,
    /// What its evidence is weighed by, across the band and along any
    /// stretch of it.
    weights: Weights,
    /// The film's density just outside, when there is film there.
    pub(super) level: Option<f32>,
}

impl Candidate {
    /// How much the film starting here counts for, from the holder or light
    /// or from the capture's border.
    fn start(&self) -> f32 {
        self.boundary.max(self.border)
    }

    /// Its evidence, whatever makes it an edge.
    fn evidence(&self) -> f32 {
        self.step.max(self.start())
    }
}

/// What an edge's evidence is weighed by, from the film either side of it
/// across the band.
#[derive(Clone, Copy, Debug)]
struct Weights {
    /// A step's: how much the film just outside looks like the rebate or a
    /// gap (0–1, see [`Evidence::step_weight`]).
    step: f32,
    /// The film starting there: less with the rebate a little inside (see
    /// [`start_weight`]).
    start: f32,
}

/// What film starting at an edge is worth: less with the rebate inside it
/// (see [`REBATE_BOUNDARY`]).
pub(super) fn start_weight(rebate_inside: bool) -> f32 {
    BOUNDARY * if rebate_inside { REBATE_BOUNDARY } else { 1.0 }
}

/// The evidence for edges across one axis of a raster: at each position
/// `e` across (an edge between pixels `e − 1` and `e`), sums along it, so
/// any stretch of an edge is read at once.
pub(super) struct Evidence {
    pub(super) across: usize,
    along: usize,
    /// Per position, prefix sums along: the step (denser at higher `e`),
    /// its square, how many steps, and film starting there going up (`up`)
    /// or down (`down`) from the holder or light, or from the capture's
    /// border (`up_border`, `down_border`).
    s1: Vec<f64>,
    s2: Vec<f64>,
    n: Vec<u32>,
    up: Vec<u32>,
    down: Vec<u32>,
    up_border: Vec<u32>,
    down_border: Vec<u32>,
    /// The base's density, which the rebate and the gaps are at.
    base: f32,
    /// The holder is plainly one: a frame's edge can hide under it.
    opaque: bool,
    /// The raster, across by along.
    pixel: Vec<(f32, Class)>,
}

impl Evidence {
    pub(super) fn new(
        across: usize,
        along: usize,
        at: impl Fn(usize, usize) -> (f32, Class),
        levels: Levels,
    ) -> Self {
        let stride = along + 1;
        let size = (across + 1) * stride;
        let (mut s1, mut s2, mut n) = (vec![0f64; size], vec![0f64; size], vec![0u32; size]);
        let [mut up, mut down, mut up_border, mut down_border] = [(); 4].map(|_| vec![0u32; size]);
        let mut pixel = vec![(f32::NAN, Class::Outside); across * along];
        for a in 0..along {
            for e in 0..across {
                pixel[e * along + a] = at(e, a);
            }
        }
        let film = |e: usize, a: usize| pixel[e * along + a].1 == Class::Film;
        // The step at each position: the mean of the `STEP` pixels after it
        // less the mean of those before, all film.
        let raw: Vec<Option<f64>> = (0..=across)
            .flat_map(|e| (0..along).map(move |a| (e, a)))
            .map(|(e, a)| {
                (e >= STEP && e + STEP <= across && (e - STEP..e + STEP).all(|x| film(x, a))).then(
                    || {
                        let mean = |r: std::ops::Range<usize>| {
                            r.map(|x| pixel[x * along + a].0 as f64).sum::<f64>() / STEP as f64
                        };
                        mean(e..e + STEP) - mean(e - STEP..e)
                    },
                )
            })
            .collect();
        let holder_or_light =
            |from: Option<Class>| matches!(from, Some(Class::Holder | Class::Light)) as u32;
        let border = |from: Option<Class>| (from == Some(Class::Outside)) as u32;
        for e in 0..=across {
            for a in 0..along {
                let i = e * stride + a;
                let (mut d, mut c) = (0.0, 0);
                if let Some(step) = raw[e * along + a] {
                    d = step;
                    c = 1;
                }
                let (from_up, from_down) = (
                    film_starts(&pixel, across, along, e, a, 1),
                    film_starts(&pixel, across, along, e, a, -1),
                );
                s1[i + 1] = s1[i] + d;
                s2[i + 1] = s2[i] + d * d;
                n[i + 1] = n[i] + c;
                up[i + 1] = up[i] + holder_or_light(from_up);
                down[i + 1] = down[i] + holder_or_light(from_down);
                up_border[i + 1] = up_border[i] + border(from_up);
                down_border[i + 1] = down_border[i] + border(from_down);
            }
        }
        Self {
            across,
            along,
            s1,
            s2,
            n,
            up,
            down,
            up_border,
            down_border,
            base: levels.base,
            opaque: levels.opaque,
            pixel,
        }
    }

    /// The t-statistic of the steps at `e` over `a0..a1`, positive when the
    /// side `inside` (+1: higher `e`) is denser.
    fn t(&self, e: usize, (a0, a1): (usize, usize), inside: i8) -> f32 {
        let (i0, i1) = (e * (self.along + 1) + a0, e * (self.along + 1) + a1);
        let n = (self.n[i1] - self.n[i0]) as f64;
        if n < 0.25 * (a1 - a0) as f64 || n < 4.0 {
            return 0.0;
        }
        let m = (self.s1[i1] - self.s1[i0]) / n;
        let var = ((self.s2[i1] - self.s2[i0]) / n - m * m).max(0.0);
        (inside as f64 * m * n.sqrt() / (var + NOISE * NOISE).sqrt()) as f32
    }

    /// Whether the film starting at `e` across the band, as
    /// [`Evidence::starts`] counts it, starts from the holder at least as
    /// often as from light.
    fn starts_from_holder(&self, e: usize, (a0, a1): (usize, usize), inside: i8) -> bool {
        let (mut holder, mut light) = (0, 0);
        for x in e.saturating_sub(1)..=(e + 1).min(self.across) {
            for a in a0..a1 {
                match film_starts(&self.pixel, self.across, self.along, x, a, inside) {
                    Some(Class::Holder) => holder += 1,
                    Some(Class::Light) => light += 1,
                    _ => {}
                }
            }
        }
        holder >= light
    }

    /// How much of `a0..a1` the film starts at `e` (give or take a pixel)
    /// going towards `inside`: from the holder or light, or (`border`) from
    /// the capture's border.
    fn starts(&self, e: usize, (a0, a1): (usize, usize), inside: i8, border: bool) -> f32 {
        let counts = match (inside > 0, border) {
            (true, false) => &self.up,
            (false, false) => &self.down,
            (true, true) => &self.up_border,
            (false, true) => &self.down_border,
        };
        let stride = self.along + 1;
        let near = e.saturating_sub(1)..=(e + 1).min(self.across);
        let c: u32 = near
            .map(|x| counts[x * stride + a1] - counts[x * stride + a0])
            .sum();
        (c as f32 / (a1 - a0) as f32).min(1.0)
    }

    /// The film's densities in a strip along `e` over the band: `WIDTH`
    /// pixels from `gap` pixels out of the frame (`outward`) or into it.
    fn strip(
        &self,
        e: usize,
        band: (usize, usize),
        inside: i8,
        outward: bool,
        gap: usize,
    ) -> Vec<f32> {
        self.strip_pixels(e, band, inside, outward, gap)
            .filter(|p| p.1 == Class::Film)
            .map(|p| p.0)
            .collect()
    }

    /// The pixels of a strip (see [`Evidence::strip`]).
    fn strip_pixels(
        &self,
        e: usize,
        (a0, a1): (usize, usize),
        inside: i8,
        outward: bool,
        gap: usize,
    ) -> impl Iterator<Item = (f32, Class)> + '_ {
        const WIDTH: usize = 4;
        let up = (inside > 0) != outward;
        let range = if up {
            (e + gap).min(self.across)..(e + gap + WIDTH).min(self.across)
        } else {
            e.saturating_sub(gap + WIDTH)..e.saturating_sub(gap)
        };
        range
            .flat_map(move |x| (a0..a1).map(move |a| (x, a)))
            .map(|(x, a)| self.pixel[x * self.along + a])
    }

    /// What a step at an edge is worth: how much the film just outside it
    /// (its median density and the spread between its quartiles) looks
    /// like the rebate or a gap (0–1), near the base and even.
    fn step_weight(&self, film: Option<(f32, f32)>) -> f32 {
        let Some((median, spread)) = film else {
            return 1.0;
        };
        let level = ((OUTSIDE_LIMIT - (median - self.base)) / (OUTSIDE_LIMIT - OUTSIDE_EXCESS))
            .clamp(0.0, 1.0);
        let even = ((OUTSIDE_SPREAD_LIMIT - spread) / (OUTSIDE_SPREAD_LIMIT - OUTSIDE_SPREAD))
            .clamp(0.0, 1.0);
        level * even
    }

    /// Whether the film just outside `e`, all along the band, is at the
    /// base and even, with light beyond it out to the capture's border: the
    /// rebate and its sprocket holes. A picture's own dark, even part, or a
    /// night sky, can be at the base too, but has no light past it.
    fn rebate_outside(&self, e: usize, band: (usize, usize), inside: i8) -> bool {
        let at_base = quartiles(self.strip(e, band, inside, true, STEP))
            .is_some_and(|(median, spread)| median <= self.base + REBATE && spread <= REBATE);
        let beyond = if inside > 0 {
            0..e
        } else {
            e.min(self.across)..self.across
        };
        let (mut light, mut all) = (0, 0);
        for p in beyond
            .flat_map(|x| (band.0..band.1).map(move |a| (x, a)))
            .map(|(x, a)| self.pixel[x * self.along + a].1)
        {
            light += (p == Class::Light) as usize;
            all += (p != Class::Outside) as usize;
        }
        at_base && light as f32 >= LIGHT_BEYOND_REBATE * all as f32
    }

    /// Whether there is rebate a little inside `e`, all along the band: film
    /// at the base, and even (the rebate, or the gap past a sliver of the
    /// next frame), or light through its sprocket holes, from `from` pixels
    /// in. Film starting at `e` is then not the frame's edge (or the frame
    /// has nothing on it there): no picture is thinner than its base.
    fn rebate_inside(&self, e: usize, band: (usize, usize), inside: i8, from: usize) -> bool {
        // To an eighth of the way across.
        let reach = self.across / 8;
        (from..reach).step_by(2).any(|gap| {
            let (mut light, mut all) = (0, 0);
            for p in self.strip_pixels(e, band, inside, false, gap) {
                light += (p.1 == Class::Light) as usize;
                all += (p.1 != Class::Outside) as usize;
            }
            light as f32 >= LIGHT_BEYOND_REBATE * all as f32 && light > 0
                || quartiles(self.strip(e, band, inside, false, gap)).is_some_and(
                    |(median, spread)| median <= self.base + REBATE && spread <= REBATE,
                )
        })
    }

    /// The best edge positions in `from..to`, for a frame on side `inside`.
    pub(super) fn candidates(
        &self,
        from: usize,
        to: usize,
        band: (usize, usize),
        inside: i8,
    ) -> Vec<Candidate> {
        let all: Vec<Candidate> = (from..=to.min(self.across))
            .map(|e| self.candidate(e, band, inside))
            .collect();
        // A step, not a slope: its steps stand out from those a little either
        // side, where shading (the picture's, or the light's falloff) would
        // step as much.
        let t = |e: usize| self.t(e, band, inside).max(0.0);
        let sharp = |c: &Candidate| {
            c.step <= c.start()
                || t(c.e)
                    >= PROMINENCE
                        * t(c.e.saturating_sub(3 * STEP)).max(t((c.e + 3 * STEP).min(self.across)))
        };
        let mut peaks: Vec<Candidate> = all
            .iter()
            .enumerate()
            .filter(|(i, c)| {
                c.evidence() >= CANDIDATE
                    && all[i.saturating_sub(2)..(i + 3).min(all.len())]
                        .iter()
                        .all(|o| o.evidence() <= c.evidence())
                    && sharp(c)
            })
            .map(|(_, c)| *c)
            .collect();
        peaks.sort_by(|a, b| b.evidence().total_cmp(&a.evidence()));
        peaks.dedup_by(|a, b| a.e.abs_diff(b.e) <= 2);
        // Where the film starts always stays a candidate.
        let start = peaks
            .iter()
            .filter(|c| c.start() > c.step)
            .max_by(|a, b| a.start().total_cmp(&b.start()))
            .copied();
        peaks.truncate(CANDIDATES);
        if let Some(start) = start.filter(|s| !peaks.iter().any(|c| c.e == s.e)) {
            peaks.push(start);
        }
        if peaks.is_empty() {
            // No edge at all: the far end, for an unsure frame.
            let e = if inside > 0 {
                from
            } else {
                to.min(self.across)
            };
            let weights = Weights {
                step: 0.0,
                start: start_weight(false),
            };
            peaks.push(Candidate {
                e,
                outside: Outside::Film { holes: false },
                step: 0.0,
                boundary: 0.0,
                border: 0.0,
                weights,
                level: None,
            });
        }
        peaks
    }

    /// The evidence of the steps at `e` over a span, as far as the film
    /// outside them is the rebate's or a gap's (`weight`, see
    /// [`Evidence::step_weight`]).
    fn step(&self, e: usize, span: (usize, usize), inside: i8, weight: f32) -> f32 {
        (self.t(e, span, inside) as f64 / T_FULL).clamp(0.0, 1.0) as f32 * weight
    }

    /// An edge at `e`, read across the band.
    pub(super) fn candidate(&self, e: usize, band: (usize, usize), inside: i8) -> Candidate {
        let film = quartiles(self.strip(e, band, inside, true, STEP));
        let (starts, border) = (
            self.starts(e, band, inside, false),
            self.starts(e, band, inside, true),
        );
        // From past the holder's edge, blurred by the scanning lens. Whether
        // the holder hides the frame's edge asks from nearer it: a band of
        // rebate too thin to weigh the evidence by still shows the frame's
        // edge in view.
        let rebate_inside =
            starts.max(border) > 0.0 && self.rebate_inside(e, band, inside, 2 * STEP + 1);
        let weights = Weights {
            step: self.step_weight(film),
            start: start_weight(rebate_inside),
        };
        let (step, boundary, border) = (
            self.step(e, band, inside, weights.step),
            weights.start * starts,
            weights.start * border,
        );
        let outside = if border > step.max(boundary) {
            Outside::Border
        } else if boundary > step {
            if self.starts_from_holder(e, band, inside) {
                Outside::Holder {
                    hides: self.opaque
                        && !rebate_inside
                        && !self.rebate_inside(e, band, inside, STEP),
                }
            } else {
                Outside::Light
            }
        } else {
            Outside::Film {
                holes: self.rebate_outside(e, band, inside),
            }
        };
        Candidate {
            e,
            outside,
            step,
            boundary,
            border,
            weights,
            level: film.map(|f| f.0),
        }
    }

    /// A candidate's evidence along `span`: its steps there (as far as the
    /// film outside it, across the band, is the rebate's or a gap's), or
    /// the film starting there.
    pub(super) fn at(&self, c: &Candidate, span: (usize, usize), inside: i8) -> f32 {
        let starts = self
            .starts(c.e, span, inside, false)
            .max(self.starts(c.e, span, inside, true));
        self.step(c.e, span, inside, c.weights.step)
            .max(c.weights.start * starts)
    }
}

/// What the film starting at `e` on row `a` of a raster (`pixel`, across
/// by along), going towards `inside`, starts from: the holder, light, or
/// the capture's border (`Class::Outside`, or the raster's end). `None`
/// where it doesn't start, `STEP` pixels of film on.
fn film_starts(
    pixel: &[(f32, Class)],
    across: usize,
    along: usize,
    e: usize,
    a: usize,
    inside: i8,
) -> Option<Class> {
    let film = |x: usize| pixel[x * along + a].1 == Class::Film;
    let (starts, before) = if inside > 0 {
        (
            e + STEP <= across && (e..e + STEP).all(film),
            e.checked_sub(1),
        )
    } else {
        (
            e >= STEP && (e - STEP..e).all(film),
            (e < across).then_some(e),
        )
    };
    if !starts {
        return None;
    }
    match before.map(|x| pixel[x * along + a].1) {
        None => Some(Class::Outside),
        Some(Class::Film) => None,
        from => from,
    }
}

/// The median and the spread between the quartiles.
fn quartiles(mut v: Vec<f32>) -> Option<(f32, f32)> {
    if v.len() < 8 {
        return None;
    }
    v.sort_by(f32::total_cmp);
    let at = |q: f32| v[((v.len() - 1) as f32 * q).round() as usize];
    Some((at(0.5), at(0.75) - at(0.25)))
}
