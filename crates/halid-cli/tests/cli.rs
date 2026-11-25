//! End-to-end tests of the `halid-cli` binary on synthetic DNG rolls.

use std::path::Path;
use std::process::Command;

use halid_cli::synthroll::{self, SynthSpec};
use halid_core::color::OutputSpace;
use halid_core::geometry::{flip_h, rotate90};
use halid_core::image::Image;
use halid_core::model::{CountingIds, Variant, VariantId};
use halid_io::ScanStore;

/// The binary, with the app's directories under `home` (`HALID_DIR`), so
/// no test reads or writes the user's own library.
fn halid_cli(home: &Path) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_halid"));
    cmd.env(halid_engine::DIR_VAR, home.join("app"));
    cmd
}

fn run(cmd: &mut Command) -> (bool, String) {
    let out = cmd.output().expect("run halid-cli");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    (out.status.success(), text)
}

/// The saved state of a scan folder's `default` variant.
fn saved_variant(dir: &Path) -> Variant {
    ScanStore::new(dir, None)
        .load_variant(&VariantId::first())
        .unwrap()
        .expect("the default variant was saved")
}

fn names(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    v.sort();
    v
}

/// The M0 exit criterion, on a synthetic roll:
/// `halid convert <roll> --film c41 --flat flat.dng --steps f012:d=2,m=-1 --out <dir>`
#[test]
fn exit_criterion_command_produces_tiffs() {
    let d = tempfile::tempdir().unwrap();
    let roll = synthroll::write_roll(d.path(), &SynthSpec::c41(12, 600, 400)).unwrap();
    let out = d.path().join("out");
    let (ok, log) = run(halid_cli(d.path())
        .arg("convert")
        .arg(&roll.roll_dir)
        .args(["--film", "c41", "--flat"])
        .arg(&roll.flat)
        .args(["--steps", "f012:d=2,m=-1", "--out"])
        .arg(&out)
        .arg("--save"));
    assert!(ok, "{log}");
    let files = names(&out);
    assert_eq!(files.len(), 12, "{files:?}");
    assert!(files.iter().all(|f| f.ends_with(".tif")));
    assert!(
        log.contains("f012 DSC_0012.dng [D+2 C0 M-1 Y0 K0 S0]"),
        "{log}"
    );
    assert!(!log.contains("no flat-field"), "{log}");

    // 16-bit RGB with an embedded sRGB profile.
    let t = halid_io::read_tiff16(&out.join("dsc_0012.tif")).unwrap();
    // The 600 × 396 frame, cropped to 35mm's 3:2 (FR-GEO-02).
    assert_eq!((t.layout.width, t.layout.height), (594, 396));
    let icc = t.icc.expect("ICC profile embedded");
    assert_eq!(
        icc,
        halid_io::icc::icc_bytes(OutputSpace::Srgb, halid_io::Channels::Rgb).unwrap()
    );

    // The variant records the steps, the base and the roll levels, and
    // scan.json the frames.
    assert!(roll.roll_dir.join(".halid/variants/default.json").is_file());
    let scan = ScanStore::new(&roll.roll_dir, None)
        .load_scan(&mut CountingIds::default())
        .unwrap()
        .unwrap();
    assert_eq!(scan.path, roll.roll_dir.join(".halid/scan.json"));
    assert_eq!(scan.file.scan.frames[11].file, "DSC_0012.dng");
    let saved = saved_variant(&roll.roll_dir);
    let f12 = &saved.frames[&"f012".into()];
    assert_eq!((f12.lab.d, f12.lab.m), (2, -1));
    assert_eq!(f12.state, halid_core::FrameState::Corrected);
    assert!(saved.base.rgb.is_some() && saved.levels.roll.is_some());

    // Exports never overwrite silently (FR-EXP-04): both kept by default,
    // or the file there skipped, or replaced when asked…
    let (ok, log) = run(halid_cli(d.path())
        .arg("convert")
        .arg(&roll.roll_dir)
        .args(["--flat"])
        .arg(&roll.flat)
        .arg("--out")
        .arg(&out));
    assert!(
        ok && log.contains("dsc_0012_2.tif (a file was there: both kept)"),
        "{log}"
    );
    assert_eq!(names(&out).len(), 24);
    let (ok, log) = run(halid_cli(d.path())
        .arg("convert")
        .arg(&roll.roll_dir)
        .args(["--if-exists", "skip", "--flat"])
        .arg(&roll.flat)
        .arg("--out")
        .arg(&out));
    assert!(
        ok && log.contains("(skipped: a file is there)") && names(&out).len() == 24,
        "{log}"
    );
    let (ok, log) = run(halid_cli(d.path())
        .arg("convert")
        .arg(&roll.roll_dir)
        .args(["--if-exists", "replace", "--flat"])
        .arg(&roll.flat)
        .arg("--out")
        .arg(&out));
    assert!(
        ok && log.contains("(replaced the file there)") && names(&out).len() == 24,
        "{log}"
    );
    // …and a re-run from the saved state reproduces the same pixels.
    let out2 = d.path().join("out2");
    let (ok, log) = run(halid_cli(d.path())
        .arg("convert")
        .arg(&roll.roll_dir)
        .arg("--flat")
        .arg(&roll.flat)
        .arg("--out")
        .arg(&out2));
    assert!(ok, "{log}");
    assert_eq!(
        halid_io::read_tiff16(&out2.join("dsc_0012.tif"))
            .unwrap()
            .samples,
        t.samples
    );
}

