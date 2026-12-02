//! The model's enums as the golden harness's flags and manifest spell them.

use clap::ValueEnum;
use halid_core::model::LevelsMode;
use halid_core::OutputSpace;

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
        Roll => LevelsMode::Roll,
        Frame => LevelsMode::Frame,
    }
    Space => OutputSpace { Srgb => OutputSpace::Srgb, Adobergb => OutputSpace::AdobeRgb, Prophoto => OutputSpace::ProPhoto }
}
