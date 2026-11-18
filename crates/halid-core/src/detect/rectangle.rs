//! The rectangle (stage 3): the frame's four edges on the work image
//! turned back by its angle, of the candidates' rectangles the one their
//! evidence and the prior score best.

use super::classes::{Class, Plane};
use super::evidence::{start_weight, Candidate, Evidence, Outside, REBATE, STEP, SURE};
use super::refine::LIP;
use super::sides::Sides;
use super::Prior;

/// The aspect error a format's frames stay within (gates differ a little).
const ASPECT_TOLERANCE: f32 = 0.03;
/// Score lost per unit of aspect error beyond the tolerance.
const ASPECT_WEIGHT: f32 = 25.0;
/// How much of a frame the holder may hide, across or down, as a share of
/// its size that way: an opening is made for its format. On the 2023
/// holder's captures the sure frames show up to 7% less than the format,
/// most of them none; those found 27% short or more have a line in the
/// picture taken for the edge across from the holder.
const HOLDER_HIDES: f32 = 0.1;
/// How much more of itself a frame may seem to show, one way round, than a
/// frame of the format could, and still lie the way it shows: an edge found
/// a little out, at the holder past the rebate and its edge print, makes a
/// 120 frame seem up to 12% taller. One cut short by the capture, with a
/// line in the picture taken for its edge across from that, can seem 35%
/// wider than it could be standing up.
const WAY_SLACK: f32 = 0.2;
/// The size error a scan's frames stay within (they agree to 0.1% or so),
/// and the score lost per unit beyond it.
pub(super) const SIZE_TOLERANCE: f32 = 0.01;
const SIZE_WEIGHT: f32 = 50.0;

