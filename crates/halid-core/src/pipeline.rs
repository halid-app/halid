//! Orchestration of the pipeline stages for one frame.
//!
//! Stages 1–5 depend only on the source, the flat, the geometry and the base,
//! and are cached by callers ([`PreparedFrame`]). Stages 6–10 run on every
//! change ([`crate::model::ConversionSettings::lut`] and
//! [`crate::render`]).
//!
//! ```text
//! LinearFrame (stage 1, from halid-raw)
//!   └─ apply_flat            stage 2
//!   └─ detect::detect        the frame's corners and film base (uncropped)
//!   └─ prepare               stages 3–5 → PreparedFrame (cached density)
//!        └─ stats            FrameStats for auto levels (uncorrected D)
//!        └─ render_*         stages 6–10
//! ```

use crate::density::{self, BwSource, DensityImage};
use crate::flatfield::FlatField;
use crate::geometry::{self, Stage3};
use crate::image::{Mask, RgbImage};
use crate::levels::{
    roll_levels_robust, ClipFractions, FrameStats, Levels, OutlierRejection, RollLevels,
    StatsOptions,
};
use crate::model::FilmType;

/// Bumped when the same settings render differently, so renders cached by
/// their look's digest are made again (§9.4).
pub const VERSION: u32 = 2;

/// Stage-1 output: linear camera-native RGB with unity white balance, plus
/// the mask of pixels clipped in the RAW.
#[derive(Clone, Debug, PartialEq)]
pub struct LinearFrame {
    pub image: RgbImage,
    pub clipped: Mask,
    /// Working pixels per full-resolution pixel (1 for full resolution,
    /// 1/2 for a Bayer superpixel proxy, 1/3 for X-Trans).
    pub scale: f32,
}

/// Stage-5 output, cached per frame.
#[derive(Clone, Debug, PartialEq)]
pub struct PreparedFrame {
    pub density: DensityImage,
    /// Pixels excluded from statistics (clipped in the RAW or outside the
    /// source after geometry).
    pub excluded: Mask,
}

/// Parameters of stages 3–5.
#[derive(Clone, Copy, Debug)]
pub struct PrepareParams<'a> {
    pub stage3: Stage3<'a>,
    pub base: [f32; 3],
    pub film: FilmType,
    pub bw_source: BwSource,
    /// Camera-RGB luminance weights for the B&W collapse.
    pub luma: [f32; 3],
}

impl LinearFrame {
    pub fn new(image: RgbImage, clipped: Option<Mask>, scale: f32) -> Self {
        let clipped = clipped.unwrap_or_else(|| Mask::none(image.width, image.height));
        Self {
            image,
            clipped,
            scale,
        }
    }

    /// Box-downsample by the smallest integer factor that brings the long
    /// edge to at most `max_long_edge` (e.g. the ~1024 px tile proxy, §9.4,
    /// used for roll statistics). A reduced pixel is excluded if any of its
    /// source pixels is.
    pub fn downsample(&self, max_long_edge: usize) -> LinearFrame {
        let (w, h) = (self.image.width, self.image.height);
        let k = w.max(h).div_ceil(max_long_edge.max(1)).max(1);
        if k == 1 {
            return self.clone();
        }
        let (ow, oh) = (w / k, h / k);
        let mut data = Vec::with_capacity(ow * oh);
        let mut mask = Vec::with_capacity(ow * oh);
        let inv = 1.0 / (k * k) as f32;
        for by in 0..oh {
            for bx in 0..ow {
                let mut acc = [0f32; 3];
                let mut m = false;
                for y in by * k..(by + 1) * k {
                    for x in bx * k..(bx + 1) * k {
                        let i = y * w + x;
                        let p = self.image.data[i];
                        acc[0] += p[0];
                        acc[1] += p[1];
                        acc[2] += p[2];
                        m |= self.clipped.data[i];
                    }
                }
                data.push(acc.map(|v| v * inv));
                mask.push(m);
            }
        }
        LinearFrame {
            image: RgbImage::from_vec(ow, oh, data),
            clipped: Mask::from_vec(ow, oh, mask),
            scale: self.scale / k as f32,
        }
    }

