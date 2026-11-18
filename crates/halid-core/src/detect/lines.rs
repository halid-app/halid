//! A frame's edges as lines, in detail pixels, and the corners where they
//! meet.

use super::sides::Sides;
use crate::pipeline::LinearFrame;

/// A line `{p : n · p = d}`, its normal `n` pointing into the frame.
#[derive(Clone, Copy, Debug)]
pub(super) struct Line {
    pub(super) n: [f32; 2],
    pub(super) d: f32,
}

impl Line {
    /// Through `a` and `b`, with the frame on the side of `inside`.
    pub(super) fn through(a: [f32; 2], b: [f32; 2], inside: [f32; 2]) -> Self {
        let (tx, ty) = (b[0] - a[0], b[1] - a[1]);
        let len = (tx * tx + ty * ty).sqrt().max(1e-6);
        let mut n = [-ty / len, tx / len];
        if n[0] * (inside[0] - a[0]) + n[1] * (inside[1] - a[1]) < 0.0 {
            n = [-n[0], -n[1]];
        }
        Self {
            n,
            d: n[0] * a[0] + n[1] * a[1],
        }
    }

    /// How far `p` is inside.
    pub(super) fn inside(&self, p: [f32; 2]) -> f32 {
        self.n[0] * p[0] + self.n[1] * p[1] - self.d
    }

    /// Moved inwards by `by`.
    pub(super) fn moved(self, by: f32) -> Self {
        Self {
            d: self.d + by,
            ..self
        }
    }
}

fn intersect(a: Line, b: Line) -> [f32; 2] {
    let det = a.n[0] * b.n[1] - a.n[1] * b.n[0];
    if det.abs() < 1e-9 {
        return [f32::NAN; 2];
    }
    [
        (a.d * b.n[1] - b.d * a.n[1]) / det,
        (a.n[0] * b.d - b.n[0] * a.d) / det,
    ]
}

/// TL, TR, BR, BL from the lines of the sides.
pub(super) fn corners_of(lines: &Sides<Line>) -> [[f32; 2]; 4] {
    let Sides {
        top,
        right,
        bottom,
        left,
    } = *lines;
    [
        intersect(left, top),
        intersect(top, right),
        intersect(right, bottom),
        intersect(bottom, left),
    ]
}

/// Each side of a quad (TL, TR, BR, BL) from corner to corner, clockwise.
pub(super) fn sides_of(q: [[f32; 2]; 4]) -> Sides<[[f32; 2]; 2]> {
    let [tl, tr, br, bl] = q;
    Sides {
        top: [tl, tr],
        right: [tr, br],
        bottom: [br, bl],
        left: [bl, tl],
    }
}

/// The lines of a quad's sides (TL, TR, BR, BL), the frame inside them.
pub(super) fn lines_of(q: [[f32; 2]; 4]) -> Sides<Line> {
    let centre = [
        (q[0][0] + q[1][0] + q[2][0] + q[3][0]) / 4.0,
        (q[0][1] + q[1][1] + q[2][1] + q[3][1]) / 4.0,
    ];
    sides_of(q).map(|[a, b]| Line::through(a, b, centre))
}

/// The shortest side of the frame whose edges are `lines`.
pub(super) fn short_side(lines: &Sides<Line>) -> f32 {
    let c = corners_of(lines);
    let len = |a: [f32; 2], b: [f32; 2]| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt();
    sides_of(c)
        .iter()
        .map(|&[a, b]| len(a, b))
        .fold(f32::INFINITY, f32::min)
}

/// The size across and down of the frame whose sides are `lines`: the mean
/// length of its top and bottom, and of its left and right.
pub(super) fn size(lines: &Sides<Line>) -> [f32; 2] {
    let c = corners_of(lines);
    let len = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
    [
        (len(c[0], c[1]) + len(c[3], c[2])) / 2.0,
        (len(c[0], c[3]) + len(c[1], c[2])) / 2.0,
    ]
}

/// The capture's own border, in detail pixels.
pub(super) fn capture_lines(frame: &LinearFrame) -> Sides<Line> {
    let (w, h) = (frame.image.width as f32, frame.image.height as f32);
    Sides {
        top: Line {
            n: [0.0, 1.0],
            d: 0.0,
        },
        right: Line {
            n: [-1.0, 0.0],
            d: -w,
        },
        bottom: Line {
            n: [0.0, -1.0],
            d: -h,
        },
        left: Line {
            n: [1.0, 0.0],
            d: 0.0,
        },
    }
}
