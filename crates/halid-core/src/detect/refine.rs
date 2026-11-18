//! The refinement (stage 4): each edge found again at detail size.

use super::classes::{log_density, Class, Levels, Plane};
use super::evidence::{Outside, NOISE, OUTSIDE_EXCESS, STEP};
use super::lines::{capture_lines, lines_of, sides_of, Line};
use super::rectangle::Found;
use super::{Edge, Quad};
use crate::pipeline::LinearFrame;

/// Detail pixels from a line within which a segment's step lies on it.
const ON_LINE: f32 = 1.5;
/// How far an edge at detail size may turn from its coarse rectangle's
/// (detail pixels across per pixel along): the frame's keystone, the lens,
/// and the coarse angle, which together reach 0.022 on real rolls. A line
/// turned further is the picture's.
const MAX_SLOPE: f32 = 0.03;
/// An edge at detail size holds when the steps of at least `SHARE` of its
/// segments lie on its line. A faint edge, where the picture is near the
/// base along much of it, shows a step in only some segments: it holds
/// when at least `AGREE` of the segments with a step have it on the line,
/// at least `SUPPORT` of them, spread over `SPAN` of the edge. A line in
/// the picture has its other segments step elsewhere.
const SHARE: f32 = 0.4;
const AGREE: f32 = 0.75;
const SUPPORT: usize = 6;
const SPAN: f32 = 0.75;
/// Of two lines that hold, the inner one is the edge when at least this
/// share of the outer one's segments support it.
const TIE: f32 = 0.9;

/// The detail image's log density at a point (bilinear), when it is film.
fn sample(frame: &LinearFrame, levels: &Levels, p: [f32; 2]) -> Option<f32> {
    let img = &frame.image;
    let (fx, fy) = (p[0] - 0.5, p[1] - 0.5);
    if fx < 0.0 || fy < 0.0 || fx > (img.width - 1) as f32 || fy > (img.height - 1) as f32 {
        return None;
    }
    let (x0, y0) = (fx as usize, fy as usize);
    let (x1, y1) = ((x0 + 1).min(img.width - 1), (y0 + 1).min(img.height - 1));
    let (ax, ay) = (fx - x0 as f32, fy - y0 as f32);
    let four = [(x0, y0), (x1, y0), (x0, y1), (x1, y1)];
    if four
        .iter()
        .any(|&(x, y)| frame.clipped.data[y * img.width + x])
    {
        return None;
    }
    let [a, b, c, d] = four.map(|(x, y)| {
        let p = img.data[y * img.width + x];
        (p[0] + p[1] + p[2]) / 3.0
    });
    let l =
        log_density([(a * (1.0 - ax) + b * ax) * (1.0 - ay) + (c * (1.0 - ax) + d * ax) * ay; 3]);
    (levels.class(l, false) == Class::Film).then_some(l)
}

/// How an edge is found again at detail size: by what lies outside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// A step from thinner film outside to denser inside.
    Step,
    /// The film starts there: the holder or light is outside.
    Boundary,
}

/// The frame at detail size: each edge found again ([`refine_edge`]), or
/// left where the coarse search put it when it can't be.
pub(super) fn refine(frame: &LinearFrame, plane: &Plane, found: &Found) -> Quad {
    let c = found.corners;
    let coarse = lines_of(c);
    let reach = ((STEP + 3) as f32 * plane.k).ceil() as i32;
    let capture = capture_lines(frame);
    let mut refined = true;
    let outside = found.edges.map(|c| c.outside);
    let lines = sides_of(c).zip(coarse).zip(outside.zip(capture)).map(
        |(([a, b], coarse), (outside, capture))| {
            let kind = match outside {
                Outside::Film { .. } => Kind::Step,
                Outside::Holder { .. } | Outside::Light => Kind::Boundary,
                Outside::Border => return capture,
            };
            match refine_edge(frame, &plane.levels, a, b, coarse, kind, reach) {
                Some(line) => line,
                None => {
                    refined = false;
                    coarse
                }
            }
        },
    );
    let edges = lines
        .zip(outside.zip(found.safe))
        .map(|(line, (outside, safe))| Edge {
            line,
            outside,
            safe,
        });
    Quad {
        edges,
        sure: found.sure && refined,
        film_to_border: found.film_to_border,
        aspect: found.aspect,
    }
}

