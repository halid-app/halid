//! The schema history of Halid's files (§9.6): a table per file kind, a file per step.
//! A released step never changes: files on people's disks depend on what it did.

mod preferences_v1_to_v2;
pub(crate) mod scan_v1_split;
mod variant_v2_to_v3;
mod variant_v3_to_v4;

use preferences_v1_to_v2::preferences_v1_to_v2;
use variant_v2_to_v3::variant_v2_to_v3;
use variant_v3_to_v4::variant_v3_to_v4;

use crate::versioned::{Migration, UNCHANGED};

/// `scan.json`, from v2: v1→v2 splits M0's `roll.json` ([`crate::ScanStore::load_scan`]).
pub(crate) const SCAN: &[(u64, Migration<'static>)] = &[(2, UNCHANGED), (3, UNCHANGED)];

/// From v3 a step needs to know whether the scan is mirrored: `scan_mirrored`, read only then.
pub(crate) fn with_variant<R>(
    scan_mirrored: &dyn Fn() -> Result<bool, String>,
    run: impl FnOnce(&[(u64, Migration<'_>)]) -> R,
) -> R {
    let v3 = |file| variant_v3_to_v4(file, scan_mirrored()?);
    run(&[(2, &variant_v2_to_v3), (3, &v3)])
}

pub(crate) const LIBRARY: &[(u64, Migration<'static>)] = &[];

/// For `stocks.json`, `setups.json`, `recipes.json` and `export-presets.json`.
pub(crate) const CONFIG: &[(u64, Migration<'static>)] = &[];

pub(crate) const PREFERENCES: &[(u64, Migration<'static>)] = &[(1, &preferences_v1_to_v2)];

pub(crate) const KEYMAP: &[(u64, Migration<'static>)] = &[];

#[cfg(test)]
mod tests {
    use halid_core::model::{ScanFile, SCHEMA_VERSION};

    use super::SCAN;
    use crate::versioned;

    const V2_SCAN: &str = r#"{
      "schemaVersion": 2,
      "scan": { "id": "s-a41b77", "scanDate": "2026-09-02", "scanSetupId": "macro100", "frames": [{ "id": "f012", "file": "DSC_0012.NEF", "index": 12 }] },
      "roll": { "id": "r-81d0e4", "name": "Portra 400 · Aug 2026" }
    }"#;

    #[test]
    fn an_m1_scan_file_reads_with_no_setup_copy() {
        let file: ScanFile = versioned::parse(
            V2_SCAN.as_bytes(),
            "scan.json".as_ref(),
            SCAN,
            SCHEMA_VERSION,
        )
        .unwrap();
        assert_eq!(
            (
                file.schema_version,
                file.scan.scan_setup_id.as_deref(),
                file.scan.setup.as_ref()
            ),
            (SCHEMA_VERSION, Some("macro100"), None)
        );
    }
}
