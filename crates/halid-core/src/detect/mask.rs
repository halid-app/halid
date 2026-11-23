//! The mask: where a capture shows no film. The holder, wherever it is
//! plainly one and reaches in from the capture's border, straight or not;
//! and light, through a sprocket hole or past the film's edge. No crop holds
//! any of it that reaches in over one of its sides (see [`Mask::clear`]).

use super::classes::{log_density, Class, Levels};
use super::lines::{corners_of, sides_of, Line};
use super::sides::Sides;
use crate::pipeline::LinearFrame;

/// A capture's pixels that show no film.
const FILM_RUN: usize = 8;

pub(super) struct Mask {
    w: usize,
    h: usize,
    off: Vec<bool>,
}

/// The pixels off the film inside a crop, each by how far inside each side
/// it reaches (whole pixels): the row of that side it is in.
struct Inside {
    rows: Vec<Sides<usize>>,
    /// Those that reach in over a side: the rest are specks in the picture
    /// (a pinhole, a scratch), or a hole the crop holds whole.
    reaching: Vec<bool>,
}

impl Mask {
    /// From a capture and the densities that tell its classes apart. Film
    /// as dense as the holder is told from it by where it lies: the holder
    /// reaches the capture's border, a picture's highlights don't, unless
    /// they touch the holder. Where the holder isn't plainly one (dense
    /// film at the border, see [`Levels::opaque`]), only light is off the
    /// film.
    pub(super) fn of(frame: &LinearFrame, levels: &Levels) -> Self {
        let (w, h) = (frame.image.width, frame.image.height);
        let class: Vec<Class> = frame
            .image
            .data
            .iter()
            .zip(&frame.clipped.data)
            .map(|(&p, &c)| levels.class(log_density(p), c))
            .collect();
        let mut off: Vec<bool> = class.iter().map(|&c| c == Class::Light).collect();
        if levels.opaque && w > 0 && h > 0 {
            let border = (0..w)
                .flat_map(|x| [x, (h - 1) * w + x])
                .chain((0..h).flat_map(|y| [y * w, y * w + w - 1]));
            let holder = |i: usize| class[i] == Class::Holder;
            flood(w, h, border.filter(|&i| holder(i)), &holder, &mut off);
        }
        Self { w, h, off }
    }

    /// Where the film starts on each side (top, right, bottom, left),
    /// pixels down or across the capture: past the holder and light at the
    /// border, on half the columns (or rows) that show film. Film is
    /// [`FILM_RUN`] pixels of it: the ramp from the holder down to light
    /// passes through film's densities.
    pub(super) fn window(&self) -> [f32; 4] {
        let (w, h) = (self.w, self.h);
        let start = |len: usize, off: &dyn Fn(usize) -> bool| {
            (0..len.saturating_sub(FILM_RUN)).find(|&k| (k..k + FILM_RUN).all(|j| !off(j)))
        };
        let middle = |mut v: Vec<usize>, none: usize| {
            v.sort_unstable();
            v.get(v.len() / 2).map_or(none, |&k| k) as f32
        };
        let down = |from_end: bool| {
            (0..w)
                .filter_map(|x| {
                    start(h, &|k| {
                        self.off[if from_end { h - 1 - k } else { k } * w + x]
                    })
                })
                .collect::<Vec<_>>()
        };
        let across = |from_end: bool| {
            (0..h)
                .filter_map(|y| {
                    start(w, &|k| {
                        self.off[y * w + if from_end { w - 1 - k } else { k }]
                    })
                })
                .collect::<Vec<_>>()
        };
        [
            middle(down(false), 0),
            w as f32 - middle(across(true), 0),
            h as f32 - middle(down(true), 0),
            middle(across(false), 0),
        ]
    }

