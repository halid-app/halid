//! Stage 7 statistics: auto levels from uncorrected density (FR-LVL-01–07, §8).

use serde::{Deserialize, Serialize};

use crate::density::DensityImage;
use crate::image::Mask;
use crate::neutral::{self, NeutralAxis, NeutralFit};

/// Black and white points in negative density; B&W stores its one channel in all three.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Levels {
    pub lo: [f32; 3],
    pub hi: [f32; 3],
}

impl Levels {
    /// The plain inversion's (FR-VIEW-01): one range for all, so the negative's own colour shows.
    pub const PLAIN: Levels = Levels {
        lo: [0.0; 3],
        hi: [1.5; 3],
    };
}

/// Clip percentages as fractions (FR-LVL-04: 0.1% each by default).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipFractions {
    pub clip_low: f32,
    pub clip_high: f32,
}

impl Default for ClipFractions {
    fn default() -> Self {
        Self {
            clip_low: 0.001,
            clip_high: 0.001,
        }
    }
}

/// SPEC: silent on a degenerate range; this keeps a blank or fogged frame from blowing up `N`.
pub const MIN_LEVEL_RANGE: f32 = 0.05;

/// Down to −4 for a base picked from dense film by mistake; up to the ε floor, D = 6.
pub const HIST_D_MIN: f32 = -4.0;
pub const HIST_D_MAX: f32 = 6.0;
/// 0.0006 density per bin, far below one colour step.
pub const HIST_BINS: usize = 16_384;

/// How statistics select pixels (FR-LVL-05).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StatsOptions {
    /// Approximate, on a regular grid.
    pub target_samples: usize,
    /// Without a flat, an ellipse (1.0 touches the edge midpoints) masks the falloff.
    pub falloff_radius: Option<f32>,
}

impl StatsOptions {
    /// SPEC: FR-LVL-05 gives no falloff amount; 0.9 drops the corners and a 10% edge band.
    pub const NO_FLAT_FALLOFF_RADIUS: f32 = 0.9;

    pub fn new(has_flat: bool) -> Self {
        Self {
            target_samples: 250_000,
            falloff_radius: if has_flat {
                None
            } else {
                Some(Self::NO_FLAT_FALLOFF_RADIUS)
            },
        }
    }
}

/// Normalised so each frame weighs 1 in a pooled roll histogram.
#[derive(Clone, Debug, PartialEq)]
pub struct Histogram {
    pub bins: Vec<f64>,
}

impl Default for Histogram {
    fn default() -> Self {
        Self {
            bins: vec![0.0; HIST_BINS],
        }
    }
}

impl Histogram {
    #[inline]
    fn bin_of(d: f32) -> usize {
        let t = (d - HIST_D_MIN) / (HIST_D_MAX - HIST_D_MIN) * HIST_BINS as f32;
        (t.max(0.0) as usize).min(HIST_BINS - 1)
    }

    fn bin_width() -> f32 {
        (HIST_D_MAX - HIST_D_MIN) / HIST_BINS as f32
    }

    pub fn total(&self) -> f64 {
        self.bins.iter().sum()
    }

    #[cfg(test)]
    pub(crate) fn of(densities: impl IntoIterator<Item = f32>) -> Self {
        let mut h = Self::default();
        for d in densities {
            h.bins[Self::bin_of(d)] += 1.0;
        }
        h
    }

    fn add_scaled(&mut self, other: &Histogram, scale: f64) {
        for (a, b) in self.bins.iter_mut().zip(&other.bins) {
            *a += b * scale;
        }
    }

    /// Interpolated inside the bin.
    pub fn quantile(&self, q: f64) -> Option<f32> {
        let total = self.total();
        if total <= 0.0 {
            return None;
        }
        let target = q.clamp(0.0, 1.0) * total;
        let mut acc = 0.0;
        for (i, &w) in self.bins.iter().enumerate() {
            if w > 0.0 && acc + w >= target {
                let frac = ((target - acc) / w).clamp(0.0, 1.0) as f32;
                return Some(HIST_D_MIN + (i as f32 + frac) * Self::bin_width());
            }
            acc += w;
        }
        Some(HIST_D_MAX)
    }
}

/// On the test rolls the neutral axis settles within 0.001 density from about 4000 a frame.
pub const PIXELS: usize = 4096;

/// One histogram per density channel, each of total weight 1.
#[derive(Clone, Debug, PartialEq)]
pub struct FrameStats {
    pub channels: Vec<Histogram>,
    pub samples: usize,
    /// For the neutral axis, on a lattice turns and flips keep; empty for B&W.
    pub pixels: Vec<[f32; 3]>,
}

