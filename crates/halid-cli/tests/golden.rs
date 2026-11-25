//! The synthetic golden cases (§12), smaller than `golden check --synthetic`'s but every frame.

use halid_cli::golden;
use halid_core::OutputSpace;

#[test]
fn every_synthetic_golden_case_passes() {
    let work = tempfile::tempdir().unwrap();
    let results =
        golden::check_synthetic(work.path(), 600, 396, OutputSpace::AdobeRgb, None).unwrap();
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
