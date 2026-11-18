//! Stage 8: the print curve (§8).
//!
//! ```text
//! N_k   = N_m + 1.05^k · (N − N_m)                 K: contrast about mid-grey
//! S     = logistic(γ · (N_k − N₀)), rescaled so S = 0 at N = 0 and 1 at N = 1
//! D_p   = Dp_range · (1 − S)
//! P     = 10^(−D_p)
//! ```
//!
//! `N_m` is where the curve prints mid-grey ([`PrintCurve::mid_grey_n`]). K
//! keeps mid-grey where it is and scales the curve's slope there, as a
//! harder or softer paper grade does: the curve keeps its shape, and its
//! black and white ends move in (K+) or out (K−).

use serde::{Deserialize, Serialize};

/// Print-curve parameters: one curve for every frame. Looks belong in an
/// editor (§2); only `halid convert`'s tuning flags change these.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrintCurve {
    /// Slope `γ` of the logistic at step K0.
    pub gamma: f32,
    /// Midpoint `N₀`.
    pub n0: f32,
    /// Print density range `Dp_range` (3.0 ≈ 10 stops).
    pub dp_range: f32,
}

/// The print's mid-grey: 18% reflectance, where a Lab step's size is
/// defined (§5.2).
pub const MID_GREY: f64 = 0.18;

impl PrintCurve {
    /// The starting point from §8 (γ = 4, N₀ = 0.5, Dp_range = 2.1), before
    /// M0 tuning.
    pub const SPEC_INITIAL: PrintCurve = PrintCurve {
        gamma: 4.0,
        n0: 0.5,
        dp_range: 2.1,
    };

    /// `g`, how fast print density falls as `N` rises at mid-grey, on this
    /// curve with no K. A Lab step of `s` moves `N` by `s / g`, so it moves
    /// mid-grey on the print by `s` in print density, whatever the roll's
    /// levels (§8, stage 7).
    pub fn mid_grey_gain(&self) -> f64 {
        let (c, l) = self.at_mid_grey();
        // D_p = Dp_range·(1 − S), S = (L − l0)·inv_span, dL/dN = g·L·(1 − L).
        c.dp_range * c.g * l * (1.0 - l) * c.inv_span
    }

    /// `N_m`, where this curve with no K prints mid-grey: the pivot of K's
    /// contrast (§8, stage 8).
    pub fn mid_grey_n(&self) -> f64 {
        let (c, l) = self.at_mid_grey();
        c.n0 + (l / (1.0 - l)).ln() / c.g
    }

    /// The curve with no K, and its logistic's value `L` at mid-grey.
    fn at_mid_grey(&self) -> (PreparedCurve, f64) {
        let c = self.k0();
        let s = 1.0 + MID_GREY.log10() / c.dp_range;
        (c, s / c.inv_span + c.l0)
    }
}

impl Default for PrintCurve {
    /// Tuned M0 defaults: γ = 4.5, N₀ = 0.1, Dp_range = 3.0.
    ///
    /// SPEC: §8 starts from γ = 4, N₀ = 0.5, Dp_range = 2.1 and says they are
    /// tuned during M0. The tuning so far rests on **one roll**: 7 frames of
    /// CineStill 400D, camera-scanned on a Panasonic GX9 without a
    /// flat-field. The reference was the output of film-negative-converter,
    /// which the owner preferred; the fit was a grid search over the logistic
    /// family minimising mean |ΔL*| on the 6 well-exposed frames, with
    /// roll-wide levels. Mean |ΔL*| went from 11.3 to 7.6. The §8 defaults
    /// rendered midtones about 20 L* too dark (N = 0.5 → L* 36, now 55).
    /// Blacks are deeper (N = 0 → L* 1 instead of 7).
    ///
    /// Colour was not part of the fit.
    ///
    /// Re-tune with more rolls and a ColorChecker on film (§12).
    fn default() -> Self {
        Self {
            gamma: 4.5,
            n0: 0.1,
            dp_range: 3.0,
        }
    }
}

