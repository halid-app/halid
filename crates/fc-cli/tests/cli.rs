//! End-to-end tests of the `fc-cli` binary on synthetic DNG rolls.

use std::path::Path;
use std::process::Command;

use fc_cli::synthroll::{self, SynthSpec};
use fc_core::color::OutputSpace;

fn fc_cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_fc-cli"))
}

fn run(cmd: &mut Command) -> (bool, String) {
    let out = cmd.output().expect("run fc-cli");
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    (out.status.success(), text)
}

fn names(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    v.sort();
    v
}

/// The M0 exit criterion, on a synthetic roll:
/// `fc-cli convert <roll> --film c41 --flat flat.dng --steps f012:d=2,m=-1 --out <dir>`
#[test]
fn exit_criterion_command_produces_tiffs() {
    let d = tempfile::tempdir().unwrap();
    let roll = synthroll::write_roll(d.path(), &SynthSpec::c41(12, 600, 400)).unwrap();
    let out = d.path().join("out");
    let (ok, log) = run(fc_cli()
        .arg("convert")
        .arg(&roll.roll_dir)
        .args(["--film", "c41", "--flat"])
        .arg(&roll.flat)
        .args(["--steps", "f012:d=2,m=-1", "--out"])
        .arg(&out)
        .arg("--save-roll"));
    assert!(ok, "{log}");
    let files = names(&out);
    assert_eq!(files.len(), 12, "{files:?}");
    assert!(files.iter().all(|f| f.ends_with(".tif")));
    assert!(log.contains("f012 DSC_0012.dng [D+2 C0 M-1 Y0 K0]"), "{log}");
    assert!(!log.contains("no flat-field"), "{log}");

    // 16-bit RGB with an embedded sRGB profile.
    let t = fc_io::read_tiff16(&out.join("DSC_0012.tif")).unwrap();
    assert_eq!((t.width, t.height), (600, 396));
    let icc = t.icc.expect("ICC profile embedded");
    assert_eq!(icc, fc_io::icc::icc_bytes(OutputSpace::Srgb).unwrap());

    // roll.json records the steps, the base and the roll levels.
    let (saved, path) = fc_io::roll_store::load(&roll.roll_dir, None).unwrap().unwrap();
    assert_eq!(path, roll.roll_dir.join(".filmconv/roll.json"));
    let f12 = &saved.frames[11];
    assert_eq!((f12.id.as_str(), f12.lab.d, f12.lab.m), ("f012", 2, -1));
    assert_eq!(f12.state, fc_core::FrameState::Corrected);
    assert!(saved.base.rgb.is_some() && saved.levels.roll.is_some());

    // Exports never overwrite silently (FR-EXP-04)…
    let (ok, log) = run(fc_cli().arg("convert").arg(&roll.roll_dir).args(["--flat"]).arg(&roll.flat).arg("--out").arg(&out));
    assert!(!ok && log.contains("already exists"), "{log}");
    // …and a re-run from roll.json reproduces the same pixels.
    let out2 = d.path().join("out2");
    let (ok, log) = run(fc_cli().arg("convert").arg(&roll.roll_dir).arg("--flat").arg(&roll.flat).arg("--out").arg(&out2));
    assert!(ok, "{log}");
    assert_eq!(fc_io::read_tiff16(&out2.join("DSC_0012.tif")).unwrap().rgb, t.rgb);
}

