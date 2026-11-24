//! Auto neutral (FR-LVL-07): the roll's neutral axis, found in its own
//! pixels.
//!
//! Each channel's percentile levels (FR-LVL-01) take the darkest and densest
//! pixels of that channel to be neutral. On a roll of strong colours they
//! aren't: the densest red is a neon sign, not a white wall, and every grey
//! of the roll lands off neutral. Most of a roll's pixels are near-neutral,
//! though, so in density they lie along a ridge, its greys: for each green
//! density, the red and blue density a grey has. That ridge is the axis.
//!
//! ```text
//! D_R = a_R + b_R·D_G        D_B = a_B + b_B·D_G        (a grey of green density D_G)
//! ```
//!
//! Green's levels stay the percentiles'; red's and blue's are where the axis
//! meets green's black and white points, so every grey on it renders with
//! `N_R = N_G = N_B`, and the roll's tones are what they were.
//!
//! - **A straight line per channel.** On four real rolls of four stocks, the
//!   ridge found here keeps within 0.011 to 0.015 `N` of its line from `N`
//!   0.09 up, under 1.5 colour steps on the print; only below that, where
//!   the print is all but black, does the film's toe bend it. A curve
//!   fitted per roll followed sky and water instead of the film.
//! - **Only pixels that could be neutral count.** Each pixel weighs by its
//!   chroma, its distance from the axis in red and blue together, through
//!   Tukey's biweight: from full weight on the axis to none at [`REACH`].
//!   The fit is taken again from each result, so a colour beyond the reach
//!   never pulls it, however much of the roll it fills; and it keeps near
//!   the axis it started from ([`TRUST`]), so a colour that shades into the
//!   greys can't lead it away either. Where it starts is in [`fit`].
//! - **Each band of tone counts once.** The line goes through a point per
//!   band of green density, the mean of its near-neutral pixels, so a roll
//!   of night shots doesn't fit its shadows alone; and it is least squares,
//!   so the bands at the ends of the tonal range, where the greys are least
//!   in doubt, keep their leverage.
//! - **An unclear axis is left alone** ([`NeutralFit::is_clear`]): too few
//!   pixels near it, too few bands of tone with them, or a slope no film
//!   has. The levels are then the percentiles', as without auto neutral.
//!
//! The fit is equivariant: a constant added to a channel's densities (an
//! error in the film base) moves its axis by as much, so `N` stays
//! independent of the base, as it is with percentiles alone.

use std::ops::RangeInclusive;

use crate::levels::Levels;

/// The channels of a pixel's `[R, G, B]` densities, and of levels: green is
/// what the axis is measured along, and red and blue are fitted to it.
const RED: usize = 0;
const GREEN: usize = 1;
const BLUE: usize = 2;
const FITTED: [usize; 2] = [RED, BLUE];

/// Bands of green density between green's black and white points.
pub const BANDS: usize = 16;
/// Chroma, in density, at which a pixel stops counting: about 15 colour
/// steps from neutral at mid-grey. On the test rolls, 0.06 or 0.10 moved
/// their levels by at most 1.6 colour steps.
pub const REACH: f32 = 0.08;
/// How far, in chroma, a fit may follow its pixels from the axis it
/// started from: each pixel weighs as well by Tukey's biweight of its chroma
/// off that axis, to none at `TRUST`. A colour that shades into the greys
/// with nothing between, a blue sky, would otherwise walk the fit along it,
/// pass by pass, into the colour: on the test roll of sky and snow, 64
/// passes went three times as far as 16. At three times [`REACH`], 16 and
/// 64 passes agree within 0.1 colour step on every test roll, and the
/// largest correction (13.7 steps in a roll's shadows) is 4% less.
pub const TRUST: f32 = 0.24;
/// Fits taken, each from the last one's axis. The test rolls settle within
/// 16: 64 change none by more than 0.1 colour step.
pub const ITERATIONS: usize = 16;
/// The share of the pixels' weight that must lie near the axis.
pub const MIN_NEAR: f32 = 0.2;
/// Bands of tone that must have near-neutral pixels: half of them.
pub const MIN_BANDS: usize = BANDS / 2;
/// A band has near-neutral pixels when they carry this share of all the
/// pixels' weight, a 25th of what a band carries when a roll's tones are
/// spread evenly…
const MIN_BAND_SHARE: f64 = 0.0025;
/// …and are this many, counted by their weights (`(Σw)² / Σw²`): their
/// mean has a fifth of their spread, which within [`REACH`] of the axis
/// puts the band's point within about half a colour step. Both were set on
/// the test rolls, with the constants above.
const MIN_BAND_PIXELS: f64 = 25.0;
/// Red's and blue's slopes against green that a film's neutral axis can
/// have: its dye layers' contrasts, as the camera sees them, are within a
/// factor of two of each other.
pub const SLOPES: RangeInclusive<f32> = 0.5..=2.0;