/// Files are named by the template, with the app's rules (FR-EXP-04):
/// lowercase with underscores, `{n}` counting the frames exported, `/` a
/// folder, and clashes numbered.
#[test]
fn files_are_named_by_the_template() {
    let d = tempfile::tempdir().unwrap();
    let roll = synthroll::write_roll(
        d.path(),
        &SynthSpec {
            vignetting: 0.0,
            ..SynthSpec::c41(3, 240, 159)
        },
    )
    .unwrap();
    let out = d.path().join("named");
    let (ok, log) = run(halid_cli(d.path())
        .arg("convert")
        .arg(&roll.roll_dir)
        .args(["--template", "Roll {variant}/{frame:02} – {n}", "--out"])
        .arg(&out));
    assert!(ok, "{log}");
    assert_eq!(names(&out), ["roll_default"]);
    assert_eq!(
        names(&out.join("roll_default")),
        ["01_1.tif", "02_2.tif", "03_3.tif"]
    );
    // One name for every frame: told apart by number.
    let out = d.path().join("clash");
    let (ok, log) = run(halid_cli(d.path())
        .arg("convert")
        .arg(&roll.roll_dir)
        .args(["--template", "{variant}", "--out"])
        .arg(&out));
    assert!(ok, "{log}");
    assert_eq!(
        names(&out),
        ["default.tif", "default_2.tif", "default_3.tif"]
    );
    // A broken template says what and where.
    let (ok, log) = run(halid_cli(d.path())
        .arg("convert")
        .arg(&roll.roll_dir)
        .args(["--template", "{rol}", "--out"])
        .arg(d.path().join("x")));
    assert!(
        !ok && log
            .contains("--template: unknown token {rol}: did you mean {roll}? (characters 1–5)"),
        "{log}"
    );
}

