//! What an export of a variant includes, and what stops it: the export guard (FR-LAB-12).

use std::path::PathBuf;

use halid_core::model::{ExportSettings, FrameId, FrameState, RollId, ScanId, VariantId};
use serde::{Deserialize, Serialize};

#[cfg(feature = "ts")]
use ts_rs::TS;

use crate::template::{NamePreview, TemplateError};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ExportScope {
    Roll,
    Frame {
        frame: FrameId,
    },
    /// The selection (FR-ROLL-03), whatever the frames' states.
    Frames {
        frames: Vec<FrameId>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ExportOffer {
    /// The accepted frames.
    Accepted,
    /// Every frame that isn't skipped (FR-LAB-08).
    NotSkipped,
    /// Every frame, skipped ones included.
    All,
    /// This frame, even a skipped one.
    Frame {
        frame: FrameId,
    },
    /// These frames, in frame order.
    Frames {
        frames: Vec<FrameId>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct Offer {
    pub offer: ExportOffer,
    pub count: u32,
    /// Its files already in the destination: what happens to them is the settings' `if_exists`.
    pub existing: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub enum ExportNote {
    /// No frames are accepted yet: every frame that isn't skipped is offered first.
    NoneAccepted,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ExportBlock {
    Offline,
    NotAnalysed,
    Template {
        error: TemplateError,
    },
    NoFolder,
    NotWritable {
        folder: PathBuf,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct ExportPlan {
    pub roll: RollId,
    pub scan: ScanId,
    pub scan_number: u32,
    pub variant: VariantId,
    pub variant_name: String,
    pub pick: bool,
    pub scope: ExportScope,
    /// The frames by state, as frame numbers.
    pub accepted: Vec<u32>,
    pub corrected: Vec<u32>,
    pub auto: Vec<u32>,
    pub skipped: Vec<u32>,
    /// The main one first; empty when there's nothing to export.
    pub offers: Vec<Offer>,
    pub note: Option<ExportNote>,
    pub settings: ExportSettings,
    pub greyscale: bool,
    /// None while no folder is chosen.
    pub destination: Option<PathBuf>,
    /// The main offer's file names, folders and extension included; empty when the template fails.
    pub names: Vec<String>,
    /// The first name, as the file name field shows it; none for a scan without frames.
    pub preview: Option<NamePreview>,
    pub blocked: Option<ExportBlock>,
}

/// The guard (FR-LAB-12): skipped frames go only with "all" or by themselves.
pub fn offers(
    states: &[(FrameId, FrameState)],
    scope: &ExportScope,
) -> (Vec<Offer>, Option<ExportNote>) {
    match scope {
        ExportScope::Frame { frame } => {
            return (
                vec![Offer {
                    offer: ExportOffer::Frame {
                        frame: frame.clone(),
                    },
                    count: 1,
                    existing: 0,
                }],
                None,
            )
        }
        ExportScope::Frames { frames } => {
            let offer = ExportOffer::Frames {
                frames: frames.clone(),
            };
            let count = frames_of(&offer, states).len() as u32;
            return (
                if count == 0 {
                    Vec::new()
                } else {
                    vec![Offer {
                        offer,
                        count,
                        existing: 0,
                    }]
                },
                None,
            );
        }
        ExportScope::Roll => {}
    }
    let count = |offer: ExportOffer| Offer {
        count: frames_of(&offer, states).len() as u32,
        offer,
        existing: 0,
    };
    let [accepted, not_skipped, all] = [
        ExportOffer::Accepted,
        ExportOffer::NotSkipped,
        ExportOffer::All,
    ]
    .map(count);
    let note = (accepted.count == 0 && all.count > 0).then_some(ExportNote::NoneAccepted);
    // With no frame skipped, every frame is "all".
    let wider = if not_skipped.count == all.count {
        vec![all]
    } else {
        vec![not_skipped, all]
    };
    // Each takes in more than the one before it.
    let mut offers: Vec<Offer> = Vec::new();
    for o in std::iter::once(accepted).chain(wider) {
        if o.count > offers.last().map_or(0, |l| l.count) {
            offers.push(o);
        }
    }
    (offers, note)
}

pub fn frames_of(offer: &ExportOffer, states: &[(FrameId, FrameState)]) -> Vec<FrameId> {
    let take = |want: fn(FrameState) -> bool| {
        states
            .iter()
            .filter(|(_, s)| want(*s))
            .map(|(f, _)| f.clone())
            .collect()
    };
    match offer {
        ExportOffer::Accepted => take(|s| s == FrameState::Accepted),
        ExportOffer::NotSkipped => take(|s| s != FrameState::Skipped),
        ExportOffer::All => take(|_| true),
        ExportOffer::Frame { frame } => states
            .iter()
            .filter(|(f, _)| f == frame)
            .map(|(f, _)| f.clone())
            .collect(),
        ExportOffer::Frames { frames } => states
            .iter()
            .filter(|(f, _)| frames.contains(f))
            .map(|(f, _)| f.clone())
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use FrameState::*;

    fn roll(states: &[FrameState]) -> Vec<(FrameId, FrameState)> {
        states
            .iter()
            .enumerate()
            .map(|(i, s)| (FrameId::for_index(i as u32 + 1), *s))
            .collect()
    }

    fn counts(o: &[Offer]) -> Vec<(ExportOffer, u32)> {
        o.iter().map(|o| (o.offer.clone(), o.count)).collect()
    }

    #[test]
    fn some_accepted_offers_them_then_the_frames_not_skipped_then_all() {
        let (o, note) = offers(
            &roll(&[Accepted, Corrected, Auto, Skipped, Accepted]),
            &ExportScope::Roll,
        );
        assert_eq!(
            counts(&o),
            [
                (ExportOffer::Accepted, 2),
                (ExportOffer::NotSkipped, 4),
                (ExportOffer::All, 5)
            ]
        );
        assert_eq!(note, None);
    }

    #[test]
    fn with_none_skipped_every_frame_is_all() {
        let (o, note) = offers(&roll(&[Accepted, Corrected, Auto]), &ExportScope::Roll);
        assert_eq!(
            (counts(&o), note),
            (
                vec![(ExportOffer::Accepted, 1), (ExportOffer::All, 3)],
                None
            )
        );
    }

    #[test]
    fn a_skipped_frame_is_only_in_all() {
        let (o, note) = offers(&roll(&[Accepted, Skipped, Accepted]), &ExportScope::Roll);
        assert_eq!(
            (counts(&o), note),
            (
                vec![(ExportOffer::Accepted, 2), (ExportOffer::All, 3)],
                None
            ),
            "the frames not skipped are the accepted ones"
        );
    }

    #[test]
    fn all_accepted_offers_them_alone() {
        let (o, note) = offers(&roll(&[Accepted, Accepted]), &ExportScope::Roll);
        assert_eq!((counts(&o), note), (vec![(ExportOffer::Accepted, 2)], None));
    }

    #[test]
    fn none_accepted_offers_the_frames_not_skipped_first() {
        let (o, note) = offers(&roll(&[Corrected, Skipped, Auto]), &ExportScope::Roll);
        assert_eq!(
            (counts(&o), note),
            (
                vec![(ExportOffer::NotSkipped, 2), (ExportOffer::All, 3)],
                Some(ExportNote::NoneAccepted)
            )
        );
        let (o, _) = offers(&roll(&[Corrected, Auto]), &ExportScope::Roll);
        assert_eq!(counts(&o), [(ExportOffer::All, 2)], "none skipped");
    }

    #[test]
    fn every_frame_skipped_still_offers_all() {
        let (o, note) = offers(&roll(&[Skipped, Skipped]), &ExportScope::Roll);
        assert_eq!(
            (counts(&o), note),
            (vec![(ExportOffer::All, 2)], Some(ExportNote::NoneAccepted))
        );
    }

    #[test]
    fn one_frame_is_exported_even_when_skipped() {
        let states = roll(&[Accepted, Skipped]);
        let frame = FrameId::for_index(2);
        let (o, note) = offers(
            &states,
            &ExportScope::Frame {
                frame: frame.clone(),
            },
        );
        assert_eq!(
            (counts(&o), note),
            (
                vec![(
                    ExportOffer::Frame {
                        frame: frame.clone()
                    },
                    1
                )],
                None
            )
        );
        assert_eq!(
            frames_of(
                &ExportOffer::Frame {
                    frame: frame.clone()
                },
                &states
            ),
            [frame]
        );
    }

    #[test]
    fn chosen_frames_are_offered_in_frame_order_skipped_or_not() {
        let states = roll(&[Auto, Skipped, Accepted]);
        let chosen = vec![
            FrameId::for_index(3),
            FrameId::for_index(2),
            FrameId::for_index(9),
        ];
        let (o, note) = offers(
            &states,
            &ExportScope::Frames {
                frames: chosen.clone(),
            },
        );
        assert_eq!(
            (counts(&o), note),
            (
                vec![(
                    ExportOffer::Frames {
                        frames: chosen.clone()
                    },
                    2
                )],
                None
            )
        );
        assert_eq!(
            frames_of(&ExportOffer::Frames { frames: chosen }, &states),
            [FrameId::for_index(2), FrameId::for_index(3)]
        );
        assert!(
            offers(&states, &ExportScope::Frames { frames: vec![] })
                .0
                .is_empty(),
            "nothing to export"
        );
    }

    #[test]
    fn an_offer_lists_its_frames_in_order() {
        let states = roll(&[Auto, Accepted, Skipped, Accepted, Corrected]);
        let ids = |v: &[u32]| v.iter().map(|&i| FrameId::for_index(i)).collect::<Vec<_>>();
        assert_eq!(frames_of(&ExportOffer::Accepted, &states), ids(&[2, 4]));
        assert_eq!(
            frames_of(&ExportOffer::NotSkipped, &states),
            ids(&[1, 2, 4, 5])
        );
        assert_eq!(frames_of(&ExportOffer::All, &states), ids(&[1, 2, 3, 4, 5]));
    }
}