/// One edge from `a` to `b` found again, or `None` when too little of it
/// could be:
///
/// - each segment along it keeps its biggest step across it (or where the
///   film starts), of those from film near the rebate outside the edge: a
///   step from far denser film is a line in the picture, close to the
///   edge and along it;
/// - the edge is the line the most segments support; of two that hold
///   about as well, the inner one, so the crop never shows the edge
///   between them;
/// - a robust line through the steps on it, which holds when enough
///   segments lie on it; or, for a faint edge, when most of the steps
///   found lie on it, spread along the edge.
fn refine_edge(
    frame: &LinearFrame,
    levels: &Levels,
    a: [f32; 2],
    b: [f32; 2],
    line: Line,
    kind: Kind,
    reach: i32,
) -> Option<Line> {
    const SEGMENT: f32 = 24.0;
    const HALF: usize = 3;
    let (tx, ty) = (b[0] - a[0], b[1] - a[1]);
    let len = (tx * tx + ty * ty).sqrt();
    let t = [tx / len, ty / len];
    let n = line.n;
    let segments = ((len * 0.84) / SEGMENT).floor().max(1.0) as usize;
    let offsets: Vec<f32> = (-reach..=reach).map(|d| d as f32).collect();
    let mut points: Vec<Point> = Vec::new();
    // The outermost film across each segment: the rebate or a gap.
    let mut rebate: Vec<f32> = Vec::new();
    for seg in 0..segments {
        let s0 = len * 0.08 + seg as f32 * SEGMENT;
        let s = s0 + SEGMENT / 2.0;
        // The profile across the edge, averaged along the segment.
        let profile: Vec<Option<f32>> = offsets
            .iter()
            .map(|&d| {
                let (mut sum, mut count, mut total) = (0.0, 0, 0);
                let mut along = 0.0;
                while along < SEGMENT {
                    let s = s0 + along;
                    let p = [a[0] + t[0] * s + n[0] * d, a[1] + t[1] * s + n[1] * d];
                    total += 1;
                    if let Some(l) = sample(frame, levels, p) {
                        sum += l;
                        count += 1;
                    }
                    along += 2.0;
                }
                (count * 2 > total).then(|| sum / count as f32)
            })
            .collect();
        match kind {
            // Film starting: the first film going inwards.
            Kind::Boundary => {
                let start = (1..profile.len()).find(|&j| {
                    profile[j - 1].is_none()
                        && profile[j..(j + HALF).min(profile.len())]
                            .iter()
                            .all(Option::is_some)
                });
                points.extend(start.map(|j| Point {
                    seg,
                    s,
                    d: offsets[j] - 0.5,
                    step: 0.0,
                    outside: None,
                }));
            }
            Kind::Step => {
                rebate.extend(profile.iter().flatten().next());
                // The step between samples `j − 1` and `j`, where `HALF` of
                // them are film on either side.
                let step: Vec<Option<f32>> = (0..profile.len())
                    .map(|j| {
                        let outer: Option<f32> =
                            profile.get(j.checked_sub(HALF)?..j)?.iter().copied().sum();
                        let inner: Option<f32> = profile.get(j..j + HALF)?.iter().copied().sum();
                        Some((inner? - outer?) / HALF as f32)
                    })
                    .collect();
                for (j, &v) in step.iter().enumerate() {
                    let Some(v) = v else { continue };
                    let (l, r) = (
                        j.checked_sub(1).and_then(|i| step[i]),
                        step.get(j + 1).copied().flatten(),
                    );
                    if v <= 2.0 * NOISE as f32
                        || l.is_some_and(|l| l > v)
                        || r.is_some_and(|r| r > v)
                    {
                        continue;
                    }
                    // Placed between samples by a parabola.
                    let shift = match (l, r) {
                        (Some(l), Some(r)) if l - 2.0 * v + r < 0.0 => {
                            (0.5 * (l - r) / (l - 2.0 * v + r)).clamp(-0.5, 0.5)
                        }
                        _ => 0.0,
                    };
                    let outside = profile[j - HALF..j].iter().flatten().sum::<f32>() / HALF as f32;
                    points.push(Point {
                        seg,
                        s,
                        d: offsets[j] - 0.5 + shift,
                        step: v,
                        outside: Some(outside),
                    });
                }
            }
        }
    }
    // Each segment keeps its biggest step of those from film near the
    // rebate's (or a gap's) level.
    let rebate = crate::image::median_in_place(&mut rebate);
    points.retain(|p| {
        p.outside
            .zip(rebate)
            .is_none_or(|(o, level)| o <= level + OUTSIDE_EXCESS)
    });
    points.sort_by(|p, q| p.seg.cmp(&q.seg).then(q.step.total_cmp(&p.step)));
    points.dedup_by_key(|p| p.seg);
    let (best, support) = consensus(&points)?;
    let inner: Vec<Point> = points
        .iter()
        .filter(|p| p.d - best.at(p.s) > 2.0 * ON_LINE)
        .copied()
        .collect();
    let along = match consensus(&inner) {
        Some((fit, n)) if n as f32 >= TIE * support as f32 => fit,
        _ => best,
    };
    // A robust line through the steps near it.
    let placed: Vec<(f32, f32)> = points
        .iter()
        .filter(|p| (p.d - along.at(p.s)).abs() <= 2.0 * ON_LINE)
        .map(|p| (p.s, p.d))
        .collect();
    let fit = robust_line(&placed)?;
    let on: Vec<f32> = placed
        .iter()
        .filter(|p| (p.1 - fit.at(p.0)).abs() <= ON_LINE)
        .map(|p| p.0)
        .collect();
    let span = on
        .last()
        .zip(on.first())
        .map_or(0.0, |(last, first)| last - first);
    let faint = on.len() as f32 >= AGREE * points.len() as f32
        && on.len() >= SUPPORT
        && span >= SPAN * segments as f32 * SEGMENT;
    let holds = fit.c1.abs() <= MAX_SLOPE && (on.len() as f32 >= SHARE * segments as f32 || faint);
    holds.then(|| {
        let p0 = [a[0] + n[0] * fit.c0, a[1] + n[1] * fit.c0];
        let p1 = [
            a[0] + t[0] * len + n[0] * fit.at(len),
            a[1] + t[1] * len + n[1] * fit.at(len),
        ];
        let centre_side = [p0[0] + n[0], p0[1] + n[1]];
        Line::through(p0, p1, centre_side)
    })
}

