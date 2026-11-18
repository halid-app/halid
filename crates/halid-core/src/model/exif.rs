//! What an export copies from a frame's RAW file into its EXIF (FR-EXP-07):
//! the scanning camera, its lens and the scan's exposure. Nothing else: no
//! serial numbers, no owner, no GPS. [`Exposure`] is the scan's exposure as
//! an import compares it across a roll's frames (FR-IMP-10).

use serde::{Deserialize, Serialize};

use super::DateTime;

/// An EXIF rational, as the RAW file has it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fraction {
    pub num: u32,
    pub den: u32,
}

/// The scanning camera's EXIF, read from a frame's RAW file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ScanExif {
    pub make: String,
    pub model: String,
    pub lens_make: Option<String>,
    pub lens_model: Option<String>,
    pub exposure_time: Option<Fraction>,
    pub f_number: Option<Fraction>,
    pub iso: Option<u16>,
    pub focal_length: Option<Fraction>,
    /// When the frame was scanned (EXIF `DateTimeOriginal`).
    pub scanned: Option<DateTime>,
    /// Its offset from UTC, as EXIF writes it (`+02:00`).
    pub offset: Option<String>,
}

/// What the scanning camera let in for a capture, as its EXIF records it:
/// the settings an import compares across a roll's frames (FR-IMP-10). An
/// export copies the exact rationals instead ([`ScanExif`]).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Exposure {
    /// The exposure time, in seconds.
    pub time: f32,
    /// The f-number; none when the lens doesn't tell the camera, as a
    /// manual or adapted one doesn't.
    pub aperture: Option<f32>,
    /// The ISO speed, when recorded.
    pub iso: Option<u32>,
}

impl Exposure {
    /// Each setting in stops, the time's, the aperture's and the ISO
    /// speed's, the last two when recorded: one more in any of them makes
    /// the capture twice as bright.
    pub fn stops(&self) -> [Option<f32>; 3] {
        [
            Some(self.time.log2()),
            self.aperture.map(|n| -2.0 * n.log2()),
            self.iso.map(|iso| (iso as f32).log2()),
        ]
    }
}
