//! The crop: the corners detection reports for the frame it found, the
//! biggest rectangle of the format's aspect just inside its edges, or
//! inside what shows of it where an edge is hidden.

use super::evidence::Outside;
use super::lines::{self, capture_lines, corners_of, lines_of, short_side, Line};
use super::sides::Sides;
use super::{Edge, Quad};
use crate::geometry::{CornerOrigin, Corners};
use crate::pipeline::LinearFrame;

/// How far the corners sit inside the frame's edges, as a fraction of its
/// short side: the crop never shows the edge.
pub const INSET: f32 = 0.003;

/// What bounds what shows of a frame on one side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bound {
    /// The frame's own edge.
    Edge,
    /// The holder, its lip included: the frame may go on under it.
    Holder,
    /// The capture's border: the frame may go on past it.
    Border,
}

/// The corners detection reports for a frame whose edges meet at `quad`
/// (TL, TR, BR, BL): inset by [`INSET`] of its short side.
pub fn inset(quad: [[f32; 2]; 4]) -> [[f32; 2]; 4] {
    crop(quad, [Bound::Edge; 4], None)
}

/// The corners detection reports for a frame of which `shown` shows (TL,
/// TR, BR, BL), bounded on each side (top, right, bottom, left) as `bounds`
/// says, in a format of `aspect` (across over down, the way round the frame
/// lies): see [`cropped`].
pub fn crop(shown: [[f32; 2]; 4], bounds: [Bound; 4], aspect: Option<f32>) -> [[f32; 2]; 4] {
    let [top, right, bottom, left] = bounds;
    let bounds = Sides {
        top,
        right,
        bottom,
        left,
    };
    corners_of(&cropped(lines_of(shown), bounds, aspect))
}

/// What the crop keeps of a frame whose sides lie on `lines`, bounded as
/// `bounds` says: [`INSET`] of its short side inside them, but on the
/// capture's border, which can't show anything past the frame; and inside
/// that, the biggest rectangle of the format's `aspect` (see
/// [`to_aspect`]), every crop the format's shape (FR-GEO-02). Where an edge
/// is hidden, that rectangle lies inside what shows: never any holder,
/// rebate or sprocket hole, for a strip of the picture.
fn cropped(lines: Sides<Line>, bounds: Sides<Bound>, aspect: Option<f32>) -> Sides<Line> {
    let short = short_side(&lines);
    let inset = lines.zip(bounds).map(|(line, bound)| match bound {
        Bound::Border => line,
        Bound::Edge | Bound::Holder => line.moved(INSET * short),
    });
    match aspect {
        Some(aspect) => to_aspect(inset, aspect),
        None => inset,
    }
}

/// The biggest rectangle of `aspect` (across over down) inside the sides
/// `lines`, centred: wider than the format, its full height and a centred
/// width; narrower, its full width and a centred height.
fn to_aspect(lines: Sides<Line>, aspect: f32) -> Sides<Line> {
    let [across, down] = lines::size(&lines);
    let mut out = lines;
    if across > aspect * down {
        let half = (across - aspect * down) / 2.0;
        out.left = lines.left.moved(half);
        out.right = lines.right.moved(half);
    } else {
        let half = (down - across / aspect) / 2.0;
        out.top = lines.top.moved(half);
        out.bottom = lines.bottom.moved(half);
    }
    out
}

/// The corners a frame found on `capture` is cropped to, in
/// full-resolution pixels (see [`cropped`]): the capture's border stands
/// for an edge the frame goes on past, or one the crop doesn't keep, for
/// the border can't cut the picture. `None` when that is every side and
/// detection is sure of the frame: it fills the capture.
pub(super) fn corners(capture: &LinearFrame, quad: &Quad) -> Option<Corners> {
    let bounds = bounds(quad);
    if quad.sure && bounds.iter().all(|&b| b == Bound::Border) {
        return None;
    }
    let lines = cropped(kept_lines(capture, quad), bounds, quad.aspect);
    let points = corners_of(&lines).map(|p| [p[0] / capture.scale, p[1] / capture.scale]);
    let origin = if quad.sure {
        CornerOrigin::Detected
    } else {
        CornerOrigin::Unsure
    };
    Some(Corners { points, origin })
}

/// The frame's size across the capture and down as found, edge to edge, in
/// full-resolution pixels: at the holder to where the film starts (see
/// `Edge::start`), and to the capture's border where that hides an edge.
pub(super) fn size(capture: &LinearFrame, quad: &Quad) -> [f32; 2] {
    lines::size(&kept_by(capture, quad, |e| e.start)).map(|v| v / capture.scale)
}

/// What bounds each of a frame's sides: its edge, or the holder or the
/// capture's border hiding it. The border stands too for an edge the crop
/// doesn't keep.
fn bounds(quad: &Quad) -> Sides<Bound> {
    quad.edges.zip(kept(quad)).map(|(e, kept)| match e.outside {
        _ if !kept => Bound::Border,
        Outside::Border => Bound::Border,
        Outside::Holder { hides: true } => Bound::Holder,
        Outside::Holder { hides: false } | Outside::Film { .. } | Outside::Light => Bound::Edge,
    })
}

