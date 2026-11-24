//! The choices of the model's enums, as the golden harness spells them: its
//! flags', and its manifest's.

use clap::ValueEnum;
use halid_core::model::LevelsMode;
use halid_core::OutputSpace;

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
    Levels => LevelsMode {
        /// Roll-wide auto levels (FR-LVL-01).
        Roll => LevelsMode::Roll,
        /// Per-frame auto levels (FR-LVL-02).
        Frame => LevelsMode::Frame,
    }
    Space => OutputSpace { Srgb => OutputSpace::Srgb, Adobergb => OutputSpace::AdobeRgb, Prophoto => OutputSpace::ProPhoto }
}