    /// Stage 2.
    pub fn apply_flat(&mut self, flat: &FlatField) {
        flat.apply(&mut self.image);
    }

    /// Stages 3–5.
    pub fn prepare(&self, p: &PrepareParams) -> PreparedFrame {
        let (img, excluded) = geometry::apply(&p.stage3, &self.image, &self.clipped, self.scale);
        Self::to_density(img, excluded, p)
    }

    /// Stages 3–5 with the output at `scale` output pixels per
    /// full-resolution pixel, whatever this frame's own scale: a zoomed
    /// view's region from a full-resolution frame.
    pub fn prepare_at(&self, p: &PrepareParams, scale: f32) -> PreparedFrame {
        let (img, excluded) =
            geometry::apply_at(&p.stage3, &self.image, &self.clipped, self.scale, scale);
        Self::to_density(img, excluded, p)
    }

    /// Stages 3–5 for a view (§9.4): the output at exactly `size` pixels as
    /// shown, from as many of this frame's pixels as it needs
    /// ([`geometry::apply_sized`]).
    pub fn prepare_sized(&self, p: &PrepareParams, size: [usize; 2]) -> PreparedFrame {
        let (img, excluded) =
            geometry::apply_sized(&p.stage3, &self.image, &self.clipped, self.scale, size);
        Self::to_density(img, excluded, p)
    }

    /// Stages 3–5, consuming the frame: with identity geometry the linear
    /// buffer becomes the density buffer in place (full-resolution exports).
    pub fn into_prepared(self, p: &PrepareParams) -> PreparedFrame {
        let (img, excluded) =
            geometry::apply_owned(&p.stage3, self.image, self.clipped, self.scale);
        Self::to_density(img, excluded, p)
    }

    fn to_density(img: RgbImage, excluded: Mask, p: &PrepareParams) -> PreparedFrame {
        let density = match p.film {
            FilmType::C41 => DensityImage::Rgb(density::rgb_to_density(img, p.base)),
            FilmType::Bw => DensityImage::Gray(density::rgb_to_density_bw(
                &img,
                p.base,
                p.bw_source,
                p.luma,
            )),
        };
        PreparedFrame { density, excluded }
    }
}

impl PreparedFrame {
    /// Statistics for auto levels, from the **uncorrected** density.
    pub fn stats(&self, has_flat: bool) -> FrameStats {
        FrameStats::from_density(&self.density, &self.excluded, &StatsOptions::new(has_flat))
    }
}

/// Roll-wide levels (FR-LVL-01) from cached per-frame statistics, one entry
/// per frame in scan order (None = not analysed), with the default
/// outlier-frame rejection. See [`roll_levels_detailed`].
pub fn roll_levels(
    stats: &[Option<FrameStats>],
    skipped: &[bool],
    clip: ClipFractions,
) -> Option<Levels> {
    roll_levels_detailed(stats, skipped, clip, Some(OutlierRejection::default())).map(|r| r.levels)
}

/// Roll-wide levels and the frames left out of each tail, as indices into
/// the frames. Frames flagged in `skipped` are left out entirely
/// (FR-LAB-08, [`crate::model::Variant::skipped`]). The Lab steps are
/// deliberately not an input (FR-LVL-06). `rejection: None` gives plain
/// FR-LVL-01 pooling.
pub fn roll_levels_detailed(
    stats: &[Option<FrameStats>],
    skipped: &[bool],
    clip: ClipFractions,
    rejection: Option<OutlierRejection>,
) -> Option<RollLevels> {
    assert_eq!(skipped.len(), stats.len());
    let used: Vec<Option<&FrameStats>> = stats
        .iter()
        .zip(skipped)
        .map(|(s, &skip)| if skip { None } else { s.as_ref() })
        .collect();
    roll_levels_robust(&used, clip, rejection)
}

