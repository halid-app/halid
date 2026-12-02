//! The export settings are the user's, not a roll's: one set every export uses (§6.9).

use serde::{Deserialize, Serialize};

use crate::color::OutputSpace;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum ExportFormat {
    #[default]
    Tiff16,
    /// 8-bit.
    Jpeg,
}

impl ExportFormat {
    pub fn extension(self) -> &'static str {
        match self {
            ExportFormat::Tiff16 => "tif",
            ExportFormat::Jpeg => "jpg",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum TiffCompression {
    /// Lossless, with the horizontal predictor.
    #[default]
    Deflate,
    None,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum ExportSize {
    #[default]
    Full,
    /// The long edge at [`ExportSettings::long_edge`] pixels.
    LongEdge,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum Destination {
    /// A folder named `export` in the scan's folder, beside its RAW files.
    #[default]
    Beside,
    /// The one folder the user chose ([`ExportSettings::folder`]).
    Folder,
}

/// A file already there is never overwritten silently (FR-EXP-04).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum IfExists {
    /// The new file takes the next free `_2`, `_3`.
    #[default]
    KeepBoth,
    Skip,
    Replace,
}

pub const DEFAULT_TEMPLATE: &str = "{original}";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase", default)]
pub struct ExportSettings {
    pub format: ExportFormat,
    /// A TIFF's.
    pub compression: TiffCompression,
    /// A JPEG's, from 1 to 100.
    pub quality: u8,
    pub space: OutputSpace,
    pub size: ExportSize,
    /// In pixels, with [`ExportSize::LongEdge`].
    pub long_edge: u32,
    /// The roll's details and the scanning camera's (FR-EXP-07).
    pub metadata: bool,
    pub destination: Destination,
    /// With [`Destination::Folder`]; none until one is chosen.
    pub folder: Option<String>,
    /// Kept as typed; its errors are reported where it's used.
    pub template: String,
    pub if_exists: IfExists,
}

impl Default for ExportSettings {
    fn default() -> Self {
        Self {
            format: ExportFormat::default(),
            compression: TiffCompression::default(),
            quality: 92,
            space: OutputSpace::AdobeRgb,
            size: ExportSize::default(),
            long_edge: 3000,
            metadata: true,
            destination: Destination::default(),
            folder: None,
            template: DEFAULT_TEMPLATE.into(),
            if_exists: IfExists::default(),
        }
    }
}

/// Choosing one sets every setting; changing one afterwards leaves the preset as it was.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ExportPreset {
    /// Unique among the presets.
    pub name: String,
    pub settings: ExportSettings,
}

/// The part of the settings the files depend on: a job keeps the one it started with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct OutputSpec {
    pub format: ExportFormat,
    pub compression: TiffCompression,
    pub quality: u8,
    pub space: OutputSpace,
    /// None for full size; never enlarged.
    pub long_edge: Option<u32>,
}

impl ExportSettings {
    pub fn output(&self) -> OutputSpec {
        OutputSpec {
            format: self.format,
            compression: self.compression,
            quality: self.quality,
            space: self.space,
            long_edge: (self.size == ExportSize::LongEdge).then_some(self.long_edge),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Preferences;

    #[test]
    fn preferences_without_export_settings_take_the_defaults() {
        let p: Preferences = serde_json::from_str(r#"{"keys": "numpad"}"#).unwrap();
        assert_eq!(p.export, ExportSettings::default());
        let partial: ExportSettings =
            serde_json::from_str(r#"{"format": "jpeg", "quality": 80}"#).unwrap();
        assert_eq!(
            (partial.format, partial.quality, partial.template.as_str()),
            (ExportFormat::Jpeg, 80, "{original}")
        );
        assert!(
            partial.metadata,
            "files written before the setting carry metadata"
        );
    }

    #[test]
    fn export_settings_round_trip() {
        let s = ExportSettings {
            format: ExportFormat::Jpeg,
            compression: TiffCompression::None,
            quality: 85,
            space: OutputSpace::Srgb,
            size: ExportSize::LongEdge,
            long_edge: 2400,
            metadata: false,
            destination: Destination::Folder,
            folder: Some("/Users/eva/Pictures/film".into()),
            template: "{roll}_{frame:02}".into(),
            if_exists: IfExists::Skip,
        };
        let json = serde_json::to_string(&s).unwrap();
        assert!(
            json.contains(r#""size":"longEdge""#) && json.contains(r#""ifExists":"skip""#),
            "{json}"
        );
        assert_eq!(serde_json::from_str::<ExportSettings>(&json).unwrap(), s);
    }
}
