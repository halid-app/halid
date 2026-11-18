//! Exporting (§6.9, §9.3): what an export of a variant includes, and what
//! stops it. The export guard (FR-LAB-12) is a rule of the core: the
//! export dialog shows its plan ([`ExportPlan`]) and counts nothing itself.

use std::path::PathBuf;

use halid_core::model::{ExportSettings, FrameId, FrameState, RollId, ScanId, VariantId};
use serde::{Deserialize, Serialize};

#[cfg(feature = "ts")]
use ts_rs::TS;

use crate::template::{NamePreview, TemplateError};

/// What an export covers (FR-EXP-03): the whole roll, one frame, or
/// several (the selection, FR-ROLL-03).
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
    /// These frames, whatever their state: the selection, or `halid convert`'s,
    /// every frame that isn't skipped (it can't accept frames).
    Frames {
        frames: Vec<FrameId>,
    },
}

/// One of the export's choices (FR-LAB-12).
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
    /// Every frame, skipped ones included.
    All,
    /// This frame, even a skipped one.
    Frame { frame: FrameId },
    /// These frames, in frame order.
    Frames { frames: Vec<FrameId> },
}

/// An offer and how many frames it writes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct Offer {
    pub offer: ExportOffer,
    pub count: u32,
}

/// What the dialog says beside its offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub enum ExportNote {
    /// No frames are accepted yet: every frame is offered.
    NoneAccepted,
}

/// What stops an export, and the way on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ExportBlock {
    /// The scan's folder is missing (FR-LIB-11).
    Offline,
    /// The variant has no film base or levels yet.
    NotAnalysed,
    /// The file name template has an error (FR-EXP-04).
    Template { error: TemplateError },
    /// "A folder…" is the destination, and none is chosen (FR-EXP-10).
    NoFolder,
    /// The destination can't be written to: a read-only drive (FR-EXP-10).
    NotWritable { folder: PathBuf },
}

/// What exporting a variant, or one of its frames, would do (`plan_export`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct ExportPlan {
    pub roll: RollId,
    pub scan: ScanId,
    /// The scan's number in its roll.
    pub scan_number: u32,
    pub variant: VariantId,
    pub variant_name: String,
    /// Whether it is the roll's pick (FR-VER-03).
    pub pick: bool,
    pub scope: ExportScope,
    /// The frames by state, as frame numbers, in order.
    pub accepted: Vec<u32>,
    pub corrected: Vec<u32>,
    pub auto: Vec<u32>,
    pub skipped: Vec<u32>,
    /// The offers in order: the first is the main one. None when there's
    /// nothing to export.
    pub offers: Vec<Offer>,
    pub note: Option<ExportNote>,
    /// The settings it uses, and whether its files are greyscale (B&W).
    pub settings: ExportSettings,
    pub greyscale: bool,
    /// Where the files go, once known: none while no folder is chosen.
    pub destination: Option<PathBuf>,
    /// The main offer's file names, in order (folders and extension
    /// included), when the template works.
    pub names: Vec<String>,
    /// The first of them, as the file name field shows it: each token's
    /// value, and the name or what's wrong with the template. None for a
    /// scan without frames.
    pub preview: Option<NamePreview>,
    pub blocked: Option<ExportBlock>,
}

/// The guard (FR-LAB-12, FR-EXP-03): the offers for frames in these
/// states, the main one first, and what the dialog notes.
///
/// - Some accepted: those, and every frame when some aren't accepted.
/// - None accepted: every frame, noted.
/// - One frame: always it, skipped or not.
/// - Chosen frames: those of them the roll has.
///
/// Skipped frames are exported only by "all" or by themselves.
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
                    vec![Offer { offer, count }]
                },
                None,
            );
        }
        ExportScope::Roll => {}
    }
    let count = |offer: ExportOffer| Offer {
        count: frames_of(&offer, states).len() as u32,
        offer,
    };
    let (accepted, all) = (count(ExportOffer::Accepted), count(ExportOffer::All));
    match (accepted.count, all.count) {
        // A scan without frames.
        (_, 0) => (Vec::new(), None),
        (0, _) => (vec![all], Some(ExportNote::NoneAccepted)),
        (a, n) if a == n => (vec![accepted], None),
        _ => (vec![accepted, all], None),
    }
}

/// The frames an offer exports, in frame order.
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
    fn some_accepted_offers_them_and_all_when_others_are_open() {
        let (o, note) = offers(
            &roll(&[Accepted, Corrected, Auto, Skipped, Accepted]),
            &ExportScope::Roll,
        );
        assert_eq!(
            counts(&o),
            [(ExportOffer::Accepted, 2), (ExportOffer::All, 5)]
        );
        assert_eq!(note, None);
    }

    #[test]
    fn a_skipped_frame_is_in_all() {
        let (o, note) = offers(&roll(&[Accepted, Skipped, Accepted]), &ExportScope::Roll);
        assert_eq!(
            (counts(&o), note),
            (
                vec![(ExportOffer::Accepted, 2), (ExportOffer::All, 3)],
                None
            )
        );
    }

    #[test]
    fn all_accepted_offers_them_alone() {
        let (o, note) = offers(&roll(&[Accepted, Accepted]), &ExportScope::Roll);
        assert_eq!((counts(&o), note), (vec![(ExportOffer::Accepted, 2)], None));
    }

    #[test]
    fn none_accepted_offers_every_frame() {
        let (o, note) = offers(&roll(&[Corrected, Skipped, Auto]), &ExportScope::Roll);
        assert_eq!(
            (counts(&o), note),
            (vec![(ExportOffer::All, 3)], Some(ExportNote::NoneAccepted))
        );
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
        assert_eq!(frames_of(&ExportOffer::All, &states), ids(&[1, 2, 3, 4, 5]));
    }
}
