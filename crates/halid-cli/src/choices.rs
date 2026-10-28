//! The choices of the model's enums, as the command line spells them: the
//! flags', and the golden manifest's.

use clap::ValueEnum;
use halid_core::geometry::Perspective;
use halid_core::model::{ExportFormat, IfExists, LevelsMode};
use halid_core::{BwSource, FilmType, OutputSpace};
use halid_io::TiffCompression;

/// Each enum the command line spells, its choices, and the model's value
/// for each.
macro_rules! choices {
    ($($cli:ident => $model:ty { $($(#[$doc:meta])* $name:ident => $value:expr),+ $(,)? })+) => {$(
        #[derive(Clone, Copy, ValueEnum)]
        pub enum $cli { $($(#[$doc])* $name),+ }

        impl From<$cli> for $model {
            fn from(c: $cli) -> Self {
                match c { $($cli::$name => $value),+ }
            }
        }
    )+};
}

choices! {
    Film => FilmType { C41 => FilmType::C41, Bw => FilmType::Bw }
    Levels => LevelsMode {
        /// Roll-wide auto levels (FR-LVL-01).
        Roll => LevelsMode::Roll,
        /// Per-frame auto levels (FR-LVL-02).
        Frame => LevelsMode::Frame,
    }
    Space => OutputSpace { Srgb => OutputSpace::Srgb, Adobergb => OutputSpace::AdobeRgb, Prophoto => OutputSpace::ProPhoto }
    PerspectiveArg => Perspective { Auto => Perspective::Auto, Off => Perspective::Off }
    BwChannel => BwSource { Luminance => BwSource::Luminance, R => BwSource::R, G => BwSource::G, B => BwSource::B }
    Format => ExportFormat {
        /// 16-bit TIFF.
        Tiff => ExportFormat::Tiff16,
        /// 8-bit JPEG (dithered).
        Jpeg => ExportFormat::Jpeg,
    }
    Compression => TiffCompression { Deflate => TiffCompression::Deflate, None => TiffCompression::None }
    IfExistsArg => IfExists { KeepBoth => IfExists::KeepBoth, Skip => IfExists::Skip, Replace => IfExists::Replace }
}
