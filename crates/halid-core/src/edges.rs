//! The edges detection finds on a capture, and a frame's corners moved by
//! hand fitted to them (FR-GEO-09).
//!
//! The hand's place wins: a side goes onto an edge only when it was let go
//! within a few screen pixels of it, or stepped onto the next one by a key.
//! A side that goes onto an edge takes the edge's line, and the corners at
//! its ends slide along the sides beside it, so no other side moves.
//!
//! All in full-resolution pixels of the capture, as captured: the corners
//! TL, TR, BR, BL, and side `k` from corner `k` to the next (top, right,
//! bottom, left).

use serde::{Deserialize, Serialize};

/// Lines on a capture that could be a frame's sides, per side (top, right,
/// bottom, left as captured): each a segment, its two ends, as far along
/// the side as it was seen.
pub type Edges = [Vec<[[f32; 2]; 2]>; 4];

/// What the hand moved, which the fit holds on to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum CornersHold {
    /// A corner, 0–3: TL, TR, BR, BL. Its two sides may go onto edges.
    Corner { corner: u8 },
    /// A side, 0–3: top, right, bottom, left, from corner `side` to the
    /// next.
    Side { side: u8 },
}

/// How corners moved by hand are fitted to the edges found.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum CornersFit {
    /// Where the hand put them, inside the capture.
    Free,
    /// Let go: a held side, or a held corner's side, whose ends both lie
    /// within `tolerance` of an edge found on that side goes onto the
    /// nearest such edge. `tolerance` is a share of the capture's width.
    Snap { tolerance: f32 },
    /// The held side onto the next edge found on that side beyond it,
    /// outwards (away from the frame's middle) or inwards. With none, it
    /// stays.
    Next { outward: bool },
}

impl CornersHold {
    /// The corner or side held, 0–3: `None` past 3.
    pub fn index(self) -> Option<usize> {
        let (CornersHold::Corner { corner: k } | CornersHold::Side { side: k }) = self;
        (k < 4).then_some(k as usize)
    }
}

type P2 = [f64; 2];

/// A line through a point, along a direction.
#[derive(Clone, Copy, Debug)]
struct Line {
    at: P2,
    along: P2,
}

impl Line {
    fn through(a: P2, b: P2) -> Line {
        Line {
            at: a,
            along: [b[0] - a[0], b[1] - a[1]],
        }
    }

    /// How far `p` is from it, signed by which side it is on.
    fn offset(&self, p: P2) -> f64 {
        let len = self.along[0].hypot(self.along[1]).max(1e-12);
        ((p[0] - self.at[0]) * self.along[1] - (p[1] - self.at[1]) * self.along[0]) / len
    }

    /// Where it meets `other`: `None` when they are parallel.
    fn meet(&self, other: &Line) -> Option<P2> {
        let det = self.along[0] * other.along[1] - self.along[1] * other.along[0];
        if det.abs() < 1e-12 {
            return None;
        }
        let d = [other.at[0] - self.at[0], other.at[1] - self.at[1]];
        let t = (d[0] * other.along[1] - d[1] * other.along[0]) / det;
        Some([
            self.at[0] + t * self.along[0],
            self.at[1] + t * self.along[1],
        ])
    }
}

/// A side's line: from corner `k` to the next.
fn side(c: &[P2; 4], k: usize) -> Line {
    Line::through(c[k], c[(k + 1) % 4])
}

/// The corners with some sides on new lines (`lines[k]`, `None` where the
/// side stays): the corners at a moved side's ends where it meets the sides
/// beside it, the others as they were. `None` when two sides that meet are
/// parallel.
fn with_lines(c: &[P2; 4], lines: [Option<Line>; 4]) -> Option<[P2; 4]> {
    let line = |k: usize| lines[k].unwrap_or_else(|| side(c, k));
    let mut out = *c;
    for (k, corner) in out.iter_mut().enumerate() {
        let before = (k + 3) % 4;
        if lines[k].is_some() || lines[before].is_some() {
            *corner = line(before).meet(&line(k))?;
        }
    }
    Some(out)
}

/// The edge found on side `k` that the side lies within `tolerance` of at
/// both ends, the nearest.
fn snap(c: &[P2; 4], k: usize, edges: &Edges, tolerance: f64) -> Option<Line> {
    let ends = [c[k], c[(k + 1) % 4]];
    edges[k]
        .iter()
        .map(|[a, b]| Line::through(widen(*a), widen(*b)))
        .filter_map(|l| {
            let off = ends.map(|p| l.offset(p).abs());
            off.iter()
                .all(|&o| o <= tolerance)
                .then_some((off[0] + off[1], l))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, l)| l)
}