#[test]
fn works_without_flat_and_writes_jpeg_in_other_spaces() {
    let d = tempfile::tempdir().unwrap();
    let roll = synthroll::write_roll(d.path(), &SynthSpec { vignetting: 0.0, ..SynthSpec::c41(3, 480, 318) }).unwrap();
    let out = d.path().join("jpeg");
    let (ok, log) = run(fc_cli()
        .arg("convert")
        .arg(&roll.roll_dir)
        .args(["--film", "c41", "--format", "jpeg", "--space", "adobergb", "--levels", "frame", "--out"])
        .arg(&out));
    assert!(ok, "{log}");
    assert!(log.contains("notice: no flat-field frame"), "FR-IMP-06 notice: {log}");
    assert_eq!(names(&out), ["DSC_0001.jpg", "DSC_0002.jpg", "DSC_0003.jpg"]);
    let bytes = std::fs::read(out.join("DSC_0001.jpg")).unwrap();
    assert!(bytes.windows(12).any(|w| w == b"ICC_PROFILE\0"));

    let out = d.path().join("prophoto");
    let (ok, log) = run(fc_cli().arg("convert").arg(&roll.roll_dir).args(["--space", "prophoto", "--size", "proxy", "--out"]).arg(&out));
    assert!(ok, "{log}");
    let t = fc_io::read_tiff16(&out.join("DSC_0001.tif")).unwrap();
    assert_eq!((t.width, t.height), (240, 159));
    assert_eq!(t.icc.unwrap(), fc_io::icc::icc_bytes(OutputSpace::ProPhoto).unwrap());
}

#[test]
fn bw_roll_ignores_color_steps_with_a_warning() {
    let d = tempfile::tempdir().unwrap();
    let roll = synthroll::write_roll(d.path(), &SynthSpec { film: fc_core::FilmType::Bw, ..SynthSpec::c41(2, 360, 240) }).unwrap();
    let out = d.path().join("out");
    let (ok, log) = run(fc_cli()
        .arg("convert")
        .arg(&roll.roll_dir)
        .args(["--film", "bw", "--flat"])
        .arg(&roll.flat)
        .args(["--steps", "f001:d=1,c=5", "--out"])
        .arg(&out));
    assert!(ok, "{log}");
    assert!(log.contains("C/M/Y steps do nothing on B&W"), "{log}");
    assert!(log.contains("f001 DSC_0001.dng [D+1 K0]"), "{log}");
    let t = fc_io::read_tiff16(&out.join("DSC_0001.tif")).unwrap();
    assert!(t.rgb.as_chunks::<3>().0.iter().all(|p| p[0] == p[1] && p[1] == p[2]), "grey output");
}

/// FR-CONV-03: the eyedropper region sets a manual roll base. With auto
/// levels the output barely depends on the base (a base error is a constant
/// density offset that Lo/Hi absorb), so the result matches the auto base.
#[test]
fn base_eyedropper_region() {
    let d = tempfile::tempdir().unwrap();
    let roll = synthroll::write_roll(d.path(), &SynthSpec::c41(2, 600, 400)).unwrap();
    let auto = d.path().join("auto");
    let (ok, log) = run(fc_cli().arg("convert").arg(&roll.roll_dir).arg("--flat").arg(&roll.flat).arg("--out").arg(&auto).arg("--save-roll"));
    assert!(ok, "{log}");
    // The auto base lands on the chart's clearest patch, N = 0.
    let auto_base = fc_io::roll_store::load(&roll.roll_dir, None).unwrap().unwrap().0.base.rgb.unwrap();
    // The big N = 1 patch: dense, far from the true base.
    let picked = d.path().join("picked");
    let (ok, log) = run(fc_cli()
        .arg("convert")
        .arg(&roll.roll_dir)
        .arg("--flat")
        .arg(&roll.flat)
        .args(["--base-region", "f001:450,40,120,120", "--out"])
        .arg(&picked)
        .arg("--save-roll"));
    assert!(ok, "{log}");
    assert!(log.contains("film base (Manual)"), "{log}");
    let (saved, _) = fc_io::roll_store::load(&roll.roll_dir, None).unwrap().unwrap();
    assert_eq!(saved.base.mode, fc_core::model::BaseMode::Manual);
    // The region sits on the N = 1 patch, so relative to the N = 0 patch its
    // transmittance is 10^−(hi − lo) per channel. A misplaced or mis-scaled
    // region would sample another patch.
    let picked_base = saved.base.rgb.unwrap();
    let film = roll.synthetic_film;
    for c in 0..3 {
        let expected = 10f32.powf(-(film.hi[c] - film.lo[c]));
        let ratio = picked_base[c] / auto_base[c];
        assert!((ratio / expected - 1.0).abs() < 0.01, "channel {c}: ratio {ratio}, expected {expected}");
    }
    let a = fc_io::read_tiff16(&auto.join("DSC_0002.tif")).unwrap();
    let b = fc_io::read_tiff16(&picked.join("DSC_0002.tif")).unwrap();
    let de = fc_cli::golden::compare_u16(&a.rgb, &b.rgb, a.width as usize, OutputSpace::Srgb, None);
    assert!(de.mean < 0.05 && de.max < 0.5, "{de:?}");
}

