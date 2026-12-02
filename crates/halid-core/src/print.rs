//! Stage 8: the print curve (§8).

use serde::{Deserialize, Serialize};

/// One curve for every frame: looks belong in an editor (§2).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrintCurve {
    /// Slope `γ` of the logistic at step K0.
    pub gamma: f32,
    pub n0: f32,
    pub dp_range: f32,
}

/// Reflectance, where a Lab step's size is defined (§5.2).
pub const MID_GREY: f64 = 0.18;

impl PrintCurve {
    /// §8's starting point, before M0's tuning.
    pub const SPEC_INITIAL: PrintCurve = PrintCurve {
        gamma: 4.0,
        n0: 0.5,
        dp_range: 2.1,
    };

    /// `g`: print density's slope at mid-grey with no K; a Lab step's shift of `N` (§8, stage 7).
    pub fn mid_grey_gain(&self) -> f64 {
        let (c, l) = self.at_mid_grey();
        // D_p = Dp_range·(1 − S), S = (L − l0)·inv_span, dL/dN = g·L·(1 − L).
        c.dp_range * c.g * l * (1.0 - l) * c.inv_span
    }

    /// `N_m`: where the curve with no K prints mid-grey, K's pivot (§8, stage 8).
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
    /// SPEC: tuned in M0 on one roll, colour not fitted (docs/m0-notes.md); needs more rolls.
    fn default() -> Self {
        Self {
            gamma: 4.5,
            n0: 0.1,
            dp_range: 3.0,
        }
    }
}

impl PrintCurve {
    /// With K's `contrast` (`1.05^k`) about `N_m`, its ends rescaled as with no K (§8, stage 8).
    pub fn eval_prepared(&self, contrast: f32) -> PreparedCurve {
        let k0 = self.k0();
        // γ·(N_m + c·(N − N_m) − N₀) = γc·(N − N_c): the same logistic.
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

    /// The reference path, in `f64`.
    pub fn eval(&self, n: f32, contrast: f32) -> f32 {
        self.eval_prepared(contrast).positive(n as f64) as f32
    }
}

#[inline]
fn logistic(x: f64) -> f64 {
    1.0 / (1.0 + (-x).exp())
}

#[derive(Clone, Copy, Debug)]
pub struct PreparedCurve {
    g: f64,
    n0: f64,
    l0: f64,
    inv_span: f64,
    dp_range: f64,
}

impl PreparedCurve {
    /// SPEC: §8 fixes S only at 0 and 1; unclamped, it rolls off softly past them, stage 10 clips.
    #[inline]
    pub fn s(&self, n: f64) -> f64 {
        (logistic(self.g * (n - self.n0)) - self.l0) * self.inv_span
    }

    #[inline]
    pub fn print_density(&self, n: f64) -> f64 {
        self.dp_range * (1.0 - self.s(n))
    }

    #[inline]
    pub fn positive(&self, n: f64) -> f64 {
        10f64.powf(-self.print_density(n))
    }

    /// Where the logistic comes within `tol` of its asymptotes: the LUT's domain.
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
        let c = PrintCurve::SPEC_INITIAL;
        let p = c.eval_prepared(1.0);
        assert!(p.s(0.0).abs() < 1e-12);
        assert!((p.s(1.0) - 1.0).abs() < 1e-12);
        assert!((p.s(0.5) - 0.5).abs() < 1e-12, "symmetric around N0 = 0.5");
        assert!((c.eval(0.0, 1.0) - 10f32.powf(-2.1)).abs() < 1e-7);
        assert!((c.eval(1.0, 1.0) - 1.0).abs() < 1e-6);
        assert!((2.1 / 2f32.log10() - 6.98).abs() < 0.01);
    }

    /// Pinned so a change is deliberate.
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