/// Which of a frame's edges the crop keeps where they were found. An unsure
/// frame with nothing around it but film to the capture's border keeps only
/// those that can't cut the picture (see `Edge::safe`), for any other could
/// be a line in it: the others go to the capture's border.
fn kept(quad: &Quad) -> Sides<bool> {
    quad.edges
        .map(|e| e.safe || quad.sure || !quad.film_to_border)
}

/// A frame's edges as the crop keeps them, the capture's border standing
/// for the others: the crop lies just inside them, and the base is sampled
/// just outside them.
pub(super) fn kept_lines(capture: &LinearFrame, quad: &Quad) -> Sides<Line> {
    kept_by(capture, quad, |e| e.line)
}

/// Each of a frame's edges the crop keeps as `line` takes it, the capture's
/// border standing for the others.
fn kept_by(capture: &LinearFrame, quad: &Quad, line: fn(Edge) -> Line) -> Sides<Line> {
    quad.edges
        .zip(kept(quad))
        .zip(capture_lines(capture))
        .map(|((edge, kept), border)| if kept { line(edge) } else { border })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What shows of a frame: 1000 × 600 pixels, wider than 3:2.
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
    fn where_an_edge_is_hidden_the_crop_is_the_formats_aspect_inside_what_shows() {
        use Bound::*;
        // #414: inset 1.8 px (0.3% of 600) from the frame's edges and the
        // holder, not from the capture's border. Then 3:2 inside that.
        //
        // The holder hides the bottom: the sides across from it are trimmed
        // alike.
        let width = 1.5 * (600.0 - 3.6);
        let side = (1000.0 - width) / 2.0;
        assert_near(
            crop(SHOWN, [Edge, Edge, Holder, Edge], Some(1.5)),
            [
                [side, 1.8],
                [1000.0 - side, 1.8],
                [1000.0 - side, 598.2],
                [side, 598.2],
            ],
        );
        // The bottom hidden, and the frame shows taller than 3:2: its full
        // width and a centred height.
        let tall = [[0.0, 0.0], [800.0, 0.0], [800.0, 600.0], [0.0, 600.0]];
        let over = (596.4 - 796.4 / 1.5) / 2.0;
        assert_near(
            crop(tall, [Edge, Edge, Holder, Edge], Some(1.5)),
            [
                [1.8, 1.8 + over],
                [798.2, 1.8 + over],
                [798.2, 598.2 - over],
                [1.8, 598.2 - over],
            ],
        );
        // The border stands for the left, the frame's edge on the right: still
        // centred, the rule the maintainer set.
        let over = (998.2 - width) / 2.0;
        assert_near(
            crop(SHOWN, [Holder, Edge, Edge, Border], Some(1.5)),
            [
                [over, 1.8],
                [998.2 - over, 1.8],
                [998.2 - over, 598.2],
                [over, 598.2],
            ],
        );
        // Every edge in view: the format's shape too, centred.
        assert_near(
            crop(SHOWN, [Edge; 4], Some(1.5)),
            [
                [side, 1.8],
                [1000.0 - side, 1.8],
                [1000.0 - side, 598.2],
                [side, 598.2],
            ],
        );
        // With no format to keep to, the frame as found.
        assert_near(crop(SHOWN, [Edge; 4], None), inset(SHOWN));
        // The capture cuts the frame's sides and it shows narrower than 3:2:
        // its top and bottom are trimmed alike.
        let narrow = [[0.0, 0.0], [800.0, 0.0], [800.0, 600.0], [0.0, 600.0]];
        let height = 800.0 / 1.5;
        let top = 1.8 + (596.4 - height) / 2.0;
        assert_near(
            crop(narrow, [Edge, Border, Edge, Border], Some(1.5)),
            [
                [0.0, top],
                [800.0, top],
                [800.0, top + height],
                [0.0, top + height],
            ],
        );
    }

    #[test]
    fn every_crop_has_the_formats_aspect() {
        // #414: whatever shows and whichever side is hidden, or none, within
        // 0.5%.
        use Bound::*;
        let bounds = [
            [Edge; 4],
            [Edge, Edge, Holder, Edge],
            [Holder, Edge, Holder, Edge],
            [Edge, Border, Edge, Border],
            [Edge, Edge, Edge, Border],
            [Holder, Holder, Holder, Holder],
        ];
        for (w, h) in [
            (1000.0, 600.0),
            (900.0, 600.0),
            (800.0, 600.0),
            (600.0, 900.0),
        ] {
            let shown = [[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]];
            for b in bounds {
                for aspect in [1.5, 56.0 / 41.5, 1.0 / 1.5] {
                    let c = crop(shown, b, Some(aspect));
                    let [across, down] = lines::size(&lines_of(c));
                    assert!(
                        (across / down / aspect - 1.0).abs() < 0.005,
                        "{w} × {h}, {b:?}, {aspect}: {across} × {down}"
                    );
                }
            }
        }
    }
}