/// A flat-field in the scan's folder goes with it, to another computer and
/// its library; one gone is said to be, and the scan converts without it,
/// as in the app (#338).
#[test]
fn a_flat_field_in_the_folder_goes_with_it_and_one_gone_says_so() {
    let d = tempfile::tempdir().unwrap();
    let roll = synthroll::write_roll(
        d.path(),
        &SynthSpec {
            vignetting: 0.0,
            ..SynthSpec::c41(3, 240, 159)
        },
    )
    .unwrap();
    std::fs::rename(&roll.flat, roll.roll_dir.join("flat.dng")).unwrap();
    // Paths given from where the CLI runs.
    let (ok, log) = run(halid_cli(d.path()).current_dir(d.path()).args([
        "convert",
        "roll",
        "--flat",
        "roll/flat.dng",
        "--save",
        "--out",
        "here",
    ]));
    assert!(ok, "{log}");
    let saved = std::fs::read_to_string(roll.roll_dir.join(".halid/scan.json")).unwrap();
    assert!(saved.contains(r#""flatField": "flat.dng""#), "{saved}");
    // On another computer: another library, the folder at another path.
    let there = d.path().join("there");
    let moved = there.join("Volumes").join("roll");
    std::fs::create_dir_all(moved.parent().unwrap()).unwrap();
    std::fs::rename(&roll.roll_dir, &moved).unwrap();
    let (ok, log) = run(halid_cli(&there)
        .arg("convert")
        .arg(&moved)
        .arg("--out")
        .arg(there.join("out")));
    assert!(
        ok && log.contains(&format!(
            "flat-field: {} (",
            moved.join("flat.dng").display()
        )),
        "{log}"
    );
    assert_eq!(names(&there.join("out")).len(), 3);
    // Gone.
    std::fs::remove_file(moved.join("flat.dng")).unwrap();
    let (ok, log) = run(halid_cli(&there)
        .arg("convert")
        .arg(&moved)
        .arg("--out")
        .arg(there.join("without")));
    let said = format!(
        "warning: couldn't read the flat-field {}: it isn't there; converting without it",
        moved.join("flat.dng").display()
    );
    assert!(ok && log.contains(&said), "{log}");
    assert_eq!(names(&there.join("without")).len(), 3);
    // Said once: no frame's render or analysis started with it, and failed, first (#342).
    assert_eq!(
        log.lines()
            .filter(|l| l.starts_with("warning:") && l.contains("flat.dng"))
            .count(),
        1,
        "{log}"
    );
}

/// Paths given from where the CLI runs are kept as full ones: a flat-field
/// outside the scan's folder is found again from anywhere.
#[test]
fn paths_from_where_the_cli_runs_are_kept_full() {
    let d = tempfile::tempdir().unwrap();
    let roll = synthroll::write_roll(
        d.path(),
        &SynthSpec {
            vignetting: 0.0,
            ..SynthSpec::c41(3, 240, 159)
        },
    )
    .unwrap();
    let (ok, log) = run(halid_cli(d.path()).current_dir(d.path()).args([
        "convert", "roll", "--flat", "flat.dng", "--save", "--out", "here",
    ]));
    assert!(ok, "{log}");
    let (ok, log) = run(halid_cli(d.path())
        .current_dir(&roll.roll_dir)
        .args(["convert", ".", "--out", "../there"]));
    assert!(
        ok && log
            .lines()
            .any(|l| l.starts_with("flat-field: ") && l.contains("flat.dng (")),
        "{log}"
    );
}

#[test]
fn works_without_flat_and_writes_jpeg_in_other_spaces() {
    let d = tempfile::tempdir().unwrap();
    let roll = synthroll::write_roll(
        d.path(),
        &SynthSpec {
            vignetting: 0.0,
            ..SynthSpec::c41(3, 480, 318)
        },
    )
    .unwrap();
    let out = d.path().join("jpeg");
    let (ok, log) = run(halid_cli(d.path())
        .arg("convert")
        .arg(&roll.roll_dir)
        .args([
            "--film", "c41", "--format", "jpeg", "--space", "adobergb", "--levels", "frame",
            "--out",
        ])
        .arg(&out));
    assert!(ok, "{log}");
    assert!(
        log.contains("notice: no flat-field frame"),
        "FR-IMP-06 notice: {log}"
    );
    assert_eq!(
        names(&out),
        ["dsc_0001.jpg", "dsc_0002.jpg", "dsc_0003.jpg"]
    );
    let bytes = std::fs::read(out.join("dsc_0001.jpg")).unwrap();
    assert!(bytes.windows(12).any(|w| w == b"ICC_PROFILE\0"));

    let out = d.path().join("prophoto");
    let (ok, log) = run(halid_cli(d.path())
        .arg("convert")
        .arg(&roll.roll_dir)
        .args(["--space", "prophoto", "--size", "proxy", "--out"])
        .arg(&out));
    assert!(ok, "{log}");
    let t = halid_io::read_tiff16(&out.join("dsc_0001.tif")).unwrap();
    assert_eq!(
        (t.layout.width, t.layout.height),
        (238, 159),
        "3:2 (FR-GEO-02)"
    );
    assert_eq!(
        t.icc.unwrap(),
        halid_io::icc::icc_bytes(OutputSpace::ProPhoto, halid_io::Channels::Rgb).unwrap()
    );
}

#[test]
fn bw_roll_ignores_color_steps_with_a_warning() {
    let d = tempfile::tempdir().unwrap();
    let roll = synthroll::write_roll(
        d.path(),
        &SynthSpec {
            film: halid_core::FilmType::Bw,
            ..SynthSpec::c41(2, 360, 240)
        },
    )
    .unwrap();
    let out = d.path().join("out");
    let (ok, log) = run(halid_cli(d.path())
        .arg("convert")
        .arg(&roll.roll_dir)
        .args(["--film", "bw", "--flat"])
        .arg(&roll.flat)
        .args(["--steps", "f001:d=1,c=5", "--out"])
        .arg(&out));
    assert!(ok, "{log}");
    assert!(log.contains("C/M/Y steps do nothing on B&W"), "{log}");
    assert!(log.contains("f001 DSC_0001.dng [D+1 K0]"), "{log}");
    let t = halid_io::read_tiff16(&out.join("dsc_0001.tif")).unwrap();
    assert_eq!(
        t.layout.channels,
        halid_io::Channels::Grey,
        "B&W is written as greyscale (FR-EXP-01)"
    );
    assert_eq!(
        t.icc.unwrap(),
        halid_io::icc::icc_bytes(OutputSpace::Srgb, halid_io::Channels::Grey).unwrap(),
        "with a grey profile (FR-EXP-02)"
    );
}

/// FR-CONV-03: the eyedropper samples the film base from a region of a
/// frame's rebate, given in full-resolution pixels, and makes it the roll's,
/// by hand; a region on the picture is refused, as in the app. With auto
/// levels the output barely depends on the base (a base error is a constant
/// density offset that Lo/Hi absorb), so it matches the auto base's.
#[test]
fn base_eyedropper_region() {
    let d = tempfile::tempdir().unwrap();
    let roll = synthroll::write_capture_roll(
        d.path(),
        halid_core::model::Format::Mm35,
        &halid_core::synth::CaptureSpec::mm35(1800, 1200),
        2,
    )
    .unwrap();
    let convert = |out: &str, extra: &[&str]| {
        run(halid_cli(d.path())
            .arg("convert")
            .arg(&roll.roll_dir)
            .args(extra)
            .arg("--out")
            .arg(d.path().join(out))
            .arg("--save"))
    };
    let (ok, log) = convert("auto", &[]);
    assert!(ok, "{log}");
    assert_eq!(
        saved_variant(&roll.roll_dir).base.mode,
        halid_core::model::BaseMode::Auto
    );
    // A strip of rebate above the picture's top edge, mid-frame: the holder
    // shows 1.5 mm of it, about 64 px here.
    let [tl, tr, br, _] = roll.frames[0].corners;
    let (mid, top) = (((tl[0] + tr[0]) / 2.0) as usize, tl[1].min(tr[1]) as usize);
    let (ok, log) = convert(
        "picked",
        &[
            "--base-region",
            &format!("f001:{},{},400,30", mid - 200, top - 45),
        ],
    );
    assert!(ok && log.contains("film base (Manual)"), "{log}");
    let saved = saved_variant(&roll.roll_dir);
    assert_eq!(saved.base.mode, halid_core::model::BaseMode::Manual);
    let (picked, truth) = (saved.base.rgb.unwrap(), roll.frames[0].base);
    for c in 0..3 {
        assert!(
            (picked[c] / truth[c] - 1.0).abs() < 0.01,
            "channel {c}: {picked:?} against the film's {truth:?}"
        );
    }
    let a = halid_io::read_tiff16(&d.path().join("auto/cap_0002.tif")).unwrap();
    let b = halid_io::read_tiff16(&d.path().join("picked/cap_0002.tif")).unwrap();
    let de = halid_cli::golden::compare_u16(
        &a.rgb(),
        &b.rgb(),
        a.layout.width as usize,
        OutputSpace::Srgb,
        None,
    );
    assert!(de.mean < 0.05 && de.max < 0.5, "{de:?}");
    // On the picture, the base can't be sampled.
    let centre = (
        ((tl[0] + br[0]) / 2.0) as usize,
        ((tl[1] + br[1]) / 2.0) as usize,
    );
    let (ok, log) = convert(
        "refused",
        &[
            "--base-region",
            &format!("f001:{},{},40,40", centre.0, centre.1),
        ],
    );
    assert!(
        !ok && log.contains("lies on the picture, not the film's rebate"),
        "{log}"
    );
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
        let (ok, log) = run(halid_cli(d.path())
            .arg("convert")
            .arg(&roll.roll_dir)
            .arg("--flat")
            .arg(&roll.flat)
            .args(extra)
            .arg("--out")
            .arg(&out));
        assert!(ok, "{log}");
        (
            halid_io::read_tiff16(&out.join("dsc_0001.tif")).unwrap(),
            log,
        )
    };
    let (reference, log) = convert("reference", &[]);
    assert!(!log.contains("ignores outlier"), "{log}");

    // Frame 9: snow, 5% of it denser than any highlight on the roll. One
    // tone per 4 × 4 block, as in a picture: a tone per pixel would reach
    // red, green and blue through different photosites, and the proxy's
    // green, two photosites averaged, would never reach the snow's tail.
    let (w, h) = (600usize, 396usize);
    let mut rng = halid_core::synth::SplitMix64(5);
    let blocks: Vec<f32> = (0..w.div_ceil(4) * h.div_ceil(4))
        .map(|_| {
            let r = rng.next_f32();
            if r < 0.05 {
                1.05 + 0.1 * rng.next_f32()
            } else if r < 0.9 {
                0.75 + 0.2 * rng.next_f32()
            } else {
                0.4 + 0.3 * rng.next_f32()
            }
        })
        .collect();
    let scene: Vec<[f32; 3]> = (0..w * h)
        .map(|i| [blocks[(i / w / 4) * w.div_ceil(4) + i % w / 4]; 3])
        .collect();
    let img = roll
        .synthetic_film
        .expose(&scene, w, h, spec.exposure, spec.vignetting);
    synthroll::write_dng(
        &roll.roll_dir.join("DSC_0009.dng"),
        &img,
        synthroll::Cfa::Bayer,
        "snow",
    )
    .unwrap();

    let (robust, log) = convert("robust", &[]);
    assert!(
        log.contains("white point ignores outlier frame(s) f009"),
        "{log}"
    );
    let (plain, log) = convert("plain", &["--no-outlier-rejection"]);
    assert!(!log.contains("ignores outlier"), "{log}");

    let de = |a: &halid_io::Tiff16, b: &halid_io::Tiff16| {
        halid_cli::golden::compare_u16(
            &a.rgb(),
            &b.rgb(),
            a.layout.width as usize,
            OutputSpace::Srgb,
            None,
        )
    };
    let robust_de = de(&reference, &robust);
    let plain_de = de(&reference, &plain);
    assert!(
        robust_de.max < 0.5,
        "with rejection, f001 renders as before: {robust_de:?}"
    );
    assert!(
        plain_de.mean > 1.0,
        "plain pooling visibly shifts f001: {plain_de:?}"
    );
}

/// FR-LVL-06 end to end: the roll levels saved in the variant are identical
/// with and without Lab steps on every frame.
#[test]
fn saved_levels_ignore_steps() {
    let d = tempfile::tempdir().unwrap();
    let roll = synthroll::write_roll(d.path(), &SynthSpec::c41(5, 480, 318)).unwrap();
    let levels = |out: &str, steps: &[&str]| {
        let (ok, log) = run(halid_cli(d.path())
            .arg("convert")
            .arg(&roll.roll_dir)
            .arg("--flat")
            .arg(&roll.flat)
            .args(steps)
            .arg("--out")
            .arg(d.path().join(out))
            .arg("--save"));
        assert!(ok, "{log}");
        saved_variant(&roll.roll_dir).levels.roll.unwrap()
    };
    let plain = levels("a", &[]);
    let stepped = levels(
        "b",
        &["--steps", "*:d=7,c=-3,m=2,y=4,k=3", "--invert-color"],
    );
    assert_eq!(plain, stepped);
}

/// Migration (FR-DATA-05) through the CLI: an M0 folder (schema v1
/// roll.json) converts with its saved steps and states, and is migrated to
/// scan.json plus variants/default.json, keeping roll.json as roll.json.v1.
#[test]
fn migrates_an_m0_folder() {
    let d = tempfile::tempdir().unwrap();
    let roll = synthroll::write_roll(d.path(), &SynthSpec::c41(3, 360, 240)).unwrap();
    let v1 = r#"{
      "schemaVersion": 1,
      "roll": { "name": "test roll", "filmType": "c41", "stock": "Portra 400" },
      "base": { "mode": "auto", "rgb": null },
      "grid": { "pageSize": 6, "activeFrame": 2 },
      "frames": [
        { "id": "f001", "file": "DSC_0001.dng", "index": 1, "state": "accepted", "lab": { "d": 3, "c": 0, "m": 0, "y": 0, "k": 0 } },
        { "id": "f002", "file": "DSC_0002.dng", "index": 2, "state": "skipped" },
        { "id": "f003", "file": "DSC_0003.dng", "index": 3 }
      ]
    }"#;
    std::fs::create_dir_all(roll.roll_dir.join(".filmconv")).unwrap();
    std::fs::write(roll.roll_dir.join(".filmconv/roll.json"), v1).unwrap();

    let out = d.path().join("out");
    let (ok, log) = run(halid_cli(d.path())
        .arg("convert")
        .arg(&roll.roll_dir)
        .arg("--flat")
        .arg(&roll.flat)
        .arg("--out")
        .arg(&out)
        .arg("--data-dir")
        .arg(d.path().join("data")));
    assert!(ok, "{log}");
    assert!(
        log.contains("migrated") && log.contains("roll.json.v1"),
        "{log}"
    );
    assert!(
        log.contains("f001 DSC_0001.dng [D+3 C0 M0 Y0 K0 S0]"),
        "the M0 steps are used: {log}"
    );
    assert!(log.contains("f002 DSC_0002.dng: skipped"), "{log}");
    assert_eq!(names(&out), ["dsc_0001.tif", "dsc_0003.tif"]);

    let state = roll.roll_dir.join(".halid");
    assert_eq!(
        std::fs::read_to_string(state.join("roll.json.v1")).unwrap(),
        v1
    );
    assert!(!state.join("roll.json").exists());
    let scan = ScanStore::new(&roll.roll_dir, None)
        .load_scan(&mut CountingIds::default())
        .unwrap()
        .unwrap();
    assert_eq!(scan.file.roll.name, "test roll");
    assert_eq!(scan.file.roll.stock.unwrap().id, "kodak-portra-400");
    let v = saved_variant(&roll.roll_dir);
    assert_eq!(v.strip.active_frame, 2);
    assert_eq!(
        v.frames[&"f001".into()].state,
        halid_core::FrameState::Accepted
    );
    assert_eq!(
        v.frames[&"f002".into()].state,
        halid_core::FrameState::Skipped
    );
}

