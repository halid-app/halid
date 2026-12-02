//! Roll, scan and setup IDs travel with the scan folders (FR-LIB-12), so they carry 48 random bits.

use std::fmt;

use serde::{Deserialize, Serialize};

macro_rules! id_type {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        #[cfg_attr(feature = "ts", derive(ts_rs::TS))]
        #[serde(transparent)]
        pub struct $name(pub String);

        impl $name {
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }

        impl From<&str> for $name {
            fn from(s: &str) -> Self {
                Self(s.to_owned())
            }
        }
    };
}

id_type!(RollId);
id_type!(ScanId);
id_type!(
    /// Unique within its scan.
    VariantId
);
id_type!(
    /// Unique within its scan: `f` and its 1-based index in file order (`f012`).
    FrameId
);

/// Random in the app; deterministic in tests and the browser build's mock backend.
pub trait IdSource {
    /// `digits` lower-case hex digits.
    fn hex(&mut self, digits: usize) -> String;
}

impl RollId {
    pub fn generate(ids: &mut dyn IdSource) -> Self {
        Self(format!("r-{}", ids.hex(12)))
    }
}

impl ScanId {
    pub fn generate(ids: &mut dyn IdSource) -> Self {
        Self(format!("s-{}", ids.hex(12)))
    }
}

impl VariantId {
    pub fn first() -> Self {
        Self("default".to_owned())
    }

    pub fn generate(ids: &mut dyn IdSource) -> Self {
        Self(format!("v-{}", ids.hex(8)))
    }
}

impl FrameId {
    /// SPEC: §9.6 shows `f012` for index 12; rolls over 999 frames get more digits.
    pub fn for_index(index: u32) -> Self {
        Self(format!("f{index:03}"))
    }
}

/// For tests and the mock backend.
#[derive(Clone, Debug, Default)]
pub struct CountingIds(pub u64);

impl IdSource for CountingIds {
    fn hex(&mut self, digits: usize) -> String {
        self.0 += 1;
        format!("{:0digits$x}", self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats() {
        let mut ids = CountingIds::default();
        assert_eq!(RollId::generate(&mut ids).as_str(), "r-000000000001");
        assert_eq!(ScanId::generate(&mut ids).as_str(), "s-000000000002");
        assert_eq!(VariantId::generate(&mut ids).as_str(), "v-00000003");
        assert_eq!(VariantId::first().as_str(), "default");
        assert_eq!(FrameId::for_index(12).as_str(), "f012");
        assert_eq!(FrameId::for_index(1234).as_str(), "f1234");
    }

    #[test]
    fn serialises_as_a_plain_string() {
        assert_eq!(
            serde_json::to_string(&RollId::from("r-81d0e4")).unwrap(),
            "\"r-81d0e4\""
        );
        let id: FrameId = serde_json::from_str("\"f012\"").unwrap();
        assert_eq!(id, FrameId::for_index(12));
    }
}
