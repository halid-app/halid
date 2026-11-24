//! Lab-mode step corrections (FR-LAB-03/04/05/13, §5.2): D, C, M and Y in
//! stage 6, K in stage 8, S in stage 9 (§8).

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
    /// Saturation (§5.2). Files from before it have none: 0.
    #[serde(default)]
    pub s: i32,
}

/// One of the six Lab-mode controls.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum LabControl {
    D,
    C,
    M,
    Y,
    K,
    S,
}

impl LabControl {
    pub const ALL: [LabControl; 6] = [
        LabControl::D,
        LabControl::C,
        LabControl::M,
        LabControl::Y,
        LabControl::K,
        LabControl::S,
    ];

    /// Allowed range, §5.2: ±40 for D/C/M/Y and S, ±10 for K.
    pub fn limit(self) -> i32 {
        match self {
            LabControl::K => 10,
            LabControl::D | LabControl::C | LabControl::M | LabControl::Y | LabControl::S => 40,
        }
    }

    /// Whether the control does anything on this film: on B&W only D and K
    /// do (FR-LAB-13).
    pub fn is_active(self, film: FilmType) -> bool {
        film == FilmType::C41 || matches!(self, LabControl::D | LabControl::K)
    }

    /// Its letter, lower-case, as steps are written (`d=2`).
    pub fn letter(self) -> &'static str {
        match self {
            LabControl::D => "d",
            LabControl::C => "c",
            LabControl::M => "m",
            LabControl::Y => "y",
            LabControl::K => "k",
            LabControl::S => "s",
        }
    }

    /// The control a letter names, in either case.
    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|c| s.trim().eq_ignore_ascii_case(c.letter()))
    }
}

/// What a step is worth in the render (FR-LAB-04, §5.2): a user
/// preference (FR-DATA-06), not per-roll state. D and C/M/Y steps are
/// print density at mid-grey, so a step looks the same on every roll.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase", default)]
pub struct LabConfig {
    /// Print density per D step at mid-grey, `s_D` (default 0.05 ≈ ⅙ stop).
    pub step_density: f32,
    /// Print density per C/M/Y step at mid-grey, in its channel, `s_col`
    /// (default 0.02, CC2).
    pub step_color: f32,
    /// Contrast factor per K step: the print curve's slope at mid-grey
    /// (default ×1.05).
    pub step_contrast: f32,
    /// Saturation per S step, `s_S` (default 0.025, so −40 is greyscale).
    pub step_saturation: f32,
}

impl Default for LabConfig {
    fn default() -> Self {
        Self {
            step_density: 0.05,
            step_color: 0.02,
            step_contrast: 1.05,
            step_saturation: 0.025,
        }
    }
}

/// How keys and readouts express steps (FR-LAB-04, -05). Steps are stored
/// in the print-density convention (`+D` darker, `+C` more cyan); the
/// convention only changes what a key does and how a step reads, never a
/// render, so a scan looks the same to everyone who opens it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase", default)]
pub struct StepConvention {
    /// Steps per keypress with Shift (default ×4).
    pub coarse_multiplier: i32,
    /// FR-LAB-05: `+D` lightens.
    pub invert_density: bool,
    /// FR-LAB-05: `+C`, `+M` and `+Y` remove their colour.
    pub invert_color: bool,
}

impl Default for StepConvention {
    fn default() -> Self {
        Self {
            coarse_multiplier: 4,
            invert_density: false,
            invert_color: false,
        }
    }
}

impl StepConvention {
    /// −1 where this convention reads a control the other way round.
    pub fn sign(&self, control: LabControl) -> i32 {
        let inverted = match control {
            LabControl::D => self.invert_density,
            LabControl::C | LabControl::M | LabControl::Y => self.invert_color,
            LabControl::K | LabControl::S => false,
        };
        if inverted {
            -1
        } else {
            1
        }
    }