/// Outlier-frame rejection end to end: an overexposed snow frame added to a
/// roll must not change how the other frames render. With plain pooling
/// (`--no-outlier-rejection`) it drags the white point and darkens them.
#[test]
fn snow_outlier_does_not_shift_the_roll() {
    let d = tempfile::tempdir().unwrap();
    let spec = SynthSpec::c41(8, 600, 400);
    let roll = synthroll::write_roll(d.path(), &spec).unwrap();
    let convert = |out: &str, extra: &[&str]| {
        let out = d.path().join(out);
        let (ok, log) = run(fc_cli().arg("convert").arg(&roll.roll_dir).arg("--flat").arg(&roll.flat).args(extra).arg("--out").arg(&out));
        assert!(ok, "{log}");
        (fc_io::read_tiff16(&out.join("DSC_0001.tif")).unwrap(), log)
    };
    let (reference, log) = convert("reference", &[]);
    assert!(!log.contains("ignores outlier"), "{log}");

    // Frame 9: snow, 5% of it denser than any highlight on the roll.
    let (w, h) = (600, 396);
    let mut rng = fc_core::synth::SplitMix64(5);
    let scene: Vec<[f32; 3]> = (0..w * h)
        .map(|_| {
            let r = rng.next_f32();
            let n = if r < 0.05 { 1.05 + 0.1 * rng.next_f32() } else if r < 0.9 { 0.75 + 0.2 * rng.next_f32() } else { 0.4 + 0.3 * rng.next_f32() };
            [n; 3]
        })
        .collect();
    let img = roll.synthetic_film.expose(&scene, w, h, spec.exposure, spec.vignetting);
    synthroll::write_dng(&roll.roll_dir.join("DSC_0009.dng"), &img, synthroll::Cfa::Bayer, "snow").unwrap();

    let (robust, log) = convert("robust", &[]);
    assert!(log.contains("white point ignores outlier frame(s) f009"), "{log}");
    let (plain, log) = convert("plain", &["--no-outlier-rejection"]);
    assert!(!log.contains("ignores outlier"), "{log}");

    let de = |a: &fc_io::Tiff16, b: &fc_io::Tiff16| fc_cli::golden::compare_u16(&a.rgb, &b.rgb, a.width as usize, OutputSpace::Srgb, None);
    let robust_de = de(&reference, &robust);
    let plain_de = de(&reference, &plain);
    assert!(robust_de.max < 0.5, "with rejection, f001 renders as before: {robust_de:?}");
    assert!(plain_de.mean > 1.0, "plain pooling visibly shifts f001: {plain_de:?}");
}

/// FR-LVL-06 end to end: the roll levels written to roll.json are identical
/// with and without Lab steps on every frame.
#[test]
fn saved_levels_ignore_steps() {
    let d = tempfile::tempdir().unwrap();
    let roll = synthroll::write_roll(d.path(), &SynthSpec::c41(5, 480, 318)).unwrap();
    let levels = |out: &str, steps: &[&str]| {
        let (ok, log) = run(fc_cli().arg("convert").arg(&roll.roll_dir).arg("--flat").arg(&roll.flat).args(steps).arg("--out").arg(d.path().join(out)).arg("--save-roll"));
        assert!(ok, "{log}");
        fc_io::roll_store::load(&roll.roll_dir, None).unwrap().unwrap().0.levels.roll.unwrap()
    };
    let plain = levels("a", &[]);
    let stepped = levels("b", &["--steps", "*:d=7,c=-3,m=2,y=4,k=3", "--invert-color"]);
    assert_eq!(plain, stepped);
}

