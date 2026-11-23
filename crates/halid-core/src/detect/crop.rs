//! The crop: the corners detection reports for the frame it found, just
//! inside its edges, and inside the capture.

use super::lines::{corners_of, lines_of, short_side, sides_of, Line};
use super::sides::Sides;

/// How far the corners sit inside the frame's edges, as a fraction of its
/// short side: an edge is a ramp a few pixels wide, and the crop shows
/// none of it.
pub const INSET: f32 = 0.001;

/// The corners detection reports for a frame whose edges meet at `quad`
/// (TL, TR, BR, BL): inset by [`INSET`] of its short side, but on a side
/// (top, right, bottom, left) that is the capture's `border`, which can't
/// show anything past the frame.
pub fn inset(quad: [[f32; 2]; 4], border: [bool; 4]) -> [[f32; 2]; 4] {
    let lines = lines_of(quad);
    let by = INSET * short_side(&lines);
    let [top, right, bottom, left] = border;
    corners_of(
        &lines
            .zip(Sides {
                top,
                right,
                bottom,
                left,
            })
            .map(|(line, border)| if border { line } else { line.moved(by) }),
    )
}

/// The sides `lines`, each moved in until both its ends lie inside
/// `capture`'s matching side.
pub(super) fn within(lines: Sides<Line>, capture: &Sides<Line>) -> Sides<Line> {
    let ends = sides_of(corners_of(&lines));
    lines
        .zip(ends)
        .zip(*capture)
        .map(|((line, [a, b]), border)| {
            let out = border.inside(a).min(border.inside(b));
            if out < 0.0 {
                line.moved(-out)
            } else {
                line
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHOWN: [[f32; 2]; 4] = [[0.0, 0.0], [1000.0, 0.0], [1000.0, 600.0], [0.0, 600.0]];

    fn assert_near(a: [[f32; 2]; 4], b: [[f32; 2]; 4]) {
        assert!(
            a.iter()
                .zip(b)
                .all(|(p, q)| (p[0] - q[0]).abs() < 0.01 && (p[1] - q[1]).abs() < 0.01),
            "{a:?} vs {b:?}"
        );
    }

    #[test]
    fn the_crop_sits_inside_the_frames_edges_but_on_the_captures_border() {
        let d = INSET * 600.0;
        assert_near(
            inset(SHOWN, [false, false, false, true]),
            [
                [0.0, d],
                [1000.0 - d, d],
                [1000.0 - d, 600.0 - d],
                [0.0, 600.0 - d],
            ],
        );
    }

    #[test]
    fn a_crop_past_the_captures_border_comes_back_inside_it() {
        // A frame placed 40 px past the right of a capture 1000 across.
        let capture = lines_of([[0.0, 0.0], [1000.0, 0.0], [1000.0, 700.0], [0.0, 700.0]]);
        let placed = lines_of([
            [140.0, 50.0],
            [1040.0, 50.0],
            [1040.0, 650.0],
            [140.0, 650.0],
        ]);
        assert_near(
            corners_of(&within(placed, &capture)),
            [
                [140.0, 50.0],
                [1000.0, 50.0],
                [1000.0, 650.0],
                [140.0, 650.0],
            ],
        );
        let inside = lines_of(SHOWN);
        assert_near(corners_of(&within(inside, &capture)), SHOWN);
    }
}