/// Per-frame auto levels (FR-LVL-02), their neutral axis found from the
/// roll's (`roll`, the roll's levels) when there are any.
pub fn frame_levels(
    stats: &FrameStats,
    clip: ClipFractions,
    roll: Option<&Levels>,
) -> Option<Levels> {
    crate::levels::frame_levels(stats, clip, roll)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::{self, OutputSpace};
    use crate::geometry::Geometry;
    use crate::lab::{LabConfig, LabControl, LabCorrection};
    use crate::lut::{self, LutParams};
    use crate::print::PrintCurve;
    use crate::render::{self, OutputTransform};
    use crate::synth::{textured_scene, SyntheticFilm};

    const W: usize = 320;
    const H: usize = 214;

    /// A Nikon-like camera matrix, so colour tests are not trivially
    /// diagonal.
    fn cam_matrix() -> color::Mat3 {
        let cm = [
            [0.9376, -0.3276, -0.0386],
            [-0.4407, 1.2227, 0.2455],
            [-0.0654, 0.1343, 0.6548],
        ];
        color::camera_to_rec2020(&cm).unwrap()
    }

    fn prepared(film: FilmType, seed: u64) -> (PreparedFrame, Levels) {
        let f = SyntheticFilm::c41();
        let scene = textured_scene(W, H, seed, 0.5, 0.5);
        let lin = LinearFrame::new(f.expose(&scene, W, H, 0.9, 0.0), None, 1.0);
        let p = lin.prepare(&PrepareParams {
            stage3: Stage3::cropped(&Geometry::default(), Default::default()),
            base: f.base,
            film,
            bw_source: BwSource::Luminance,
            luma: color::camera_luma_weights(&cam_matrix()),
        });
        let lv = frame_levels(&p.stats(true), ClipFractions::default(), None).unwrap();
        (p, lv)
    }

    fn render_u16(
        p: &PreparedFrame,
        lv: &Levels,
        lab: LabCorrection,
        cfg: LabConfig,
        film: FilmType,
    ) -> Vec<u16> {
        let lut = lut::bake(&LutParams {
            levels: lv,
            lab: &lab,
            lab_config: &cfg,
            print: &PrintCurve::default(),
            film,
        });
        let xf = OutputTransform::for_film(
            film,
            &cam_matrix(),
            lab.saturation_factor(&cfg),
            OutputSpace::Srgb,
        );
        render::render_u16(&p.density, &lut, &xf)
    }

    /// Mean linear value per channel of a 16-bit sRGB render.
    fn mean_linear(out: &[u16]) -> [f64; 3] {
        let mut acc = [0f64; 3];
        for px in out.as_chunks::<3>().0 {
            for c in 0..3 {
                acc[c] += OutputSpace::Srgb.decode(px[c] as f32 / 65535.0) as f64;
            }
        }
        let n = (out.len() / 3) as f64;
        acc.map(|v| v / n)
    }

    fn luminance(m: [f64; 3]) -> f64 {
        0.2126 * m[0] + 0.7152 * m[1] + 0.0722 * m[2]
    }

    fn with(control: LabControl, n: i32) -> LabCorrection {
        let mut lab = LabCorrection::default();
        lab.set(control, n);
        lab
    }

    #[test]
    fn plus_d_lowers_mean_luminance() {
        let (p, lv) = prepared(FilmType::C41, 1);
        let cfg = LabConfig::default();
        let y0 = luminance(mean_linear(&render_u16(
            &p,
            &lv,
            LabCorrection::default(),
            cfg,
            FilmType::C41,
        )));
        let y1 = luminance(mean_linear(&render_u16(
            &p,
            &lv,
            with(LabControl::D, 1),
            cfg,
            FilmType::C41,
        )));
        let ym = luminance(mean_linear(&render_u16(
            &p,
            &lv,
            with(LabControl::D, -1),
            cfg,
            FilmType::C41,
        )));
        assert!(
            y1 < y0 && ym > y0,
            "+D darkens, −D lightens: {ym} {y0} {y1}"
        );
    }

    /// §5.2: a step moves mid-grey on the print by its size, in print
    /// density, in every channel and whatever the levels: here three
    /// channels with different density ranges, as a real roll has. Measured
    /// from −1 to +1 step: the curve's bend makes one side a little more
    /// than the other (±2.4% for a D step).
    #[test]
    fn a_step_moves_mid_grey_on_the_print_by_its_size_in_every_channel() {
        let lv = Levels {
            lo: [0.1, 0.3, 0.5],
            hi: [0.8, 1.14, 1.5],
        };
        let cfg = LabConfig::default();
        let print = PrintCurve::default();
        let curve = print.eval_prepared(1.0);
        // Each channel's negative density that prints as mid-grey.
        let (mut a, mut b) = (-1.0, 2.0);
        for _ in 0..100 {
            let n = 0.5 * (a + b);
            if curve.positive(n) < crate::print::MID_GREY {
                a = n
            } else {
                b = n
            }
        }
        let mid = |c: usize| lv.lo[c] + (0.5 * (a + b)) as f32 * (lv.hi[c] - lv.lo[c]);
        // Print density added in each channel by `lab`, against none.
        let added = |lab: LabCorrection| -> [f64; 3] {
            let at = |lab: &LabCorrection| {
                lut::bake(&LutParams {
                    levels: &lv,
                    lab,
                    lab_config: &cfg,
                    print: &print,
                    film: FilmType::C41,
                })
            };
            let (zero, with) = (at(&LabCorrection::default()), at(&lab));
            std::array::from_fn(|c| {
                (zero.channels[c].eval(mid(c)) as f64 / with.channels[c].eval(mid(c)) as f64)
                    .log10()
            })
        };
        let step = |control, size: f32, expected: [f32; 3]| {
            let (up, down) = (added(with(control, 1)), added(with(control, -1)));
            for c in 0..3 {
                let measured = (up[c] - down[c]) / 2.0;
                let want = (size * expected[c]) as f64;
                assert!(
                    (measured - want).abs() < 0.005 * size as f64,
                    "{control:?}, channel {c}: {measured} vs {want}"
                );
            }
        };
        // D moves every channel alike: no colour shift, whatever their ranges.
        step(LabControl::D, cfg.step_density, [1.0; 3]);
        // C, M and Y move their own channel only.
        step(LabControl::C, cfg.step_color, [1.0, 0.0, 0.0]);
        step(LabControl::M, cfg.step_color, [0.0, 1.0, 0.0]);
        step(LabControl::Y, cfg.step_color, [0.0, 0.0, 1.0]);
    }

    #[test]
    fn color_steps_move_the_complementary_channel() {
        let (p, lv) = prepared(FilmType::C41, 2);
        let cfg = LabConfig::default();
        let base = mean_linear(&render_u16(
            &p,
            &lv,
            LabCorrection::default(),
            cfg,
            FilmType::C41,
        ));
        for (control, ch) in [(LabControl::C, 0), (LabControl::M, 1), (LabControl::Y, 2)] {
            let m = mean_linear(&render_u16(&p, &lv, with(control, 1), cfg, FilmType::C41));
            let others: Vec<usize> = (0..3).filter(|&c| c != ch).collect();
            for &o in &others {
                let before = base[ch] / base[o];
                let after = m[ch] / m[o];
                assert!(
                    after < before,
                    "+{control:?} lowers channel {ch} relative to {o}: {before} → {after}"
                );
            }
            // And the opposite step does the opposite.
            let m = mean_linear(&render_u16(&p, &lv, with(control, -1), cfg, FilmType::C41));
            for &o in &others {
                assert!(m[ch] / m[o] > base[ch] / base[o]);
            }
        }
    }

    /// §12: "+S raises chroma at mid-grey, and S at −40 gives greyscale".
    #[test]
    fn saturation_steps_raise_chroma_and_minus_40_is_grey() {
        let (p, lv) = prepared(FilmType::C41, 4);
        let cfg = LabConfig::default();
        // Mean distance of each pixel from its own grey, in linear light.
        let chroma = |out: &[u16]| {
            let px = out.as_chunks::<3>().0;
            px.iter()
                .map(|q| {
                    let v = q.map(|c| OutputSpace::Srgb.decode(c as f32 / 65535.0) as f64);
                    let y = luminance(v);
                    v.iter().map(|c| (c - y).abs()).sum::<f64>()
                })
                .sum::<f64>()
                / px.len() as f64
        };
        let c0 = chroma(&render_u16(
            &p,
            &lv,
            LabCorrection::default(),
            cfg,
            FilmType::C41,
        ));
        let up = chroma(&render_u16(
            &p,
            &lv,
            with(LabControl::S, 4),
            cfg,
            FilmType::C41,
        ));
        let down = chroma(&render_u16(
            &p,
            &lv,
            with(LabControl::S, -4),
            cfg,
            FilmType::C41,
        ));
        assert!(
            up > c0 && down < c0,
            "+S more saturated, −S less: {down} {c0} {up}"
        );
        let grey = render_u16(&p, &lv, with(LabControl::S, -40), cfg, FilmType::C41);
        for px in grey.as_chunks::<3>().0 {
            assert!(
                px[0].abs_diff(px[1]) <= 2 && px[1].abs_diff(px[2]) <= 2,
                "{px:?}"
            );
        }
        // Luminance stays put: saturation pivots on each pixel's own grey.
        let (y0, y1) = (
            luminance(mean_linear(&render_u16(
                &p,
                &lv,
                LabCorrection::default(),
                cfg,
                FilmType::C41,
            ))),
            luminance(mean_linear(&grey)),
        );
        assert!((y1 / y0 - 1.0).abs() < 0.02, "{y0} {y1}");
    }

    #[test]
    fn plus_n_then_minus_n_is_bit_identical() {
        let (p, lv) = prepared(FilmType::C41, 3);
        let cfg = LabConfig::default();
        let reference = render_u16(&p, &lv, LabCorrection::default(), cfg, FilmType::C41);
        let mut lab = LabCorrection::default();
        let seq = [
            (LabControl::D, 3),
            (LabControl::C, -2),
            (LabControl::K, 4),
            (LabControl::Y, 7),
            (LabControl::M, -40),
            (LabControl::S, 9),
        ];
        for &(c, n) in &seq {
            lab.step(c, n, FilmType::C41);
        }
        assert_ne!(render_u16(&p, &lv, lab, cfg, FilmType::C41), reference);
        for &(c, n) in seq.iter().rev() {
            lab.step(c, -n, FilmType::C41);
        }
        assert_eq!(render_u16(&p, &lv, lab, cfg, FilmType::C41), reference);
        // Steps add up: +2 then +3 equals +5.
        let mut a = LabCorrection::default();
        a.step(LabControl::D, 2, FilmType::C41);
        a.step(LabControl::D, 3, FilmType::C41);
        assert_eq!(
            render_u16(&p, &lv, a, cfg, FilmType::C41),
            render_u16(&p, &lv, with(LabControl::D, 5), cfg, FilmType::C41)
        );
    }

    #[test]
    fn auto_levels_are_unchanged_by_steps() {
        use crate::model::{FrameId, FrameState, Scan, Variant, VariantId, VariantMeta};
        let files: Vec<String> = (1..=5).map(|i| format!("{i}.dng")).collect();
        let scan = Scan::new("s-1".into(), &files);
        let mut variant = Variant::new(
            VariantMeta {
                id: VariantId::first(),
                name: "default".into(),
                film_type: FilmType::C41,
                bw_source: Default::default(),
            },
            &scan,
        );
        let clip = variant.levels.clip();
        let stats: Vec<Option<FrameStats>> = (0..5)
            .map(|i| Some(prepared(FilmType::C41, 10 + i).0.stats(true)))
            .collect();
        let before = roll_levels(&stats, &variant.skipped(&scan), clip).unwrap();
        let per_frame_before: Vec<_> = stats
            .iter()
            .map(|s| frame_levels(s.as_ref().unwrap(), clip, None))
            .collect();
        for (i, f) in variant.frames.values_mut().enumerate() {
            let i = i as i32;
            f.set_lab(LabCorrection {
                d: 7 * i - 11,
                c: 40 - i,
                m: -3 * i,
                y: i,
                k: 10 - 4 * i,
                s: 13 - 9 * i,
            });
        }
        assert_eq!(
            roll_levels(&stats, &variant.skipped(&scan), clip).unwrap(),
            before
        );
        let per_frame_after: Vec<_> = stats
            .iter()
            .map(|s| frame_levels(s.as_ref().unwrap(), clip, None))
            .collect();
        assert_eq!(per_frame_after, per_frame_before);
        // Skipping a frame, by contrast, is a legitimate input.
        variant.frame_mut(&FrameId::for_index(1)).unwrap().state = FrameState::Skipped;
        assert_ne!(
            roll_levels(&stats, &variant.skipped(&scan), clip).unwrap(),
            before
        );
    }

    #[test]
    fn bw_ignores_cmy_and_s_and_honours_d_and_k() {
        let (p, lv) = prepared(FilmType::Bw, 5);
        assert!(matches!(p.density, DensityImage::Gray(_)));
        let cfg = LabConfig::default();
        let reference = render_u16(&p, &lv, LabCorrection::default(), cfg, FilmType::Bw);
        let cmy = LabCorrection {
            c: 9,
            m: -13,
            y: 40,
            s: 25,
            ..Default::default()
        };
        assert_eq!(render_u16(&p, &lv, cmy, cfg, FilmType::Bw), reference);
        assert_ne!(
            render_u16(&p, &lv, with(LabControl::D, 1), cfg, FilmType::Bw),
            reference
        );
        assert_ne!(
            render_u16(&p, &lv, with(LabControl::K, 1), cfg, FilmType::Bw),
            reference
        );
        // Grey out: one sample per pixel (FR-EXP-01).
        let (w, h) = p.density.dims();
        assert_eq!(reference.len(), w * h);
        // B&W skips stage 9: the camera matrix doesn't apply.
        let settings = crate::model::ConversionSettings {
            film: FilmType::Bw,
            base: [1.0; 3],
            levels: lv,
            lab: LabCorrection::default(),
            lab_config: cfg,
            print: PrintCurve::default(),
            geometry: Geometry::default(),
            optics: Default::default(),
            bw_source: BwSource::Luminance,
        };
        assert_eq!(
            settings.output_transform(&cam_matrix(), OutputSpace::Srgb),
            settings.output_transform(&color::IDENTITY, OutputSpace::Srgb)
        );
    }

    #[test]
    fn levels_absorb_base_error() {
        let f = SyntheticFilm::c41();
        let scene = textured_scene(W, H, 6, 0.5, 0.5);
        let lin = LinearFrame::new(f.expose(&scene, W, H, 0.9, 0.0), None, 1.0);
        let run = |base: [f32; 3]| {
            let p = lin.prepare(&PrepareParams {
                stage3: Stage3::cropped(&Geometry::default(), Default::default()),
                base,
                film: FilmType::C41,
                bw_source: BwSource::Luminance,
                luma: [0.3, 0.6, 0.1],
            });
            let lv = frame_levels(&p.stats(true), ClipFractions::default(), None).unwrap();
            render_u16(
                &p,
                &lv,
                LabCorrection::default(),
                LabConfig::default(),
                FilmType::C41,
            )
        };
        let good = run(f.base);
        let off = run([f.base[0] * 1.3, f.base[1] * 0.8, f.base[2] * 1.1]);
        // Mathematically identical; numerically the percentiles differ by up
        // to one histogram bin (0.0006 density), far below one Lab step.
        let lab = |px: &[u16]| {
            color::encoded_to_lab(OutputSpace::Srgb, [0, 1, 2].map(|c| px[c] as f32 / 65535.0))
        };
        let max_de = good
            .as_chunks::<3>()
            .0
            .iter()
            .zip(off.as_chunks::<3>().0)
            .map(|(a, b)| color::delta_e_2000(lab(a), lab(b)))
            .fold(0.0, f64::max);
        assert!(max_de < 0.25, "max ΔE2000 {max_de}");
    }

    /// Statistics of twelve ordinary frames of varying content. Their deepest
    /// shadows reach base + fog and their highlights the top of the range,
    /// like real photographs with a shadow and a specular.
    fn ordinary_roll_stats() -> Vec<Option<FrameStats>> {
        (0..12)
            .map(|i| {
                Some(
                    prep_synthetic(textured_scene(
                        300,
                        200,
                        100 + i,
                        0.5 + 0.03 * (i as f32 - 6.0) / 6.0,
                        0.48,
                    ))
                    .stats(true),
                )
            })
            .collect()
    }

    fn prep_synthetic(scene: Vec<[f32; 3]>) -> PreparedFrame {
        let film = SyntheticFilm::c41();
        LinearFrame::new(film.expose(&scene, 300, 200, 0.9, 0.0), None, 1.0).prepare(
            &PrepareParams {
                stage3: Stage3::cropped(&Geometry::default(), Default::default()),
                base: film.base,
                film: FilmType::C41,
                bw_source: BwSource::Luminance,
                luma: [0.3, 0.6, 0.1],
            },
        )
    }

    struct OutlierCase {
        /// Roll levels of the twelve ordinary frames alone.
        without: Levels,
        /// With the outlier added: plain pooling (FR-LVL-01 as written).
        plain: Levels,
        /// With the outlier added: outlier-frame rejection.
        robust: RollLevels,
        /// The outlier's own per-frame levels.
        own: Levels,
    }

    fn outlier_case(outlier: impl Fn(&mut crate::synth::SplitMix64) -> [f32; 3]) -> OutlierCase {
        let mut stats = ordinary_roll_stats();
        let clip = ClipFractions::default();
        let without = roll_levels(&stats, &[false; 12], clip).unwrap();
        let mut rng = crate::synth::SplitMix64(7);
        let outlier_stats =
            prep_synthetic((0..300 * 200).map(|_| outlier(&mut rng)).collect()).stats(true);
        let own = frame_levels(&outlier_stats, ClipFractions::default(), None).unwrap();
        stats.push(Some(outlier_stats));
        let mut skipped = [false; 13];
        let plain = roll_levels_detailed(&stats, &skipped, clip, None)
            .unwrap()
            .levels;
        let robust =
            roll_levels_detailed(&stats, &skipped, clip, Some(OutlierRejection::default()))
                .unwrap();
        assert_eq!(
            roll_levels(&stats, &skipped, clip).unwrap(),
            robust.levels,
            "rejection is the default"
        );
        skipped[12] = true;
        assert_eq!(
            roll_levels(&stats, &skipped, clip).unwrap(),
            without,
            "skipping the outlier restores the levels exactly"
        );
        OutlierCase {
            without,
            plain,
            robust,
            own,
        }
    }

    /// Largest level movement as a fraction of the level range.
    fn max_shift(a: &Levels, b: &Levels) -> f32 {
        (0..3)
            .map(|c| {
                let range = a.hi[c] - a.lo[c];
                ((b.lo[c] - a.lo[c]).abs() / range).max((b.hi[c] - a.hi[c]).abs() / range)
            })
            .fold(0.0, f32::max)
    }

    /// A night shot: mostly fog-level shadows plus 0.6% overexposed lamps.
    fn night(rng: &mut crate::synth::SplitMix64) -> [f32; 3] {
        if rng.next_f32() < 0.006 {
            [1.1 + 0.1 * rng.next_f32(); 3]
        } else {
            [0.12 * rng.next_f32() * rng.next_f32(); 3]
        }
    }

    /// An overexposed snow scene: 5% of pixels above every other highlight.
    fn snow(rng: &mut crate::synth::SplitMix64) -> [f32; 3] {
        let r = rng.next_f32();
        if r < 0.05 {
            [1.05 + 0.1 * rng.next_f32(); 3]
        } else if r < 0.9 {
            [0.75 + 0.2 * rng.next_f32(); 3]
        } else {
            [0.4 + 0.3 * rng.next_f32(); 3]
        }
    }

    /// Outlier rejection must not change the levels of an ordinary roll.
    #[test]
    fn rejection_is_a_no_op_on_an_ordinary_roll() {
        let stats = ordinary_roll_stats();
        let (skipped, clip) = ([false; 12], ClipFractions::default());
        let robust =
            roll_levels_detailed(&stats, &skipped, clip, Some(OutlierRejection::default()))
                .unwrap();
        assert!(
            robust.excluded_low.is_empty() && robust.excluded_high.is_empty(),
            "{robust:?}"
        );
        assert_eq!(
            robust.levels,
            roll_levels_detailed(&stats, &skipped, clip, None)
                .unwrap()
                .levels
        );
    }

    /// §12 synthetic test: roll-wide levels barely move when an extreme
    /// outlier is added, and are restored exactly when it is skipped.
    ///
    /// SPEC: §12 says "less than a set threshold" without a value. We use 3%
    /// of the level range (≈ 0.035 density here, under one D step).
    #[test]
    fn roll_levels_are_stable_against_a_night_shot() {
        let case = outlier_case(night);
        let plain = max_shift(&case.without, &case.plain);
        let robust = max_shift(&case.without, &case.robust.levels);
        eprintln!(
            "night shot: plain pooling moved {:.2}%, with rejection {:.2}% of the range",
            plain * 100.0,
            robust * 100.0
        );
        assert!(plain < 0.03 && robust < 0.03);
        // The lamps put its white point outward; its shadows are fog, like
        // every other frame's, so it stays in the black-point pool.
        assert_eq!(case.robust.excluded_high, vec![12]);
        assert!(case.robust.excluded_low.is_empty());
        // The frame's own auto levels differ far more, which is why roll-wide
        // levels are the default (§6.5).
        assert!(max_shift(&case.without, &case.own) > 5.0 * plain.max(0.01));
    }

    /// The case plain pooling (FR-LVL-01 as written) fails: an overexposed
    /// snow scene moves the pooled Hi by ≈ 12% of the range (≈ 2.7 D steps).
    /// Outlier-frame rejection keeps it under the §12 threshold.
    #[test]
    fn roll_levels_are_stable_against_a_snow_scene() {
        let case = outlier_case(snow);
        let plain = max_shift(&case.without, &case.plain);
        let robust = max_shift(&case.without, &case.robust.levels);
        eprintln!(
            "snow scene: plain pooling moved {:.2}%, with rejection {:.2}% of the range",
            plain * 100.0,
            robust * 100.0
        );
        assert!(
            plain > 0.10,
            "the plain-pooling failure this guards against: {plain}"
        );
        assert!(
            robust < 0.03,
            "roll levels moved {:.2}% of the range",
            robust * 100.0
        );
        assert_eq!(case.robust.excluded_high, vec![12]);
    }

    #[test]
    fn downsample_keeps_means_masks_and_scale() {
        let img = RgbImage::from_vec(9, 6, (0..54).map(|i| [i as f32, 1.0, 2.0]).collect());
        let mut clipped = Mask::none(9, 6);
        *clipped.get_mut(8, 5) = true;
        let f = LinearFrame::new(img, Some(clipped), 0.5);
        let d = f.downsample(4);
        // k = ceil(9 / 4) = 3 → 3 × 2 output.
        assert_eq!((d.image.width, d.image.height), (3, 2));
        assert!((d.scale - 0.5 / 3.0).abs() < 1e-7);
        // Top-left block: rows 0..3, cols 0..3 → mean of 0,1,2,9,10,11,18,19,20.
        assert!((d.image.get(0, 0)[0] - 10.0).abs() < 1e-5);
        assert_eq!(d.clipped.count(), 1);
        assert!(*d.clipped.get(2, 1));
        assert_eq!(f.downsample(100), f);
    }
}