impl Plane {
    /// The best rectangle on the capture turned back by its angle.
    pub(super) fn find(&self, prior: Prior) -> Option<Found> {
        if !self.class.contains(&Class::Film) {
            return None;
        }
        let theta = self.angle();
        let r = Raster::new(self, theta);
        let vertical = Evidence::new(r.w, r.h, |e, a| r.at(e, a), self.levels);
        let horizontal = Evidence::new(r.h, r.w, |e, a| r.at(a, e), self.levels);
        // Candidates from the middle of the capture, where the frame is.
        let band = |len: usize| ((len as f32 * 0.3) as usize, (len as f32 * 0.7) as usize);
        let (rows, cols) = (band(r.h), band(r.w));
        let mut left = vertical.candidates(0, r.w / 2, rows, 1);
        let mut right = vertical.candidates(r.w / 2, r.w, rows, -1);
        let mut top = horizontal.candidates(0, r.h / 2, cols, 1);
        let mut bottom = horizontal.candidates(r.h / 2, r.h, cols, -1);
        // With the frame's size known, each side's best edges say where the
        // opposite one is, however faint.
        let size = prior.size.map(|s| s.map(|v| v * self.scale));
        if let Some([across, down]) = size {
            // The frame `d` across from each of `from`'s best edges.
            let implied = |from: &[Candidate],
                           ev: &Evidence,
                           to: &[Candidate],
                           band,
                           inside: i8,
                           d: f32|
             -> Vec<Candidate> {
                from.iter()
                    .take(3)
                    .map(|c| c.e as f32 - inside as f32 * d)
                    .filter(|&e| e >= 0.0 && e <= ev.across as f32)
                    .map(|e| e.round() as usize)
                    .filter(|&e| !to.iter().any(|c| c.e.abs_diff(e) <= 2))
                    .map(|e| ev.candidate(e, band, inside))
                    .collect()
            };
            let (l, rt) = (
                implied(&right, &vertical, &left, rows, 1, across),
                implied(&left, &vertical, &right, rows, -1, across),
            );
            let (t, b) = (
                implied(&bottom, &horizontal, &top, cols, 1, down),
                implied(&top, &horizontal, &bottom, cols, -1, down),
            );
            left.extend(l);
            right.extend(rt);
            top.extend(t);
            bottom.extend(b);
        }
        let min_size = (self.w.min(self.h) as f32 * 0.25) as usize;
        let mut best: Option<Found> = None;
        for l in &left {
            for rt in &right {
                for t in &top {
                    for b in &bottom {
                        let (width, height) = (rt.e.saturating_sub(l.e), b.e.saturating_sub(t.e));
                        if width < min_size || height < min_size {
                            continue;
                        }
                        let trim = |a: usize, b: usize| {
                            let m = (b - a) / 20 + STEP;
                            (a + m, b.saturating_sub(m).max(a + m + 1))
                        };
                        let (span_v, span_h) = (trim(t.e, b.e), trim(l.e, rt.e));
                        let edges = Sides {
                            top: *t,
                            right: *rt,
                            bottom: *b,
                            left: *l,
                        };
                        let ev = Sides {
                            top: horizontal.at(t, span_h, 1),
                            right: vertical.at(rt, span_v, -1),
                            bottom: horizontal.at(b, span_h, -1),
                            left: vertical.at(l, span_v, 1),
                        };
                        // A frame whose edge the holder or the capture's
                        // border hides shows less of itself that way, never
                        // more.
                        let cut = |a: &Candidate, b: &Candidate| {
                            if [a, b].iter().any(|c| c.outside == Outside::Border) {
                                Cut::Border
                            } else if [a, b].iter().any(|c| c.outside.hidden()) {
                                Cut::Holder
                            } else {
                                Cut::No
                            }
                        };
                        let shown = Shown {
                            w: width as f32,
                            h: height as f32,
                            cut_w: cut(l, rt),
                            cut_h: cut(t, b),
                        };
                        let aspect_error = prior.aspect.map(|a| shown.aspect_error(a));
                        let size_error = size.map(|s| shown.size_error(s));
                        let penalty = aspect_error
                            .map_or(0.0, |e| (e - ASPECT_TOLERANCE).max(0.0) * ASPECT_WEIGHT)
                            + size_error
                                .map_or(0.0, |e| (e - SIZE_TOLERANCE).max(0.0) * SIZE_WEIGHT);
                        // Summed in this order on purpose: two rectangles tie
                        // only when their scores are equal to the bit (see
                        // `thinner_outside`), and an f32 sum in another order
                        // can round another way.
                        let score = ev.left + ev.top + ev.right + ev.bottom - penalty;
                        if best.as_ref().is_none_or(|f| {
                            score > f.score
                                || (score == f.score && thinner_outside(&edges, &f.edges))
                        }) {
                            let sure = ev.iter().all(|&e| e >= SURE)
                                && aspect_error.is_none_or(|e| e <= ASPECT_TOLERANCE)
                                && size_error.is_none_or(|e| e <= SIZE_TOLERANCE);
                            let safe = edges.zip(ev).map(|(c, ev)| match c.outside {
                                Outside::Border => true,
                                Outside::Film { holes } => holes && ev >= SURE,
                                Outside::Holder { .. } | Outside::Light => false,
                            });
                            best = Some(Found {
                                score,
                                sure,
                                edges,
                                safe,
                                corners: r.corners(edges.map(|c| c.e as f32)),
                                film_to_border: false,
                                aspect: prior.aspect.map(|a| shown.way_round(a, size)),
                            });
                        }
                    }
                }
            }
        }
        // Whether the film reaches the capture's border on every side (along
        // at least half of it, the rebate inside or not).
        let film_to_border = [&left, &top, &right, &bottom]
            .iter()
            .all(|side| side.iter().any(|c| c.border >= 0.5 * start_weight(true)));
        best.map(|f| Found {
            film_to_border,
            ..f
        })
    }
}

/// What cuts a frame short one way, across or down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cut {
    /// Nothing: both its edges that way are in view.
    No,
    /// The holder hides an edge: the frame may come up a little short that
    /// way (see [`HOLDER_HIDES`]), or seem a little long, its edge where the
    /// film starts, outside the holder's lip (see [`LIP`]).
    Holder,
    /// The capture's border: the frame may come up any amount short.
    Border,
}

/// How much of a frame a rectangle shows: its size, and what cuts it short
/// across (`cut_w`) and down (`cut_h`).
struct Shown {
    w: f32,
    h: f32,
    cut_w: Cut,
    cut_h: Cut,
}

impl Shown {
    /// How far `shown` is from `expected` (log ratio): a cut side may come
    /// up short, but never over; where the holder cuts it, short by no more
    /// than a holder hides, and over by its lip.
    fn side_error(shown: f32, expected: f32, cut: Cut) -> f32 {
        let e = (shown / expected).ln();
        match cut {
            Cut::No => e.abs(),
            Cut::Holder => (e - LIP).max(-e - HOLDER_HIDES).max(0.0),
            Cut::Border => e.max(0.0),
        }
    }

