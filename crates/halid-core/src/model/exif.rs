//! What an export copies from a frame's RAW file into its EXIF (FR-EXP-07):
//! the scanning camera, its lens and the scan's exposure. Nothing else: no
//! serial numbers, no owner, no GPS.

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
