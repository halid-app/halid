//! The exposure verdict (§5.1): what a render's tone says, and the steps to try.

use halid_core::{LabControl, StepConvention};
use serde::{Deserialize, Serialize};

use crate::contract::{Direction, RenderStats};

#[cfg(feature = "ts")]
use ts_rs::TS;

/// More than this share of pixels at one end clips there.
const CLIP: f32 = 0.03;
/// A mean tone further than this from middle grey, in EV, looks dark or bright.
const EV_LIMIT: f32 = 0.7;

/// In the order they're checked: the first that holds is the verdict.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub enum Tone {
    ShadowsClipping,
    HighlightsClipping,
    Dark,
    Bright,
    Balanced,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub enum StepEffect {
    Lighter,
    Darker,
    LessContrast,
}

/// A step to try, in the user's convention (FR-LAB-05): the UI names its key from the key map.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct Remedy {
    pub control: LabControl,
    pub direction: Direction,
    pub effect: StepEffect,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct Verdict {
    pub tone: Tone,
    /// Each end clips: the histogram's pips.
    pub clips_low: bool,
    pub clips_high: bool,
    /// The likeliest first; none when balanced.
    pub remedies: Vec<Remedy>,
}

impl Tone {
    fn remedies(self) -> &'static [StepEffect] {
        match self {
            Tone::ShadowsClipping => &[StepEffect::Lighter, StepEffect::LessContrast],
            Tone::HighlightsClipping => &[StepEffect::Darker, StepEffect::LessContrast],
            Tone::Dark => &[StepEffect::Lighter],
            Tone::Bright => &[StepEffect::Darker],
            Tone::Balanced => &[],
        }
    }
}

impl StepEffect {
    /// In print density: `+D` darkens.
    fn step(self) -> (LabControl, Direction) {
        match self {
            StepEffect::Lighter => (LabControl::D, Direction::Decrease),
            StepEffect::Darker => (LabControl::D, Direction::Increase),
            StepEffect::LessContrast => (LabControl::K, Direction::Decrease),
        }
    }
}

impl Verdict {
    pub fn of(stats: &RenderStats, convention: &StepConvention) -> Self {
        let clips_low = stats.clip_low > CLIP;
        let clips_high = stats.clip_high > CLIP;
        let tone = if clips_low {
            Tone::ShadowsClipping
        } else if clips_high {
            Tone::HighlightsClipping
        } else if stats.ev < -EV_LIMIT {
            Tone::Dark
        } else if stats.ev > EV_LIMIT {
            Tone::Bright
        } else {
            Tone::Balanced
        };
        let remedies = tone
            .remedies()
            .iter()
            .map(|&effect| {
                let (control, direction) = effect.step();
                let direction = match (convention.sign(control) < 0, direction) {
                    (false, d) => d,
                    (true, Direction::Increase) => Direction::Decrease,
                    (true, Direction::Decrease) => Direction::Increase,
                };
                Remedy {
                    control,
                    direction,
                    effect,
                }
            })
            .collect();
        Self {
            tone,
            clips_low,
            clips_high,
            remedies,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stats(clip_low: f32, clip_high: f32, ev: f32) -> RenderStats {
        RenderStats {
            histogram: Vec::new(),
            clip_low,
            clip_high,
            ev,
            levels: None,
            points: None,
            density: Vec::new(),
        }
    }

    const PRINT: StepConvention = StepConvention {
        coarse_multiplier: 4,
        invert_density: false,
        invert_color: false,
    };

    fn tone(s: RenderStats) -> Tone {
        Verdict::of(&s, &PRINT).tone
    }

    #[test]
    fn checks_shadows_highlights_dark_bright_then_balanced() {
        assert_eq!(tone(stats(0.034, 0.2, -2.0)), Tone::ShadowsClipping);
        assert_eq!(tone(stats(0.0, 0.05, 2.0)), Tone::HighlightsClipping);
        assert_eq!(tone(stats(0.0, 0.0, -0.9)), Tone::Dark);
        assert_eq!(tone(stats(0.0, 0.0, 0.8)), Tone::Bright);
        assert_eq!(tone(stats(0.0, 0.0, -0.3)), Tone::Balanced);
    }

    #[test]
    fn three_percent_and_seven_tenths_of_a_stop_are_not_flagged() {
        assert_eq!(tone(stats(0.03, 0.03, 0.7)), Tone::Balanced);
        assert_eq!(tone(stats(0.0, 0.0, -0.7)), Tone::Balanced);
        let v = Verdict::of(&stats(0.034, 0.05, 0.0), &PRINT);
        assert!(v.clips_low && v.clips_high);
    }

    #[test]
    fn remedies_follow_the_density_convention() {
        let v = Verdict::of(&stats(0.05, 0.0, 0.0), &PRINT);
        let lighter = |direction| Remedy {
            control: LabControl::D,
            direction,
            effect: StepEffect::Lighter,
        };
        let less_contrast = Remedy {
            control: LabControl::K,
            direction: Direction::Decrease,
            effect: StepEffect::LessContrast,
        };
        assert_eq!(v.remedies, [lighter(Direction::Decrease), less_contrast]);
        let inverted = StepConvention {
            invert_density: true,
            ..PRINT
        };
        let v = Verdict::of(&stats(0.05, 0.0, 0.0), &inverted);
        assert_eq!(v.remedies, [lighter(Direction::Increase), less_contrast]);
        assert!(Verdict::of(&stats(0.0, 0.0, 0.0), &PRINT)
            .remedies
            .is_empty());
    }
}
