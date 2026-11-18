//! The crop: the corners detection reports for the frame it found, just
//! inside its edges.

use super::evidence::Outside;
use super::lines::{capture_lines, corners_of, lines_of, short_side, Line};
use super::sides::Sides;
use super::Quad;
use crate::geometry::{CornerOrigin, Corners};
use crate::pipeline::LinearFrame;

/// How far the corners sit inside the frame's edges, as a fraction of its
/// short side: the crop never shows the edge.
pub const INSET: f32 = 0.003;

/// The corners detection reports for a frame whose edges meet at `quad`
/// (TL, TR, BR, BL): inset by [`INSET`] of its short side.
pub fn inset(quad: [[f32; 2]; 4]) -> [[f32; 2]; 4] {
    let lines = lines_of(quad);
    let short = short_side(&lines);
    corners_of(&lines.map(|l| l.moved(INSET * short)))
}

/// The corners a frame found on `capture` is cropped to, in
/// full-resolution pixels: inset from its edges by [`INSET`] of its short
/// side, but on the capture's border where the frame goes on past it or
/// doesn't keep its edge, for the border can't cut the picture. `None`
/// when that is every side and detection is sure of the frame: it fills
/// the capture.
pub(super) fn corners(capture: &LinearFrame, quad: &Quad) -> Option<Corners> {
    let border = quad
        .edges
        .zip(kept(quad))
        .map(|(e, kept)| e.outside == Outside::Border || !kept);
    if border.iter().all(|&b| b) {
        let [w, h] = [
            capture.image.width as f32 / capture.scale,
            capture.image.height as f32 / capture.scale,
        ];
        let whole = Corners {
            points: [[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]],
            origin: CornerOrigin::Unsure,
        };
        return (!quad.sure).then_some(whole);
    }
    let lines = kept_lines(capture, quad);
    let short = short_side(&lines);
    let inset = lines.zip(border).map(|(line, border)| {
        if border {
            line
        } else {
            line.moved(INSET * short)
        }
    });
    let points = corners_of(&inset).map(|p| [p[0] / capture.scale, p[1] / capture.scale]);
    let origin = if quad.sure {
        CornerOrigin::Detected
    } else {
        CornerOrigin::Unsure
    };
    Some(Corners { points, origin })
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
    quad.edges
        .zip(kept(quad))
        .zip(capture_lines(capture))
        .map(|((edge, kept), border)| if kept { edge.line } else { border })
}
