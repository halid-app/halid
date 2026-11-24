//! Identifiers of rolls, scans, variants and frames (§9.6).
//!
//! Roll and scan IDs travel with the scan folders (FR-LIB-12), and so does
//! the ID of a scan's setup ([`super::ScanSetup`]), so they must stay unique
//! across libraries: they carry 48 random bits. A setup's is never given
//! again once the setup is deleted, as its scans still name it. Variant and
//! frame IDs only need to be unique within their scan.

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

id_type!(
    /// A roll: `r-` and 12 hex digits.
    RollId
);
id_type!(
    /// A scan: `s-` and 12 hex digits.
    ScanId
);
id_type!(
    /// A variant, unique within its scan: `default` for a scan's first
    /// variant, `v-` and 8 hex digits for the others.
    VariantId
);
id_type!(
    /// A frame, unique within its scan: `f` and its 1-based file-order
    /// index, zero-padded to 3 digits (`f012`).
    FrameId
);

/// Where new IDs come from: random in the app and the CLI, deterministic in
/// tests and in the browser build's mock backend.
pub trait IdSource {
    /// `digits` random lower-case hex digits.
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
    /// A scan's first variant, and the one `halid-cli` uses outside a library.
    pub fn first() -> Self {
        Self("default".to_owned())
    }

    pub fn generate(ids: &mut dyn IdSource) -> Self {
        Self(format!("v-{}", ids.hex(8)))
    }
}

impl FrameId {
    /// The ID of the frame at 1-based file-order `index`. SPEC: §9.6 shows
    /// `"id": "f012"` for index 12; rolls over 999 frames get more digits.
    pub fn for_index(index: u32) -> Self {
        Self(format!("f{index:03}"))
    }
}

/// Deterministic IDs: a counter, as hex. For tests and the mock backend.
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
