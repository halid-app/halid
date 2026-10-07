//! Previews on synthetic negatives (#13): renders coalesce, an analysis
//! sets the base and levels, and skipping a frame moves the roll levels.

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use fc_core::model::{BaseMode, BaseSettings, FrameId, LevelsSettings, VariantLook};
use fc_core::synth::SyntheticFilm;
use fc_core::{FilmType, FrameEdit, Geometry, LabConfig, Levels};
use fc_engine::previews::{Previews, Size, View};
use fc_state::{AnalyseFrame, Fact, RenderFrame, Source};

const BLACK: u16 = 512;
const WHITE: u16 = 16383;

/// A 14-bit RGGB DNG of a synthetic C-41 negative: a horizontal ramp from
/// shadow to highlight, brighter by `lift`.
fn write_frame(path: &Path, lift: f32) {
    let (w, h) = (192, 128);
    let film = SyntheticFilm::c41();
    let scene: Vec<[f32; 3]> = (0..w * h).map(|i| [((i % w) as f32 / w as f32 + lift).min(1.0); 3]).collect();
    let img = film.expose(&scene, w, h, 0.9, 0.0);
    let data: Vec<u16> = img
        .data
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let c = fc_io::dng::BAYER_RGGB[(i / w % 2) * 2 + i % w % 2] as usize;
            (BLACK as f32 + p[c] * (WHITE - BLACK) as f32).round() as u16
        })
        .collect();
    let dng = fc_io::dng::CfaDng {
        width: w as u32,
        height: h as u32,
        pattern: &fc_io::dng::BAYER_RGGB,
        pattern_dim: (2, 2),
        data: &data,
        black_levels: &[BLACK],
        black_repeat: (1, 1),
        white_level: WHITE,
        active_area: None,
        make: "film-converter",
        model: "synthetic",
        color_matrix: fc_core::color::REC2020.xyz_to_rgb(),
        captured: None,
    };
    fc_io::dng::write(path, &dng, fc_io::Overwrite::Replace).unwrap();
}

struct Lab {
    _dir: tempfile::TempDir,
    folder: PathBuf,
    previews: Previews,
    facts: mpsc::Receiver<Fact>,
}

fn lab(frames: usize) -> Lab {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("roll");
    std::fs::create_dir_all(&folder).unwrap();
    for i in 0..frames {
        write_frame(&folder.join(format!("DSC_{:04}.dng", i + 1)), i as f32 * 0.05);
    }
    let (tx, facts) = mpsc::channel();
    let tx = std::sync::Mutex::new(tx);
    let previews = Previews::start(dir.path().join("cache"), 1, move |f| {
        let _ = tx.lock().unwrap().send(f);
    });
    Lab { _dir: dir, folder, previews, facts }
}

fn source(lab: &Lab) -> Source {
    Source { folder: lab.folder.clone(), flat: None, optics: Default::default() }
}

fn look(base: Option<[f32; 3]>, roll: Option<Levels>) -> VariantLook {
    let levels = LevelsSettings { roll, ..Default::default() };
    VariantLook { film_type: FilmType::C41, bw_source: Default::default(), base: BaseSettings { mode: if base.is_some() { BaseMode::Manual } else { BaseMode::Auto }, rgb: base, frame: None }, levels }
}

fn job(index: u32, rev: u64, d: i32) -> RenderFrame {
    let mut edit = FrameEdit::default();
    edit.lab.d = d;
    RenderFrame { frame: FrameId::for_index(index), index, file: format!("DSC_{index:04}.dng"), rev, edit, look: format!("look{rev}") }
}

/// Facts until `done` says stop, or a timeout.
fn collect(lab: &Lab, done: impl Fn(&Fact) -> bool) -> Vec<Fact> {
    let mut out = Vec::new();
    let deadline = Instant::now() + Duration::from_secs(30);
    while let Ok(f) = lab.facts.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
        let stop = done(&f);
        out.push(f);
        if stop {
            break;
        }
    }
    out
}

fn analyse(lab: &Lab, skipped: &[bool]) -> (Option<[f32; 3]>, Option<Levels>) {
    let frames = skipped
        .iter()
        .enumerate()
        .map(|(i, &skipped)| AnalyseFrame { frame: FrameId::for_index(i as u32 + 1), file: format!("DSC_{:04}.dng", i + 1), geometry: Geometry::default(), skipped })
        .collect();
    lab.previews.analyse("s-1".into(), "default".into(), source(lab), look(None, None), frames);
    let facts = collect(lab, |f| matches!(f, Fact::Analysed { .. }));
    match facts.last() {
        Some(Fact::Analysed { base, roll, .. }) => (*base, *roll),
        other => panic!("{other:?}"),
    }
}

#[test]
fn an_analysis_samples_the_base_and_sets_roll_levels_without_the_skipped_frames() {
    let lab = lab(3);
    let (base, roll) = analyse(&lab, &[false, false, false]);
    let base = base.expect("an automatic base is sampled");
    // The base is the film's, near the synthetic mask (relative to full scale).
    let film = SyntheticFilm::c41().base;
    assert!(base[0] > base[1] && base[1] > base[2], "orange: {base:?} vs {film:?}");
    let all = roll.expect("levels");
    // Skipping the brightest frame moves the roll levels (FR-LAB-08).
    let (_, without) = analyse(&lab, &[false, false, true]);
    assert_ne!(Some(all), without);
}

