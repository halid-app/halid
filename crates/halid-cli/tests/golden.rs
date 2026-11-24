//! The synthetic golden cases (SPEC §12), in `cargo test`: negatives with
//! known densities, converted by the CLI's own code, against positives from
//! §8's formulas. Smaller than `halid golden check --synthetic`'s, so it is
//! quick, but every case and frame.

use halid_cli::golden;
use halid_core::OutputSpace;

#[test]
fn every_synthetic_golden_case_passes() {
    let work = tempfile::tempdir().unwrap();
    let results =
        golden::check_synthetic(work.path(), 600, 396, OutputSpace::AdobeRgb, None, &|_| {})
            .unwrap();
    let failed: Vec<String> = results
        .iter()
        .filter(|r| !r.passed)
        .map(|r| r.to_string())
        .collect();
    assert_eq!(
        results.len(),
        20,
        "12 C-41 Bayer, 4 X-Trans and 4 B&W frames"
    );
    assert!(failed.is_empty(), "{failed:#?}");
}
