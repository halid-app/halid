//! A roll: the physical film, and its metadata (FR-LIB-03…06, §9.6).

use serde::{Deserialize, Serialize};

use super::date::Date;
use super::format::Format;
use super::ids::{RollId, ScanId, VariantId};
use super::stock::Stock;

/// When the roll was shot (FR-LIB-05): a single day (`start` only) or a
/// range. Both are optional.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ShotDates {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub start: Option<Date>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub end: Option<Date>,
}

impl ShotDates {
    /// Shot dates from two optional days, put in order: an end before the
    /// start swaps the two, and an end alone becomes the start.
    pub fn new(start: Option<Date>, end: Option<Date>) -> Self {
        match (start, end) {
            (Some(s), Some(e)) if e < s => Self {
                start: Some(e),
                end: Some(s),
            },
            (Some(s), Some(e)) if e == s => Self {
                start: Some(s),
                end: None,
            },
            (None, Some(e)) => Self {
                start: Some(e),
                end: None,
            },
            _ => Self { start, end },
        }
    }

    /// Shot on one day (or not dated at all).
    pub fn is_single_day(&self) -> bool {
        self.end.is_none()
    }
}

/// A roll's metadata. The library index holds the working copy, and every
/// scan folder carries a copy in its `scan.json` (FR-LIB-12).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct RollMeta {
    pub id: RollId,
    /// Defaults to the stock plus the shot date, e.g. "Portra 400 · Aug 2026"
    /// (FR-LIB-06); editable.
    pub name: String,
    #[serde(default)]
    pub stock: Option<Stock>,
    #[serde(default)]
    pub format: Format,
    #[serde(default)]
    pub shot: ShotDates,
    /// Order among the rolls shot on the same day, from 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub seq: Option<u32>,
    /// The film camera and lens (FR-LIB-06), not the scanning camera.
    #[serde(default)]
    pub camera: String,
    #[serde(default)]
    pub lens: String,
    #[serde(default)]
    pub notes: String,
}

impl RollMeta {
    pub fn new(id: RollId, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            stock: None,
            format: Format::default(),
            shot: ShotDates::default(),
            seq: None,
            camera: String::new(),
            lens: String::new(),
            notes: String::new(),
        }
    }
}

/// The scan and variant that represent a roll (FR-VER-03).
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Pick {
    pub scan: ScanId,
    pub variant: VariantId,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(s: &str) -> Date {
        s.parse().unwrap()
    }

    #[test]
    fn shot_dates_are_put_in_order() {
        let (a, b) = (day("2026-08-12"), day("2026-08-19"));
        assert_eq!(
            ShotDates::new(Some(b), Some(a)),
            ShotDates {
                start: Some(a),
                end: Some(b)
            }
        );
        assert_eq!(
            ShotDates::new(None, Some(b)),
            ShotDates {
                start: Some(b),
                end: None
            }
        );
        assert_eq!(
            ShotDates::new(Some(a), Some(a)),
            ShotDates {
                start: Some(a),
                end: None
            }
        );
        assert!(ShotDates::new(Some(a), None).is_single_day());
        assert!(!ShotDates::new(Some(a), Some(b)).is_single_day());
    }

    #[test]
    fn minimal_metadata_parses_with_defaults() {
        let m: RollMeta =
            serde_json::from_str(r#"{"id": "r-81d0e4", "name": "Portra 400 · Aug 2026"}"#).unwrap();
        assert_eq!(m, RollMeta::new("r-81d0e4".into(), "Portra 400 · Aug 2026"));
        let json = serde_json::to_string(&m).unwrap();
        assert!(
            json.contains(r#""shot":{}"#) && !json.contains("seq"),
            "{json}"
        );
    }
}