/// Odd stride, offset `r` with `2r ≡ len − 1 (mod stride)`: turns and flips map it onto itself.
fn lattice(w: usize, h: usize, n: usize) -> impl Iterator<Item = (usize, usize)> {
    let stride = ((w * h) as f64 / n.max(1) as f64).sqrt().floor().max(1.0) as usize | 1;
    let start = move |len: usize| len.saturating_sub(1) * stride.div_ceil(2) % stride;
    (start(h)..h)
        .step_by(stride)
        .flat_map(move |y| (start(w)..w).step_by(stride).map(move |x| (x, y)))
}

impl FrameStats {
    /// `excluded`: clipped in the RAW, or outside the source after geometry.
    pub fn from_density(
        density: &DensityImage,
        excluded: &Mask,
        opts: &StatsOptions,
    ) -> FrameStats {
        let (w, h) = density.dims();
        assert_eq!((excluded.width, excluded.height), (w, h));
        let n_ch = density.channels();
        let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
        let kept = |x: usize, y: usize| -> Option<&[f32]> {
            let i = y * w + x;
            if excluded.data[i] {
                return None;
            }
            if let Some(r) = opts.falloff_radius {
                let dx = (x as f32 + 0.5 - cx) / cx;
                let dy = (y as f32 + 0.5 - cy) / cy;
                if dx * dx + dy * dy > r * r {
                    return None;
                }
            }
            let p = density.samples(i);
            p.iter().all(|v| v.is_finite()).then_some(p)
        };
        let grid = |n: usize| {
            let stride = ((w * h) as f64 / n.max(1) as f64).sqrt().floor().max(1.0) as usize;
            (stride / 2..h)
                .step_by(stride)
                .flat_map(move |y| (stride / 2..w).step_by(stride).map(move |x| (x, y)))
        };
        let mut channels = vec![Histogram::default(); n_ch];
        let mut samples = 0usize;
        for p in grid(opts.target_samples).filter_map(|(x, y)| kept(x, y)) {
            for (hist, &d) in channels.iter_mut().zip(p) {
                hist.bins[Histogram::bin_of(d)] += 1.0;
            }
            samples += 1;
        }
        if samples > 0 {
            let inv = 1.0 / samples as f64;
            for hist in &mut channels {
                hist.bins.iter_mut().for_each(|b| *b *= inv);
            }
        }
        let pixels = match density {
            DensityImage::Rgb(_) => {
                let mut pixels: Vec<[f32; 3]> = lattice(w, h, PIXELS)
                    .filter_map(|(x, y)| kept(x, y))
                    .map(|p| [p[0], p[1], p[2]])
                    .collect();
                // Sorted, so a turned or flipped frame sums them alike, to the last bit.
                pixels.sort_unstable_by_key(|p| p.map(f32::to_bits));
                pixels
            }
            DensityImage::Gray(_) => Vec::new(),
        };
        FrameStats {
            channels,
            samples,
            pixels,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.samples == 0
    }
}

/// Each frame weighs the same; `None` if there are none, or B&W and colour mix.
fn pool<'a>(frames: impl IntoIterator<Item = &'a FrameStats>) -> Option<Vec<Histogram>> {
    let mut pooled: Option<Vec<Histogram>> = None;
    for stats in frames.into_iter().filter(|s| !s.is_empty()) {
        let acc = pooled.get_or_insert_with(|| vec![Histogram::default(); stats.channels.len()]);
        if acc.len() != stats.channels.len() {
            return None;
        }
        for (a, h) in acc.iter_mut().zip(&stats.channels) {
            a.add_scaled(h, 1.0);
        }
    }
    pooled
}

/// The same pool twice unless outlier rejection split them.
fn levels_from_pools(low: &[Histogram], high: &[Histogram], clip: ClipFractions) -> Option<Levels> {
    let mut lo = [0.0f32; 3];
    let mut hi = [0.0f32; 3];
    for c in 0..3 {
        let l = low[c.min(low.len() - 1)].quantile(clip.clip_low as f64)?;
        let h = high[c.min(high.len() - 1)].quantile(1.0 - clip.clip_high as f64)?;
        lo[c] = l;
        hi[c] = h.max(l + MIN_LEVEL_RANGE);
    }
    Some(Levels { lo, hi })
}

/// Pooled percentiles (FR-LVL-01), red and blue on the frames' neutral axis (FR-LVL-07).
pub fn levels_from_stats<'a>(
    frames: impl IntoIterator<Item = &'a FrameStats>,
    clip: ClipFractions,
) -> Option<Levels> {
    let frames: Vec<&FrameStats> = frames.into_iter().collect();
    Some(on_neutral_axis(percentiles(frames.iter().copied(), clip)?, &frames, None).0)
}

