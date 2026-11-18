//! Stages 6–8 baked into one per-channel lookup table (§8, §9.4).
//!
//! ```text
//! 6  Δ_c  = s_D·d + s_col·k_c                     print density at mid-grey
//! 7  N_c  = (D_c − Lo_c) / (Hi_c − Lo_c) − Δ_c / g
//! 8  P_c  = print(N_m + 1.05^k·(N_c − N_m); γ, N₀, Dp_range)
//! ```
//!
//! `g` is the print curve's slope at mid-grey ([`PrintCurve::mid_grey_gain`]),
//! so a step moves mid-grey on the print by its size, whatever the
//! channel's levels. `N_m` is where the curve prints mid-grey: K turns the
//! contrast about it ([`PrintCurve::mid_grey_n`]).
//!
//! Each channel's LUT is sampled uniformly in `N` over the range where the
//! print curve is not yet saturated, and indexed by density. Outside that
//! range the curve is flat to within [`SATURATION_TOL`], so clamping is safe.

use crate::lab::{LabConfig, LabCorrection};
use crate::levels::Levels;
use crate::model::FilmType;
use crate::print::PrintCurve;

/// Entries per channel. 4096 keeps the texture small for the GPU path
/// (§9.4) and the interpolation error below 16-bit quantisation.
pub const LUT_SIZE: usize = 4096;

/// The logistic is within this of its asymptotes at the LUT domain edges.
pub const SATURATION_TOL: f64 = 1e-5;

/// One channel: `P = table[(D − d0) · inv_step]`, linearly interpolated.
#[derive(Clone, Debug, PartialEq)]
pub struct ChannelLut {
    pub d0: f32,
    pub inv_step: f32,
    pub table: Vec<f32>,
}

impl ChannelLut {
    #[inline]
    pub fn eval(&self, d: f32) -> f32 {
        let last = self.table.len() - 1;
        let t = (d - self.d0) * self.inv_step;
        if t.is_nan() || t <= 0.0 {
            return self.table[0];
        }
        let i = t as usize;
        if i >= last {
            return self.table[last];
        }
        let f = t - i as f32;
        let a = self.table[i];
        let b = self.table[i + 1];
        a + (b - a) * f
    }
}

/// Everything that changes on a keypress, baked. Three channels for C-41,
/// one for B&W.
#[derive(Clone, Debug, PartialEq)]
pub struct Lut {
    pub channels: Vec<ChannelLut>,
}

#[derive(Clone, Copy, Debug)]
pub struct LutParams<'a> {
    pub levels: &'a Levels,
    pub lab: &'a LabCorrection,
    pub lab_config: &'a LabConfig,
    pub print: &'a PrintCurve,
    pub film: FilmType,
}

/// Reference (unbaked) stages 6–8 for one channel value. The LUT must agree
/// with this to well below 16-bit precision.
pub fn eval_exact(p: &LutParams, channel: usize, d: f32) -> f32 {
    let shift = shifts(p)[channel];
    let lo = p.levels.lo[channel] as f64;
    let hi = p.levels.hi[channel] as f64;
    let n = (d as f64 - lo) / (hi - lo) - shift;
    p.print
        .eval_prepared(p.lab.contrast_scale(p.lab_config))
        .positive(n) as f32
}

/// Stage 7's shift of `N` per channel: the Lab offsets over `g`.
fn shifts(p: &LutParams) -> [f64; 3] {
    let gain = p.print.mid_grey_gain();
    p.lab
        .print_offsets(p.lab_config, p.film)
        .map(|o| o as f64 / gain)
}

