//! Recipes (FR-ADJ-06): a named offset of the six Lab steps, for a setup,
//! a light or a stock that always needs the same correction. They form a
//! small library of their own (`recipes.json`), like the scan setups; a
//! variant keeps a copy of the one it uses, so editing or deleting a recipe
//! never changes a roll that used it. It sits under the frame's own steps in
//! stage 6 (§8): step 0 includes it.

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