/// A step found across an edge at detail size: in segment `seg`, centred
/// `s` along the edge, `d` across it (detail pixels inwards of the coarse
/// edge), with its height and the film's density just outside it (`None`
/// where the film starts).
#[derive(Clone, Copy, Debug)]
struct Point {
    seg: usize,
    s: f32,
    d: f32,
    step: f32,
    outside: Option<f32>,
}

/// A line across an edge, `d = c0 + c1·s`.
#[derive(Clone, Copy, Debug)]
struct Fit {
    c0: f32,
    c1: f32,
}

impl Fit {
    fn at(&self, s: f32) -> f32 {
        self.c0 + self.c1 * s
    }
}

/// The line the most segments support, their steps within [`ON_LINE`] of
/// it (the larger steps break a tie): through the steps of two segments
/// (`points`, a segment's each), within [`MAX_SLOPE`] of the coarse edge;
/// and how many segments it has.
fn consensus(points: &[Point]) -> Option<(Fit, usize)> {
    let mut best: Option<(usize, f32, Fit)> = None;
    for (i, p) in points.iter().enumerate() {
        for q in &points[i + 1..] {
            let c1 = (q.d - p.d) / (q.s - p.s);
            if c1.abs() > MAX_SLOPE {
                continue;
            }
            let fit = Fit {
                c0: p.d - c1 * p.s,
                c1,
            };
            let (segments, steps) = points
                .iter()
                .filter(|o| (o.d - fit.at(o.s)).abs() <= ON_LINE)
                .fold((0, 0.0), |(n, sum), o| (n + 1, sum + o.step));
            if best.is_none_or(|(n, sum, _)| (segments, steps) > (n, sum)) {
                best = Some((segments, steps, fit));
            }
        }
    }
    best.map(|(n, _, fit)| (fit, n))
}

