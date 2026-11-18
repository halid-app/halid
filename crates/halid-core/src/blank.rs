//! Frames with nothing on them (FR-LAB-19): a blank frame, at the film's
//! base, and fogged leader, dense all over; both all but flat. Told from a
//! frame's statistics inside its crop, its density above the base, so the
//! analysis can start them as skipped before the roll's base and levels are
//! pooled.
//!
//! A picture, even a thin one or a night sky with a few lights in it, has
//! some spread: the test reads the 0.1% and 99.9% quantiles, so a few
//! lights anywhere in the crop keep a frame.

use serde::{Deserialize, Serialize};

use crate::levels::FrameStats;

/// What the analysis found a frame to be.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum Blank {
    /// Unexposed: the film at its base.
    Unexposed,
    /// Light-struck all over: a roll's leader, or its end.
    Leader,
}

/// The density spread, 0.1% to 99.9%, a blank frame stays within in every
/// channel. Grain and what a flat-field leaves of the falloff are well
/// inside it; the thinnest picture of the test rolls spreads about 0.12–0.18.
pub const FLAT: f32 = 0.15;
/// Its median density above the base at most: unexposed.
pub const NEAR_BASE: f32 = 0.15;
/// Its median density above the base at least: fogged leader.
pub const DENSE: f32 = 0.6;

/// What a frame's statistics say it is, if it's blank.
pub fn blank(stats: &FrameStats) -> Option<Blank> {
    let mut median = f32::NEG_INFINITY;
    for h in &stats.channels {
        let (lo, mid, hi) = (h.quantile(0.001)?, h.quantile(0.5)?, h.quantile(0.999)?);
        if hi - lo > FLAT {
            return None;
        }
        median = median.max(mid);
    }
    if median <= NEAR_BASE {
        Some(Blank::Unexposed)
    } else if median >= DENSE {
        Some(Blank::Leader)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::levels::Histogram;

    /// Statistics of three channels, each these densities spread evenly from `lo` to `hi`.
    fn stats(lo: f32, hi: f32) -> FrameStats {
        let h = Histogram::of((0..=1000).map(|i| lo + (hi - lo) * i as f32 / 1000.0));
        FrameStats {
            channels: vec![h.clone(), h.clone(), h],
            samples: 3003,
            pixels: Vec::new(),
        }
    }

    #[test]
    fn a_flat_frame_at_the_base_is_blank_and_one_dense_all_over_is_leader() {
        assert_eq!(blank(&stats(-0.01, 0.01)), Some(Blank::Unexposed));
        assert_eq!(
            blank(&stats(0.05, 0.15)),
            Some(Blank::Unexposed),
            "a frame of night sky, a little above the base"
        );
        assert_eq!(blank(&stats(1.45, 1.55)), Some(Blank::Leader));
        assert_eq!(
            blank(&stats(0.75, 0.85)),
            Some(Blank::Leader),
            "fogged less"
        );
    }

    #[test]
    fn a_picture_is_never_blank_however_thin() {
        assert_eq!(blank(&stats(0.1, 0.3)), None, "a thin frame");
        assert_eq!(blank(&stats(0.3, 1.2)), None);
        assert_eq!(
            blank(&stats(0.3, 0.4)),
            None,
            "flat, but neither at the base nor dense: a grey wall"
        );
        // A night sky with lights: 0.5% of it dense.
        let mut night = Histogram::of((0..=1000).map(|i| i as f32 / 10_000.0));
        night.bins[Histogram::of([1.0])
            .bins
            .iter()
            .position(|&w| w > 0.0)
            .unwrap()] += 5.0;
        let s = FrameStats {
            channels: vec![night.clone(), night.clone(), night],
            samples: 3018,
            pixels: Vec::new(),
        };
        assert_eq!(blank(&s), None);
    }

    #[test]
    fn a_frame_without_statistics_is_not_blank() {
        assert_eq!(
            blank(&FrameStats {
                channels: vec![Histogram::default()],
                samples: 0,
                pixels: Vec::new()
            }),
            None
        );
    }
}