/// The app open on the library would write over what `--save` saves:
/// refused before any work, saying so. Without `--save`, nothing is
/// written there, and Halid being open is no matter.
#[test]
fn save_is_refused_while_halid_is_open() {
    let d = tempfile::tempdir().unwrap();
    let roll = synthroll::write_roll(d.path(), &SynthSpec::c41(2, 360, 240)).unwrap();
    let convert = |extra: &[&str]| {
        run(halid_cli(d.path())
            .arg("convert")
            .arg(&roll.roll_dir)
            .args(extra)
            .arg("--out")
            .arg(d.path().join("out")))
    };
    let app = halid_io::dirs::hold(&d.path().join("app/data")).unwrap();
    let (ok, log) = convert(&["--save"]);
    assert!(
        !ok && log.contains("Halid is open on this library"),
        "{log}"
    );
    assert!(!roll.roll_dir.join(".halid").exists(), "nothing saved");
    let (ok, log) = convert(&[]);
    assert!(ok, "{log}");
    drop(app);
    let (ok, log) = convert(&["--save"]);
    assert!(ok && roll.roll_dir.join(".halid").exists(), "{log}");
}

/// `--variant` and the library's pick choose what is rendered (§9.6).
#[test]
fn renders_the_picked_or_named_variant() {
    use halid_core::model::{FrameState, LibraryFile, Pick, RollEntry, ScanEntry, VariantMeta};

    let d = tempfile::tempdir().unwrap();
    let roll = synthroll::write_roll(d.path(), &SynthSpec::c41(2, 360, 240)).unwrap();
    let data = d.path().join("data");
    let convert = |out: &str, extra: &[&str]| {
        run(halid_cli(d.path())
            .arg("convert")
            .arg(&roll.roll_dir)
            .arg("--flat")
            .arg(&roll.flat)
            .args(extra)
            .arg("--out")
            .arg(d.path().join(out))
            .arg("--data-dir")
            .arg(&data))
    };
    // A first save creates the scan and its default variant.
    let (ok, log) = convert("a", &["--save"]);
    assert!(ok && log.contains("variant 'default'"), "{log}");
    // A second variant, "warm", with frame 1 skipped, as the roll's pick.
    let store = ScanStore::new(&roll.roll_dir, Some(&data));
    let scan = store
        .load_scan(&mut CountingIds::default())
        .unwrap()
        .unwrap()
        .file;
    let mut warm = Variant::new(
        VariantMeta {
            id: "v-0000beef".into(),
            name: "warm".into(),
            film_type: halid_core::FilmType::C41,
            bw_source: Default::default(),
        },
        &scan.scan,
    );
    warm.frames.get_mut(&"f001".into()).unwrap().state = FrameState::Skipped;
    store.save_variant(&scan.scan.id, &warm).unwrap();
    let library = LibraryFile::new(vec![RollEntry {
        meta: scan.roll.clone(),
        scans: vec![ScanEntry {
            id: scan.scan.id.clone(),
            path: roll.roll_dir.clone(),
            summary: None,
        }],
        pick: Some(Pick {
            scan: scan.scan.id.clone(),
            variant: warm.meta.id.clone(),
        }),
    }]);
    halid_io::library_store::save(&data, &library).unwrap();

    let (ok, log) = convert("pick", &[]);
    assert!(
        ok && log.contains("variant 'v-0000beef'") && log.contains("f001 DSC_0001.dng: skipped"),
        "the pick: {log}"
    );
    let (ok, log) = convert("named", &["--variant", "default"]);
    assert!(
        ok && log.contains("variant 'default'") && !log.contains("skipped"),
        "--variant wins: {log}"
    );
    let (ok, log) = convert("missing", &["--variant", "v-nope"]);
    assert!(
        !ok && log.contains("no variant 'v-nope'") && log.contains("default, v-0000beef"),
        "{log}"
    );
    // A pick naming a variant the folder no longer holds: one it has is rendered (#189).
    let gone = LibraryFile::new(vec![RollEntry {
        pick: Some(Pick {
            scan: scan.scan.id.clone(),
            variant: "v-gone".into(),
        }),
        ..library.rolls[0].clone()
    }]);
    halid_io::library_store::save(&data, &gone).unwrap();
    let (ok, log) = convert("gone", &[]);
    assert!(
        ok && (log.contains("variant 'default'") || log.contains("variant 'v-0000beef'")),
        "{log}"
    );
}