    /// The pixels off the film inside the sides `lines`, or within `guard`
    /// pixels outside them, no further than `reach` rows inside one of them.
    fn inside(&self, lines: &Sides<Line>, guard: f32, reach: usize) -> Inside {
        let wide = lines.map(|l| l.moved(-guard));
        let c = corners_of(&wide);
        let range = |axis: usize, len: usize| {
            let lo = c.iter().map(|p| p[axis]).fold(f32::INFINITY, f32::min);
            let hi = c.iter().map(|p| p[axis]).fold(f32::NEG_INFINITY, f32::max);
            if !(lo.is_finite() && hi.is_finite()) {
                return 0..0;
            }
            (lo.floor().max(0.0) as usize).min(len)..(hi.ceil().max(0.0) as usize).min(len)
        };
        let (xs, ys) = (range(0, self.w), range(1, self.h));
        let (bw, bh) = (xs.len(), ys.len());
        // Over the crop's bounding box: each pixel's place in `rows`.
        let mut at = vec![usize::MAX; bw * bh];
        let mut rows = Vec::new();
        for y in ys.clone() {
            for x in xs.clone() {
                if !self.off[y * self.w + x] {
                    continue;
                }
                let p = [x as f32 + 0.5, y as f32 + 0.5];
                // Past the guard line, the pixel's far corner.
                let depth = wide.map(|l| l.inside(p) + 0.5 * (l.n[0].abs() + l.n[1].abs()));
                if depth.iter().all(|&d| d > 0.0) {
                    let row = depth.map(|d| d.ceil() as usize - 1);
                    if row.iter().any(|&d| d < reach) {
                        at[(y - ys.start) * bw + (x - xs.start)] = rows.len();
                        rows.push(row);
                    }
                }
            }
        }
        // Those in a side's first row, and those that touch them.
        let mut reached = vec![false; bw * bh];
        let first =
            (0..bw * bh).filter(|&i| at[i] != usize::MAX && rows[at[i]].iter().any(|&d| d == 0));
        flood(bw, bh, first, &|i| at[i] != usize::MAX, &mut reached);
        let mut reaching = vec![false; rows.len()];
        for i in (0..bw * bh).filter(|&i| reached[i]) {
            reaching[at[i]] = true;
        }
        Inside { rows, reaching }
    }

    /// How many pixels inside the quad `corners` (TL, TR, BR, BL) show no
    /// film: those of the holder or light reaching in over one of its
    /// sides, and the rest.
    pub(super) fn count(&self, corners: [[f32; 2]; 4]) -> [usize; 2] {
        let centre = [0, 1].map(|k| corners.iter().map(|p| p[k]).sum::<f32>() / 4.0);
        let lines = sides_of(corners).map(|[a, b]| Line::through(a, b, centre));
        let inside = self.inside(&lines, 0.0, usize::MAX);
        let reaching = inside.reaching.iter().filter(|&&r| r).count();
        [reaching, inside.rows.len() - reaching]
    }