impl PrintCurve {
    /// The curve with K's `contrast` (`1.05^k`): `N` scaled about `N_m`, so
    /// mid-grey stays where it is and the slope there scales by `contrast`.
    /// The rescaling is the curve's with no K, so K moves its ends.
    pub fn eval_prepared(&self, contrast: f32) -> PreparedCurve {
        let k0 = self.k0();
        // γ·(N_m + c·(N − N_m) − N₀) = γc·(N − N_c): the same logistic, steeper
        // or flatter about N_m. At c = 1 it is K0's exactly.
        let (c, pivot) = (contrast as f64, self.mid_grey_n());
        PreparedCurve {
            g: k0.g * c,
            n0: k0.n0 + (pivot - k0.n0) * (1.0 - 1.0 / c),
            ..k0
        }
    }

    /// The curve with no K.
    fn k0(&self) -> PreparedCurve {
        let (g, n0) = (self.gamma as f64, self.n0 as f64);
        let l0 = logistic(g * (0.0 - n0));
        let l1 = logistic(g * (1.0 - n0));
        PreparedCurve {
            g,
            n0,
            l0,
            inv_span: 1.0 / (l1 - l0),
            dp_range: self.dp_range as f64,
        }
    }

    /// Evaluate `P(N)` directly (reference path, `f64` inside).
    pub fn eval(&self, n: f32, contrast: f32) -> f32 {
        self.eval_prepared(contrast).positive(n as f64) as f32
    }
}

#[inline]
fn logistic(x: f64) -> f64 {
    1.0 / (1.0 + (-x).exp())
}

/// A print curve with its normalisation constants precomputed.
#[derive(Clone, Copy, Debug)]
pub struct PreparedCurve {
    g: f64,
    n0: f64,
    l0: f64,
    inv_span: f64,
    dp_range: f64,
}

impl PreparedCurve {
    /// `S(N)`. SPEC: §8 defines S only through its values at 0 and 1. `N` is
    /// not clamped: outside [0, 1] the rescaled logistic keeps rolling off
    /// towards its asymptotes, so values past the clip points (0.1% of
    /// pixels by default) get a soft toe and shoulder instead of a hard
    /// clip, and large D steps stay smooth. `P` can therefore leave [0, 1]
    /// slightly; stage 10 clips.
    #[inline]
    pub fn s(&self, n: f64) -> f64 {
        (logistic(self.g * (n - self.n0)) - self.l0) * self.inv_span
    }

    /// Print density `D_p`.
    #[inline]
    pub fn print_density(&self, n: f64) -> f64 {
        self.dp_range * (1.0 - self.s(n))
    }

    /// Linear positive `P = 10^(−D_p)`.
    #[inline]
    pub fn positive(&self, n: f64) -> f64 {
        10f64.powf(-self.print_density(n))
    }

    /// `N` range outside which the logistic is within `tol` of its
    /// asymptotes. Used to size the LUT domain.
    pub fn saturation_range(&self, tol: f64) -> (f64, f64) {
        let half = ((1.0 - tol) / tol).ln() / self.g;
        (self.n0 - half, self.n0 + half)
    }