/// A straight neutral axis: a grey of green density `g` has density
/// `offset[c] + slope[c]·g` in channel `c` (green's is `0 + 1·g`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NeutralAxis {
    pub offset: [f32; 3],
    pub slope: [f32; 3],
}

impl NeutralAxis {
    /// The axis levels put greys on: each channel's black point against
    /// green's, and its white point against green's.
    pub fn of(levels: &Levels) -> Self {
        let slope = std::array::from_fn(|c| {
            (levels.hi[c] - levels.lo[c]) / (levels.hi[GREEN] - levels.lo[GREEN])
        });
        let offset = std::array::from_fn(|c| levels.lo[c] - slope[c] * levels.lo[GREEN]);
        Self { offset, slope }
    }

    /// Channel `c`'s density of the grey of green density `g`.
    pub fn at(&self, c: usize, g: f32) -> f32 {
        self.offset[c] + self.slope[c] * g
    }

    /// `levels` with red's and blue's black and white points moved onto the
    /// axis, at green's.
    pub fn levels(&self, levels: &Levels) -> Levels {
        let mut on = *levels;
        for c in FITTED {
            on.lo[c] = self.at(c, levels.lo[GREEN]);
            on.hi[c] = self
                .at(c, levels.hi[GREEN])
                .max(on.lo[c] + crate::levels::MIN_LEVEL_RANGE);
        }
        on
    }
}

/// A neutral axis fitted to a roll's pixels, and how clearly they show it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NeutralFit {
    pub axis: NeutralAxis,
    /// The share of the pixels' weight near the axis, 0–1.
    pub near: f32,
    /// Bands of tone with near-neutral pixels, of [`BANDS`].
    pub bands: usize,
}

impl NeutralFit {
    /// Whether the pixels show the axis clearly enough to set levels by it.
    pub fn is_clear(&self) -> bool {
        self.near >= MIN_NEAR
            && self.bands >= MIN_BANDS
            && FITTED.iter().all(|&c| SLOPES.contains(&self.axis.slope[c]))
    }
}

/// Weighted sums of one band's pixels.
#[derive(Clone, Copy, Default)]
struct Band {
    w: f64,
    w2: f64,
    d: [f64; 3],
}

impl Band {
    fn add(&mut self, p: &[f32; 3], w: f64) {
        self.w += w;
        self.w2 += w * w;
        for (d, &v) in self.d.iter_mut().zip(p) {
            *d += w * v as f64;
        }
    }
}

/// The neutral axis of `frames`' pixels (each frame's `[R, G, B]`
/// densities, each frame weighing the same), between green's black and
/// white points in `levels`. `None` without pixels.
///
/// A roll's fit starts from the axis `levels` put greys on: the extremes'
/// guess. When it finds no clear axis within reach of that, it starts again
/// from the bands' medians, taking most pixels to be near-neutral: a roll
/// whose neon signs set its levels has its greys far from the first, and a
/// roll mostly of one colour has its medians in that colour.
///
/// A frame of a roll (`roll`, the roll's levels) starts from the roll's
/// axis instead, and from nowhere else: a frame is often mostly one
/// subject, a blue sky or a lit wall, which its own extremes and medians
/// would take for grey, and which the roll's axis keeps out of reach.
pub fn fit(frames: &[&[[f32; 3]]], levels: &Levels, roll: Option<&Levels>) -> Option<NeutralFit> {
    let pixels = Pixels::of(frames, levels)?;
    if let Some(roll) = roll {
        return Some(pixels.refine(NeutralAxis::of(roll)));
    }
    let first = pixels.refine(NeutralAxis::of(levels));
    if first.is_clear() {
        return Some(first);
    }
    Some(
        pixels
            .medians()
            .map(|axis| pixels.refine(axis))
            .filter(NeutralFit::is_clear)
            .unwrap_or(first),
    )
}