/// Manual corners, per-frame rotation and straightening, lens and
/// print-curve overrides from the CLI.
#[test]
fn crop_rotate_and_print_overrides() {
    let d = tempfile::tempdir().unwrap();
    let roll = synthroll::write_roll(d.path(), &SynthSpec::c41(2, 600, 400)).unwrap();
    let base = |out: &str, extra: &[&str]| {
        let out = d.path().join(out);
        let (ok, log) = run(halid_cli(d.path())
            .arg("convert")
            .arg(&roll.roll_dir)
            .arg("--flat")
            .arg(&roll.flat)
            .args(extra)
            .arg("--out")
            .arg(&out));
        assert!(ok, "{log}");
        (
            halid_io::read_tiff16(&out.join("dsc_0001.tif")).unwrap(),
            halid_io::read_tiff16(&out.join("dsc_0002.tif")).unwrap(),
        )
    };
    // A 400 × 300 frame, cropped to 35mm's 3:2 (FR-GEO-02).
    let (a1, a2) = base("crop", &["--crop", "100,50,500,350", "--rotate", "f002:1"]);
    assert_eq!((a1.layout.width, a1.layout.height), (400, 266));
    assert_eq!(
        (a2.layout.width, a2.layout.height),
        (266, 400),
        "f002 turned a quarter clockwise"
    );
    let (s1, s2) = base(
        "straight",
        &["--crop", "100,50,500,350", "--straighten", "f001:3"],
    );
    assert!(
        s1.layout.width < 400
            && s1.layout.height < 266
            && (s1.layout.width as f64 / s1.layout.height as f64 - 1.5).abs() < 0.02,
        "{}×{}",
        s1.layout.width,
        s1.layout.height
    );
    assert_eq!(
        (s2.layout.width, s2.layout.height),
        (400, 266),
        "only f001 is straightened"
    );
    // Mirrored captures come out flipped back, pixel for pixel, and a
    // quarter turn is clockwise as shown (FR-GEO-03).
    let pixels = |t: &halid_io::Tiff16| {
        Image::from_vec(
            t.layout.width as usize,
            t.layout.height as usize,
            t.samples.chunks(3).map(|p| [p[0], p[1], p[2]]).collect(),
        )
    };
    let (m1, m2) = base(
        "mirrored",
        &[
            "--crop",
            "100,50,500,350",
            "--mirrored",
            "--rotate",
            "f002:1",
        ],
    );
    assert!(
        pixels(&m1) == flip_h(&pixels(&a1)),
        "f001 mirrored left to right"
    );
    let plain = rotate90(&pixels(&a2), -1);
    assert!(
        pixels(&m2) == rotate90(&flip_h(&plain), 1),
        "f002 mirrored, then turned clockwise"
    );
    let (lens, _) = base("lens", &["--k1", "-0.04", "--perspective", "off"]);
    assert!(lens.layout.width > 0);
    let (plain, _) = base("plain", &[]);
    let (soft, _) = base("soft", &["--print-gamma", "3", "--print-n0", "0.3"]);
    assert_ne!(plain.samples, soft.samples);
    let (ok, log) = run(halid_cli(d.path())
        .arg("convert")
        .arg(&roll.roll_dir)
        .args(["--crop", "5,5,1", "--out"])
        .arg(d.path().join("bad")));
    assert!(!ok && log.contains("--crop"), "{log}");
}