/// The edge found on side `k` next beyond it, outwards or inwards: where
/// each crosses the line through the side's middle, square to it.
fn next(c: &[P2; 4], k: usize, edges: &Edges, outward: bool) -> Option<Line> {
    /// Nearer than this, pixels, an edge is the one the side is on.
    const ON: f64 = 0.5;
    let s = side(c, k);
    let mid = [
        (c[k][0] + c[(k + 1) % 4][0]) / 2.0,
        (c[k][1] + c[(k + 1) % 4][1]) / 2.0,
    ];
    let centre = [0, 1].map(|i| c.iter().map(|p| p[i]).sum::<f64>() / 4.0);
    let mut normal = [s.along[1], -s.along[0]];
    let len = normal[0].hypot(normal[1]).max(1e-12);
    normal = normal.map(|v| v / len);
    if normal[0] * (mid[0] - centre[0]) + normal[1] * (mid[1] - centre[1]) < 0.0 {
        normal = normal.map(|v| -v);
    }
    let across = Line {
        at: mid,
        along: normal,
    };
    edges[k]
        .iter()
        .map(|[a, b]| Line::through(widen(*a), widen(*b)))
        .filter_map(|l| {
            let p = across.meet(&l)?;
            let t = (p[0] - mid[0]) * normal[0] + (p[1] - mid[1]) * normal[1];
            let beyond = if outward { t } else { -t };
            (beyond > ON).then_some((beyond, l))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, l)| l)
}

fn widen(p: [f32; 2]) -> P2 {
    [p[0] as f64, p[1] as f64]
}