    /// The sides `lines` moved in until none of the holder or light that
    /// reaches in over them is inside them, nor within `guard` pixels of
    /// them, where it ends within `reach` pixels of the side; `None` when
    /// no side moves. Row by row: the side whose next
    /// row holds the biggest share of it moves in past that row, so a
    /// holder along one side moves that side, and one across a corner the
    /// side it lies along the most.
    pub(super) fn clear(&self, lines: Sides<Line>, guard: f32, reach: f32) -> Option<Sides<Line>> {
        let reach = (guard + reach).ceil() as usize;
        let inside = self.inside(&lines, guard, reach);
        let pixels: Vec<Sides<usize>> = inside
            .rows
            .iter()
            .zip(&inside.reaching)
            .filter(|(_, &r)| r)
            .map(|(p, _)| *p)
            .collect();
        if pixels.is_empty() {
            return None;
        }
        let len = sides_of(corners_of(&lines)).map(|[a, b]| (b[0] - a[0]).hypot(b[1] - a[1]));
        // Per side, the pixels in each of its rows.
        let rows = |pick: fn(&Sides<usize>) -> usize| {
            let mut rows: Vec<Vec<usize>> = Vec::new();
            for (i, p) in pixels.iter().enumerate() {
                let k = pick(p);
                if rows.len() <= k {
                    rows.resize(k + 1, Vec::new());
                }
                rows[k].push(i);
            }
            rows
        };
        let rows = Sides {
            top: rows(|p| p.top),
            right: rows(|p| p.right),
            bottom: rows(|p| p.bottom),
            left: rows(|p| p.left),
        };
        let rows = [rows.top, rows.right, rows.bottom, rows.left];
        let len = [len.top, len.right, len.bottom, len.left];
        let mut left_in = pixels.len();
        let mut out = vec![false; pixels.len()];
        // How far each side has moved in.
        let mut depth = [0usize; 4];
        while left_in > 0 {
            // Each side's next row with any of it: the share of the side it
            // holds, for each row the side moves in to leave it out. The
            // side that leaves out the most for the least moves.
            let next = |side: usize| {
                (depth[side]..rows[side].len()).find_map(|k| {
                    let n = rows[side][k].iter().filter(|&&i| !out[i]).count();
                    let gain = n as f32 / len[side].max(1.0) / (k - depth[side] + 1) as f32;
                    (n > 0).then_some((side, k, gain))
                })
            };
            let Some((side, row, _)) = (0..4).filter_map(next).max_by(|a, b| a.2.total_cmp(&b.2))
            else {
                break;
            };
            for &i in &rows[side][row] {
                if !out[i] {
                    out[i] = true;
                    left_in -= 1;
                }
            }
            depth[side] = row + 1;
        }
        debug_assert_eq!(left_in, 0, "off the film, inside the crop");
        // What still goes on where the reach ends is no edge of the holder
        // or of a hole: a picture's highlight as dense as the holder that
        // touches it, or the holder far inside a frame placed wrong. The
        // side stays where it was placed.
        let [top, right, bottom, left] = depth.map(|d| if d < reach { d } else { 0 });
        if top + right + bottom + left == 0 {
            return None;
        }
        let depth = Sides {
            top,
            right,
            bottom,
            left,
        };
        Some(lines.zip(depth).map(|(l, d)| l.moved(d as f32)))
    }
}

