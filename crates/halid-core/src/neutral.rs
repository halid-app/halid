//! Auto neutral (FR-LVL-07): the roll's neutral axis, fitted to its own pixels (§8, stage 7).

use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};

use crate::levels::Levels;

/// Green is what the axis is measured along; red and blue are fitted to it.
const RED: usize = 0;
const GREEN: usize = 1;
const BLUE: usize = 2;
const FITTED: [usize; 2] = [RED, BLUE];

/// Bands of green density between green's black and white points.
pub const BANDS: usize = 16;
/// Chroma where a pixel stops counting; 0.06 or 0.10 moved levels at most 1.6 colour steps.
pub const REACH: f32 = 0.08;
/// Chroma off the starting axis: at 3 × [`REACH`], 16 and 64 passes agree within 0.1 step.
pub const TRUST: f32 = 0.24;
/// The test rolls settle within 16: 64 change none by more than 0.1 colour step.
pub const ITERATIONS: usize = 16;
/// The share of the pixels' weight that must lie near the axis.
pub const MIN_NEAR: f32 = 0.2;
/// Bands of tone that must have near-neutral pixels.
pub const MIN_BANDS: usize = BANDS / 2;
/// A 25th of the weight a band carries when a roll's tones are spread evenly.
const MIN_BAND_SHARE: f64 = 0.0025;
/// By weight, `(Σw)² / Σw²`: enough to place a band's point within half a colour step.
const MIN_BAND_PIXELS: f64 = 25.0;
/// A film's dye layers' contrasts, as the camera sees them, are within a factor of two.
pub const SLOPES: RangeInclusive<f32> = 0.5..=2.0;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct NeutralAxis {
    pub offset: [f32; 3],
    pub slope: [f32; 3],
}

impl NeutralAxis {
    /// The axis the percentile levels put greys on.
    pub fn of(levels: &Levels) -> Self {
        let slope = std::array::from_fn(|c| {
            (levels.hi[c] - levels.lo[c]) / (levels.hi[GREEN] - levels.lo[GREEN])
        });
        let offset = std::array::from_fn(|c| levels.lo[c] - slope[c] * levels.lo[GREEN]);
        Self { offset, slope }
    }

    pub fn at(&self, c: usize, g: f32) -> f32 {
        self.offset[c] + self.slope[c] * g
    }

    /// Each term's median: several rolls' axes as one.
    pub fn median(axes: &[NeutralAxis]) -> Option<Self> {
        let term = |of: fn(&NeutralAxis) -> [f32; 3], c: usize| {
            crate::image::median_in_place(&mut axes.iter().map(|a| of(a)[c]).collect::<Vec<_>>())
        };
        Some(Self {
            offset: [term(|a| a.offset, 0)?, 0.0, term(|a| a.offset, 2)?],
            slope: [term(|a| a.slope, 0)?, 1.0, term(|a| a.slope, 2)?],
        })
    }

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

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NeutralFit {
    pub axis: NeutralAxis,
    pub near: f32,
    pub bands: usize,
}

impl NeutralFit {
    pub fn is_clear(&self) -> bool {
        self.near >= MIN_NEAR
            && self.bands >= MIN_BANDS
            && FITTED.iter().all(|&c| SLOPES.contains(&self.axis.slope[c]))
    }
}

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

/// A roll's frame starts from the roll's axis alone: its own takes a sky filling it for grey.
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

    fn enough(&self, b: &Band) -> bool {
        b.w / self.frames.len() as f64 >= MIN_BAND_SHARE && b.w * b.w / b.w2 >= MIN_BAND_PIXELS
    }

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

    /// Each pass weighs pixels by their chroma off the last axis, and off `start` to stay near it.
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

/// Squared, in density: red and blue together.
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

/// Least squares, not Theil–Sen: a robust line ignored the surest end bands and followed a sky.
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

    const LEVELS: Levels = Levels {
        lo: [0.02, 0.0, -0.02],
        hi: [0.82, 1.0, 1.08],
    };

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

    /// A forest: the bands' plain medians would take the colour for grey.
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

    #[test]
    fn several_rolls_axes_make_one_term_by_term() {
        let axis = |r: f32, b: f32| NeutralAxis {
            offset: [r / 10.0, 0.0, b / 10.0],
            slope: [r, 1.0, b],
        };
        let one = NeutralAxis::median(&[axis(0.7, 1.3), axis(0.9, 1.1), axis(0.8, 1.2)]).unwrap();
        assert_eq!(one, axis(0.8, 1.2));
        assert_eq!(NeutralAxis::median(&[]), None);
    }

    #[test]
    fn a_roll_with_no_greys_has_no_clear_axis() {
        let axis = NeutralAxis::of(&LEVELS);
        let mut rng = SplitMix64(11);
        let pixels = colours(&axis, 10_000, &mut rng);
        let fit = fit(&[&pixels], &LEVELS, None).unwrap();
        assert!(!fit.is_clear(), "{fit:?}");
        assert!(fit.near < MIN_NEAR, "{fit:?}");
    }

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
        // By pixel count the fit would sit 0.003 from the big frame's, not half way.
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
