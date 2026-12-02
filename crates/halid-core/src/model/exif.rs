//! An export copies only the scanning camera, lens and exposure: no serial or GPS (FR-EXP-07).

use serde::{Deserialize, Serialize};

use super::DateTime;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fraction {
    pub num: u32,
    pub den: u32,
}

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
    /// EXIF `DateTimeOriginal`.
    pub scanned: Option<DateTime>,
    /// As EXIF writes it: `+02:00`.
    pub offset: Option<String>,
}

/// A capture's exposure, as an import compares it across a roll (FR-IMP-10).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Exposure {
    /// Seconds.
    pub time: f32,
    /// None when the lens doesn't tell the camera, as a manual or adapted one doesn't.
    pub aperture: Option<f32>,
    pub iso: Option<u32>,
}

impl Exposure {
    /// Time, aperture and ISO in stops: one more in any of them doubles the capture's brightness.
    pub fn stops(&self) -> [Option<f32>; 3] {
        [
            Some(self.time.log2()),
            self.aperture.map(|n| -2.0 * n.log2()),
            self.iso.map(|iso| (iso as f32).log2()),
        ]
    }
}
