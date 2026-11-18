//! Film formats (FR-LIB-04): how many frames a strip holds (§5.1), the
//! film they are on, and the frame's shape, which sets the default crop
//! aspect (FR-GEO-02) and the sleeve layout (FR-LIB-08).

use serde::{Deserialize, Serialize};

/// The film a format is shot on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum FilmSize {
    #[serde(rename = "35mm")]
    Mm35,
    #[serde(rename = "120")]
    Mm120,
}

/// Stored as `"35mm"`, `"half-frame"`, `"6x4.5"`, `"6x6"`, `"6x7"`, `"6x9"`,
/// or `{"other": n}` with the frames per strip.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum Format {
    #[default]
    #[serde(rename = "35mm")]
    Mm35,
    #[serde(rename = "half-frame")]
    HalfFrame,
    #[serde(rename = "6x4.5")]
    M645,
    #[serde(rename = "6x6")]
    M66,
    #[serde(rename = "6x7")]
    M67,
    #[serde(rename = "6x9")]
    M69,
    /// Any other format, with the frames per strip (§5.1: 6 unless set).
    #[serde(rename = "other")]
    Other(u32),
}

impl Format {
    /// Every named format, in the order the UI lists them.
    pub const NAMED: [Format; 6] = [
        Format::Mm35,
        Format::HalfFrame,
        Format::M645,
        Format::M66,
        Format::M67,
        Format::M69,
    ];

    /// Frames per strip, as cut for a binder sleeve (§5.1).
    pub fn frames_per_strip(self) -> u32 {
        match self {
            Format::Mm35 => 6,
            Format::HalfFrame => 12,
            Format::M645 => 4,
            Format::M66 | Format::M67 => 3,
            Format::M69 => 2,
            Format::Other(n) => n.max(1),
        }
    }

    pub fn film_size(self) -> Option<FilmSize> {
        match self {
            Format::Mm35 | Format::HalfFrame => Some(FilmSize::Mm35),
            Format::M645 | Format::M66 | Format::M67 | Format::M69 => Some(FilmSize::Mm120),
            Format::Other(_) => None,
        }
    }

    /// Nominal frame size in mm, `[across, along]` the strip as it lies in
    /// a horizontal strip: 36 × 24 for 35mm, and 41.5 × 56 for 6×4.5,
    /// whose frames stand upright on 120 film.
    pub fn frame_mm(self) -> Option<[f32; 2]> {
        match self {
            Format::Mm35 => Some([36.0, 24.0]),
            Format::HalfFrame => Some([18.0, 24.0]),
            Format::M645 => Some([41.5, 56.0]),
            Format::M66 => Some([56.0, 56.0]),
            Format::M67 => Some([69.5, 56.0]),
            Format::M69 => Some([84.0, 56.0]),
            Format::Other(_) => None,
        }
    }

    /// Width over height of a frame in a horizontal strip.
    pub fn aspect(self) -> Option<f32> {
        self.frame_mm().map(|[w, h]| w / h)
    }

    /// 35mm film has sprocket holes along both edges; 120 has a plain edge.
    pub fn has_sprockets(self) -> bool {
        self.film_size() == Some(FilmSize::Mm35)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_lengths_match_spec_5_1() {
        let per: Vec<u32> = Format::NAMED.iter().map(|f| f.frames_per_strip()).collect();
        assert_eq!(per, [6, 12, 4, 3, 3, 2]);
        assert_eq!(Format::Other(8).frames_per_strip(), 8);
        assert_eq!(
            Format::Other(0).frames_per_strip(),
            1,
            "a strip always holds a frame"
        );
    }

    #[test]
    fn stored_names() {
        let names: Vec<String> = Format::NAMED
            .iter()
            .map(|f| serde_json::to_string(f).unwrap())
            .collect();
        assert_eq!(
            names,
            [
                "\"35mm\"",
                "\"half-frame\"",
                "\"6x4.5\"",
                "\"6x6\"",
                "\"6x7\"",
                "\"6x9\""
            ]
        );
        assert_eq!(
            serde_json::to_string(&Format::Other(5)).unwrap(),
            r#"{"other":5}"#
        );
        assert_eq!(
            serde_json::from_str::<Format>(r#"{"other":5}"#).unwrap(),
            Format::Other(5)
        );
    }

    #[test]
    fn shapes() {
        assert_eq!(Format::Mm35.aspect(), Some(1.5));
        assert_eq!(Format::M66.aspect(), Some(1.0));
        assert!(
            Format::M645.aspect().unwrap() < 1.0,
            "6×4.5 frames stand upright on the strip"
        );
        assert!(
            Format::Mm35.has_sprockets()
                && Format::HalfFrame.has_sprockets()
                && !Format::M67.has_sprockets()
        );
        assert_eq!(Format::Other(6).aspect(), None);
    }
}