/// Mark in `reached` (a grid `w` by `h`) every pixel `open` that touches one
/// of `from`, side to side, through pixels that are `open`.
fn flood(
    w: usize,
    h: usize,
    from: impl Iterator<Item = usize>,
    open: &dyn Fn(usize) -> bool,
    reached: &mut [bool],
) {
    let mut stack: Vec<usize> = from.collect();
    while let Some(i) = stack.pop() {
        if reached[i] {
            continue;
        }
        reached[i] = true;
        let (x, y) = (i % w, i / w);
        let next = [
            (x > 0).then(|| i - 1),
            (x + 1 < w).then(|| i + 1),
            (y > 0).then(|| i - w),
            (y + 1 < h).then(|| i + w),
        ];
        stack.extend(
            next.into_iter()
                .flatten()
                .filter(|&j| open(j) && !reached[j]),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detect::lines::lines_of;
    use crate::image::RgbImage;

    const BASE: f32 = 0.3;
    const HOLDER: f32 = 2.6;

    /// The mask of a capture 400 × 300 of log densities `density(x, y)`,
    /// its base at 0.3 and its holder plainly one.
    fn mask(density: impl Fn(usize, usize) -> f32) -> Mask {
        let (w, h) = (400, 300);
        let data = (0..h)
            .flat_map(|y| (0..w).map(move |x| (x, y)))
            .map(|(x, y)| [10f32.powf(-density(x, y)); 3])
            .collect();
        let frame = LinearFrame::new(RgbImage::from_vec(w, h, data), None, 1.0);
        let levels = Levels {
            base: BASE,
            holder: 2.0,
            opaque: true,
        };
        Mask::of(&frame, &levels)
    }

    /// A crop from (20, 20) to (380, 280).
    fn crop() -> Sides<Line> {
        lines_of([[20.0, 20.0], [380.0, 20.0], [380.0, 280.0], [20.0, 280.0]])
    }

    /// How far each side of [`crop`] moved in (top, right, bottom, left).
    fn moved(mask: &Mask, guard: f32) -> [f32; 4] {
        let c = corners_of(&mask.clear(crop(), guard, 400.0).unwrap_or(crop()));
        assert_eq!(mask.count(c)[0], 0, "off the film");
        [
            c[0][1] - 20.0,
            380.0 - c[1][0],
            280.0 - c[2][1],
            c[0][0] - 20.0,
        ]
    }

    #[test]
    fn a_crop_on_the_film_stays() {
        assert_eq!(moved(&mask(|_, _| 0.9), 2.0), [0.0; 4]);
        // A highlight as dense as the holder, away from the border, is the
        // picture's; so is a pinhole.
        let picture = |x: usize, y: usize| match (x, y) {
            (100..140, 100..140) => HOLDER,
            (200, 200) => -1.0,
            _ => 0.9,
        };
        assert_eq!(moved(&mask(picture), 2.0), [0.0; 4]);
    }

    #[test]
    fn a_ragged_holder_along_a_side_moves_that_side_in() {
        // The holder on the right, its edge wandering between columns 350
        // and 359: it makes no straight line.
        let ragged = |x: usize, y: usize| {
            if x >= 350 + (y / 7 * 5) % 10 {
                HOLDER
            } else {
                0.9
            }
        };
        assert_eq!(moved(&mask(ragged), 0.0), [0.0, 30.0, 0.0, 0.0]);
        assert_eq!(moved(&mask(ragged), 2.0), [0.0, 32.0, 0.0, 0.0]);
    }

    #[test]
    fn a_holder_along_a_side_on_the_captures_border_moves_that_side_in() {
        // No pixel lies in the guard past the border: the side's first rows
        // are empty, and still it is the one to move.
        let band = |x: usize, _: usize| if x >= 350 { HOLDER } else { 0.9 };
        let crop = lines_of([[20.0, 24.0], [400.0, 20.0], [400.0, 280.0], [20.0, 280.0]]);
        let c = corners_of(&mask(band).clear(crop, 2.0, 400.0).expect("moved"));
        assert_eq!([c[1][0], c[2][0]], [348.0, 348.0]);
        assert!((c[0][1] - 24.0).abs() < 0.01 && c[2][1] == 280.0, "{c:?}");
    }

    #[test]
    fn a_highlight_that_touches_the_holder_and_goes_on_is_the_pictures() {
        // The holder 10 pixels into the crop's top, and under it a
        // highlight as dense, 60 wide, 150 down into the picture.
        let touching = |x: usize, y: usize| match (x, y) {
            (_, 0..30) => HOLDER,
            (200..260, 30..180) => HOLDER,
            _ => 0.9,
        };
        let m = mask(touching);
        // Within reach of the holder's edge alone, the top moves past it.
        let c = corners_of(&m.clear(crop(), 0.0, 400.0).expect("moved"));
        assert_eq!(c[0][1], 180.0);
        // The highlight goes on past the reach: the side stays.
        assert!(m.clear(crop(), 0.0, 40.0).is_none());
    }

    #[test]
    fn a_holder_across_a_corner_moves_the_side_it_lies_along() {
        // Over the crop's top right corner: 100 along the top, 12 down.
        let corner = |x: usize, y: usize| if x >= 280 && y < 32 { HOLDER } else { 0.9 };
        assert_eq!(moved(&mask(corner), 0.0), [12.0, 0.0, 0.0, 0.0]);
    }

    #[test]
    fn light_reaching_in_over_a_side_is_left_out() {
        // A sprocket hole cut by the crop's bottom side.
        let hole = |x: usize, y: usize| match (x, y) {
            (150..190, 270..290) => -0.5,
            _ => 0.9,
        };
        assert_eq!(moved(&mask(hole), 0.0), [0.0, 0.0, 10.0, 0.0]);
    }
}
