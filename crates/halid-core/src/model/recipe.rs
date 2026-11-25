//! A variant keeps a copy of its recipe (FR-ADJ-06), so editing one never changes a roll.

use serde::{Deserialize, Serialize};

use crate::lab::LabCorrection;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Recipe {
    /// Unique in the library.
    pub name: String,
    pub steps: LabCorrection,
}
