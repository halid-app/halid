//! What a roll's film camera and lens fields offer as you type (FR-LIB-06):
//! the ones on the library's rolls, most recent first, never made up. A lens
//! comes first when it was used with the camera typed. Names are told apart
//! as the library's camera filter tells them ([`query::fold`]): "Café" and
//! "cafe " are one.

use halid_core::model::{RollEntry, RollId};
use serde::{Deserialize, Serialize};

use crate::query;

#[cfg(feature = "ts")]
use ts_rs::TS;

/// How many a field offers at once.
const SHOWN: usize = 6;

/// From this many letters typed, a name one letter off is offered too:
/// "Leice" finds "Leica M4-P".
const NEAR_FROM: usize = 4;

/// The field that offers names.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum NameField {
    Camera,
    /// The lenses used with `camera`, as typed, come first.
    Lens {
        camera: String,
    },
}

/// What `field` offers for `typed`, from `rolls` but `except` (the roll
/// being edited): each name that contains it, then each one letter off it
/// so far, the typed name itself aside.
pub fn suggest(
    rolls: &[RollEntry],
    except: Option<&RollId>,
    field: &NameField,
    typed: &str,
) -> Vec<String> {
    let mut latest: Vec<&RollEntry> = rolls
        .iter()
        .filter(|r| Some(&r.meta.id) != except)
        .collect();
    // The latest shot first; those without dates last, as the library has them.
    latest.sort_by_key(|r| std::cmp::Reverse(r.meta.shot.start));
    let names = match field {
        NameField::Camera => distinct(latest.iter().map(|r| r.meta.camera.as_str())),
        NameField::Lens { camera } => {
            let camera = key(camera);
            let with_it = latest
                .iter()
                .filter(|r| !camera.is_empty() && key(&r.meta.camera) == camera);
            distinct(with_it.chain(&latest).map(|r| r.meta.lens.as_str()))
        }
    };
    offered(&names, typed)
}

/// A name as names are told apart: its ends trimmed, folded.
fn key(name: &str) -> Vec<char> {
    query::fold(name.trim()).chars().collect()
}

/// Each name once, as it was first written, in order; none empty.
fn distinct<'a>(names: impl Iterator<Item = &'a str>) -> Vec<&'a str> {
    let mut seen = Vec::new();
    names
        .filter(|n| {
            let k = key(n);
            let new = !k.is_empty() && !seen.contains(&k);
            if new {
                seen.push(k);
            }
            new
        })
        .collect()
}

fn offered(names: &[&str], typed: &str) -> Vec<String> {
    let typed = key(typed);
    let others: Vec<(&str, Vec<char>)> = names
        .iter()
        .map(|n| (*n, key(n)))
        .filter(|(_, k)| *k != typed)
        .collect();
    let containing = |k: &[char]| typed.is_empty() || k.windows(typed.len()).any(|w| w == typed);
    let near = |k: &[char]| {
        typed.len() >= NEAR_FROM
            && [typed.len() - 1, typed.len(), typed.len() + 1]
                .iter()
                .any(|&n| one_off(&k[..n.min(k.len())], &typed))
    };
    let first = others.iter().filter(|(_, k)| containing(k));
    let then = others.iter().filter(|(_, k)| !containing(k) && near(k));
    first
        .chain(then)
        .take(SHOWN)
        .map(|(n, _)| (*n).to_owned())
        .collect()
}