/// A frame's own (FR-LVL-02): its axis found from `roll`'s when there is one.
pub fn frame_levels(
    stats: &FrameStats,
    clip: ClipFractions,
    roll: Option<&Levels>,
) -> Option<Levels> {
    Some(on_neutral_axis(percentiles([stats], clip)?, &[stats], roll).0)
}

fn percentiles<'a>(
    frames: impl IntoIterator<Item = &'a FrameStats>,
    clip: ClipFractions,
) -> Option<Levels> {
    let pooled = pool(frames)?;
    levels_from_pools(&pooled, &pooled, clip)
}

/// Red and blue on the axis when it's clear; and the fit, if there were pixels.
fn on_neutral_axis(
    levels: Levels,
    frames: &[&FrameStats],
    roll: Option<&Levels>,
) -> (Levels, Option<NeutralFit>) {
    let pixels: Vec<&[[f32; 3]]> = frames.iter().map(|f| f.pixels.as_slice()).collect();
    let fit = neutral::fit(&pixels, &levels, roll);
    (
        fit.filter(NeutralFit::is_clear)
            .map_or(levels, |f| f.axis.levels(&levels)),
        fit,
    )
}

/// Leaves outlier frames out of the roll's levels (FR-LVL-01, §14.1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OutlierRejection {
    pub k: f32,
    /// Density: one D step, below which pooled levels can't move a step anyway.
    pub min_gap: f32,
    /// Fewer usable frames pool plainly: a handful's median and MAD mean little.
    pub min_frames: usize,
}

impl Default for OutlierRejection {
    fn default() -> Self {
        Self {
            k: 3.0,
            min_gap: 0.05,
            min_frames: 5,
        }
    }
}

/// `excluded_*` index the frames passed to [`roll_levels_robust`].
#[derive(Clone, Debug, PartialEq)]
pub struct RollLevels {
    pub levels: Levels,
    /// Left out of the black-point (low-density) pool.
    pub excluded_low: Vec<usize>,
    /// Left out of the white-point (high-density) pool.
    pub excluded_high: Vec<usize>,
    /// Fitted to the frames left out of neither pool; `None` for B&W.
    pub neutral: Option<NeutralFit>,
}

impl RollLevels {
    /// FR-LVL-07: what its stock's other rolls learn from.
    pub fn own_axis(&self) -> Option<NeutralAxis> {
        self.neutral.filter(NeutralFit::is_clear).map(|f| f.axis)
    }

    /// FR-LVL-07: red's and blue's points onto `stock` when its own axis is unclear; whether they moved there.
    pub fn take_stock_axis(&mut self, stock: NeutralAxis) -> bool {
        // Unclear, the levels are each channel's percentiles: green's stay, as on its own axis.
        if self.neutral.is_none_or(|f| f.is_clear()) {
            return false;
        }
        self.levels = stock.levels(&self.levels);
        true
    }
}

fn median_mad(values: &mut [f32]) -> (f32, f32) {
    let med = crate::image::median_in_place(values).unwrap_or(0.0);
    let mut dev: Vec<f32> = values.iter().map(|v| (v - med).abs()).collect();
    let mad = crate::image::median_in_place(&mut dev).unwrap_or(0.0);
    (med, mad)
}

/// A tail of the roll's frames: their black points, or their white points.
#[derive(Clone, Copy)]
enum Tail {
    Low,
    High,
}

impl Tail {
    /// Negating is exact, so the low tail's median and MAD are the black points', negated.
    fn outward(self, l: &Levels, c: usize) -> f32 {
        match self {
            Tail::Low => -l.lo[c],
            Tail::High => l.hi[c],
        }
    }

    /// Frames outward on this tail, in any channel, by more than `rej` allows.
    fn outliers(self, own: &[Levels], rej: OutlierRejection) -> Vec<bool> {
        let mut outlier = vec![false; own.len()];
        for c in 0..3 {
            let (med, mad) =
                median_mad(&mut own.iter().map(|l| self.outward(l, c)).collect::<Vec<_>>());
            let limit = (rej.k * 1.4826 * mad).max(rej.min_gap);
            for (f, l) in own.iter().enumerate() {
                outlier[f] |= self.outward(l, c) - med > limit;
            }
        }
        outlier
    }
}

