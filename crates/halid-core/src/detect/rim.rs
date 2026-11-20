//! The rim (stage 5): the crop's sides moved in to where only the picture
//! shows.
//!
//! The crop is taken from lines: a frame's edges, a holder's lip, a
//! capture's border. A line can lie a little outside the picture all the
//! same. An edge found on the outer of two steps leaves the inner one
//! inside the crop; a holder's edge leaves the foot of its ramp; a window
//! taken for the frame leaves the strip of rebate between the holder and
//! the picture; and a holder that isn't straight reaches past its line at a
//! corner. So each side of the crop is read once more at detail size, from
//! corner to corner, going inwards from it, and moved in past what isn't
//! picture:
//!
//! ```text
//! outside  the film hasn't started along all of it (the holder, light)
//! ramp     it is still falling off something dense: a holder's or a
//!          lip's edge, down to its foot
//! clear    it is at the film's base, and a rise follows: a rebate or a
//!          gap
//! rise     from clear film it steps denser going in, all along the side:
//!          the frame's edge, up to where it levels off
//! ```
//!
//! A side moves only past a step, within the lip's reach of it: a
//! picture's own shadows at the base, with no straight step along the whole
//! side just inside them, stay in the crop, and so does a picture that
//! grows denser inwards from film that isn't clear. Clear film and a rise
//! are looked for only where the frame's edge is hidden: inside an edge
//! that was found, thin film is the picture's.

use super::classes::Levels;
use super::crop::Bound;
use super::lines::{corners_of, short_side, sides_of, Line};
use super::observe::{CLEAR, CLEAR_SHARE};
use super::refine::{sample, LIP};
use super::sides::Sides;
use crate::pipeline::LinearFrame;

/// Detail pixels along a side that one segment of its rim is read over,
/// and between its samples.
const SEGMENT: f32 = 24.0;
const ALONG: f32 = 2.0;
/// Detail pixels further in that the rim is compared with: an edge's step
/// is this wide at detail size.
const AHEAD: usize = 3;
/// The rim rises into the picture while it is at least this much thinner
/// (density) than the film `AHEAD` of it, at the median segment: the least
/// step a line is made of.
const RISE: f32 = 0.02;
/// It is on the ramp of a holder's or a lip's edge from where it is this
/// much denser than the film `AHEAD` of it, down to where it is `RISE`
/// denser. A picture next to a fogged gap is denser towards it too, but
/// over ten pixels or more: 0.08 over three at its steepest on real rolls.
const RAMP: f32 = 0.1;
/// The film has started along the rim when fewer than this share of its
/// segments are without it, and no two in a row: a speck of dust is no
/// holder.
const UNSTARTED: f32 = 0.25;

/// The crop whose sides lie on `lines`, bounded as `bounds` says, each
/// side moved in to where only the picture shows (see the module's doc).
pub(super) fn settled(
    frame: &LinearFrame,
    levels: &Levels,
    lines: Sides<Line>,
    bounds: Sides<Bound>,
) -> Sides<Line> {
    let reach = (LIP * short_side(&lines)).ceil() as usize;
    lines
        .zip(sides_of(corners_of(&lines)))
        .zip(bounds)
        .map(|((line, [a, b]), bound)| {
            // Inside a frame's own edge the film is its picture, however
            // thin: only where the edge is hidden can a rebate lie inside
            // the line. Nothing but the frame is past the capture's border.
            let rebate = match bound {
                Bound::Hidden => true,
                Bound::Edge | Bound::Border => false,
            };
            line.moved(depth(frame, levels, a, b, line, reach, rebate) as f32)
        })
}

/// What the rim shows at one distance inside a side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Rim {
    /// The film hasn't started along it, or it is on a holder's ramp.
    Outside,
    /// Clear film: a rebate or a gap, or a picture's shadows.
    Clear,
    /// It steps denser going in.
    Rise,
    Picture,
}