/// A roll's pixels, in bands of green density.
struct Pixels<'a> {
    frames: Vec<&'a [[f32; 3]]>,
    lo: f32,
    hi: f32,
}

impl<'a> Pixels<'a> {
    fn of(frames: &[&'a [[f32; 3]]], levels: &Levels) -> Option<Self> {
        let frames: Vec<&[[f32; 3]]> = frames.iter().copied().filter(|f| !f.is_empty()).collect();
        (!frames.is_empty()).then_some(Self {
            frames,
            lo: levels.lo[GREEN],
            hi: levels.hi[GREEN],
        })
    }

    fn band(&self, g: f32) -> Option<usize> {
        let b = ((g - self.lo) / (self.hi - self.lo) * BANDS as f32).floor();
        (0.0..BANDS as f32).contains(&b).then_some(b as usize)
    }

    /// Every pixel with its weight: each frame's sum to 1.
    fn weighed(&self) -> impl Iterator<Item = (&[f32; 3], f64)> {
        self.frames.iter().flat_map(|f| {
            let each = 1.0 / f.len() as f64;
            f.iter().map(move |p| (p, each))
        })
    }

    /// Whether a band's pixels, by their weights, are enough to place it.
    fn enough(&self, b: &Band) -> bool {
        b.w / self.frames.len() as f64 >= MIN_BAND_SHARE && b.w * b.w / b.w2 >= MIN_BAND_PIXELS
    }

    /// The axis through each band's point, a line per channel.
    fn through(points: &[[f64; 3]]) -> Option<NeutralAxis> {
        if points.len() < 2 {
            return None;
        }
        let mut axis = NeutralAxis {
            offset: [0.0; 3],
            slope: [0.0, 1.0, 0.0],
        };
        for c in FITTED {
            (axis.offset[c], axis.slope[c]) = line(points.iter().map(|p| (p[GREEN], p[c])));
        }
        Some(axis)
    }

    /// The axis through each band's medians, every pixel counting.
    fn medians(&self) -> Option<NeutralAxis> {
        let mut bands = [Band::default(); BANDS];
        let mut members: Vec<Vec<(&[f32; 3], f64)>> = vec![Vec::new(); BANDS];
        for (p, w) in self.weighed() {
            if let Some(b) = self.band(p[GREEN]) {
                bands[b].add(p, w);
                members[b].push((p, w));
            }
        }
        let points: Vec<[f64; 3]> = members
            .iter_mut()
            .zip(&bands)
            .filter(|(_, b)| self.enough(b))
            .map(|(m, b)| std::array::from_fn(|c| weighted_median(m, c, b.w / 2.0)))
            .collect();
        Self::through(&points)
    }

    /// The fit from `axis`, taken again from each result: every pixel weighs
    /// by its chroma off the axis, and each band's near-neutral pixels make
    /// one point on the ridge.
    fn refine(&self, start: NeutralAxis) -> NeutralFit {
        let mut axis = start;
        let mut taken = 0;
        loop {
            let mut bands = [Band::default(); BANDS];
            let mut near = 0.0;
            for (p, each) in self.weighed() {
                let w = each * biweight(p, &axis, REACH);
                near += w;
                let w = w * biweight(p, &start, TRUST);
                if let Some(b) = self.band(p[GREEN]).filter(|_| w > 0.0) {
                    bands[b].add(p, w);
                }
            }
            let points: Vec<[f64; 3]> = bands
                .iter()
                .filter(|b| self.enough(b))
                .map(|b| b.d.map(|d| d / b.w))
                .collect();
            let fit = NeutralFit {
                axis,
                near: (near / self.frames.len() as f64) as f32,
                bands: points.len(),
            };
            match Self::through(&points) {
                Some(next) if taken < ITERATIONS => {
                    axis = next;
                    taken += 1;
                }
                _ => return fit,
            }
        }
    }
}

/// A pixel's chroma off `axis`, squared: its distance from it in red and
/// blue together, in density.
fn chroma2(p: &[f32; 3], axis: &NeutralAxis) -> f32 {
    (p[RED] - axis.at(RED, p[GREEN])).powi(2) + (p[BLUE] - axis.at(BLUE, p[GREEN])).powi(2)
}

/// Tukey's biweight of a pixel's chroma off `axis`: 1 on it, 0 from `reach`.
fn biweight(p: &[f32; 3], axis: &NeutralAxis, reach: f32) -> f64 {
    let u = chroma2(p, axis) / (reach * reach);
    if u >= 1.0 {
        0.0
    } else {
        ((1.0 - u) as f64).powi(2)
    }
}

/// Channel `c` of the pixel at which `pixels`' weights, in order of that
/// channel, pass `half`.
fn weighted_median(pixels: &mut [(&[f32; 3], f64)], c: usize, half: f64) -> f64 {
    pixels.sort_by(|a, b| a.0[c].total_cmp(&b.0[c]));
    let mut acc = 0.0;
    pixels
        .iter()
        .find(|(_, w)| {
            acc += w;
            acc >= half
        })
        .map_or(0.0, |(p, _)| p[c] as f64)
}

/// The least-squares line through points `(x, y)`: its value at 0 and its
/// slope. A robust line (Theil–Sen, plain or weighted) ignored the bands at
/// the ends of the tonal range, where the greys are least in doubt, when
/// the mid-tones were full of sky: the fit then followed the sky a little
/// further with every pass.
fn line(points: impl Iterator<Item = (f64, f64)> + Clone) -> (f32, f32) {
    let n = points.clone().count() as f64;
    let (mx, my) = points
        .clone()
        .fold((0.0, 0.0), |(x, y), p| (x + p.0 / n, y + p.1 / n));
    let (sxx, sxy) = points.fold((0.0, 0.0), |(xx, xy), p| {
        (xx + (p.0 - mx).powi(2), xy + (p.0 - mx) * (p.1 - my))
    });
    let slope = sxy / sxx;
    ((my - slope * mx) as f32, slope as f32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synth::SplitMix64;

    /// A roll's levels as its percentiles would set them.
    const LEVELS: Levels = Levels {
        lo: [0.02, 0.0, -0.02],
        hi: [0.82, 1.0, 1.08],
    };

    /// Greys on `axis` at green densities spread over 0–1, a little grain on
    /// each channel.
    fn greys(axis: &NeutralAxis, n: usize, rng: &mut SplitMix64) -> Vec<[f32; 3]> {
        (0..n)
            .map(|_| {
                let g = rng.next_f32();
                let grain = |rng: &mut SplitMix64| 0.01 * (rng.next_f32() + rng.next_f32() - 1.0);
                [
                    axis.at(RED, g) + grain(rng),
                    g + grain(rng),
                    axis.at(BLUE, g) + grain(rng),
                ]
            })
            .collect()
    }

    /// Saturated colours at green densities spread over 0–1: each at least
    /// 0.15 off `axis` in red or blue.
    fn colours(axis: &NeutralAxis, n: usize, rng: &mut SplitMix64) -> Vec<[f32; 3]> {
        (0..n)
            .map(|_| {
                let g = rng.next_f32();
                let off = |rng: &mut SplitMix64| {
                    let v = 0.15 + 0.35 * rng.next_f32();
                    if rng.next_f32() < 0.5 {
                        -v
                    } else {
                        v
                    }
                };
                [axis.at(RED, g) + off(rng), g, axis.at(BLUE, g) + off(rng)]
            })
            .collect()
    }

    fn close(a: &NeutralAxis, b: &NeutralAxis, tol: f32) -> bool {
        FITTED.iter().all(|&c| {
            (a.at(c, 0.0) - b.at(c, 0.0)).abs() < tol && (a.at(c, 1.0) - b.at(c, 1.0)).abs() < tol
        })
    }

    #[test]
    fn the_axis_levels_put_greys_on_is_each_channels_points_joined() {
        let axis = NeutralAxis::of(&LEVELS);
        for c in 0..3 {
            assert!(
                (axis.at(c, LEVELS.lo[GREEN]) - LEVELS.lo[c]).abs() < 1e-6
                    && (axis.at(c, LEVELS.hi[GREEN]) - LEVELS.hi[c]).abs() < 1e-6
            );
        }
        assert_eq!(
            (axis.offset[GREEN], axis.slope[GREEN]),
            (0.0, 1.0),
            "green against itself"
        );
        let back = axis.levels(&LEVELS);
        for c in 0..3 {
            assert!(
                (back.lo[c] - LEVELS.lo[c]).abs() < 1e-6
                    && (back.hi[c] - LEVELS.hi[c]).abs() < 1e-6
            );
        }
    }

    /// The roll in #283: greys tilted off the line the percentiles join,
    /// their red lower than the densest red and their blue higher.
    #[test]
    fn greys_off_the_percentiles_axis_are_found() {
        let truth = NeutralAxis {
            offset: [0.05, 0.0, -0.04],
            slope: [0.70, 1.0, 1.0],
        };
        let mut rng = SplitMix64(283);
        let mut pixels = greys(&truth, 6000, &mut rng);
        pixels.extend(colours(&truth, 4000, &mut rng));
        let fit = fit(&[&pixels], &LEVELS, None).unwrap();
        assert!(fit.is_clear(), "{fit:?}");
        assert!(
            close(&fit.axis, &truth, 0.005),
            "{:?} vs {truth:?}",
            fit.axis
        );
        assert!(
            !close(&NeutralAxis::of(&LEVELS), &truth, 0.03),
            "the percentiles' axis is well off it"
        );
    }

    /// Levels set by colours far from every grey: nothing is within reach
    /// of their axis, so the fit starts again from the bands' medians.
    #[test]
    fn greys_out_of_reach_of_the_percentiles_axis_are_found_from_the_medians() {
        let truth = NeutralAxis {
            offset: [0.05, 0.0, -0.04],
            slope: [0.70, 1.0, 1.0],
        };
        let far = Levels {
            lo: [-0.3, 0.0, 0.25],
            hi: [1.1, 1.0, 1.4],
        };
        assert!(!close(&NeutralAxis::of(&far), &truth, 0.25));
        let mut rng = SplitMix64(29);
        let mut pixels = greys(&truth, 7000, &mut rng);
        pixels.extend(colours(&truth, 3000, &mut rng));
        let fit = fit(&[&pixels], &far, None).unwrap();
        assert!(fit.is_clear(), "{fit:?}");
        assert!(close(&fit.axis, &truth, 0.005), "{:?}", fit.axis);
    }

    /// The guard: a roll whose pixels are mostly one colour, at every tone
    /// (a forest). The bands' plain medians would take the colour for grey.
    #[test]
    fn a_roll_mostly_one_colour_keeps_to_its_greys() {
        let truth = NeutralAxis::of(&LEVELS);
        let mut rng = SplitMix64(7);
        let mut pixels = greys(&truth, 2500, &mut rng);
        // Green leaves: less red and blue than a grey of their green.
        pixels.extend((0..7500).map(|_| {
            let g = rng.next_f32();
            [
                truth.at(RED, g) - 0.2 - 0.05 * rng.next_f32(),
                g,
                truth.at(BLUE, g) - 0.25 - 0.05 * rng.next_f32(),
            ]
        }));
        let fit = fit(&[&pixels], &LEVELS, None).unwrap();
        assert!(fit.is_clear(), "{fit:?}");
        assert!(close(&fit.axis, &truth, 0.005), "{:?}", fit.axis);
        // What the medians would have found: the leaves.
        let mut reds: Vec<f32> = pixels
            .iter()
            .filter(|p| (0.45..0.55).contains(&p[GREEN]))
            .map(|p| p[RED] - truth.at(RED, p[GREEN]))
            .collect();
        assert!(crate::image::median_in_place(&mut reds).unwrap() < -0.15);
    }

    /// A roll with no greys at all is left to its percentiles.
    #[test]
    fn a_roll_with_no_greys_has_no_clear_axis() {
        let axis = NeutralAxis::of(&LEVELS);
        let mut rng = SplitMix64(11);
        let pixels = colours(&axis, 10_000, &mut rng);
        let fit = fit(&[&pixels], &LEVELS, None).unwrap();
        assert!(!fit.is_clear(), "{fit:?}");
        assert!(fit.near < MIN_NEAR, "{fit:?}");
    }

    /// Greys at a few tones only (a foggy roll) can't set a slope.
    #[test]
    fn greys_in_too_few_tones_have_no_clear_axis() {
        let axis = NeutralAxis::of(&LEVELS);
        let mut rng = SplitMix64(13);
        let pixels: Vec<[f32; 3]> = greys(&axis, 8000, &mut rng)
            .into_iter()
            .map(|p| {
                let g = 0.4 + 0.2 * p[GREEN];
                [
                    axis.at(RED, g) + p[RED] - axis.at(RED, p[GREEN]),
                    g,
                    axis.at(BLUE, g) + p[BLUE] - axis.at(BLUE, p[GREEN]),
                ]
            })
            .collect();
        let fit = fit(&[&pixels], &LEVELS, None).unwrap();
        assert!(fit.bands < MIN_BANDS && !fit.is_clear(), "{fit:?}");
    }

    #[test]
    fn each_frame_weighs_the_same() {
        // Two frames' greys 0.03 apart in red and in blue: by pixel count,
        // the fit would sit 0.003 from the big frame's, not half way.
        let truth = NeutralAxis {
            offset: [0.05, 0.0, -0.04],
            slope: [0.70, 1.0, 1.0],
        };
        let other = NeutralAxis {
            offset: [0.08, 0.0, -0.07],
            ..truth
        };
        let mut rng = SplitMix64(17);
        let (big, small) = (
            greys(&truth, 20_000, &mut rng),
            greys(&other, 2000, &mut rng),
        );
        let one = fit(&[&big, &small], &LEVELS, None).unwrap().axis;
        for c in FITTED {
            let half_way = 0.5 * (truth.at(c, 0.5) + other.at(c, 0.5));
            assert!((one.at(c, 0.5) - half_way).abs() < 0.004, "{one:?}");
        }
    }

    /// A film base off in some channel moves that channel's densities by a
    /// constant: the axis moves with them.
    #[test]
    fn a_base_error_moves_the_axis_by_as_much() {
        let truth = NeutralAxis {
            offset: [0.05, 0.0, -0.04],
            slope: [0.70, 1.0, 1.0],
        };
        let mut rng = SplitMix64(19);
        let mut pixels = greys(&truth, 6000, &mut rng);
        pixels.extend(colours(&truth, 3000, &mut rng));
        let a = fit(&[&pixels], &LEVELS, None).unwrap();
        let shift = [0.11f32, -0.07, 0.2];
        let moved: Vec<[f32; 3]> = pixels
            .iter()
            .map(|p| std::array::from_fn(|c| p[c] + shift[c]))
            .collect();
        let levels = Levels {
            lo: std::array::from_fn(|c| LEVELS.lo[c] + shift[c]),
            hi: std::array::from_fn(|c| LEVELS.hi[c] + shift[c]),
        };
        let b = fit(&[&moved], &levels, None).unwrap();
        assert!(
            (a.near - b.near).abs() < 1e-5 && a.bands == b.bands,
            "{a:?} {b:?}"
        );
        for c in FITTED {
            let g = 0.5;
            assert!(
                (b.axis.at(c, g + shift[GREEN]) - (a.axis.at(c, g) + shift[c])).abs() < 1e-4,
                "{a:?} {b:?}"
            );
            assert!((b.axis.slope[c] - a.axis.slope[c]).abs() < 1e-4);
        }
    }

    #[test]
    fn no_pixels_no_fit() {
        assert_eq!(fit(&[], &LEVELS, None), None);
        assert_eq!(fit(&[&[]], &LEVELS, None), None);
    }
}
