//! Stage 8: the print curve (§8).
//!
//! ```text
//! S(N)  = logistic(γ_k · (N − N₀)), rescaled so S(0) = 0 and S(1) = 1
//! D_p   = Dp_range · (1 − S(N))
//! P     = 10^(−D_p)
//! ```

use serde::{Deserialize, Serialize};

/// Print-curve parameters. The look profiles (FR-ADJ-05, P1) will be presets
/// of these three numbers.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrintCurve {
    /// Slope `γ` of the logistic at step K0.
    pub gamma: f32,
    /// Midpoint `N₀`.
    pub n0: f32,
    /// Print density range `Dp_range` (2.1 ≈ 7 stops).
    pub dp_range: f32,
}

impl Default for PrintCurve {
    /// §8 defaults. PENDING: these still have to be tuned on real negatives
    /// (M0 exit criterion); nothing in this repository has tuned them yet.
    fn default() -> Self {
        Self { gamma: 4.0, n0: 0.5, dp_range: 2.1 }
    }
}

impl PrintCurve {
    /// Curve with the slope scaled by `gamma_scale` (`1.05^k`).
    pub fn eval_prepared(&self, gamma_scale: f32) -> PreparedCurve {
        let g = self.gamma as f64 * gamma_scale as f64;
        let n0 = self.n0 as f64;
        let l0 = logistic(g * (0.0 - n0));
        let l1 = logistic(g * (1.0 - n0));
        PreparedCurve { g, n0, l0, inv_span: 1.0 / (l1 - l0), dp_range: self.dp_range as f64 }
    }

    /// Evaluate `P(N)` directly (reference path, `f64` inside).
    pub fn eval(&self, n: f32, gamma_scale: f32) -> f32 {
        self.eval_prepared(gamma_scale).positive(n as f64) as f32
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
        let c = PrintCurve::default();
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
    fn k_steps_scale_midtone_slope() {
        let c = PrintCurve::default();
        let slope = |scale: f32| {
            let h = 1e-3;
            (c.eval_prepared(scale).print_density(0.5 + h) - c.eval_prepared(scale).print_density(0.5 - h)) / (2.0 * h)
        };
        let s0 = slope(1.0).abs();
        let s1 = slope(1.05).abs();
        assert!(s1 > s0, "K+1 raises mid-tone contrast");
        // Endpoints stay pinned for every K.
        for k in [-10, -3, 4, 10] {
            let p = c.eval_prepared(1.05f32.powi(k));
            assert!(p.s(0.0).abs() < 1e-12 && (p.s(1.0) - 1.0).abs() < 1e-12);
        }
    }

    #[test]
    fn bounded_outside_unit_interval() {
        let c = PrintCurve::default();
        let p = c.eval_prepared(1.0);
        let lo = p.positive(-50.0);
        let hi = p.positive(50.0);
        assert!(lo > 0.0 && lo < 10f64.powf(-2.1));
        assert!(hi > 1.0 && hi < 3.0);
    }
}
