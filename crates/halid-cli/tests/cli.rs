//! End-to-end tests of the `halid` binary.

use std::path::Path;
use std::process::Command;

fn run(cmd: &mut Command) -> (bool, String) {
    let out = cmd.output().expect("run halid");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    (out.status.success(), text)
}

/// The golden harness's command (§12 golden tests): it runs the case it is
/// given and reports it, and a case it hasn't is an error, never a pass.
/// Every synthetic case is checked once, by the library's test
/// (`tests/golden.rs`).
#[test]
fn golden_check_runs_the_case_it_is_given() {
    let d = tempfile::tempdir().unwrap();
    let check = |case: &str| {
        run(Command::new(env!("CARGO_BIN_EXE_halid"))
            .args([
                "golden",
                "check",
                "--synthetic",
                "--case",
                case,
                "--width",
                "720",
                "--height",
                "480",
                "--work",
            ])
            .arg(d.path()))
    };
    let (ok, log) = check("bw-bayer");
    assert!(ok, "{log}");
    assert!(log.contains("4 passed, 0 failed"), "{log}");
    assert!(!log.contains("c41-"), "{log}");
    let (ok, log) = check("c41-portra");
    assert!(!ok && log.contains("no case c41-portra"), "{log}");
}

#[test]
fn golden_manifest_in_repo_is_valid() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden/manifest.toml");
    let m = halid_cli::golden::load_manifest(&manifest).unwrap();
    // No real reference negatives are committed yet.
    assert!(
        m.cases.is_empty(),
        "update this test when real golden cases land"
    );
    assert_eq!((m.defaults.mean_de_max, m.defaults.max_de_max), (1.0, 3.0));
}
