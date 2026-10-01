//! Lab-mode step corrections (FR-LAB-03/04/05/13, §5.2, §8 stage 6).

use serde::{Deserialize, Serialize};

use crate::model::FilmType;

/// Integer step offsets from the auto result. Step 0 means "as
/// auto-corrected".
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct LabCorrection {
    pub d: i32,
    pub c: i32,
    pub m: i32,
    pub y: i32,
    pub k: i32,
}

/// One of the five Lab-mode controls.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum LabControl {
    D,
    C,
    M,
    Y,
    K,
}

impl LabControl {
    pub const ALL: [LabControl; 5] = [LabControl::D, LabControl::C, LabControl::M, LabControl::Y, LabControl::K];

    /// Allowed range, §5.2: ±40 for D/C/M/Y, ±10 for K.
    pub fn limit(self) -> i32 {
        match self {
            LabControl::K => 10,
            _ => 40,
        }
    }

    pub fn is_color(self) -> bool {
        matches!(self, LabControl::C | LabControl::M | LabControl::Y)
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "d" => Some(LabControl::D),
            "c" => Some(LabControl::C),
            "m" => Some(LabControl::M),
            "y" => Some(LabControl::Y),
            "k" => Some(LabControl::K),
            _ => None,
        }
    }
}

/// Step sizes and sign conventions. These are user preferences (settings,
/// FR-DATA-06), not per-roll state.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase", default)]
pub struct LabConfig {
    /// Density per D step, `s_D` (default 0.05 ≈ ⅙ stop of print exposure).
    pub step_density: f32,
    /// Density per C/M/Y step, `s_col` (default 0.025 ≈ 2.5 CC).
    pub step_color: f32,
    /// Print-curve slope factor per K step (default ×1.05).
    pub step_contrast: f32,
    /// Multiplier for Shift+key (default ×4).
    pub coarse_multiplier: i32,
    /// FR-LAB-05: flip the sign of `d`.
    pub invert_density: bool,
    /// FR-LAB-05: flip the sign of `c`, `m` and `y`.
    pub invert_color: bool,
}

impl Default for LabConfig {
    fn default() -> Self {
        Self {
            step_density: 0.05,
            step_color: 0.025,
            step_contrast: 1.05,
            coarse_multiplier: 4,
            invert_density: false,
            invert_color: false,
        }
    }
}

impl LabCorrection {
    pub fn get(&self, control: LabControl) -> i32 {
        match control {
            LabControl::D => self.d,
            LabControl::C => self.c,
            LabControl::M => self.m,
            LabControl::Y => self.y,
            LabControl::K => self.k,
        }
    }

    /// Set a control, clamped to its range.
    pub fn set(&mut self, control: LabControl, value: i32) {
        let v = value.clamp(-control.limit(), control.limit());
        match control {
            LabControl::D => self.d = v,
            LabControl::C => self.c = v,
            LabControl::M => self.m = v,
            LabControl::Y => self.y = v,
            LabControl::K => self.k = v,
        }
    }

    /// Apply `delta` steps to a control (FR-LAB-03). On B&W rolls the colour
    /// controls do nothing (FR-LAB-13). Returns whether anything changed.
    pub fn step(&mut self, control: LabControl, delta: i32, film: FilmType) -> bool {
        if film == FilmType::Bw && control.is_color() {
            return false;
        }
        let before = *self;
        self.set(control, self.get(control).saturating_add(delta));
        before != *self
    }

    pub fn is_zero(&self) -> bool {
        *self == Self::default()
    }

    /// Stage 6 density offsets `Δ_c = s_D·d + s_col·k_c` with `k_R = c`,
    /// `k_G = m`, `k_B = y`. `D' = D − Δ`, so positive offsets darken and add
    /// the complementary colour. On B&W only `d` applies; the returned array
    /// then has the same value in every slot.
    pub fn density_offsets(&self, cfg: &LabConfig, film: FilmType) -> [f32; 3] {
        let ds = if cfg.invert_density { -1 } else { 1 };
        let cs = if cfg.invert_color { -1 } else { 1 };
        let base = cfg.step_density * (ds * self.d) as f32;
        match film {
            FilmType::Bw => [base; 3],
            FilmType::C41 => [
                base + cfg.step_color * (cs * self.c) as f32,
                base + cfg.step_color * (cs * self.m) as f32,
                base + cfg.step_color * (cs * self.y) as f32,
            ],
        }
    }

    /// Stage 8 slope factor `1.05^k`.
    pub fn contrast_scale(&self, cfg: &LabConfig) -> f32 {
        (cfg.step_contrast as f64).powi(self.k) as f32
    }