/// How far inside the side from `a` to `b` (detail pixels, on `line`) the
/// picture starts, looking up to `reach` in: 0 where the side's rim is the
/// picture's already, or the film doesn't start within reach. A `rebate`
/// may lie inside the side, clear film up to a rise.
fn depth(
    frame: &LinearFrame,
    levels: &Levels,
    a: [f32; 2],
    b: [f32; 2],
    line: Line,
    reach: usize,
    rebate: bool,
) -> usize {
    let (tx, ty) = (b[0] - a[0], b[1] - a[1]);
    let len = tx.hypot(ty);
    if !len.is_finite() || len < SEGMENT {
        return 0;
    }
    let (t, n) = ([tx / len, ty / len], line.n);
    let segments = (len / SEGMENT).floor() as usize;
    let segment = len / segments as f32;
    // Each segment's density at each distance in, where most of it is film.
    let rows: Vec<Vec<Option<f32>>> = (0..=reach + AHEAD)
        .map(|d| {
            (0..segments)
                .map(|i| {
                    let (mut sum, mut film, mut all) = (0.0, 0, 0);
                    let mut s = i as f32 * segment;
                    while s < (i + 1) as f32 * segment {
                        let across = d as f32 + 0.5;
                        let p = [
                            a[0] + t[0] * s + n[0] * across,
                            a[1] + t[1] * s + n[1] * across,
                        ];
                        all += 1;
                        if let Some(l) = sample(frame, levels, p) {
                            sum += l;
                            film += 1;
                        }
                        s += ALONG;
                    }
                    (film * 2 > all).then(|| sum / film as f32)
                })
                .collect()
        })
        .collect();
    let rim = |d: usize, ramped: bool| {
        let (row, ahead) = (&rows[d], &rows[d + AHEAD]);
        let without = row.iter().filter(|v| v.is_none()).count();
        let started = (without as f32) < UNSTARTED * segments as f32
            && !row.windows(2).any(|w| w[0].is_none() && w[1].is_none());
        let mut steps: Vec<f32> = row
            .iter()
            .zip(ahead)
            .filter_map(|(v, a)| Some((*v)? - (*a)?))
            .collect();
        let Some(step) = crate::image::median_in_place(&mut steps).filter(|_| started) else {
            return (Rim::Outside, false);
        };
        let clear = row
            .iter()
            .flatten()
            .filter(|&&v| (v - levels.base).abs() <= CLEAR)
            .count() as f32
            >= CLEAR_SHARE * segments as f32;
        let class = if step >= RAMP || (ramped && step >= RISE) {
            Rim::Outside
        } else if step <= -RISE {
            Rim::Rise
        } else if clear {
            Rim::Clear
        } else {
            Rim::Picture
        };
        (class, clear)
    };
    // The picture starts just past the last of what isn't picture. A rise
    // counts when it starts from clear film: one from denser film is the
    // picture's own.
    let (mut starts, mut ramped, mut from_clear) = (0, false, false);
    for d in 0..=reach {
        match rim(d, ramped) {
            (Rim::Outside, _) => {
                (starts, ramped, from_clear) = (d + 1, true, false);
            }
            (Rim::Clear, _) => {
                (ramped, from_clear) = (false, true);
            }
            (Rim::Rise, clear) if rebate && (from_clear || clear) => {
                (starts, ramped, from_clear) = (d + 1, false, true);
            }
            (Rim::Rise | Rim::Picture, _) => break,
        }
    }
    if starts > reach {
        0
    } else {
        starts
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image::RgbImage;

    /// How far the top side of a crop moves in on a detail image of log
    /// densities `density(x, y)`: the side along row 40 from column 40 to
    /// 760, the frame below it, the base at 0.3 and the holder from 2.0.
    fn moved(density: impl Fn(usize, usize) -> f32, rebate: bool) -> usize {
        let (w, h) = (800, 160);
        let data = (0..h)
            .flat_map(|y| (0..w).map(move |x| (x, y)))
            .map(|(x, y)| [10f32.powf(-density(x, y)); 3])
            .collect();
        let frame = LinearFrame::new(RgbImage::from_vec(w, h, data), None, 1.0);
        let levels = Levels {
            base: 0.3,
            holder: 2.0,
            opaque: true,
        };
        let (a, b) = ([40.0, 40.0], [760.0, 40.0]);
        let line = Line::through(a, b, [400.0, 100.0]);
        depth(&frame, &levels, a, b, line, 24, rebate)
    }

    /// A picture whose texture differs from segment to segment.
    fn picture(x: usize, y: usize) -> f32 {
        0.9 + 0.1 * ((x / 24 * 7 + y / 5) % 5) as f32 / 5.0
    }

    #[test]
    fn a_side_on_the_picture_stays() {
        assert_eq!(moved(picture, true), 0);
        // Its own shadows at the base, with no step along the side.
        assert_eq!(
            moved(|x, y| if y < 60 { 0.3 } else { picture(x, y) }, false),
            0
        );
        assert_eq!(moved(|_, _| 0.3, true), 0);
    }

    #[test]
    fn a_strip_of_rebate_inside_a_hidden_edge_is_left_out() {
        // Clear film for six pixels inside the side, then the picture.
        let sliver = |x: usize, y: usize| if y < 46 { 0.3 } else { picture(x, y) };
        assert_eq!(moved(sliver, true), 6);
        // Inside a frame's own edge, thin film is the picture's.
        assert_eq!(moved(sliver, false), 0);
    }

    #[test]
    fn the_foot_of_a_holders_ramp_is_left_out() {
        // The side lies on a lip's edge, 1.6 falling to the picture's 0.9:
        // three rows of the ramp are inside it.
        let ramp = |_: usize, y: usize| match y {
            0..40 => 1.6,
            40..44 => 1.6 - 0.175 * (y - 39) as f32,
            _ => 0.9,
        };
        assert_eq!(moved(ramp, false), 3);
    }

    #[test]
    fn a_holder_reaching_past_its_line_at_a_corner_is_left_out() {
        // The holder comes five pixels into the crop over the side's last
        // 60 pixels: two segments and more.
        let corner = |x: usize, y: usize| {
            if x >= 700 && y < 45 {
                2.6
            } else {
                picture(x, y)
            }
        };
        assert_eq!(moved(corner, false), 5);
        // A speck of dust is no holder.
        let speck = |x: usize, y: usize| {
            if (300..310).contains(&x) && y < 45 {
                2.6
            } else {
                picture(x, y)
            }
        };
        assert_eq!(moved(speck, false), 0);
    }
}