/// Whether `a` and `b` are at most one letter apart: one changed, added or
/// left out.
fn one_off(a: &[char], b: &[char]) -> bool {
    if a.len().abs_diff(b.len()) > 1 {
        return false;
    }
    let i = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    // After the first difference the rest is the same, past the letter
    // changed, added or left out.
    let skip = |s: &[char], other: &[char]| i + usize::from(s.len() >= other.len());
    a.get(skip(a, b)..).unwrap_or_default() == b.get(skip(b, a)..).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use halid_core::model::{RollMeta, ShotDates};

    use super::*;

    fn roll(id: &str, camera: &str, lens: &str, start: Option<&str>) -> RollEntry {
        let mut meta = RollMeta::new(id.into(), "x");
        meta.camera = camera.into();
        meta.lens = lens.into();
        meta.shot = ShotDates {
            start: start.map(|s| s.parse().unwrap()),
            end: None,
        };
        RollEntry {
            meta,
            scans: Vec::new(),
            pick: None,
        }
    }

    fn rolls() -> Vec<RollEntry> {
        vec![
            roll("a", "Nikon FM2", "Nikkor 50mm f/1.8", Some("2026-08-12")),
            roll("b", "Leica M6", "Summicron 35mm", Some("2026-09-05")),
            roll("c", "nikon fm2", "Nikkor 28mm f/2.8", Some("2026-07-01")),
            roll("d", "", "", Some("2026-09-30")),
            roll("e", "Hasselblad 500C/M", "Planar 80mm", None),
        ]
    }

    fn cameras(typed: &str) -> Vec<String> {
        suggest(&rolls(), None, &NameField::Camera, typed)
    }

    fn named(names: &[&str], typed: &str) -> Vec<String> {
        offered(names, typed)
    }

    #[test]
    fn offers_the_cameras_on_earlier_rolls_most_recent_first_each_once() {
        assert_eq!(cameras(""), ["Leica M6", "Nikon FM2", "Hasselblad 500C/M"]);
        assert!(suggest(&[], None, &NameField::Camera, "").is_empty());
        assert_eq!(
            suggest(&rolls(), Some(&"b".into()), &NameField::Camera, ""),
            ["Nikon FM2", "Hasselblad 500C/M"],
            "the roll being edited is left out"
        );
    }

    #[test]
    fn offers_the_lenses_used_with_the_camera_typed_first() {
        let lenses = |camera: &str| {
            suggest(
                &rolls(),
                None,
                &NameField::Lens {
                    camera: camera.into(),
                },
                "",
            )
        };
        assert_eq!(
            lenses("Nikon FM2"),
            [
                "Nikkor 50mm f/1.8",
                "Nikkor 28mm f/2.8",
                "Summicron 35mm",
                "Planar 80mm"
            ]
        );
        assert_eq!(
            lenses(""),
            [
                "Summicron 35mm",
                "Nikkor 50mm f/1.8",
                "Nikkor 28mm f/2.8",
                "Planar 80mm"
            ]
        );
    }

    #[test]
    fn narrows_to_whats_typed_anywhere_in_the_name_never_what_is_there() {
        assert_eq!(cameras("ni"), ["Nikon FM2"]);
        assert_eq!(cameras("m"), ["Leica M6", "Nikon FM2", "Hasselblad 500C/M"]);
        assert!(cameras("Leica M6").is_empty());
        assert_eq!(cameras("").len(), 3);
    }

    #[test]
    fn offers_a_name_one_letter_off_after_the_ones_that_contain_it() {
        let names = ["Leica M4-P", "Nikon FM2", "Leica M6"];
        assert_eq!(named(&names, "Leice"), ["Leica M4-P", "Leica M6"]);
        assert_eq!(named(&names, "Leice M4-P"), ["Leica M4-P"]);
        assert_eq!(named(&names, "Leca M4-P"), ["Leica M4-P"]);
        assert_eq!(named(&names, "Leiica M6"), ["Leica M6"]);
        assert_eq!(named(&names, "Nixon"), ["Nikon FM2"]);
        assert!(named(&names, "Mamiya").is_empty());
        // Too short to tell a slip from another name.
        assert!(named(&names, "Lec").is_empty());
    }

    /// #357: the suggestions told names apart by case and spaces only, and
    /// the library's camera filter by accents too.
    #[test]
    fn names_are_one_whatever_their_accents() {
        let rolls = [
            roll("a", "Rolleiflex Café", "", Some("2026-08-12")),
            roll("b", "rolleiflex cafe ", "", Some("2026-07-12")),
        ];
        assert_eq!(
            suggest(&rolls, None, &NameField::Camera, ""),
            ["Rolleiflex Café"]
        );
        assert_eq!(
            suggest(&rolls, None, &NameField::Camera, "cafe"),
            ["Rolleiflex Café"]
        );
        assert!(suggest(&rolls, None, &NameField::Camera, "Rolleiflex Cafe").is_empty());
    }
}