/// `d = c0 + c1·s` through points (`(s, d)`), reweighted (Tukey's
/// biweight) so stray points don't pull it.
fn robust_line(points: &[(f32, f32)]) -> Option<Fit> {
    if points.len() < 4 {
        return None;
    }
    let mut w = vec![1f32; points.len()];
    let (mut c0, mut c1) = (0.0, 0.0);
    for _ in 0..12 {
        let sw: f32 = w.iter().sum();
        if sw <= 0.0 {
            return None;
        }
        let ms = points.iter().zip(&w).map(|(p, w)| p.0 * w).sum::<f32>() / sw;
        let md = points.iter().zip(&w).map(|(p, w)| p.1 * w).sum::<f32>() / sw;
        let sxx: f32 = points
            .iter()
            .zip(&w)
            .map(|(p, w)| w * (p.0 - ms).powi(2))
            .sum();
        let sxy: f32 = points
            .iter()
            .zip(&w)
            .map(|(p, w)| w * (p.0 - ms) * (p.1 - md))
            .sum();
        c1 = if sxx > 0.0 { sxy / sxx } else { 0.0 };
        c0 = md - c1 * ms;
        let mut r: Vec<f32> = points.iter().map(|p| (p.1 - c0 - c1 * p.0).abs()).collect();
        let scale = (1.4826 * crate::image::median_in_place(&mut r.clone())?).max(0.5);
        let c = 4.685 * scale;
        for (wi, ri) in w.iter_mut().zip(r.drain(..)) {
            *wi = if ri < c {
                (1.0 - (ri / c).powi(2)).powi(2)
            } else {
                0.0
            };
        }
    }
    Some(Fit { c0, c1 })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image::RgbImage;

    /// The rows where a horizontal edge across a detail image of log
    /// densities `density(x, y)` is found again, at its two ends, from a
    /// coarse edge along row `coarse` with the frame below it: 720 pixels
    /// long, in 25 segments.
    fn refined_rows(density: impl Fn(usize, usize) -> f32, coarse: f32) -> Option<[f32; 2]> {
        let (w, h) = (800, 120);
        let data = (0..h)
            .flat_map(|y| (0..w).map(move |x| (x, y)))
            .map(|(x, y)| [10f32.powf(-density(x, y)); 3])
            .collect();
        let frame = LinearFrame::new(RgbImage::from_vec(w, h, data), None, 1.0);
        let levels = Levels {
            base: 0.3,
            holder: f32::INFINITY,
            opaque: false,
        };
        let (a, b) = ([40.0, coarse], [760.0, coarse]);
        let found = refine_edge(
            &frame,
            &levels,
            a,
            b,
            Line::through(a, b, [400.0, 120.0]),
            Kind::Step,
            15,
        )?;
        Some([a[0], b[0]].map(|x| (found.d - found.n[0] * x) / found.n[1]))
    }

    /// The segment of [`refined_rows`]'s edge that column `x` lies in.
    fn segment(x: usize) -> i32 {
        ((x as f32 - 40.0 - 720.0 * 0.08) / 24.0).floor() as i32
    }

    fn assert_rows(found: Option<[f32; 2]>, row: f32) {
        let found = found.expect("the edge holds");
        assert!(
            found.iter().all(|y| (y - row).abs() < 0.5),
            "found along rows {found:?}, not {row}"
        );
    }

    #[test]
    fn a_faint_edge_seen_in_a_third_of_its_segments_holds() {
        // #293: a picture at the base along most of the edge, a little
        // denser in every third stretch: a step in under the two fifths of
        // the segments an edge otherwise needs, but all of them on it.
        let edge = refined_rows(
            |x, y| {
                if y >= 60 && segment(x).rem_euclid(3) == 0 {
                    0.33
                } else {
                    0.3
                }
            },
            62.0,
        );
        assert_rows(edge, 60.0);
    }

    #[test]
    fn of_two_lines_that_hold_about_as_well_the_inner_one_is_the_edge() {
        // #293: two steps a few pixels apart, the outer one the bigger in
        // one segment more than the inner: the crop never shows the band
        // between them.
        let edge = refined_rows(
            |x, y| {
                if y < 54 {
                    0.3
                } else if y < 60 {
                    0.5
                } else if segment(x) % 2 == 0 {
                    0.57
                } else {
                    1.0
                }
            },
            57.0,
        );
        assert_rows(edge, 60.0);
    }

    #[test]
    fn a_line_in_the_picture_beside_the_edge_is_not_the_edge() {
        // #293: a picture line just inside the frame's edge and along it
        // (a shelf, a ledge), the bigger step in every segment, but from
        // film far denser than the rebate.
        let edge = refined_rows(
            |_, y| {
                if y < 56 {
                    0.3
                } else if y < 64 {
                    0.7
                } else {
                    1.3
                }
            },
            60.0,
        );
        assert_rows(edge, 56.0);
    }
}