    /// How far it is from a frame of `aspect`, across over down.
    fn fit(&self, aspect: f32) -> f32 {
        let off = (self.w / self.h / aspect).ln();
        match (self.cut_w, self.cut_h) {
            (Cut::No, Cut::No) => off.abs(),
            (cut, Cut::No) => Self::side_error(self.w, aspect * self.h, cut),
            (Cut::No, cut) => Self::side_error(self.h, self.w / aspect, cut),
            (Cut::Border, _) | (_, Cut::Border) => 0.0,
            (Cut::Holder, Cut::Holder) => (off - LIP).max(-off - HOLDER_HIDES).max(0.0),
        }
    }

    /// How far it is from a format's aspect, either way up.
    fn aspect_error(&self, format: f32) -> f32 {
        self.fit(format).min(self.fit(1.0 / format))
    }

    /// A format's aspect, across over down, the way round the frame lies: as
    /// the roll's frames lie, once their size (`size`, across and down) is
    /// known. Otherwise the way it shows, unless it shows more of itself
    /// than a frame of the format could, that way round, by more than
    /// [`WAY_SLACK`] (cut short across by the capture and an edge across from
    /// that found in the picture, it may show taller than wide). Not simply
    /// the way it fits best: a frame cut short one way fits either way round
    /// as long as it is longest that way.
    fn way_round(&self, format: f32, size: Option<[f32; 2]>) -> f32 {
        let (wide, tall) = (format.max(1.0 / format), format.min(1.0 / format));
        if let Some([across, down]) = size {
            return if across >= down { wide } else { tall };
        }
        let (shows, other) = if self.w >= self.h {
            (wide, tall)
        } else {
            (tall, wide)
        };
        if self.fit(shows) > WAY_SLACK && self.fit(other) < self.fit(shows) {
            other
        } else {
            shows
        }
    }

    /// How far it is from a frame size, across and down.
    fn size_error(&self, [w, h]: [f32; 2]) -> f32 {
        Self::side_error(self.w, w, self.cut_w).max(Self::side_error(self.h, h, self.cut_h))
    }
}

/// Whether a rectangle (`a`, its edges) has thinner film outside it than
/// another (`b`) the evidence scores the same, by more than [`REBATE`] over
/// the edges where they differ: the film outside a frame is the rebate,
/// where a line in the picture beside the frame's edge has the picture
/// outside it.
fn thinner_outside(a: &Sides<Candidate>, b: &Sides<Candidate>) -> bool {
    let mut by = 0.0;
    for (ca, cb) in a.iter().zip(b.iter()).filter(|(x, y)| x.e != y.e) {
        match (ca.level, cb.level) {
            (Some(la), Some(lb)) => by += lb - la,
            _ => return false,
        }
    }
    by > REBATE
}

/// The work image turned back by an angle, so the frame's edges run along
/// its rows and columns. Large enough to hold the whole capture.
struct Raster {
    w: usize,
    h: usize,
    l: Vec<f32>,
    class: Vec<Class>,
    /// Raster to work coordinates: about the centres, by the angle.
    sin: f32,
    cos: f32,
    centre: [f32; 2],
    work_centre: [f32; 2],
    k: f32,
}

impl Raster {
    fn new(p: &Plane, theta: f32) -> Self {
        let (sin, cos) = theta.to_radians().sin_cos();
        let (pw, ph) = (p.w as f32, p.h as f32);
        let w = (pw * cos.abs() + ph * sin.abs()).ceil() as usize;
        let h = (pw * sin.abs() + ph * cos.abs()).ceil() as usize;
        let mut r = Self {
            w,
            h,
            l: vec![f32::NAN; w * h],
            class: vec![Class::Outside; w * h],
            sin,
            cos,
            centre: [w as f32 / 2.0, h as f32 / 2.0],
            work_centre: [pw / 2.0, ph / 2.0],
            k: p.k,
        };
        for v in 0..h {
            for u in 0..w {
                let [x, y] = r.to_work([u as f32 + 0.5, v as f32 + 0.5]);
                let (fx, fy) = (x - 0.5, y - 0.5);
                if fx < 0.0 || fy < 0.0 || fx > pw - 1.0 || fy > ph - 1.0 {
                    continue;
                }
                let (x0, y0) = (fx as usize, fy as usize);
                let (x1, y1) = ((x0 + 1).min(p.w - 1), (y0 + 1).min(p.h - 1));
                let (ax, ay) = (fx - x0 as f32, fy - y0 as f32);
                let at = |x: usize, y: usize| y * p.w + x;
                let near = at(
                    if ax < 0.5 { x0 } else { x1 },
                    if ay < 0.5 { y0 } else { y1 },
                );
                let i = v * w + u;
                r.class[i] = p.class[near];
                let four = [at(x0, y0), at(x1, y0), at(x0, y1), at(x1, y1)];
                if r.class[i] == Class::Film && four.iter().all(|&j| p.class[j] == Class::Film) {
                    let [a, b, c, d] = four.map(|j| p.l[j]);
                    r.l[i] =
                        (a * (1.0 - ax) + b * ax) * (1.0 - ay) + (c * (1.0 - ax) + d * ax) * ay;
                } else if r.class[i] == Class::Film {
                    r.l[i] = p.l[near];
                }
            }
        }
        r
    }