#[test]
fn a_burst_of_revisions_renders_only_the_latest() {
    let lab = lab(1);
    let (base, roll) = analyse(&lab, &[false]);
    let look = look(base, roll);
    let lab_config = LabConfig::default();
    for rev in 1..=20 {
        lab.previews.render("s-1".into(), "default".into(), source(&lab), look, lab_config, vec![job(1, rev, rev as i32 % 5)]);
    }
    let facts = collect(&lab, |f| matches!(f, Fact::Rendered { rev: 20, .. }));
    let revs: Vec<u64> = facts.iter().filter_map(|f| if let Fact::Rendered { rev, .. } = f { Some(*rev) } else { None }).collect();
    assert_eq!(revs.last(), Some(&20));
    assert!(revs.len() <= 3, "{revs:?}: renders that were already stale were dropped");
    // The latest is what the protocol serves; a detail render comes on request.
    let key = ("s-1".into(), "default".into(), FrameId::for_index(1));
    let tile = lab.previews.frame(&key, Size::Tile, 20, false, View::Final, Duration::from_secs(5)).expect("rendered");
    assert_eq!(&tile[..2], [0xFF, 0xD8], "a JPEG");
    assert!(lab.previews.frame(&key, Size::Detail, 20, false, View::Final, Duration::from_secs(5)).is_some());
    assert!(lab.previews.frame(&key, Size::Tile, 20, true, View::Final, Duration::from_secs(5)).is_some(), "the before view");
    // Its thumbnail is kept by its look.
    assert!(lab.previews.thumb("s-1", "f001", "look20", Duration::from_secs(5)).is_some());
    assert!(lab.previews.thumb("s-1", "f001", "no-such-look", Duration::from_secs(5)).is_none(), "nothing coming: no wait");
    // A synthetic DNG has no embedded preview.
    assert!(lab.previews.embedded(&"s-1".into(), &FrameId::for_index(1), Duration::ZERO).is_none());
}

/// A JPEG's size, from its start-of-frame marker.
fn jpeg_size(jpeg: &[u8]) -> (u32, u32) {
    let mut i = 2;
    while i + 9 < jpeg.len() {
        let (marker, len) = (jpeg[i + 1], u16::from_be_bytes([jpeg[i + 2], jpeg[i + 3]]) as usize);
        if (0xC0..=0xC2).contains(&marker) {
            return (u16::from_be_bytes([jpeg[i + 7], jpeg[i + 8]]) as u32, u16::from_be_bytes([jpeg[i + 5], jpeg[i + 6]]) as u32);
        }
        i += 2 + len;
    }
    panic!("no SOF marker");
}

#[test]
fn the_frame_and_capture_views_render_on_request() {
    let lab = lab(1);
    let (base, roll) = analyse(&lab, &[false]);
    let look = look(base, roll);
    // A frame turned by 2° keeps a smaller crop; its uncropped frame view
    // shows the whole frame, and the capture views the whole capture.
    let mut job = job(1, 1, 0);
    job.edit.geometry.straighten = 2.0;
    lab.previews.render("s-1".into(), "default".into(), source(&lab), look, LabConfig::default(), vec![job]);
    let facts = collect(&lab, |f| matches!(f, Fact::Rendered { rev: 1, .. }));
    let Some(Fact::Rendered { capture, .. }) = facts.last() else { panic!("{facts:?}") };
    assert!(capture[0] > 0 && capture[1] > 0, "the capture's size comes with the render");
    let key = ("s-1".into(), "default".into(), FrameId::for_index(1));
    let size = |view| jpeg_size(&lab.previews.frame(&key, Size::Tile, 1, false, view, Duration::from_secs(5)).expect("a view"));
    let (final_, frame, negative, converted) = (size(View::Final), size(View::Frame), size(View::CaptureNegative), size(View::CaptureConverted));
    assert!(frame.0 > final_.0 && frame.1 > final_.1, "uncropped: {frame:?} vs {final_:?}");
    assert_eq!(negative, converted, "both show the whole capture");
    assert!(negative.0 >= frame.0, "{negative:?} vs {frame:?}");
}

#[test]
fn each_frame_is_found_once_and_reported_to_every_analysis() {
    let lab = lab(2);
    let frames: Vec<AnalyseFrame> =
        (1..=2).map(|i| AnalyseFrame { frame: FrameId::for_index(i), file: format!("DSC_{i:04}.dng"), geometry: Geometry::default(), skipped: false }).collect();
    let detections = |lab: &Lab| {
        lab.previews.analyse("s-1".into(), "default".into(), source(lab), look(None, None), frames.clone());
        collect(lab, |f| matches!(f, Fact::Analysed { .. })).into_iter().filter(|f| matches!(f, Fact::FrameDetected { .. })).count()
    };
    let cached = |lab: &Lab| {
        let proxies = lab._dir.path().join("cache/proxies");
        std::fs::read_dir(proxies).unwrap().flat_map(|d| std::fs::read_dir(d.unwrap().path()).unwrap()).filter(|f| f.as_ref().unwrap().file_name().to_string_lossy().starts_with("detect-")).count()
    };
    assert_eq!(detections(&lab), 2, "each frame's detection is reported");
    assert_eq!(cached(&lab), 2, "and kept with its proxies");
    assert_eq!(detections(&lab), 2, "reported again by the next analysis");
    assert_eq!(cached(&lab), 2, "from the cache: detection ran once per proxy");
}

#[test]
fn a_frame_without_a_base_waits_for_the_analysis() {
    let lab = lab(1);
    lab.previews.render("s-1".into(), "default".into(), source(&lab), look(None, None), LabConfig::default(), vec![job(1, 1, 0)]);
    assert!(lab.facts.recv_timeout(Duration::from_millis(500)).is_err(), "nothing to render yet");
}
