//! Frame detection on whole synthetic captures, through the RAW decoder.

use halid_cli::detect_check::{self, Verdict};
use halid_cli::headless::{convert, Convert};
use halid_cli::synthroll::{self, CaptureTruth};
use halid_core::detect;
use halid_core::geometry::CornerOrigin;
use halid_core::model::Format;
use halid_core::synth::CaptureSpec;
use halid_engine::analysis;

fn distance(a: [f32; 2], b: [f32; 2]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

fn close(a: [f32; 3], b: [f32; 3], within: f32) -> bool {
    a.iter().zip(b).all(|(a, b)| (a / b - 1.0).abs() <= within)
}

/// Unsure where no capture shows two opposite sides, so the roll can't measure its gate.
fn sure_as(roll: &str) -> CornerOrigin {
    match roll {
        "35mm-hidden" | "35mm-tight" | "6x7-hidden" => CornerOrigin::Unsure,
        _ => CornerOrigin::Detected,
    }
}

#[test]
fn every_capture_is_found_to_within_two_detail_pixels() {
    let d = tempfile::tempdir().unwrap();
    for (name, roll) in synthroll::write_capture_set(d.path(), 1800, 1200, 2).unwrap() {
        for t in &roll.frames {
            let (proxy, _) = analysis::decode(&roll.roll_dir.join(&t.file), None).unwrap();
            let detail = analysis::detail(&proxy);
            let found = detect::detect(&detail, roll.format.aspect());
            let corners = found
                .corners
                .unwrap_or_else(|| panic!("{name} {}: no frame", t.file));
            assert_eq!(corners.origin, sure_as(&name), "{name} {}", t.file);
            // Alone, an unsure frame has no roll to tell its size: its crops are checked below.
            if corners.origin == CornerOrigin::Detected {
                let worst = corners
                    .points
                    .iter()
                    .zip(t.crop)
                    .map(|(&a, b)| distance(a, b) * detail.scale)
                    .fold(0.0, f32::max);
                assert!(
                    worst <= 2.0,
                    "{name} {}: off by {worst:.2} detail px",
                    t.file
                );
            }
            // #433: a thin strip of rebate in the window reads as light; the base is the lip's.
            if name == "35mm-rebate" {
                continue;
            }
            assert!(
                close(found.base.unwrap(), t.base, 0.005),
                "{name} {}: base {:?} vs {:?}",
                t.file,
                found.base,
                t.base
            );
        }
    }
}

#[test]
fn the_detection_check_finds_the_synthetic_captures_sure_and_right() {
    let d = tempfile::tempdir().unwrap();
    for (roll, truth) in detect_check::synthetic(d.path(), 1800, 1200, 3).unwrap() {
        let sure = sure_as(&roll.name) == CornerOrigin::Detected;
        let found = detect_check::find(&roll).unwrap();
        let result = detect_check::score(&roll.name, &found, &truth, detect_check::TOLERANCE);
        assert!(
            result.frames.len() == 3
                && result
                    .frames
                    .iter()
                    .all(|f| f.sure == sure && f.verdict == Verdict::Right && f.off_film == 0),
            "{}",
            detect_check::report(&result)
        );
        assert!(
            detect_check::sheets(&roll, &found, &truth)
                .unwrap()
                .iter()
                .all(|j| j.starts_with(&[0xFF, 0xD8])),
            "two JPEGs"
        );
    }
}

/// A crop placed by hand that fits every frame, shrunk by `margin` of its size.
fn inside_all(frames: &[CaptureTruth], margin: f32) -> [f32; 4] {
    let x0 = frames
        .iter()
        .map(|t| t.corners[0][0].max(t.corners[3][0]))
        .fold(f32::MIN, f32::max);
    let y0 = frames
        .iter()
        .map(|t| t.corners[0][1].max(t.corners[1][1]))
        .fold(f32::MIN, f32::max);
    let x1 = frames
        .iter()
        .map(|t| t.corners[1][0].min(t.corners[2][0]))
        .fold(f32::MAX, f32::min);
    let y1 = frames
        .iter()
        .map(|t| t.corners[2][1].min(t.corners[3][1]))
        .fold(f32::MAX, f32::min);
    let (mx, my) = ((x1 - x0) * margin, (y1 - y0) * margin);
    [x0 + mx, y0 + my, x1 - mx, y1 - my]
}

#[test]
fn a_roll_in_its_holder_converts_as_one_cropped_by_hand() {
    let d = tempfile::tempdir().unwrap();
    let spec = CaptureSpec::mm35(1800, 1200);
    // A roll of its own for each run: the engine saves its state in it.
    let run = |crop: fn(&[CaptureTruth]) -> Option<[f32; 4]>, name: &str| {
        let dir = d.path().join(name);
        let roll = synthroll::write_capture_roll(&dir, Format::Mm35, &spec, 4).unwrap();
        let mut c = Convert::new(&roll.roll_dir, dir.join("out"));
        c.crop = crop(&roll.frames);
        (roll, convert(&c).unwrap())
    };
    let (roll, detected) = run(|_| None, "detected");
    let (_, by_hand) = run(|frames| Some(inside_all(frames, 0.01)), "by-hand");
    let (a, b) = (
        detected.variant.levels.roll.unwrap(),
        by_hand.variant.levels.roll.unwrap(),
    );
    // Levels are densities: within 1% of their range.
    for c in 0..3 {
        let range = b.hi[c] - b.lo[c];
        assert!(
            (a.lo[c] - b.lo[c]).abs() <= 0.01 * range && (a.hi[c] - b.hi[c]).abs() <= 0.01 * range,
            "{a:?} vs {b:?}"
        );
    }
    // The base from the rebate, against the film's.
    let base = detected.variant.base.rgb.unwrap();
    assert!(
        close(base, roll.frames[0].base, 0.005),
        "{base:?} vs {:?}",
        roll.frames[0].base
    );
    assert!(detected.frames.iter().all(|(f, _)| f
        .edit
        .geometry
        .corners
        .is_some_and(|c| c.origin == CornerOrigin::Detected)));
}