/// Frames not analysed or empty are ignored; with no `rejection`, [`levels_from_stats`].
pub fn roll_levels_robust(
    frames: &[Option<&FrameStats>],
    clip: ClipFractions,
    rejection: Option<OutlierRejection>,
) -> Option<RollLevels> {
    let usable: Vec<(usize, &FrameStats)> = frames
        .iter()
        .enumerate()
        .filter_map(|(i, s)| s.filter(|s| !s.is_empty()).map(|s| (i, s)))
        .collect();
    let stats: Vec<&FrameStats> = usable.iter().map(|(_, s)| *s).collect();
    let (points, excluded_low, excluded_high) =
        match rejection.filter(|r| usable.len() >= r.min_frames) {
            None => (
                percentiles(stats.iter().copied(), clip)?,
                Vec::new(),
                Vec::new(),
            ),
            Some(rej) => {
                // Told by each frame's own percentiles: outliers sit out on a tail.
                let own: Vec<Levels> = stats
                    .iter()
                    .map(|s| percentiles([*s], clip))
                    .collect::<Option<_>>()?;
                let [low, high] = [Tail::Low, Tail::High].map(|tail| tail.outliers(&own, rej));
                let kept = |outlier: &[bool]| {
                    pool(
                        stats
                            .iter()
                            .zip(outlier)
                            .filter(|(_, &o)| !o)
                            .map(|(s, _)| *s),
                    )
                };
                let left_out = |outlier: &[bool]| {
                    usable
                        .iter()
                        .zip(outlier)
                        .filter(|(_, &o)| o)
                        .map(|((i, _), _)| *i)
                        .collect()
                };
                (
                    levels_from_pools(&kept(&low)?, &kept(&high)?, clip)?,
                    left_out(&low),
                    left_out(&high),
                )
            }
        };
    // An outlier frame doesn't move the roll's colour either (FR-LVL-01).
    let typical: Vec<&FrameStats> = usable
        .iter()
        .filter(|(i, _)| !excluded_low.contains(i) && !excluded_high.contains(i))
        .map(|(_, s)| *s)
        .collect();
    let (levels, neutral) = on_neutral_axis(points, &typical, None);
    Some(RollLevels {
        levels,
        excluded_low,
        excluded_high,
        neutral,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image::{GrayImage, RgbImage};

    fn ramp_frame(w: usize, h: usize, lo: f32, hi: f32) -> DensityImage {
        let data = (0..w * h)
            .map(|i| {
                let t = i as f32 / (w * h - 1) as f32;
                let d = lo + t * (hi - lo);
                [d, d + 0.1, d + 0.2]
            })
            .collect();
        DensityImage::Rgb(RgbImage::from_vec(w, h, data))
    }

    #[test]
    fn percentiles_of_uniform_ramp() {
        let frame = ramp_frame(1000, 500, 0.2, 1.2);
        let stats =
            FrameStats::from_density(&frame, &Mask::none(1000, 500), &StatsOptions::new(true));
        let lv = levels_from_stats(
            [&stats],
            ClipFractions {
                clip_low: 0.01,
                clip_high: 0.05,
            },
        )
        .unwrap();
        // A uniform ramp over [0.2, 1.2]: the q-quantile is 0.2 + q.
        assert!((lv.lo[0] - 0.21).abs() < 0.003, "{:?}", lv);
        assert!((lv.hi[0] - 1.15).abs() < 0.003, "{:?}", lv);
        assert!((lv.lo[2] - 0.41).abs() < 0.003);
    }

    #[test]
    fn excluded_pixels_do_not_count() {
        let w = 400;
        let h = 400;
        let mut data = vec![[0.5f32; 3]; w * h];
        let mut mask = Mask::none(w, h);
        // 5% of pixels are extreme but excluded (clipped sprocket holes).
        for (d, m) in data.iter_mut().zip(mask.data.iter_mut()).take(w * h / 20) {
            *d = [-0.8; 3];
            *m = true;
        }
        let frame = DensityImage::Rgb(RgbImage::from_vec(w, h, data));
        let stats = FrameStats::from_density(&frame, &mask, &StatsOptions::new(true));
        let lv = levels_from_stats([&stats], ClipFractions::default()).unwrap();
        assert!((lv.lo[0] - 0.5).abs() < 0.001, "{lv:?}");
    }

    #[test]
    fn falloff_mask_ignores_corners_without_flat() {
        let (w, h) = (600, 400);
        let data = (0..w * h)
            .map(|i| {
                let (x, y) = ((i % w) as f32 + 0.5, (i / w) as f32 + 0.5);
                let dx = (x - 300.0) / 300.0;
                let dy = (y - 200.0) / 200.0;
                // Corners read as thin film (falloff) → very low density.
                if dx * dx + dy * dy > 1.0 {
                    0.0
                } else {
                    0.6
                }
            })
            .collect();
        let frame = DensityImage::Gray(GrayImage::from_vec(w, h, data));
        let with_mask =
            FrameStats::from_density(&frame, &Mask::none(w, h), &StatsOptions::new(false));
        let without = FrameStats::from_density(&frame, &Mask::none(w, h), &StatsOptions::new(true));
        let a = levels_from_stats([&with_mask], ClipFractions::default()).unwrap();
        let b = levels_from_stats([&without], ClipFractions::default()).unwrap();
        assert!((a.lo[0] - 0.6).abs() < 0.001, "masked: {a:?}");
        assert!(b.lo[0] < 0.01, "unmasked sees the corners: {b:?}");
        // B&W levels fill all three slots.
        assert_eq!(a.lo[0], a.lo[2]);
    }

    #[test]
    fn frames_are_weighted_equally_when_pooling() {
        let small = DensityImage::Gray(GrayImage::from_vec(100, 100, vec![0.2; 10_000]));
        let large = DensityImage::Gray(GrayImage::from_vec(1000, 1000, vec![1.0; 1_000_000]));
        let opts = StatsOptions::new(true);
        let a = FrameStats::from_density(&small, &Mask::none(100, 100), &opts);
        let b = FrameStats::from_density(&large, &Mask::none(1000, 1000), &opts);
        let lv = levels_from_stats(
            [&a, &b],
            ClipFractions {
                clip_low: 0.49,
                clip_high: 0.49,
            },
        )
        .unwrap();
        // With equal weights the 49% quantile is still inside the small frame.
        assert!((lv.lo[0] - 0.2).abs() < 0.01, "{lv:?}");
        assert!((lv.hi[0] - 1.0).abs() < 0.01, "{lv:?}");
    }

    #[test]
    fn degenerate_range_is_widened() {
        let flat = DensityImage::Gray(GrayImage::from_vec(50, 50, vec![0.7; 2500]));
        let s = FrameStats::from_density(&flat, &Mask::none(50, 50), &StatsOptions::new(true));
        let lv = levels_from_stats([&s], ClipFractions::default()).unwrap();
        assert!(lv.hi[0] - lv.lo[0] >= MIN_LEVEL_RANGE - 1e-6);
    }

    #[test]
    fn negative_densities_are_not_clipped() {
        // Normalised by a base 1.5 denser than the film's: every density shifted down.
        let frame = ramp_frame(1000, 500, -1.5 + 0.2, -1.5 + 1.2);
        let stats =
            FrameStats::from_density(&frame, &Mask::none(1000, 500), &StatsOptions::new(true));
        let lv = levels_from_stats(
            [&stats],
            ClipFractions {
                clip_low: 0.01,
                clip_high: 0.05,
            },
        )
        .unwrap();
        assert!((lv.lo[0] - (-1.5 + 0.21)).abs() < 0.003, "{lv:?}");
        assert!((lv.hi[0] - (-1.5 + 1.15)).abs() < 0.003, "{lv:?}");
    }

    /// A B&W frame whose densities span `[lo, hi]` uniformly.
    fn gray_ramp(lo: f32, hi: f32) -> FrameStats {
        let (w, h) = (400, 250);
        let data = (0..w * h)
            .map(|i| lo + (hi - lo) * i as f32 / (w * h - 1) as f32)
            .collect();
        FrameStats::from_density(
            &DensityImage::Gray(GrayImage::from_vec(w, h, data)),
            &Mask::none(w, h),
            &StatsOptions::new(true),
        )
    }

    fn robust(frames: &[FrameStats]) -> RollLevels {
        let refs: Vec<Option<&FrameStats>> = frames.iter().map(Some).collect();
        roll_levels_robust(
            &refs,
            ClipFractions::default(),
            Some(OutlierRejection::default()),
        )
        .unwrap()
    }

    /// Ten ordinary frames whose ranges vary a little.
    fn ordinary() -> Vec<FrameStats> {
        (0..10)
            .map(|i| gray_ramp(0.10 + 0.004 * i as f32, 1.20 + 0.006 * (i % 4) as f32))
            .collect()
    }

    #[test]
    fn rejection_leaves_an_ordinary_roll_alone() {
        let frames = ordinary();
        let r = robust(&frames);
        assert!(
            r.excluded_low.is_empty() && r.excluded_high.is_empty(),
            "{r:?}"
        );
        assert_eq!(
            r.levels,
            levels_from_stats(&frames, ClipFractions::default()).unwrap(),
            "bit-identical to plain pooling"
        );
    }

    #[test]
    fn rejection_drops_an_outward_outlier_from_that_tail_only() {
        let mut frames = ordinary();
        frames.push(gray_ramp(0.30, 1.60)); // denser highlights, but no deeper shadows
        let r = robust(&frames);
        assert_eq!(r.excluded_high, vec![10]);
        assert!(
            r.excluded_low.is_empty(),
            "shadows that stop short are not outward on the low tail"
        );
        let without = levels_from_stats(&frames[..10], ClipFractions::default()).unwrap();
        assert!(
            (r.levels.hi[0] - without.hi[0]).abs() < 0.002,
            "{:?} vs {:?}",
            r.levels,
            without
        );
        // Plain pooling is pulled towards the outlier.
        let plain = levels_from_stats(&frames, ClipFractions::default()).unwrap();
        assert!(plain.hi[0] - without.hi[0] > 0.02);
    }

    #[test]
    fn rejection_needs_enough_frames_and_a_real_gap() {
        // Four frames: plain pooling even with an outlier.
        let mut few: Vec<FrameStats> = ordinary().into_iter().take(3).collect();
        few.push(gray_ramp(0.10, 1.60));
        let r = robust(&few);
        assert!(r.excluded_high.is_empty());
        assert_eq!(
            r.levels,
            levels_from_stats(&few, ClipFractions::default()).unwrap()
        );
        // Under one D step out is kept, even when the others agree exactly (MAD = 0).
        let mut same: Vec<FrameStats> = (0..8).map(|_| gray_ramp(0.1, 1.2)).collect();
        same.push(gray_ramp(0.1, 1.24));
        assert!(robust(&same).excluded_high.is_empty());
        same.push(gray_ramp(0.1, 1.35));
        assert_eq!(robust(&same).excluded_high, vec![9]);
    }

    #[test]
    fn rejection_ignores_missing_and_empty_frames() {
        let frames = ordinary();
        let empty = FrameStats {
            channels: vec![Histogram::default()],
            samples: 0,
            pixels: Vec::new(),
        };
        let mut refs: Vec<Option<&FrameStats>> = frames.iter().map(Some).collect();
        refs.insert(3, None);
        refs.insert(5, Some(&empty));
        let r = roll_levels_robust(
            &refs,
            ClipFractions::default(),
            Some(OutlierRejection::default()),
        )
        .unwrap();
        assert_eq!(
            r.levels,
            levels_from_stats(&frames, ClipFractions::default()).unwrap()
        );
        assert!(roll_levels_robust(
            &[None, Some(&empty)],
            ClipFractions::default(),
            Some(OutlierRejection::default())
        )
        .is_none());
    }

    #[test]
    fn empty_input_gives_none() {
        assert!(levels_from_stats(std::iter::empty(), ClipFractions::default()).is_none());
    }

    #[test]
    fn the_lattice_maps_onto_itself_flipped_and_turned() {
        use std::collections::BTreeSet;
        for (w, h) in [(400, 266), (783, 522), (1024, 1024), (601, 400), (37, 91)] {
            let points: BTreeSet<(usize, usize)> = lattice(w, h, PIXELS).collect();
            assert!(
                points.len() >= PIXELS.min(w * h) / 2,
                "{w}×{h}: {}",
                points.len()
            );
            let flipped: BTreeSet<(usize, usize)> =
                points.iter().map(|&(x, y)| (w - 1 - x, y)).collect();
            assert_eq!(flipped, points, "{w}×{h} flipped");
            let upside_down: BTreeSet<(usize, usize)> =
                points.iter().map(|&(x, y)| (x, h - 1 - y)).collect();
            assert_eq!(upside_down, points, "{w}×{h} upside down");
            // Turned a quarter clockwise, (x, y) lands at (h − 1 − y, x) of an h × w frame.
            let turned: BTreeSet<(usize, usize)> =
                points.iter().map(|&(x, y)| (h - 1 - y, x)).collect();
            assert_eq!(turned, lattice(h, w, PIXELS).collect(), "{w}×{h} turned");
        }
    }

    /// In the same order too, so its levels don't move.
    #[test]
    fn a_frames_pixels_are_the_same_turned_or_flipped() {
        let (w, h) = (401, 266);
        let data: Vec<[f32; 3]> = (0..w * h)
            .map(|i| {
                [
                    (i % 977) as f32 * 1e-3,
                    (i % 613) as f32 * 1e-3,
                    (i % 331) as f32 * 1e-3,
                ]
            })
            .collect();
        let stats = |data: Vec<[f32; 3]>, w, h| {
            FrameStats::from_density(
                &DensityImage::Rgb(RgbImage::from_vec(w, h, data)),
                &Mask::none(w, h),
                &StatsOptions::new(false),
            )
        };
        let plain = stats(data.clone(), w, h);
        let flipped = stats(
            (0..w * h)
                .map(|i| data[(i / w) * w + w - 1 - i % w])
                .collect(),
            w,
            h,
        );
        let turned = stats(
            (0..w * h)
                .map(|i| data[(h - 1 - i % h) * w + i / h])
                .collect(),
            h,
            w,
        );
        assert!(plain.pixels.len() > PIXELS / 2);
        assert_eq!(flipped.pixels, plain.pixels);
        assert_eq!(turned.pixels, plain.pixels);
    }

    /// A roll's grey of green density `g`: red thinner than green, blue as green.
    fn grey(g: f32) -> [f32; 3] {
        [0.05 + 0.7 * g, g, -0.04 + g]
    }

    /// Greys 0–1 across, red `warm` denser; a quarter coloured: 2% `neon`, 2% a thin-blue shadow.
    fn neon_frame(seed: u64, warm: f32, neon: [f32; 3]) -> FrameStats {
        let mut rng = crate::synth::SplitMix64(seed);
        let (w, h) = (400, 300);
        let data = (0..w * h)
            .map(|i| {
                let (g, r) = ((i % w) as f32 / w as f32, rng.next_f32());
                let grain = 0.01 * (rng.next_f32() - 0.5);
                let p = grey(g);
                if r < 0.02 {
                    neon
                } else if r < 0.04 {
                    [0.0, 0.05, -0.25]
                } else if r < 0.25 {
                    [
                        p[0] + 0.3 * (rng.next_f32() - 0.5),
                        g,
                        p[2] - 0.2 - 0.2 * rng.next_f32(),
                    ]
                } else {
                    [p[0] + warm + grain, g - grain, p[2] + grain]
                }
            })
            .collect();
        FrameStats::from_density(
            &DensityImage::Rgb(RgbImage::from_vec(w, h, data)),
            &Mask::none(w, h),
            &StatsOptions::new(true),
        )
    }

    /// A roll of six such frames, its neon denser in red than any grey.
    fn neon_frames() -> Vec<FrameStats> {
        (0..6)
            .map(|seed| neon_frame(seed, 0.0, [1.1, 0.7, 0.6]))
            .collect()
    }

    /// Red's and blue's `N` less green's, for the roll's grey at green density `g`.
    fn off_neutral(levels: &Levels, g: f32) -> [f32; 2] {
        let n = |c: usize| (grey(g)[c] - levels.lo[c]) / (levels.hi[c] - levels.lo[c]);
        [n(0) - n(1), n(2) - n(1)]
    }

    /// #283: coloured extremes put the percentiles' greys off neutral; the axis puts them back.
    #[test]
    fn greys_come_out_grey_when_a_rolls_extremes_are_coloured() {
        let frames = neon_frames();
        assert!(
            frames
                .iter()
                .all(|f| (PIXELS..PIXELS * 5 / 4).contains(&f.pixels.len())),
            "{}",
            frames[0].pixels.len()
        );
        let r = robust(&frames);
        let fit = r.neutral.unwrap();
        assert!(fit.is_clear(), "{fit:?}");
        let points = percentiles(&frames, ClipFractions::default()).unwrap();
        assert_eq!(
            (r.levels.lo[1], r.levels.hi[1]),
            (points.lo[1], points.hi[1]),
            "green's points are the percentiles'"
        );
        for g in [0.1, 0.3, 0.5, 0.7, 0.9] {
            let [red, blue] = off_neutral(&r.levels, g);
            assert!(
                red.abs() < 0.004 && blue.abs() < 0.004,
                "at {g}: {red} {blue}"
            );
        }
        let [red, blue] = off_neutral(&points, 0.5);
        assert!(
            red < -0.1 && blue > 0.03,
            "the percentiles' grey is cyan: {red} {blue}"
        );
        // A frame alone (FR-LVL-02), with the roll's levels and before there are any.
        for roll in [Some(&r.levels), None] {
            let own = frame_levels(&frames[0], ClipFractions::default(), roll).unwrap();
            assert!(
                off_neutral(&own, 0.5).iter().all(|v| v.abs() < 0.004),
                "{own:?}"
            );
        }
    }

    /// Greys in its shadows only; its densest pixels warm lamps, thin in blue.
    fn night_frame(seed: u64) -> FrameStats {
        let mut rng = crate::synth::SplitMix64(seed);
        let (w, h) = (400, 300);
        let data = (0..w * h)
            .map(|_| {
                let grain = 0.01 * (rng.next_f32() - 0.5);
                if rng.next_f32() < 0.8 {
                    let p = grey(0.3 * rng.next_f32());
                    [p[0] + grain, p[1] - grain, p[2] + grain]
                } else {
                    let p = grey(0.3 + 0.7 * rng.next_f32());
                    [p[0] + 0.1, p[1], p[2] - 0.45 + grain]
                }
            })
            .collect();
        FrameStats::from_density(
            &DensityImage::Rgb(RgbImage::from_vec(w, h, data)),
            &Mask::none(w, h),
            &StatsOptions::new(true),
        )
    }

    /// The axis [`grey`] lies on.
    const GREY_AXIS: NeutralAxis = NeutralAxis {
        offset: [0.05, 0.0, -0.04],
        slope: [0.7, 1.0, 1.0],
    };

    /// #775: lamps set blue's percentile, so the roll prints blue; its stock's axis puts it back.
    #[test]
    fn a_night_roll_takes_its_stocks_axis() {
        let frames: Vec<FrameStats> = (0..6).map(night_frame).collect();
        let mut r = robust(&frames);
        assert!(r.neutral.is_some_and(|f| !f.is_clear()), "{:?}", r.neutral);
        assert_eq!(r.own_axis(), None);
        let [_, blue] = off_neutral(&r.levels, 0.5);
        assert!(blue > 0.1, "the percentiles' grey is blue: {blue}");
        let green = (r.levels.lo[1], r.levels.hi[1]);
        assert!(r.take_stock_axis(GREY_AXIS));
        assert_eq!((r.levels.lo[1], r.levels.hi[1]), green, "green's stay");
        for g in [0.1, 0.3, 0.5, 0.7, 0.9] {
            let [red, blue] = off_neutral(&r.levels, g);
            assert!(
                red.abs() < 1e-4 && blue.abs() < 1e-4,
                "at {g}: {red} {blue}"
            );
        }
    }

    #[test]
    fn a_roll_with_its_own_axis_keeps_it() {
        let mut r = robust(&neon_frames());
        let (own, levels) = (r.own_axis(), r.levels);
        assert!(own.is_some());
        assert!(!r.take_stock_axis(NeutralAxis {
            offset: [0.0; 3],
            slope: [1.0; 3],
        }));
        assert_eq!(r.levels, levels);
        // B&W has no fit to be unclear.
        r.neutral = None;
        assert!(!r.take_stock_axis(GREY_AXIS));
    }

    /// Alone it takes the sky for grey; starting from the roll's axis keeps the sky out of reach.
    #[test]
    fn a_frame_mostly_sky_keeps_to_the_rolls_greys() {
        let roll = robust(&neon_frames()).levels;
        let (w, h) = (400, 300);
        let mut rng = crate::synth::SplitMix64(41);
        let data = (0..w * h)
            .map(|i| {
                let (g, p) = ((i % w) as f32 / w as f32, grey((i % w) as f32 / w as f32));
                let grain = 0.01 * (rng.next_f32() - 0.5);
                // Blue sky: close enough to grey to pull a fit that starts near it.
                if rng.next_f32() < 0.7 {
                    [p[0] - 0.09 + grain, g, p[2] + 0.07 - grain]
                } else {
                    [p[0] + grain, g - grain, p[2] + grain]
                }
            })
            .collect();
        let sky = FrameStats::from_density(
            &DensityImage::Rgb(RgbImage::from_vec(w, h, data)),
            &Mask::none(w, h),
            &StatsOptions::new(true),
        );
        let alone = frame_levels(&sky, ClipFractions::default(), None).unwrap();
        assert!(
            off_neutral(&alone, 0.5)[0] > 0.05,
            "alone, the sky is its grey: {alone:?}"
        );
        let with_roll = frame_levels(&sky, ClipFractions::default(), Some(&roll)).unwrap();
        assert!(
            off_neutral(&with_roll, 0.5).iter().all(|v| v.abs() < 0.004),
            "{with_roll:?}"
        );
    }

    #[test]
    fn bw_levels_are_the_percentiles() {
        let frames = ordinary();
        assert!(frames.iter().all(|f| f.pixels.is_empty()));
        let r = robust(&frames);
        assert_eq!(r.neutral, None);
        assert_eq!(
            r.levels,
            percentiles(&frames, ClipFractions::default()).unwrap()
        );
    }

    /// A night shot under warmer light, told by its own percentiles (FR-LVL-01).
    #[test]
    fn an_outlier_frame_moves_neither_the_rolls_points_nor_its_axis() {
        let mut frames = neon_frames();
        let without = robust(&frames);
        frames.push(neon_frame(9, 0.06, [1.8, 1.4, 1.3]));
        let r = robust(&frames);
        assert_eq!(r.excluded_high, vec![6]);
        assert_eq!(
            r.neutral.map(|f| f.axis),
            without.neutral.map(|f| f.axis),
            "the same frames' pixels, the same axis"
        );
        // It is still in the black points' pool, which it barely moves.
        for c in 0..3 {
            assert!(
                (r.levels.lo[c] - without.levels.lo[c]).abs() < 0.001
                    && (r.levels.hi[c] - without.levels.hi[c]).abs() < 0.001,
                "{:?} vs {:?}",
                r.levels,
                without.levels
            );
        }
        // Its warmer greys would have moved the axis.
        let pixels: Vec<&[[f32; 3]]> = frames.iter().map(|f| f.pixels.as_slice()).collect();
        let with = neutral::fit(&pixels, &without.levels, None).unwrap().axis;
        assert!(
            with.offset[0] - without.neutral.unwrap().axis.offset[0] > 0.001,
            "{with:?}"
        );
    }
}