    /// Steps as this convention reads them, or stored steps from steps read
    /// this way: the same flip both ways.
    pub fn read(&self, lab: LabCorrection) -> LabCorrection {
        let mut out = lab;
        for c in LabControl::ALL {
            out.set(c, lab.get(c) * self.sign(c));
        }
        out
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
            LabControl::S => self.s,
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
            LabControl::S => self.s = v,
        }
    }

    /// These steps with a recipe's beneath them (FR-ADJ-06), each control
    /// within its range; on B&W only the recipe's D and K (FR-LAB-13).
    pub fn over(self, recipe: LabCorrection, film: FilmType) -> LabCorrection {
        let mut out = self;
        for control in LabControl::ALL {
            out.step(control, recipe.get(control), film);
        }
        out
    }

    /// Apply `delta` steps to a control (FR-LAB-03). On B&W rolls C, M, Y
    /// and S do nothing (FR-LAB-13). Returns whether anything changed.
    pub fn step(&mut self, control: LabControl, delta: i32, film: FilmType) -> bool {
        if !control.is_active(film) {
            return false;
        }
        let before = *self;
        self.set(control, self.get(control).saturating_add(delta));
        before != *self
    }

    pub fn is_zero(&self) -> bool {
        *self == Self::default()
    }

    /// Stage 6's offsets `Δ_c = s_D·d + s_col·k_c`, with `k_R = c`,
    /// `k_G = m` and `k_B = y`: print density at mid-grey, per channel.
    /// Positive offsets darken and add the complementary colour. On B&W only
    /// `d` applies, and every slot holds the same value.
    pub fn print_offsets(&self, cfg: &LabConfig, film: FilmType) -> [f32; 3] {
        let base = cfg.step_density * self.d as f32;
        match film {
            FilmType::Bw => [base; 3],
            FilmType::C41 => [
                base + cfg.step_color * self.c as f32,
                base + cfg.step_color * self.m as f32,
                base + cfg.step_color * self.y as f32,
            ],
        }
    }

    /// Stage 8 contrast `1.05^k`, about mid-grey.
    pub fn contrast_scale(&self, cfg: &LabConfig) -> f32 {
        (cfg.step_contrast as f64).powi(self.k) as f32
    }

    /// Stage 9 saturation factor `1 + s_S·s` (§8), never below 0 (grey).
    pub fn saturation_factor(&self, cfg: &LabConfig) -> f32 {
        (1.0 + cfg.step_saturation * self.s as f32).max(0.0)
    }

    /// Readout as shown on a grid tile, e.g. `D+2 C0 M-1 Y+1 K0 S0`. B&W
    /// rolls show only D and K (§10.1).
    pub fn readout(&self, film: FilmType) -> String {
        LabControl::ALL
            .into_iter()
            .filter(|c| c.is_active(film))
            .map(|c| match self.get(c) {
                0 => format!("{c:?}0"),
                v => format!("{c:?}{v:+}"),
            })
            .collect::<Vec<_>>()
            .join(" ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_spec_5_2() {
        let cfg = LabConfig::default();
        assert_eq!(cfg.step_density, 0.05);
        assert_eq!(cfg.step_color, 0.02);
        assert_eq!(cfg.step_contrast, 1.05);
        assert_eq!(cfg.step_saturation, 0.025);
        let conv = StepConvention::default();
        assert_eq!(conv.coarse_multiplier, 4);
        assert!(!conv.invert_density && !conv.invert_color);
    }

    #[test]
    fn offsets_follow_print_density_convention() {
        let cfg = LabConfig::default();
        let lab = LabCorrection {
            d: 2,
            c: 1,
            m: -1,
            ..Default::default()
        };
        let o = lab.print_offsets(&cfg, FilmType::C41);
        assert!((o[0] - (0.10 + 0.02)).abs() < 1e-6);
        assert!((o[1] - (0.10 - 0.02)).abs() < 1e-6);
        assert!((o[2] - 0.10).abs() < 1e-6);
    }

    #[test]
    fn a_convention_reads_only_its_group_the_other_way_and_never_renders() {
        let lab = LabCorrection {
            d: 3,
            c: 2,
            m: -1,
            y: 4,
            k: 2,
            s: 0,
        };
        let inv_d = StepConvention {
            invert_density: true,
            ..Default::default()
        };
        let inv_c = StepConvention {
            invert_color: true,
            ..Default::default()
        };
        assert_eq!(inv_d.read(lab), LabCorrection { d: -3, ..lab });
        assert_eq!(
            inv_c.read(lab),
            LabCorrection {
                c: -2,
                m: 1,
                y: -4,
                ..lab
            }
        );
        let both = StepConvention {
            invert_density: true,
            invert_color: true,
            ..Default::default()
        };
        assert_eq!(
            both.read(both.read(lab)),
            lab,
            "reading and storing are the same flip"
        );
        assert_eq!(both.sign(LabControl::K), 1, "contrast has one convention");
        assert_eq!(both.sign(LabControl::S), 1, "and so has saturation");
        assert_eq!(StepConvention::default().read(lab), lab);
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
        let mut lab = LabCorrection {
            m: 7,
            ..Default::default()
        };
        lab.step(LabControl::M, 4, FilmType::C41);
        lab.step(LabControl::M, -4, FilmType::C41);
        assert_eq!(
            lab,
            LabCorrection {
                m: 7,
                ..Default::default()
            }
        );
    }

    #[test]
    fn bw_ignores_color_steps() {
        let mut lab = LabCorrection::default();
        assert!(!lab.step(LabControl::C, 3, FilmType::Bw));
        assert!(!lab.step(LabControl::M, 3, FilmType::Bw));
        assert!(!lab.step(LabControl::Y, 3, FilmType::Bw));
        assert!(!lab.step(LabControl::S, 3, FilmType::Bw), "saturation too");
        assert!(lab.step(LabControl::D, 1, FilmType::Bw));
        assert!(!lab.is_zero() && lab.c == 0 && lab.m == 0 && lab.y == 0);
        // Even if colour values are present (e.g. roll switched from C-41),
        // the B&W offsets ignore them.
        let lab = LabCorrection {
            d: 1,
            c: 9,
            m: -9,
            y: 5,
            ..Default::default()
        };
        let o = lab.print_offsets(&LabConfig::default(), FilmType::Bw);
        assert_eq!(o, [0.05; 3]);
    }

    #[test]
    fn readout_format() {
        let lab = LabCorrection {
            d: 2,
            m: -1,
            y: 1,
            s: 3,
            ..Default::default()
        };
        assert_eq!(lab.readout(FilmType::C41), "D+2 C0 M-1 Y+1 K0 S+3");
        assert_eq!(lab.readout(FilmType::Bw), "D+2 K0");
    }

    #[test]
    fn saturation_steps_scale_saturation_down_to_grey() {
        let cfg = LabConfig::default();
        let at = |s| {
            LabCorrection {
                s,
                ..Default::default()
            }
            .saturation_factor(&cfg)
        };
        assert_eq!((at(0), at(4)), (1.0, 1.1));
        assert_eq!(at(-40), 0.0, "−40 is greyscale");
        assert_eq!(
            LabCorrection {
                s: -40,
                ..Default::default()
            }
            .saturation_factor(&LabConfig {
                step_saturation: 0.05,
                ..cfg
            }),
            0.0,
            "never below grey"
        );
        let mut lab = LabCorrection::default();
        for _ in 0..50 {
            lab.step(LabControl::S, 1, FilmType::C41);
        }
        assert_eq!(lab.s, 40);
    }
}