/// Bake stages 6–8.
pub fn bake(p: &LutParams) -> Lut {
    let shift = shifts(p);
    let curve = p.print.eval_prepared(p.lab.contrast_scale(p.lab_config));
    let (n_lo, n_hi) = curve.saturation_range(SATURATION_TOL);
    let channels = (0..p.film.channels().count())
        .map(|c| {
            let lo = p.levels.lo[c] as f64;
            let range = (p.levels.hi[c] - p.levels.lo[c]) as f64;
            // N = (D − lo)/range − shift → D = (N + shift)·range + lo.
            let d_of = |n: f64| (n + shift[c]) * range + lo;
            let d0 = d_of(n_lo);
            let d1 = d_of(n_hi);
            let step = (d1 - d0) / (LUT_SIZE - 1) as f64;
            let table = (0..LUT_SIZE)
                .map(|i| {
                    let n = n_lo + (n_hi - n_lo) * i as f64 / (LUT_SIZE - 1) as f64;
                    curve.positive(n) as f32
                })
                .collect();
            ChannelLut {
                d0: d0 as f32,
                inv_step: (1.0 / step) as f32,
                table,
            }
        })
        .collect();
    Lut { channels }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lab::LabControl;

    fn levels() -> Levels {
        Levels {
            lo: [0.12, 0.35, 0.51],
            hi: [1.21, 1.38, 1.62],
        }
    }

    #[test]
    fn lut_matches_exact_pipeline() {
        let lv = levels();
        let cfg = LabConfig::default();
        let print = PrintCurve::default();
        for lab in [
            LabCorrection::default(),
            LabCorrection {
                d: 40,
                c: -40,
                m: 40,
                y: -40,
                k: 10,
                s: 0,
            },
            LabCorrection {
                d: -40,
                c: 40,
                m: -40,
                y: 40,
                k: -10,
                s: 0,
            },
            LabCorrection {
                d: 3,
                c: 1,
                m: -2,
                y: 0,
                k: 2,
                s: 0,
            },
        ] {
            let p = LutParams {
                levels: &lv,
                lab: &lab,
                lab_config: &cfg,
                print: &print,
                film: FilmType::C41,
            };
            let lut = bake(&p);
            // Compare where it matters: after stage 10 clips to [0, 1] and
            // encodes. (Above paper white, P > 1 is clipped anyway.)
            let enc = |v: f32| crate::color::OutputSpace::Srgb.encode(v);
            let mut max_err = 0f32;
            for i in 0..20_000 {
                let d = -0.5 + 4.0 * i as f32 / 20_000.0;
                for (c, channel) in lut.channels.iter().enumerate() {
                    let err = (enc(channel.eval(d)) - enc(eval_exact(&p, c, d))).abs();
                    max_err = max_err.max(err);
                }
            }
            // Half a 16-bit code value.
            assert!(
                max_err < 0.5 / 65535.0,
                "{lab:?}: max encoded error {max_err} ({} codes)",
                max_err * 65535.0
            );
        }
    }

    #[test]
    fn plus_d_darkens_every_channel() {
        let lv = levels();
        let cfg = LabConfig::default();
        let print = PrintCurve::default();
        let base = LabCorrection::default();
        let mut plus = base;
        plus.step(LabControl::D, 1, FilmType::C41);
        let a = bake(&LutParams {
            levels: &lv,
            lab: &base,
            lab_config: &cfg,
            print: &print,
            film: FilmType::C41,
        });
        let b = bake(&LutParams {
            levels: &lv,
            lab: &plus,
            lab_config: &cfg,
            print: &print,
            film: FilmType::C41,
        });
        for c in 0..3 {
            let mid = 0.5 * (lv.lo[c] + lv.hi[c]);
            assert!(b.channels[c].eval(mid) < a.channels[c].eval(mid));
        }
    }

    #[test]
    fn nan_and_extremes_are_finite() {
        let lv = levels();
        let lab = LabCorrection::default();
        let lut = bake(&LutParams {
            levels: &lv,
            lab: &lab,
            lab_config: &LabConfig::default(),
            print: &PrintCurve::default(),
            film: FilmType::C41,
        });
        for d in [f32::NAN, -100.0, 100.0, f32::INFINITY, f32::NEG_INFINITY] {
            assert!(lut.channels[0].eval(d).is_finite());
        }
    }

    #[test]
    fn bw_has_one_channel() {
        let lv = levels();
        let lab = LabCorrection::default();
        let lut = bake(&LutParams {
            levels: &lv,
            lab: &lab,
            lab_config: &LabConfig::default(),
            print: &PrintCurve::default(),
            film: FilmType::Bw,
        });
        assert_eq!(lut.channels.len(), 1);
    }
}