    pub fn slope(&self) -> f64 {
        self.g
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn endpoints_and_midpoint() {
        // The §8 formula with the spec's initial parameters.
        let c = PrintCurve::SPEC_INITIAL;
        let p = c.eval_prepared(1.0);
        assert!(p.s(0.0).abs() < 1e-12);
        assert!((p.s(1.0) - 1.0).abs() < 1e-12);
        assert!((p.s(0.5) - 0.5).abs() < 1e-12, "symmetric around N0 = 0.5");
        // N = 0 → full print density → black; N = 1 → paper white.
        assert!((c.eval(0.0, 1.0) - 10f32.powf(-2.1)).abs() < 1e-7);
        assert!((c.eval(1.0, 1.0) - 1.0).abs() < 1e-6);
        // Dp_range 2.1 ≈ 7 stops.
        assert!((2.1 / 2f32.log10() - 6.98).abs() < 0.01);
    }

    /// The tuned defaults, pinned so a change is deliberate: black at
    /// Dp_range, white at N = 1, and the midtone lift the tuning was for.
    #[test]
    fn tuned_defaults() {
        let c = PrintCurve::default();
        assert_eq!(
            c,
            PrintCurve {
                gamma: 4.5,
                n0: 0.1,
                dp_range: 3.0
            }
        );
        assert!((c.eval(0.0, 1.0) - 1e-3).abs() < 1e-9);
        assert!((c.eval(1.0, 1.0) - 1.0).abs() < 1e-6);
        let l_star = |y: f64| {
            if y > 0.008856 {
                116.0 * y.cbrt() - 16.0
            } else {
                903.3 * y
            }
        };
        let mid = l_star(c.eval(0.5, 1.0) as f64);
        let old = l_star(PrintCurve::SPEC_INITIAL.eval(0.5, 1.0) as f64);
        assert!(
            (mid - 55.5).abs() < 0.5 && (old - 35.8).abs() < 0.5,
            "N = 0.5: L* {mid:.1} (was {old:.1})"
        );
    }

    #[test]
    fn monotonic_increasing_in_n() {
        let c = PrintCurve::default();
        for k in [-10, 0, 10] {
            let scale = 1.05f32.powi(k);
            let mut prev = c.eval(-1.0, scale);
            for i in -99..=200 {
                let n = i as f32 / 100.0;
                let v = c.eval(n, scale);
                assert!(v >= prev, "k={k} n={n}");
                prev = v;
            }
        }
    }

    #[test]
    fn k_turns_contrast_about_mid_grey() {
        // §8: K scales N about N_m, so mid-grey stays where it is and the
        // slope there scales by 1.05^k, whatever the curve's N₀.
        for c in [PrintCurve::SPEC_INITIAL, PrintCurve::default()] {
            let n_m = c.mid_grey_n();
            let slope = |scale: f32| {
                let (p, h) = (c.eval_prepared(scale), 1e-6);
                (p.print_density(n_m - h) - p.print_density(n_m + h)) / (2.0 * h)
            };
            for k in [-10, -3, 1, 4, 10] {
                let scale = 1.05f32.powi(k);
                let p = c.eval_prepared(scale);
                assert!(
                    (p.positive(n_m) / MID_GREY - 1.0).abs() < 1e-9,
                    "{c:?} k={k}: mid-grey moved"
                );
                assert!(
                    (slope(scale) / (slope(1.0) * scale as f64) - 1.0).abs() < 1e-6,
                    "{c:?} k={k}: slope at mid-grey"
                );
                // The ends move: K+ deepens the black and lifts the white, K−
                // gives a flatter print.
                let k0 = c.eval_prepared(1.0);
                assert_eq!(
                    p.positive(0.0) < k0.positive(0.0),
                    k > 0,
                    "{c:?} k={k}: black end"
                );
                assert_eq!(
                    p.positive(1.0) > k0.positive(1.0),
                    k > 0,
                    "{c:?} k={k}: white end"
                );
            }
        }
        // With the tuned defaults the pivot sits mid-range, not at N₀ = 0.1.
        assert!((PrintCurve::default().mid_grey_n() - 0.461).abs() < 0.001);
    }

    #[test]
    fn k0_is_the_curve_itself() {
        // No K renders exactly as the curve with no contrast applied.
        let c = PrintCurve::default();
        let (p, k0) = (c.eval_prepared(1.0), c.k0());
        for i in -50..=150 {
            let n = i as f64 / 100.0;
            assert_eq!(p.positive(n).to_bits(), k0.positive(n).to_bits(), "n={n}");
        }
    }

    #[test]
    fn the_mid_grey_gain_is_the_print_density_slope_at_mid_grey() {
        for c in [PrintCurve::default(), PrintCurve::SPEC_INITIAL] {
            let p = c.eval_prepared(1.0);
            // N at mid-grey, by bisection: print density falls as N rises.
            let (mut lo, mut hi) = (-1.0, 2.0);
            for _ in 0..100 {
                let n = 0.5 * (lo + hi);
                if p.positive(n) < MID_GREY {
                    lo = n
                } else {
                    hi = n
                }
            }
            let (n, h) = (0.5 * (lo + hi), 1e-6);
            let slope = (p.print_density(n - h) - p.print_density(n + h)) / (2.0 * h);
            assert!(
                (c.mid_grey_gain() / slope - 1.0).abs() < 1e-6,
                "{c:?}: {} vs {slope}",
                c.mid_grey_gain()
            );
        }
        assert!((PrintCurve::default().mid_grey_gain() - 3.13).abs() < 0.01);
    }

    #[test]
    fn bounded_outside_unit_interval() {
        let c = PrintCurve::default();
        let p = c.eval_prepared(1.0);
        let lo = p.positive(-50.0);
        let hi = p.positive(50.0);
        assert!(lo > 0.0 && lo < 10f64.powf(-c.dp_range as f64));
        assert!(hi > 1.0 && hi < 10.0);
    }
}