/// Manual crop, per-frame rotation and print-curve overrides from the CLI.
#[test]
fn crop_rotate_and_print_overrides() {
    let d = tempfile::tempdir().unwrap();
    let roll = synthroll::write_roll(d.path(), &SynthSpec::c41(2, 600, 400)).unwrap();
    let base = |out: &str, extra: &[&str]| {
        let out = d.path().join(out);
        let (ok, log) = run(fc_cli().arg("convert").arg(&roll.roll_dir).arg("--flat").arg(&roll.flat).args(extra).arg("--out").arg(&out));
        assert!(ok, "{log}");
        (fc_io::read_tiff16(&out.join("DSC_0001.tif")).unwrap(), fc_io::read_tiff16(&out.join("DSC_0002.tif")).unwrap())
    };
    let (a1, a2) = base("crop", &["--crop", "100,50,500,350", "--rotate", "f002:1"]);
    assert_eq!((a1.width, a1.height), (400, 300));
    assert_eq!((a2.width, a2.height), (300, 400), "f002 turned a quarter clockwise");
    let (plain, _) = base("plain", &[]);
    let (soft, _) = base("soft", &["--print-gamma", "3", "--print-n0", "0.3"]);
    assert_ne!(plain.rgb, soft.rgb);
    let (ok, log) = run(fc_cli().arg("convert").arg(&roll.roll_dir).args(["--crop", "5,5,1", "--out"]).arg(d.path().join("bad")));
    assert!(!ok && log.contains("--crop"), "{log}");
}

#[test]
fn bad_arguments_fail_cleanly() {
    let d = tempfile::tempdir().unwrap();
    let roll = synthroll::write_roll(d.path(), &SynthSpec::c41(2, 240, 160)).unwrap();
    let (ok, log) = run(fc_cli().arg("convert").arg(&roll.roll_dir).args(["--steps", "f099:d=1", "--out"]).arg(d.path().join("o")));
    assert!(!ok && log.contains("no frame 'f099'"), "{log}");
    let (ok, log) = run(fc_cli().arg("convert").arg(&roll.roll_dir).args(["--steps", "f001:q=1", "--out"]).arg(d.path().join("o")));
    assert!(!ok && log.contains("unknown control"), "{log}");
    let (ok, log) = run(fc_cli().arg("convert").arg(d.path().join("missing")).arg("--out").arg(d.path().join("o")));
    assert!(!ok && log.contains("reading roll folder"), "{log}");
}

/// The golden harness on synthetic negatives (§12 golden tests; no stored
/// reference images).
#[test]
fn golden_synthetic_cases_pass() {
    let d = tempfile::tempdir().unwrap();
    let (ok, log) = run(fc_cli().args(["golden", "check", "--synthetic", "--width", "720", "--height", "480", "--work"]).arg(d.path()));
    assert!(ok, "{log}");
    assert!(log.contains("20 passed, 0 failed"), "{log}");
}

#[test]
fn golden_manifest_in_repo_is_valid() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden/manifest.toml");
    let m = fc_cli::golden::load_manifest(&manifest).unwrap();
    // No real reference negatives are committed yet.
    assert!(m.cases.is_empty(), "update this test when real golden cases land");
    assert_eq!((m.defaults.mean_de_max, m.defaults.max_de_max), (1.0, 3.0));
}

#[test]
fn probe_reports_synthetic_dng() {
    let d = tempfile::tempdir().unwrap();
    let roll = synthroll::write_roll(d.path(), &SynthSpec::c41(1, 240, 160)).unwrap();
    let (ok, log) = run(fc_cli().arg("probe").arg(&roll.files[0]).arg(d.path().join("nope.NEF")));
    assert!(!ok);
    assert!(log.contains("OK") && log.contains("Bayer RGGB  240x156") && log.contains("matrix D65"), "{log}");
    assert!(log.contains("FAIL"), "{log}");
}