/// Corners moved by hand fitted to the edges found on their capture, of
/// `capture` pixels, as `how` says, holding what the hand moved. A corner
/// or side held that a quad hasn't leaves them as they are.
pub fn fit(
    corners: [[f32; 2]; 4],
    hold: CornersHold,
    how: CornersFit,
    edges: &Edges,
    capture: [f32; 2],
) -> [[f32; 2]; 4] {
    let c = corners.map(widen);
    let Some(k) = hold.index() else {
        return corners;
    };
    let mut lines = [None; 4];
    match (how, hold) {
        (CornersFit::Free, _) => {}
        (CornersFit::Snap { tolerance }, _) => {
            let tolerance = (tolerance * capture[0]) as f64;
            let sides = match hold {
                CornersHold::Corner { .. } => vec![(k + 3) % 4, k],
                CornersHold::Side { .. } => vec![k],
            };
            for s in sides {
                lines[s] = snap(&c, s, edges, tolerance);
            }
        }
        (CornersFit::Next { outward }, CornersHold::Side { .. }) => {
            lines[k] = next(&c, k, edges, outward);
        }
        (CornersFit::Next { .. }, CornersHold::Corner { .. }) => {}
    }
    let fitted = with_lines(&c, lines).unwrap_or(c);
    fitted.map(|p| {
        [
            (p[0] as f32).clamp(0.0, capture[0]),
            (p[1] as f32).clamp(0.0, capture[1]),
        ]
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const CAPTURE: [f32; 2] = [6000.0, 4000.0];
    /// A frame a little turned, its sides on these lines.
    const FRAME: [[f32; 2]; 4] = [
        [1000.0, 800.0],
        [5000.0, 840.0],
        [4980.0, 3240.0],
        [980.0, 3200.0],
    ];

    /// The frame's own edges, a rebate's edge outside its top, a line in
    /// the picture inside it, and the holder's end outside its left.
    fn edges() -> Edges {
        let along = |k: usize| {
            let (a, b) = (FRAME[k], FRAME[(k + 1) % 4]);
            let d = [b[0] - a[0], b[1] - a[1]];
            [
                [a[0] - 0.2 * d[0], a[1] - 0.2 * d[1]],
                [b[0] + 0.2 * d[0], b[1] + 0.2 * d[1]],
            ]
        };
        let mut e: Edges = [0, 1, 2, 3].map(|k| vec![along(k)]);
        e[0].push([[0.0, 600.0], [6000.0, 600.0]]);
        e[0].push(along(0).map(|p| [p[0], p[1] + 300.0]));
        e[3].push([[700.0, 0.0], [700.0, 4000.0]]);
        e
    }

    fn near(a: [[f32; 2]; 4], b: [[f32; 2]; 4], px: f32) -> bool {
        a.iter()
            .flatten()
            .zip(b.iter().flatten())
            .all(|(x, y)| (x - y).abs() <= px)
    }

    fn moved(mut q: [[f32; 2]; 4], k: usize, by: [f32; 2]) -> [[f32; 2]; 4] {
        q[k] = [q[k][0] + by[0], q[k][1] + by[1]];
        q
    }

    const SNAP: CornersFit = CornersFit::Snap {
        tolerance: 6.0 / 6000.0,
    };

    #[test]
    fn a_side_let_go_near_an_edge_goes_onto_it_and_its_corners_slide() {
        // The top dropped 4 px below its edge, both ends: it goes back onto
        // the edge, and the left and right sides keep their lines.
        let dropped = moved(moved(FRAME, 0, [0.0, 4.0]), 1, [0.0, 4.0]);
        let fitted = fit(
            dropped,
            CornersHold::Side { side: 0 },
            SNAP,
            &edges(),
            CAPTURE,
        );
        assert!(near(fitted, FRAME, 0.5), "{fitted:?}");
    }

    #[test]
    fn a_side_let_go_further_than_the_tolerance_stays_where_the_hand_put_it() {
        let dropped = moved(moved(FRAME, 0, [0.0, 9.0]), 1, [0.0, 9.0]);
        let fitted = fit(
            dropped,
            CornersHold::Side { side: 0 },
            SNAP,
            &edges(),
            CAPTURE,
        );
        assert_eq!(fitted, dropped);
        // Near the edge at one end only: a side at another angle stays too.
        let tilted = moved(FRAME, 1, [0.0, 20.0]);
        assert_eq!(
            fit(
                tilted,
                CornersHold::Side { side: 0 },
                SNAP,
                &edges(),
                CAPTURE
            ),
            tilted
        );
    }

    #[test]
    fn a_corner_let_go_near_its_sides_edges_goes_onto_both() {
        let dropped = moved(FRAME, 2, [3.0, -4.0]);
        let fitted = fit(
            dropped,
            CornersHold::Corner { corner: 2 },
            SNAP,
            &edges(),
            CAPTURE,
        );
        assert!(near(fitted, FRAME, 0.5), "{fitted:?}");
        // Only one of its sides near an edge: the bottom goes onto it, and
        // the corner slides along the right side, 40 px off its edge.
        let away = moved(FRAME, 2, [40.0, 3.0]);
        let fitted = fit(
            away,
            CornersHold::Corner { corner: 2 },
            SNAP,
            &edges(),
            CAPTURE,
        );
        let right = Line::through(widen(away[1]), widen(away[2]));
        let bottom = Line::through(widen(FRAME[2]), widen(FRAME[3]));
        assert!(right.offset(widen(fitted[2])).abs() < 0.01, "{fitted:?}");
        assert!(bottom.offset(widen(fitted[2])).abs() < 0.01, "{fitted:?}");
        assert_eq!(fitted[..2], away[..2]);
        assert!(near([fitted[3]; 4], [FRAME[3]; 4], 0.01), "{fitted:?}");
    }

    #[test]
    fn free_is_where_the_hand_put_them_inside_the_capture() {
        let out = moved(FRAME, 0, [-2000.0, 1.0]);
        let fitted = fit(
            out,
            CornersHold::Corner { corner: 0 },
            CornersFit::Free,
            &edges(),
            CAPTURE,
        );
        assert_eq!(fitted[0], [0.0, 801.0]);
        assert_eq!(fitted[1..], out[1..]);
    }

    #[test]
    fn a_side_steps_to_the_next_edge_outwards_or_inwards() {
        let step = |q, side, outward| {
            fit(
                q,
                CornersHold::Side { side },
                CornersFit::Next { outward },
                &edges(),
                CAPTURE,
            )
        };
        // On its edge, the top steps out to the rebate's, then no further.
        let out = step(FRAME, 0, true);
        assert!(
            (out[0][1] - 600.0).abs() < 0.5 && (out[1][1] - 600.0).abs() < 0.5,
            "{out:?}"
        );
        assert_eq!(step(out, 0, true), out, "none beyond");
        // In again: its own edge, then the line in the picture.
        assert!(near(step(out, 0, false), FRAME, 0.5));
        let inner = step(FRAME, 0, false);
        assert!((inner[0][1] - 1100.0).abs() < 0.1, "{inner:?}");
        // The left steps out to the holder's end; the corners slide along
        // the top and the bottom.
        let left = step(FRAME, 3, true);
        assert!(left.iter().take(3).skip(1).eq(FRAME.iter().take(3).skip(1)));
        assert!(
            (left[0][0] - 700.0).abs() < 0.5 && (left[3][0] - 700.0).abs() < 0.5,
            "{left:?}"
        );
        // A corner held has no next.
        assert_eq!(
            fit(
                FRAME,
                CornersHold::Corner { corner: 0 },
                CornersFit::Next { outward: true },
                &edges(),
                CAPTURE
            ),
            FRAME
        );
    }

    #[test]
    fn no_edge_found_leaves_the_corners_as_the_hand_put_them() {
        let dropped = moved(FRAME, 0, [3.0, 3.0]);
        let none: Edges = Default::default();
        for how in [SNAP, CornersFit::Next { outward: true }] {
            for hold in [
                CornersHold::Corner { corner: 0 },
                CornersHold::Side { side: 0 },
            ] {
                assert_eq!(fit(dropped, hold, how, &none, CAPTURE), dropped);
            }
        }
        assert_eq!(
            fit(
                dropped,
                CornersHold::Side { side: 4 },
                SNAP,
                &edges(),
                CAPTURE
            ),
            dropped,
            "no fifth side"
        );
    }
}