#[test]
fn bad_arguments_fail_cleanly() {
    let d = tempfile::tempdir().unwrap();
    let roll = synthroll::write_roll(d.path(), &SynthSpec::c41(2, 240, 160)).unwrap();
    let (ok, log) = run(halid_cli(d.path())
        .arg("convert")
        .arg(&roll.roll_dir)
        .args(["--steps", "f099:d=1", "--out"])
        .arg(d.path().join("o")));
    assert!(!ok && log.contains("no frame 'f099'"), "{log}");
    let (ok, log) = run(halid_cli(d.path())
        .arg("convert")
        .arg(&roll.roll_dir)
        .args(["--steps", "f001:q=1", "--out"])
        .arg(d.path().join("o")));
    assert!(!ok && log.contains("unknown control"), "{log}");
    let (ok, log) = run(halid_cli(d.path())
        .arg("convert")
        .arg(d.path().join("missing"))
        .arg("--out")
        .arg(d.path().join("o")));
    assert!(!ok && log.contains("reading roll folder"), "{log}");
}

/// The golden harness's command (§12 golden tests): it runs the case it is
/// given and reports it, and a case it hasn't is an error, never a pass.
/// Every synthetic case is checked once, by the library's test
/// (`tests/golden.rs`).
#[test]
fn golden_check_runs_the_case_it_is_given() {
    let d = tempfile::tempdir().unwrap();
    let check = |case: &str| {
        run(halid_cli(d.path())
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

#[test]
fn probe_reports_synthetic_dng() {
    let d = tempfile::tempdir().unwrap();
    let roll = synthroll::write_roll(d.path(), &SynthSpec::c41(1, 240, 160)).unwrap();
    let (ok, log) = run(halid_cli(d.path())
        .arg("probe")
        .arg(&roll.files[0])
        .arg(d.path().join("nope.NEF")));
    assert!(!ok);
    assert!(
        log.contains("OK") && log.contains("Bayer RGGB  240x156") && log.contains("matrix D65"),
        "{log}"
    );
    assert!(log.contains("FAIL"), "{log}");
}