    /// A raster point on the work image.
    fn to_work(&self, p: [f32; 2]) -> [f32; 2] {
        let (du, dv) = (p[0] - self.centre[0], p[1] - self.centre[1]);
        [
            self.work_centre[0] + du * self.cos - dv * self.sin,
            self.work_centre[1] + du * self.sin + dv * self.cos,
        ]
    }

    fn at(&self, u: usize, v: usize) -> (f32, Class) {
        let i = v * self.w + u;
        (self.l[i], self.class[i])
    }

    /// The corners of a rectangle whose edges lie at `edges`, TL, TR, BR,
    /// BL, in detail pixels.
    fn corners(&self, edges: Sides<f32>) -> [[f32; 2]; 4] {
        let Sides {
            top: t,
            right: r,
            bottom: b,
            left: l,
        } = edges;
        [[l, t], [r, t], [r, b], [l, b]].map(|p| self.to_work(p).map(|v| v * self.k))
    }
}

/// The best rectangle: its corners in detail pixels, TL, TR, BR, BL.
pub(super) struct Found {
    score: f32,
    pub(super) sure: bool,
    /// Its edges on the raster, each with what lies outside it.
    pub(super) edges: Sides<Candidate>,
    /// Which edges can't cut the picture: the capture's border, or a step
    /// with a sure frame's evidence from the rebate, with its sprocket
    /// holes' light beyond.
    pub(super) safe: Sides<bool>,
    pub(super) corners: [[f32; 2]; 4],
    /// The film reaches the capture's border on every side: nothing around
    /// the frame tells its edges.
    pub(super) film_to_border: bool,
    /// The format's aspect, across over down, the way round the frame lies.
    pub(super) aspect: Option<f32>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detect::classes::mode;

    #[test]
    fn modes_and_aspects() {
        let v: Vec<f32> = (0..1000)
            .map(|i| {
                if i % 3 == 0 {
                    2.0 + i as f32 * 1e-4
                } else {
                    1.0
                }
            })
            .collect();
        assert!((mode(&v).unwrap() - 1.0).abs() < 0.01);
        let whole = |w, h| Shown {
            w,
            h,
            cut_w: Cut::No,
            cut_h: Cut::No,
        };
        assert!(whole(2.0, 3.0).aspect_error(1.5) < 1e-6, "either way up");
        assert!((whole(1.6, 1.0).aspect_error(1.5) - (1.6f32 / 1.5).ln()).abs() < 1e-6);
        let cut = Shown {
            cut_w: Cut::Border,
            ..whole(1.2, 1.0)
        };
        assert_eq!(cut.aspect_error(1.5), 0.0, "cut short across");
        assert!(
            (Shown {
                cut_w: Cut::Border,
                ..whole(1.8, 1.0)
            }
            .aspect_error(1.5)
                - 0.2f32.ln_1p())
            .abs()
                < 1e-6,
            "but never longer"
        );
        // #414: the holder hides a little of a frame, not a quarter of it.
        let held = |w| Shown {
            cut_h: Cut::Holder,
            ..whole(w, 1.0)
        };
        assert_eq!(held(1.55).aspect_error(1.5), 0.0, "a little short down");
        assert!(
            (held(2.0).aspect_error(1.5) - ((2.0f32 / 1.5).ln() - HOLDER_HIDES)).abs() < 1e-6,
            "a quarter short"
        );
    }
}