    /// Readout as shown on a grid tile, e.g. `D+2 C0 M-1 Y+1 K0`. B&W rolls
    /// show only D and K (§10.1).
    pub fn readout(&self, film: FilmType) -> String {
        let f = |name: &str, v: i32| if v == 0 { format!("{name}0") } else { format!("{name}{v:+}") };
        match film {
            FilmType::C41 => format!("{} {} {} {} {}", f("D", self.d), f("C", self.c), f("M", self.m), f("Y", self.y), f("K", self.k)),
            FilmType::Bw => format!("{} {}", f("D", self.d), f("K", self.k)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_spec_5_2() {
        let cfg = LabConfig::default();
        assert_eq!(cfg.step_density, 0.05);
        assert_eq!(cfg.step_color, 0.025);
        assert_eq!(cfg.step_contrast, 1.05);
        assert_eq!(cfg.coarse_multiplier, 4);
        assert!(!cfg.invert_density && !cfg.invert_color);
    }

    #[test]
    fn offsets_follow_print_density_convention() {
        let cfg = LabConfig::default();
        let lab = LabCorrection { d: 2, c: 1, m: -1, y: 0, k: 0 };
        let o = lab.density_offsets(&cfg, FilmType::C41);
        assert!((o[0] - (0.10 + 0.025)).abs() < 1e-6);
        assert!((o[1] - (0.10 - 0.025)).abs() < 1e-6);
        assert!((o[2] - 0.10).abs() < 1e-6);
    }

    #[test]
    fn invert_toggles_flip_only_their_group() {
        let lab = LabCorrection { d: 3, c: 2, m: -1, y: 4, k: 2 };
        let normal = lab.density_offsets(&LabConfig::default(), FilmType::C41);
        let inv_d = lab.density_offsets(&LabConfig { invert_density: true, ..Default::default() }, FilmType::C41);
        let inv_c = lab.density_offsets(&LabConfig { invert_color: true, ..Default::default() }, FilmType::C41);
        let dens = 0.05 * 3.0;
        for ch in 0..3 {
            // Density part flips, colour part stays.
            assert!(((inv_d[ch] + dens) - (normal[ch] - dens)).abs() < 1e-6);
            // Colour part flips, density part stays.
            assert!(((inv_c[ch] - dens) + (normal[ch] - dens)).abs() < 1e-6);
        }
        // K is not affected by either toggle.
        let cfg_both = LabConfig { invert_density: true, invert_color: true, ..Default::default() };
        assert_eq!(lab.contrast_scale(&cfg_both), lab.contrast_scale(&LabConfig::default()));
    }

    #[test]
    fn steps_clamp_to_range_and_undo() {
        let mut lab = LabCorrection::default();
        for _ in 0..100 {
            lab.step(LabControl::D, 1, FilmType::C41);
            lab.step(LabControl::K, -1, FilmType::C41);
        }
        assert_eq!(lab.d, 40);
        assert_eq!(lab.k, -10);
        let mut lab = LabCorrection { m: 7, ..Default::default() };
        lab.step(LabControl::M, 4, FilmType::C41);
        lab.step(LabControl::M, -4, FilmType::C41);
        assert_eq!(lab, LabCorrection { m: 7, ..Default::default() });
    }

    #[test]
    fn bw_ignores_color_steps() {
        let mut lab = LabCorrection::default();
        assert!(!lab.step(LabControl::C, 3, FilmType::Bw));
        assert!(!lab.step(LabControl::M, 3, FilmType::Bw));
        assert!(!lab.step(LabControl::Y, 3, FilmType::Bw));
        assert!(lab.step(LabControl::D, 1, FilmType::Bw));
        assert!(!lab.is_zero() && lab.c == 0 && lab.m == 0 && lab.y == 0);
        // Even if colour values are present (e.g. roll switched from C-41),
        // the B&W offsets ignore them.
        let lab = LabCorrection { d: 1, c: 9, m: -9, y: 5, k: 0 };
        let o = lab.density_offsets(&LabConfig::default(), FilmType::Bw);
        assert_eq!(o, [0.05; 3]);
    }

    #[test]
    fn readout_format() {
        let lab = LabCorrection { d: 2, c: 0, m: -1, y: 1, k: 0 };
        assert_eq!(lab.readout(FilmType::C41), "D+2 C0 M-1 Y+1 K0");
        assert_eq!(lab.readout(FilmType::Bw), "D+2 K0");
    }
}
