//! Previews on synthetic negatives.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use halid_core::model::{BaseMode, BaseSettings, FrameId, LevelsSettings, StockAxis, VariantLook};
use halid_core::neutral::NeutralAxis;
use halid_core::synth::SyntheticFilm;
use halid_core::{FilmType, FrameEdit, Geometry, LabConfig, Levels, RgbImage};
use halid_engine::previews::{FrameKey, PixelSize, Previews, Proxy, View};
use halid_engine::{Ask, BeforeShows, ClipEnd, Crop, SampleError};
use halid_io::dng::{Cfa, Synthetic};
use halid_state::{AnalyseFrame, Fact, FileProblem, FlatCheck, FlatState, RenderFrame, Source};

/// A synthetic C-41 negative: a horizontal ramp from shadow to highlight, brighter by `lift`.
fn write_frame(path: &Path, lift: f32) {
    let (w, h) = (192, 128);
    let film = SyntheticFilm::c41();
    let scene: Vec<[f32; 3]> = (0..w * h)
        .map(|i| [((i % w) as f32 / w as f32 + lift).min(1.0); 3])
        .collect();
    write_dng(path, &film.expose(&scene, w, h, 0.9, 0.0));
}

/// A linear image as a 14-bit RGGB DNG, camera primaries Rec.2020.
fn write_dng(path: &Path, img: &RgbImage) {
    halid_io::dng::write_linear(
        path,
        img,
        &Synthetic {
            cfa: Cfa::Bayer,
            make: "Halid",
            model: "synthetic",
            captured: None,
            exposure: None,
        },
    )
    .unwrap();
}

struct Lab {
    _dir: tempfile::TempDir,
    folder: PathBuf,
    previews: Previews,
    facts: mpsc::Receiver<Fact>,
}

fn lab(frames: usize) -> Lab {
    lab_with(frames, |_| {})
}

/// `before` sees each fact before it's reported, on the thread that reports it.
fn lab_with(frames: usize, before: impl Fn(&Fact) + Send + Sync + 'static) -> Lab {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("roll");
    std::fs::create_dir_all(&folder).unwrap();
    for i in 0..frames {
        write_frame(
            &folder.join(format!("DSC_{:04}.dng", i + 1)),
            i as f32 * 0.05,
        );
    }
    let (tx, facts) = mpsc::channel();
    let previews = Previews::start(dir.path().join("cache"), 1, move |f| {
        before(&f);
        let _ = tx.send(f);
    });
    Lab {
        _dir: dir,
        folder,
        previews,
        facts,
    }
}

fn source(lab: &Lab) -> Source {
    Source {
        folder: lab.folder.clone(),
        flat: None,
        optics: Default::default(),
    }
}

fn look(base: Option<[f32; 3]>, roll: Option<Levels>) -> VariantLook {
    let levels = LevelsSettings {
        roll,
        ..Default::default()
    };
    VariantLook {
        film_type: FilmType::C41,
        bw_source: Default::default(),
        base: BaseSettings {
            mode: if base.is_some() {
                BaseMode::Manual
            } else {
                BaseMode::Auto
            },
            rgb: base,
            frame: None,
            ..Default::default()
        },
        levels,
        recipe: None,
    }
}

fn job(index: u32, rev: u64, d: i32) -> RenderFrame {
    let mut edit = FrameEdit::default();
    edit.lab.d = d;
    RenderFrame {
        frame: FrameId::for_index(index),
        index,
        file: format!("DSC_{index:04}.dng"),
        rev,
        edit,
        look: format!("look{rev}"),
    }
}

/// Facts until `done` says stop, or a timeout.
fn collect(lab: &Lab, done: impl Fn(&Fact) -> bool) -> Vec<Fact> {
    let mut out = Vec::new();
    let deadline = Instant::now() + Duration::from_secs(30);
    while let Ok(f) = lab
        .facts
        .recv_timeout(deadline.saturating_duration_since(Instant::now()))
    {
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
        .map(|(i, &skipped)| AnalyseFrame {
            frame: FrameId::for_index(i as u32 + 1),
            file: format!("DSC_{:04}.dng", i + 1),
            geometry: Geometry::default(),
            skipped,
            find_blank: false,
        })
        .collect();
    lab.previews.analyse(
        "s-1".into(),
        "default".into(),
        1,
        source(lab),
        look(None, None),
        frames,
        None,
    );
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
    assert!(
        base[0] > base[1] && base[1] > base[2],
        "orange: {base:?} vs {film:?}"
    );
    let all = roll.expect("levels");
    // Skipping the brightest frame moves the roll levels (FR-LAB-08).
    let (_, without) = analyse(&lab, &[false, false, true]);
    assert_ne!(Some(all), without);
}

/// FR-CONV-02: a stop less and half a stop more by EXIF, each frame's base following: all alike.
#[test]
fn frames_scanned_at_other_exposures_render_as_at_the_rolls() {
    use halid_core::model::Exposure;
    let lab = lab(0);
    let (w, h) = (192, 128);
    let scene: Vec<[f32; 3]> = (0..w * h).map(|i| [(i % w) as f32 / w as f32; 3]).collect();
    let negative = SyntheticFilm::c41().expose(&scene, w, h, 0.4, 0.0);
    let stops = [0.0f32, -1.0, 0.5];
    for (i, &stops) in stops.iter().enumerate() {
        let mut img = negative.clone();
        img.data
            .iter_mut()
            .for_each(|p| *p = p.map(|c| c * stops.exp2()));
        halid_io::dng::write_linear(
            &lab.folder.join(format!("DSC_{:04}.dng", i + 1)),
            &img,
            &Synthetic {
                cfa: Cfa::Bayer,
                make: "Halid",
                model: "synthetic",
                captured: None,
                exposure: Some(Exposure {
                    time: stops.exp2() / 250.0,
                    aperture: Some(5.6),
                    iso: Some(200),
                }),
            },
        )
        .unwrap();
    }
    let frames = (1..=3)
        .map(|i| AnalyseFrame {
            frame: FrameId::for_index(i),
            file: format!("DSC_{i:04}.dng"),
            geometry: Geometry::default(),
            skipped: false,
            find_blank: false,
        })
        .collect();
    lab.previews.analyse(
        "s-1".into(),
        "default".into(),
        1,
        source(&lab),
        look(None, None),
        frames,
        None,
    );
    let facts = collect(&lab, |f| matches!(f, Fact::Analysed { .. }));
    let Some(Fact::Analysed {
        base,
        exposure,
        roll,
        ..
    }) = facts.last()
    else {
        panic!("{facts:?}")
    };
    assert_eq!(
        exposure.len(),
        2,
        "the first frame is at the roll's: {exposure:?}"
    );
    for (i, want) in [(2, -1.0), (3, 0.5)] {
        let got = exposure[&FrameId::for_index(i)];
        assert!((got - want).abs() < 0.01, "frame {i}: {got} stops");
    }
    let ev = |exposure: &std::collections::BTreeMap<FrameId, f32>, rev: u64| {
        let mut look = look(*base, *roll);
        look.base.exposure = exposure.clone();
        lab.previews.render(
            "s-1".into(),
            "default".into(),
            source(&lab),
            look,
            LabConfig::default(),
            (1..=3).map(|i| job(i, rev, 0)).collect(),
        );
        let seen = std::cell::Cell::new(0);
        let facts = collect(&lab, |f| {
            if matches!(f, Fact::Rendered { rev: r, .. } if *r == rev) {
                seen.set(seen.get() + 1);
            }
            seen.get() == 3
        });
        let mut ev = [f32::NAN; 3];
        for f in facts {
            if let Fact::Rendered {
                frame,
                stats,
                rev: r,
                ..
            } = f
            {
                if r == rev {
                    ev[frame.as_str()[1..].parse::<usize>().unwrap() - 1] = stats.ev;
                }
            }
        }
        ev
    };
    let even = ev(exposure, 1);
    assert!(
        (even[1] - even[0]).abs() < 0.02 && (even[2] - even[0]).abs() < 0.02,
        "every frame renders alike: {even:?} EV"
    );
    let one_base = ev(&Default::default(), 2);
    assert!(
        (one_base[1] - one_base[0]).abs() > 0.5,
        "against one base, the camera's exposure shows: {one_base:?} EV"
    );
}

/// `before` for [`lab_with`]: a panic, the first time `this` is reported.
fn panic_once(this: impl Fn(&Fact) -> bool + Send + Sync) -> impl Fn(&Fact) + Send + Sync {
    let panicked = AtomicBool::new(false);
    move |f| {
        if this(f) && !panicked.swap(true, Ordering::SeqCst) {
            panic!("a bug");
        }
    }
}

/// NFR-REL-03.
#[test]
fn a_panic_reading_a_frame_fails_that_frame_not_the_rolls_analysis() {
    let lab = lab_with(
        3,
        panic_once(|f| matches!(f, Fact::FrameRead { frame, .. } if frame.as_str() == "f002")),
    );
    let frames = (1..=3)
        .map(|i| AnalyseFrame {
            frame: FrameId::for_index(i),
            file: format!("DSC_{i:04}.dng"),
            geometry: Geometry::default(),
            skipped: false,
            find_blank: false,
        })
        .collect();
    lab.previews.analyse(
        "s-1".into(),
        "default".into(),
        1,
        source(&lab),
        look(None, None),
        frames,
        None,
    );
    let facts = collect(&lab, |f| matches!(f, Fact::Analysed { .. }));
    let problems: Vec<_> = facts
        .iter()
        .filter_map(|f| match f {
            Fact::FrameRead { frame, problem, .. } => Some((frame.as_str(), *problem)),
            _ => None,
        })
        .collect();
    assert_eq!(problems.len(), 3, "{problems:?}");
    assert!(problems.contains(&("f002", Some(FileProblem::Other))));
    assert!(
        matches!(facts.last(), Some(Fact::Analysed { base: Some(_), .. })),
        "{:?}",
        facts.last()
    );
}

/// NFR-REL-03.
#[test]
fn a_panic_rendering_fails_that_render_not_the_worker() {
    let lab = lab_with(1, panic_once(|f| matches!(f, Fact::Rendered { .. })));
    let (base, roll) = analyse(&lab, &[false]);
    let look = look(base, roll);
    for rev in [1, 2] {
        lab.previews.render(
            "s-1".into(),
            "default".into(),
            source(&lab),
            look.clone(),
            LabConfig::default(),
            vec![job(1, rev, 0)],
        );
        let facts = collect(&lab, |f| {
            matches!(f, Fact::Rendered { .. } | Fact::RenderFailed { .. })
        });
        match (rev, facts.last()) {
            (
                1,
                Some(Fact::RenderFailed {
                    rev: 1, problem, ..
                }),
            ) => {
                assert_eq!(*problem, FileProblem::Other)
            }
            (2, Some(Fact::Rendered { rev: 2, .. })) => {}
            (_, other) => panic!("{rev}: {other:?}"),
        }
    }
}

/// As quitting does: only the frames under way finish (#509).
#[test]
fn stopping_the_previews_does_not_wait_for_the_analysis_under_way() {
    const FRAMES: u32 = 200;
    let lab = lab(FRAMES as usize);
    let frames = (1..=FRAMES)
        .map(|i| AnalyseFrame {
            frame: FrameId::for_index(i),
            file: format!("DSC_{i:04}.dng"),
            geometry: Geometry::default(),
            skipped: false,
            find_blank: false,
        })
        .collect();
    lab.previews.analyse(
        "s-1".into(),
        "default".into(),
        1,
        source(&lab),
        look(None, None),
        frames,
        None,
    );
    collect(&lab, |f| matches!(f, Fact::FrameRead { .. }));
    lab.previews.stop();
    let reads = 1 + std::iter::from_fn(|| lab.facts.try_recv().ok())
        .filter(|f| matches!(f, Fact::FrameRead { .. }))
        .count();
    assert!(reads < FRAMES as usize / 2, "{reads} of {FRAMES} read");
}

#[test]
fn a_burst_of_revisions_renders_only_the_latest() {
    let lab = lab(1);
    let (base, roll) = analyse(&lab, &[false]);
    let look = look(base, roll);
    let lab_config = LabConfig::default();
    for rev in 1..=20 {
        lab.previews.render(
            "s-1".into(),
            "default".into(),
            source(&lab),
            look.clone(),
            lab_config,
            vec![job(1, rev, rev as i32 % 5)],
        );
    }
    let facts = collect(&lab, |f| matches!(f, Fact::Rendered { rev: 20, .. }));
    let revs: Vec<u64> = facts
        .iter()
        .filter_map(|f| {
            if let Fact::Rendered { rev, .. } = f {
                Some(*rev)
            } else {
                None
            }
        })
        .collect();
    assert_eq!(revs.last(), Some(&20));
    assert!(
        revs.len() <= 3,
        "{revs:?}: renders that were already stale were dropped"
    );
    // The latest is what the protocol serves; a detail render comes on request.
    let key = ("s-1".into(), "default".into(), FrameId::for_index(1));
    let tile = lab
        .previews
        .frame(
            &key,
            Proxy::Tile,
            20,
            None,
            View::Final,
            Duration::from_secs(5),
        )
        .expect("rendered");
    assert_eq!(&tile[..4], b"\x89PNG", "a PNG, every sample as rendered");
    assert!(lab
        .previews
        .frame(
            &key,
            Proxy::Detail,
            20,
            None,
            View::Final,
            Duration::from_secs(5)
        )
        .is_some());
    assert!(
        lab.previews
            .frame(
                &key,
                Proxy::Tile,
                20,
                Some(BeforeShows::Auto),
                View::Final,
                Duration::from_secs(5)
            )
            .is_some(),
        "the before view"
    );
    // Its thumbnail is kept by its look.
    assert!(lab
        .previews
        .thumb("s-1", "f001", "look20", Duration::from_secs(5))
        .is_some());
    assert!(
        lab.previews
            .thumb("s-1", "f001", "no-such-look", Duration::from_secs(5))
            .is_none(),
        "nothing coming: no wait"
    );
    // Its file's embedded preview, as a JPEG: the whole frame, as small as it is.
    let embedded = lab
        .previews
        .embedded(&"s-1".into(), &FrameId::for_index(1), Duration::ZERO)
        .expect("the file's preview");
    assert_eq!(jpeg_size(&embedded), (192, 128));
}

#[test]
fn a_folder_listed_for_import_shows_its_files_thumbnails_and_no_others() {
    let lab = lab(0);
    let (roll_12, roll_13) = (
        PathBuf::from("/Volumes/SCANS/roll 12"),
        PathBuf::from("/Volumes/SCANS/roll 13"),
    );
    let thumbnail = vec![0xFF, 0xD8, 0x12];
    lab.previews.list_folder(
        roll_12.clone(),
        HashMap::from([("DSC_0001.NEF".into(), thumbnail.clone())]),
    );
    assert_eq!(
        lab.previews.answer(
            Ask::Listed {
                folder: roll_12.clone(),
                file: "DSC_0001.NEF".into()
            },
            Duration::ZERO
        ),
        Some(thumbnail.clone())
    );
    assert_eq!(
        lab.previews.listed(&roll_12, "DSC_0002.NEF"),
        None,
        "a file without one"
    );
    assert_eq!(
        lab.previews.listed(&roll_13, "DSC_0001.NEF"),
        None,
        "the same name in a folder not listed"
    );
    // The folder listed next takes its place.
    lab.previews.list_folder(
        roll_13.clone(),
        HashMap::from([("DSC_0001.NEF".into(), vec![0xFF, 0xD8, 0x13])]),
    );
    assert_eq!(lab.previews.listed(&roll_12, "DSC_0001.NEF"), None);
    assert_eq!(
        lab.previews.listed(&roll_13, "DSC_0001.NEF"),
        Some(vec![0xFF, 0xD8, 0x13])
    );
}

/// A JPEG's size, from its start-of-frame marker.
fn jpeg_size(jpeg: &[u8]) -> (u32, u32) {
    let mut i = 2;
    while i + 9 < jpeg.len() {
        let (marker, len) = (
            jpeg[i + 1],
            u16::from_be_bytes([jpeg[i + 2], jpeg[i + 3]]) as usize,
        );
        if (0xC0..=0xC2).contains(&marker) {
            return (
                u16::from_be_bytes([jpeg[i + 7], jpeg[i + 8]]) as u32,
                u16::from_be_bytes([jpeg[i + 5], jpeg[i + 6]]) as u32,
            );
        }
        i += 2 + len;
    }
    panic!("no SOF marker");
}

/// A PNG's size, from its header.
fn png_size(png: &[u8]) -> (u32, u32) {
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n", "a PNG");
    (
        u32::from_be_bytes(png[16..20].try_into().unwrap()),
        u32::from_be_bytes(png[20..24].try_into().unwrap()),
    )
}

#[test]
fn the_frame_and_capture_views_render_on_request() {
    let lab = lab(1);
    let (base, roll) = analyse(&lab, &[false]);
    let look = look(base, roll);
    // Turned 2°: a smaller crop; the frame view shows the whole frame, the capture view all of it.
    let mut job = job(1, 1, 0);
    job.edit.geometry.straighten = 2.0;
    lab.previews.render(
        "s-1".into(),
        "default".into(),
        source(&lab),
        look.clone(),
        LabConfig::default(),
        vec![job],
    );
    let facts = collect(&lab, |f| matches!(f, Fact::Rendered { rev: 1, .. }));
    let Some(Fact::Rendered { capture, .. }) = facts.last() else {
        panic!("{facts:?}")
    };
    assert!(
        capture[0] > 0 && capture[1] > 0,
        "the capture's size comes with the render"
    );
    let key = ("s-1".into(), "default".into(), FrameId::for_index(1));
    let size = |view| {
        png_size(
            &lab.previews
                .frame(&key, Proxy::Tile, 1, None, view, Duration::from_secs(5))
                .expect("a view"),
        )
    };
    let (final_, frame, negative, converted) = (
        size(View::Final),
        size(View::Frame),
        size(View::CaptureNegative),
        size(View::CaptureConverted),
    );
    assert!(
        frame.0 > final_.0 && frame.1 > final_.1,
        "uncropped: {frame:?} vs {final_:?}"
    );
    assert_eq!(negative, converted, "both show the whole capture");
    assert!(negative.0 >= frame.0, "{negative:?} vs {frame:?}");
}

#[test]
fn each_frame_is_found_once_and_reported_to_every_analysis() {
    let lab = lab(2);
    let frames: Vec<AnalyseFrame> = (1..=2)
        .map(|i| AnalyseFrame {
            frame: FrameId::for_index(i),
            file: format!("DSC_{i:04}.dng"),
            geometry: Geometry::default(),
            skipped: false,
            find_blank: false,
        })
        .collect();
    let detections = |lab: &Lab| {
        lab.previews.analyse(
            "s-1".into(),
            "default".into(),
            1,
            source(lab),
            look(None, None),
            frames.clone(),
            None,
        );
        collect(lab, |f| matches!(f, Fact::Analysed { .. }))
            .into_iter()
            .filter(|f| matches!(f, Fact::FrameDetected { .. }))
            .count()
    };
    let cached = |lab: &Lab| {
        let proxies = lab._dir.path().join("cache/proxies");
        std::fs::read_dir(proxies)
            .unwrap()
            .flat_map(|d| std::fs::read_dir(d.unwrap().path()).unwrap())
            .filter(|f| f.as_ref().unwrap().file_name().to_string_lossy() == "detect.json")
            .count()
    };
    assert_eq!(detections(&lab), 2, "each frame's detection is reported");
    assert_eq!(cached(&lab), 2, "and kept with its proxies");
    assert_eq!(detections(&lab), 2, "reported again by the next analysis");
    assert_eq!(
        cached(&lab),
        2,
        "from the cache: detection ran once per proxy"
    );
}

#[test]
fn a_frame_placed_in_its_rolls_setup_is_reported_once() {
    // A part-empty night frame on a sure roll: at the roll's size, reported once, always alike.
    use halid_core::synth::CaptureSpec;
    let lab = lab(0);
    let film = SyntheticFilm {
        lo: [0.0; 3],
        ..SyntheticFilm::c41()
    };
    let roll: Vec<CaptureSpec> = (0..4)
        .map(|i| CaptureSpec {
            seed: 7 + i,
            offset: [i as f32 * 18.0 - 24.0, 8.0 - i as f32 * 6.0],
            ..CaptureSpec::mm35(2520, 1800)
        })
        .collect();
    let night = CaptureSpec {
        blank: 0.4,
        n_centre: 0.15,
        n_spread: 0.15,
        ..roll[1].clone()
    };
    for (i, spec) in roll.iter().chain([&night]).enumerate() {
        write_dng(
            &lab.folder.join(format!("DSC_{:04}.dng", i + 1)),
            &spec.render(&film).image,
        );
    }
    let frames: Vec<AnalyseFrame> = (1..=5)
        .map(|i| AnalyseFrame {
            frame: FrameId::for_index(i),
            file: format!("DSC_{i:04}.dng"),
            geometry: Geometry::default(),
            skipped: false,
            find_blank: false,
        })
        .collect();
    let source = Source {
        optics: halid_core::geometry::ScanOptics {
            aspect: Some(1.5),
            ..Default::default()
        },
        ..source(&lab)
    };
    let found = || {
        lab.previews.analyse(
            "s-1".into(),
            "default".into(),
            1,
            source.clone(),
            look(None, None),
            frames.clone(),
            None,
        );
        collect(&lab, |f| matches!(f, Fact::Analysed { .. }))
            .into_iter()
            .filter_map(|f| match f {
                Fact::FrameDetected { frame, corners, .. } if frame == FrameId::for_index(5) => {
                    Some(corners.expect("corners"))
                }
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let first = found();
    assert_eq!(first.len(), 1, "once: {first:?}");
    let c = first[0].points;
    let len = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
    let (across, down) = (
        (len(c[0], c[1]) + len(c[3], c[2])) / 2.0,
        (len(c[0], c[3]) + len(c[1], c[2])) / 2.0,
    );
    assert!(
        (across / down - 1.5).abs() < 0.02,
        "at the roll's frame size: {first:?}"
    );
    assert_eq!(found(), first, "and the same, once, by the next analysis");
}

#[test]
fn blank_frames_and_fogged_leader_start_skipped_and_leave_the_base_and_levels_as_if_skipped_by_hand(
) {
    // FR-LAB-19: four pictures, a blank frame, fogged leader and a night frame mostly sky.
    use halid_core::blank::Blank;
    use halid_core::synth::CaptureSpec;
    let lab = lab(0);
    let film = SyntheticFilm {
        lo: [0.0; 3],
        ..SyntheticFilm::c41()
    };
    let spec = CaptureSpec::mm35(1800, 1200);
    let roll = [
        CaptureSpec {
            seed: 1,
            ..spec.clone()
        },
        CaptureSpec {
            seed: 2,
            ..spec.clone()
        },
        CaptureSpec {
            blank: 1.0,
            seed: 3,
            ..spec.clone()
        },
        CaptureSpec {
            seed: 4,
            ..spec.clone()
        },
        CaptureSpec {
            blank: 1.0,
            fog: 1.5,
            seed: 5,
            ..spec.clone()
        },
        CaptureSpec {
            blank: 0.7,
            n_centre: 0.6,
            n_spread: 0.4,
            seed: 6,
            ..spec.clone()
        },
        CaptureSpec {
            seed: 7,
            ..spec.clone()
        },
    ];
    for (i, spec) in roll.iter().enumerate() {
        write_dng(
            &lab.folder.join(format!("DSC_{:04}.dng", i + 1)),
            &spec.render(&film).image,
        );
    }
    let source = Source {
        optics: halid_core::geometry::ScanOptics {
            aspect: Some(1.5),
            ..Default::default()
        },
        ..source(&lab)
    };
    let analyse = |frame: &dyn Fn(u32) -> AnalyseFrame| {
        let frames = (1..=7).map(frame).collect();
        lab.previews.analyse(
            "s-1".into(),
            "default".into(),
            1,
            source.clone(),
            look(None, None),
            frames,
            None,
        );
        let facts = collect(&lab, |f| matches!(f, Fact::Analysed { .. }));
        let Some(Fact::Analysed {
            base, roll, blanks, ..
        }) = facts
            .into_iter()
            .find(|f| matches!(f, Fact::Analysed { .. }))
        else {
            panic!("analysed")
        };
        (base, roll, blanks)
    };
    let frame = |i: u32, skipped: bool, find_blank: bool| AnalyseFrame {
        frame: FrameId::for_index(i),
        file: format!("DSC_{i:04}.dng"),
        geometry: Geometry::default(),
        skipped,
        find_blank,
    };
    let (base, levels, blanks) = analyse(&|i| frame(i, false, true));
    let found: Vec<(FrameId, Option<Blank>)> =
        blanks.into_iter().map(|b| (b.frame, b.blank)).collect();
    assert_eq!(
        found,
        [
            None,
            None,
            Some(Blank::Unexposed),
            None,
            Some(Blank::Leader),
            None,
            None
        ]
        .into_iter()
        .zip(1..)
        .map(|(b, i)| (FrameId::for_index(i), b))
        .collect::<Vec<_>>(),
        "the blank and the leader, not the night frame"
    );
    let (by_hand, by_hand_levels, none) = analyse(&|i| frame(i, i == 3 || i == 5, false));
    assert!(none.is_empty(), "nothing to decide");
    assert_eq!(
        (base, levels),
        (by_hand, by_hand_levels),
        "as if skipped by hand"
    );
}

/// The statistics of the render at `rev`, once it has come.
fn rendered(lab: &Lab, rev: u64) -> halid_state::RenderStats {
    let facts = collect(
        lab,
        |f| matches!(f, Fact::Rendered { rev: r, .. } if *r == rev),
    );
    facts
        .into_iter()
        .find_map(|f| {
            if let Fact::Rendered { rev: r, stats, .. } = f {
                (r == rev).then_some(stats)
            } else {
                None
            }
        })
        .expect("rendered")
}

#[test]
fn a_render_let_go_over_the_budget_is_made_again_when_asked_for_not_waited_on() {
    let lab = lab(3);
    let (base, roll) = analyse(&lab, &[false; 3]);
    // Room for one tile: each render lets the one before go (#198).
    lab.previews.set_render_budget(1);
    let jobs: Vec<RenderFrame> = (1..=3).map(|i| job(i, i as u64, 0)).collect();
    lab.previews.render(
        "s-1".into(),
        "default".into(),
        source(&lab),
        look(base, roll),
        LabConfig::default(),
        jobs,
    );
    for rev in 1..=3 {
        rendered(&lab, rev);
    }
    let key = |i: u32| ("s-1".into(), "default".into(), FrameId::for_index(i));
    let asked = Instant::now();
    let tile = lab
        .previews
        .frame(
            &key(1),
            Proxy::Tile,
            1,
            None,
            View::Final,
            Duration::from_secs(5),
        )
        .expect("made again");
    assert!(
        asked.elapsed() < Duration::from_secs(2),
        "not the timeout: {:?}",
        asked.elapsed()
    );
    assert_eq!(
        png_size(&tile).0,
        png_size(
            &lab.previews
                .frame(
                    &key(3),
                    Proxy::Tile,
                    3,
                    None,
                    View::Final,
                    Duration::from_secs(5)
                )
                .unwrap()
        )
        .0
    );
}

#[test]
fn locked_levels_survive_another_analysis_and_the_fine_tune_goes_on_top() {
    let lab = lab(3);
    let (base, roll) = analyse(&lab, &[false, false, false]);
    let locked = Levels {
        lo: [0.2, 0.3, 0.4],
        hi: [1.0, 1.2, 1.4],
    };
    let render = |rev: u64, roll: Option<Levels>, levels: Option<Levels>, black: f32| {
        let mut job = job(1, rev, 0);
        job.edit.levels = levels;
        job.edit.fine_tune.black = [black; 3];
        lab.previews.render(
            "s-1".into(),
            "default".into(),
            source(&lab),
            look(base, roll),
            LabConfig::default(),
            vec![job],
        );
        let stats = rendered(&lab, rev);
        (stats.levels, stats.points)
    };
    assert_eq!(render(1, roll, Some(locked), 0.0).0, Some(locked));
    // Skipping a frame moves the roll's levels, not the locked ones.
    let (_, without) = analyse(&lab, &[false, false, true]);
    assert_ne!(without, roll);
    assert_eq!(render(2, without, Some(locked), 0.0).0, Some(locked));
    assert_eq!(render(3, without, None, 0.0).0, without, "auto: the roll's");
    // The levels in use come without the fine-tune, what a lock takes; the points drawn have it.
    let (in_use, points) = render(4, without, None, 0.1);
    assert_eq!(in_use, without);
    let (in_use, points) = (in_use.expect("levels"), points.expect("points"));
    assert!(
        points
            .lo
            .iter()
            .zip(in_use.lo)
            .all(|(p, l)| (p - l - 0.1).abs() < 1e-6)
            && points.hi == in_use.hi,
        "{points:?}"
    );
}

#[test]
fn each_frames_auto_levels_follow_its_crop() {
    let lab = lab(1);
    let (base, roll) = analyse(&lab, &[false]);
    let mut look = look(base, roll);
    look.levels.mode = halid_core::model::LevelsMode::Frame;
    let render = |rev: u64, x: f32| {
        let mut job = job(1, rev, 0);
        job.edit.geometry.crop = Some(halid_core::geometry::Crop {
            x,
            y: 0.0,
            w: 0.4,
            h: 0.4,
        });
        lab.previews.render(
            "s-1".into(),
            "default".into(),
            source(&lab),
            look.clone(),
            LabConfig::default(),
            vec![job],
        );
        rendered(&lab, rev).levels.expect("levels")
    };
    // The ramp's shadow end and its highlight end.
    let (dark, light) = (render(1, 0.0), render(2, 0.6));
    assert!(light.hi[1] > dark.hi[1] + 0.1, "{dark:?} vs {light:?}");
}

/// A frame of the scan to sample.
fn sample_job(lab: &Lab, look: VariantLook, edit: FrameEdit) -> halid_state::SampleJob {
    let frame = RenderFrame {
        frame: FrameId::for_index(1),
        index: 1,
        file: "DSC_0001.dng".into(),
        rev: 1,
        edit,
        look: "look".into(),
    };
    halid_state::SampleJob {
        scan: "s-1".into(),
        variant: "default".into(),
        source: source(lab),
        look,
        lab: LabConfig::default(),
        frame,
    }
}

#[test]
fn pick_neutral_finds_a_grey_patch_grey_and_a_cast_patch_cast() {
    let lab = lab(1);
    // A ramp, its middle rows cast red (N 0.1 higher), with neutral patches that set the levels.
    let (w, h) = (192, 128);
    let scene: Vec<[f32; 3]> = (0..w * h)
        .map(|i| {
            let (x, y) = (i % w, i / w);
            let v = 0.2 + 0.6 * x as f32 / w as f32;
            // (Inside: without a flat-field, the statistics leave the edges out.)
            match (x, y) {
                (40..64, 16..40) => [0.0; 3],
                (128..152, 88..112) => [1.0; 3],
                (_, 48..80) => [v + 0.1, v, v],
                _ => [v; 3],
            }
        })
        .collect();
    write_dng(
        &lab.folder.join("DSC_0001.dng"),
        &SyntheticFilm::c41().expose(&scene, w, h, 0.9, 0.0),
    );
    // The frame fills its capture, so detection doesn't take the cast band's edges for the frame's.
    let mut edit = FrameEdit::default();
    edit.geometry.corners = Some(Geometry::placed_rect(0.0, 0.0, w as f32, h as f32));
    let frames = vec![AnalyseFrame {
        frame: FrameId::for_index(1),
        file: "DSC_0001.dng".into(),
        geometry: edit.geometry.clone(),
        skipped: false,
        find_blank: false,
    }];
    let region = |y: f32| halid_core::geometry::Crop {
        x: 0.4,
        y,
        w: 0.2,
        h: 0.1,
    };
    // Before the analysis has the roll's base and levels, it's refused as that: the file is fine.
    let early = sample_job(&lab, look(None, None), edit.clone());
    assert!(matches!(
        lab.previews.sample_neutral(&early, region(0.1)),
        Err(SampleError::NotAnalysed)
    ));
    lab.previews.analyse(
        "s-1".into(),
        "default".into(),
        1,
        source(&lab),
        look(None, None),
        frames,
        None,
    );
    let Some(Fact::Analysed { base, roll, .. }) =
        collect(&lab, |f| matches!(f, Fact::Analysed { .. })).pop()
    else {
        panic!()
    };
    let job = sample_job(&lab, look(base, roll), edit);
    let cfg = LabConfig::default();
    let n = lab.previews.sample_neutral(&job, region(0.1)).unwrap();
    let grey = halid_state::actions::neutral(Default::default(), Default::default(), n, &cfg);
    assert!(
        grey.c.abs() <= 1 && grey.m.abs() <= 1 && grey.y.abs() <= 1,
        "grey, to a step: {grey:?} from {n:?}"
    );
    let n = lab.previews.sample_neutral(&job, region(0.45)).unwrap();
    let cast = halid_state::actions::neutral(Default::default(), Default::default(), n, &cfg);
    assert!(
        cast.c > grey.c + 1,
        "the red cast takes cyan: {cast:?} from {n:?}"
    );
    // With those steps, the patch is grey within a step: each moves N by s_col/g (§8, stage 7).
    let shift = cfg.step_color / halid_core::print::PrintCurve::default().mid_grey_gain() as f32;
    let after: Vec<f32> = (0..3)
        .map(|c| n[c] - shift * [cast.c, cast.m, cast.y][c] as f32)
        .collect();
    let spread = after.iter().copied().fold(f32::MIN, f32::max)
        - after.iter().copied().fold(f32::MAX, f32::min);
    assert!(spread <= shift, "{after:?}");
}

#[test]
fn the_base_eyedropper_reads_the_rebate_on_the_capture() {
    use halid_core::synth::CaptureSpec;
    let lab = lab(1);
    let spec = CaptureSpec::mm35(1260, 840);
    let capture = spec.render(&SyntheticFilm::c41());
    write_dng(&lab.folder.join("DSC_0001.dng"), &capture.image);
    let (base, roll) = analyse(&lab, &[false]);
    let mut edit = FrameEdit::default();
    edit.geometry.corners = Some(halid_core::geometry::Corners {
        points: capture.corners,
        origin: halid_core::geometry::CornerOrigin::Detected,
    });
    let job = sample_job(&lab, look(base, roll), edit);
    // In the capture view: the rebate above the frame, and the frame.
    let ppm = spec.px_per_mm / 1260.0;
    let rebate = halid_core::geometry::Crop {
        x: 0.45,
        y: 0.5 - 12.8 * ppm * 1260.0 / 840.0,
        w: 0.1,
        h: 0.01,
    };
    let (on, sampled) = lab.previews.sample_base(&job, rebate).unwrap();
    assert_eq!(on, halid_core::detect::Surface::Rebate);
    let sampled = sampled.unwrap();
    assert!(
        sampled
            .iter()
            .zip(capture.base)
            .all(|(s, t)| (s / t - 1.0).abs() < 0.005),
        "{sampled:?} vs {:?}",
        capture.base
    );
    let (on, _) = lab
        .previews
        .sample_base(
            &job,
            halid_core::geometry::Crop {
                x: 0.4,
                y: 0.4,
                w: 0.2,
                h: 0.2,
            },
        )
        .unwrap();
    assert_eq!(on, halid_core::detect::Surface::Image);
}

#[test]
fn a_flat_field_check_is_work_the_previews_wait_for() {
    let lab = lab(1);
    lab.previews
        .check_flats(vec![lab.folder.join("DSC_0001.dng")]);
    assert!(lab.previews.wait_idle(Duration::from_secs(30)));
    assert!(
        lab.facts
            .try_iter()
            .any(|f| matches!(f, Fact::FlatsChecked { .. })),
        "reported before the previews are idle"
    );
}

/// Each file as soon as it knows, before reading any: a scan's renders wait for that (#342).
#[test]
fn a_flat_field_check_says_which_files_are_there_before_it_reads_them() {
    let lab = lab(1);
    let (there, gone) = (lab.folder.join("DSC_0001.dng"), lab.folder.join("gone.dng"));
    lab.previews.check_flats(vec![there.clone(), gone.clone()]);
    assert!(lab.previews.wait_idle(Duration::from_secs(30)));
    let reports: Vec<Vec<FlatCheck>> = lab
        .facts
        .try_iter()
        .filter_map(|f| {
            if let Fact::FlatsChecked { flats } = f {
                Some(flats)
            } else {
                None
            }
        })
        .collect();
    let [first, second, read] = reports.as_slice() else {
        panic!("{reports:?}")
    };
    let mut found = [first.as_slice(), second.as_slice()].concat();
    found.sort_by(|a, b| a.flat.cmp(&b.flat));
    assert_eq!(
        found,
        [
            FlatCheck {
                flat: there.clone(),
                state: FlatState::Found
            },
            FlatCheck {
                flat: gone,
                state: FlatState::Missing
            }
        ],
        "{reports:?}"
    );
    assert!(
        matches!(read.as_slice(), [FlatCheck { flat, state: FlatState::Ok | FlatState::Warned { .. } }] if *flat == there),
        "only the one there is read: {read:?}"
    );
}

/// Kept by the file's path, size and date, so a check at open on a slow share reads nothing (#387).
#[test]
fn a_flat_field_check_reads_the_file_again_only_once_it_has_changed() {
    let lab = lab(1);
    let flat = lab.folder.join("DSC_0001.dng");
    let check = |previews: &Previews, facts: &mpsc::Receiver<Fact>| {
        previews.check_flats(vec![flat.clone()]);
        assert!(previews.wait_idle(Duration::from_secs(30)));
        facts
            .try_iter()
            .filter_map(|f| match f {
                Fact::FlatsChecked { flats } => flats.into_iter().last(),
                _ => None,
            })
            .last()
            .unwrap()
            .state
    };
    let read = check(&lab.previews, &lab.facts);
    assert!(
        matches!(read, FlatState::Ok | FlatState::Warned { .. }),
        "{read:?}"
    );
    // Unreadable now, same size and date: a new session answers from what was kept.
    let date = std::fs::metadata(&flat).unwrap().modified().unwrap();
    let size = std::fs::metadata(&flat).unwrap().len() as usize;
    std::fs::write(&flat, vec![0; size]).unwrap();
    let dated = |date| {
        std::fs::File::options()
            .write(true)
            .open(&flat)
            .unwrap()
            .set_modified(date)
            .unwrap()
    };
    dated(date);
    let (tx, facts) = mpsc::channel();
    let previews = Previews::start(lab._dir.path().join("cache"), 1, move |f| {
        let _ = tx.send(f);
    });
    assert_eq!(check(&previews, &facts), read);
    // Changed since: read again, and it can't be.
    dated(date + Duration::from_secs(1));
    assert_eq!(check(&previews, &facts), FlatState::Missing);
}

#[test]
fn a_frame_without_a_base_waits_for_the_analysis() {
    let lab = lab(1);
    lab.previews.render(
        "s-1".into(),
        "default".into(),
        source(&lab),
        look(None, None),
        LabConfig::default(),
        vec![job(1, 1, 0)],
    );
    assert!(
        lab.facts.recv_timeout(Duration::from_millis(500)).is_err(),
        "nothing to render yet"
    );
}

/// A PNG mask's coverage: the share of its pixels it marks.
fn coverage(png: &[u8]) -> f32 {
    use std::io::Read;
    let (w, h) = (
        u32::from_be_bytes(png[16..20].try_into().unwrap()),
        u32::from_be_bytes(png[20..24].try_into().unwrap()),
    );
    let idat = u32::from_be_bytes(png[33..37].try_into().unwrap()) as usize;
    let mut raw = Vec::new();
    flate2::read::ZlibDecoder::new(&png[41..41 + idat])
        .read_to_end(&mut raw)
        .unwrap();
    // Each row: a filter byte, then grey and alpha per pixel.
    let marked = raw
        .chunks(1 + 2 * w as usize)
        .flat_map(|row| row[1..].chunks(2).map(|p| p[1]))
        .filter(|&a| a == 255)
        .count();
    marked as f32 / (w * h) as f32
}

/// Render frame 1 with this edit at `rev`, and its tile as it shows.
fn tile_with(
    lab: &Lab,
    look: VariantLook,
    rev: u64,
    edit: FrameEdit,
    before: Option<BeforeShows>,
) -> Vec<u8> {
    let job = RenderFrame {
        edit,
        ..job(1, rev, 0)
    };
    lab.previews.render(
        "s-1".into(),
        "default".into(),
        source(lab),
        look,
        LabConfig::default(),
        vec![job],
    );
    rendered(lab, rev);
    let key = ("s-1".into(), "default".into(), FrameId::for_index(1));
    lab.previews
        .frame(
            &key,
            Proxy::Tile,
            rev,
            before,
            View::Final,
            Duration::from_secs(5),
        )
        .expect("a tile")
        .as_ref()
        .clone()
}

#[test]
fn a_raw_gone_renders_from_the_proxies_it_last_had_after_a_restart_too() {
    let lab = lab(1);
    let (base, roll) = analyse(&lab, &[false]);
    let look = look(base, roll);
    let first = tile_with(&lab, look.clone(), 1, FrameEdit::default(), None);
    // Its folder renamed (the scan offline): rendered again, as it was.
    std::fs::rename(&lab.folder, lab.folder.with_file_name("roll moved")).unwrap();
    assert_eq!(
        tile_with(&lab, look.clone(), 2, FrameEdit::default(), None),
        first
    );
    let key = ("s-1".into(), "default".into(), FrameId::for_index(1));
    assert!(
        lab.previews
            .frame(
                &key,
                Proxy::Detail,
                2,
                None,
                View::Final,
                Duration::from_secs(5)
            )
            .is_some(),
        "the detail too"
    );
    assert!(
        lab.previews.density(&key).is_some(),
        "and the GPU's density"
    );
    // A new engine on the same cache: the key it last had is kept on disk.
    lab.previews.stop();
    let (tx, facts) = mpsc::channel();
    let previews = Previews::start(lab._dir.path().join("cache"), 1, move |f| {
        let _ = tx.send(f);
    });
    previews.render(
        "s-1".into(),
        "default".into(),
        source(&lab),
        look.clone(),
        LabConfig::default(),
        vec![job(1, 3, 0)],
    );
    let until = Instant::now() + Duration::from_secs(10);
    while !matches!(
        facts.recv_timeout(until.saturating_duration_since(Instant::now())),
        Ok(Fact::Rendered { rev: 3, .. })
    ) {
        assert!(Instant::now() < until, "rendered after a restart");
    }
    let again = previews
        .frame(
            &key,
            Proxy::Tile,
            3,
            None,
            View::Final,
            Duration::from_secs(5),
        )
        .expect("a tile");
    assert_eq!(again.as_ref(), &first);
    previews.stop();
}

#[test]
fn a_before_shows_the_auto_result_or_the_plain_inversion() {
    let lab = lab(1);
    let (base, roll) = analyse(&lab, &[false]);
    let look = look(base, roll);
    let mut corrected = FrameEdit::default();
    corrected.lab.d = 4;
    corrected.levels = Some(Levels {
        lo: [0.2; 3],
        hi: [1.0; 3],
    });
    corrected.fine_tune.black = [0.05; 3];
    // Auto: every correction off, the levels on auto.
    let auto = tile_with(
        &lab,
        look.clone(),
        1,
        corrected.clone(),
        Some(BeforeShows::Auto),
    );
    assert_eq!(
        auto,
        tile_with(&lab, look.clone(), 2, FrameEdit::default(), None)
    );
    assert_ne!(
        auto,
        tile_with(&lab, look.clone(), 3, corrected.clone(), None)
    );
    // Uncorrected: the base and the plain inversion's fixed levels.
    let plain = tile_with(
        &lab,
        look.clone(),
        4,
        corrected,
        Some(BeforeShows::Uncorrected),
    );
    let locked = FrameEdit {
        levels: Some(Levels::PLAIN),
        ..FrameEdit::default()
    };
    assert_eq!(plain, tile_with(&lab, look.clone(), 5, locked, None));
    assert_ne!(plain, auto);
}

#[test]
fn a_recipe_renders_as_its_steps_would_and_an_auto_before_keeps_it() {
    let lab = lab(1);
    let (base, roll) = analyse(&lab, &[false]);
    let plain = look(base, roll);
    let steps = halid_core::LabCorrection {
        d: 2,
        m: -6,
        k: 3,
        ..Default::default()
    };
    let with = VariantLook {
        recipe: Some(halid_core::model::Recipe {
            name: "LED panel".into(),
            steps,
        }),
        ..plain.clone()
    };
    // Step 0 with the recipe is the frame stepped by hand without it (FR-ADJ-06).
    let recipe = tile_with(&lab, with.clone(), 1, FrameEdit::default(), None);
    assert_eq!(
        recipe,
        tile_with(
            &lab,
            plain.clone(),
            2,
            FrameEdit {
                lab: steps,
                ..FrameEdit::default()
            },
            None
        )
    );
    assert_ne!(
        recipe,
        tile_with(&lab, plain.clone(), 3, FrameEdit::default(), None)
    );
    // The frame's own steps go on top.
    let own = halid_core::LabCorrection {
        d: -1,
        ..Default::default()
    };
    assert_eq!(
        tile_with(
            &lab,
            with.clone(),
            4,
            FrameEdit {
                lab: own,
                ..FrameEdit::default()
            },
            None
        ),
        tile_with(
            &lab,
            plain.clone(),
            5,
            FrameEdit {
                lab: halid_core::LabCorrection { d: 1, ..steps },
                ..FrameEdit::default()
            },
            None
        )
    );
    // The auto result includes it; the plain inversion doesn't.
    assert_eq!(
        tile_with(
            &lab,
            with.clone(),
            6,
            FrameEdit {
                lab: own,
                ..FrameEdit::default()
            },
            Some(BeforeShows::Auto)
        ),
        recipe
    );
    let locked = FrameEdit {
        levels: Some(Levels::PLAIN),
        ..FrameEdit::default()
    };
    assert_eq!(
        tile_with(
            &lab,
            with,
            7,
            FrameEdit::default(),
            Some(BeforeShows::Uncorrected)
        ),
        tile_with(&lab, plain, 8, locked, None)
    );
}

#[test]
fn a_region_renders_from_the_full_resolution_frame() {
    let lab = lab(1);
    let (base, roll) = analyse(&lab, &[false]);
    tile_with(&lab, look(base, roll), 1, FrameEdit::default(), None);
    let key = ("s-1".into(), "default".into(), FrameId::for_index(1));
    let region = |rect: Crop, px: PixelSize| {
        png_size(
            &lab.previews
                .region(&key, rect, px, None, View::Final, None)
                .expect("a region"),
        )
    };
    // The synthetic capture is 192 × 128, its frame the whole of it.
    assert_eq!(
        region(Crop::WHOLE, PixelSize::new(192, 128)),
        (192, 128),
        "1:1 with the capture"
    );
    assert_eq!(
        region(
            Crop {
                x: 0.5,
                y: 0.5,
                w: 0.5,
                h: 0.5
            },
            PixelSize::new(96, 64)
        ),
        (96, 64)
    );
    assert_eq!(region(Crop::WHOLE, PixelSize::new(96, 64)), (96, 64));
    assert_eq!(
        region(
            Crop {
                x: 0.25,
                y: 0.5,
                w: 0.33,
                h: 0.25
            },
            PixelSize::new(37, 19)
        ),
        (37, 19),
        "the pixels the view shows, however the rect rounds"
    );
    assert_eq!(
        region(Crop::WHOLE, PixelSize::new(384, 256)),
        (192, 128),
        "never more than the frame's own"
    );
    // At the frame's revision it renders; at an older one it's out of date: nothing renders.
    assert_eq!(lab.previews.rev(&key), Some(1));
    assert!(lab
        .previews
        .region(
            &key,
            Crop::WHOLE,
            PixelSize::new(96, 64),
            None,
            View::Final,
            Some(1)
        )
        .is_some());
    assert!(
        lab.previews
            .region(
                &key,
                Crop::WHOLE,
                PixelSize::new(96, 64),
                None,
                View::Final,
                Some(0)
            )
            .is_none(),
        "stale"
    );
}

/// A PNG's size and its pixels, row by row.
fn rgb(png: &[u8]) -> (usize, usize, Vec<[u8; 3]>) {
    use std::io::Read;
    let (w, h) = png_size(png);
    let idat = u32::from_be_bytes(png[33..37].try_into().unwrap()) as usize;
    let mut raw = Vec::new();
    flate2::read::ZlibDecoder::new(&png[41..41 + idat])
        .read_to_end(&mut raw)
        .unwrap();
    // Each row: a filter byte, then red, green and blue per pixel.
    let pixels = raw
        .chunks(1 + 3 * w as usize)
        .flat_map(|row| row[1..].chunks(3).map(|p| [p[0], p[1], p[2]]))
        .collect();
    (w as usize, h as usize, pixels)
}

/// The corners' loupe (#321): converted or negative, balanced on the whole capture's light.
#[test]
fn a_region_of_the_capture_is_that_part_of_the_whole_capture() {
    let lab = lab(1);
    let (base, roll) = analyse(&lab, &[false]);
    tile_with(&lab, look(base, roll), 1, FrameEdit::default(), None);
    let key = ("s-1".into(), "default".into(), FrameId::for_index(1));
    // The synthetic capture is 192 × 128: its right half's top three quarters, 1:1.
    let rect = Crop {
        x: 0.5,
        y: 0.25,
        w: 0.5,
        h: 0.5,
    };
    // Each channel's mean, and the largest difference of a pixel from the whole capture's.
    let compare = |view: View| {
        let (w, _, whole) = rgb(&lab
            .previews
            .sized(&key, PixelSize::new(192, 128), 1, None, view)
            .expect("the whole"));
        let (pw, ph, part) = rgb(&lab
            .previews
            .region(&key, rect, PixelSize::new(96, 64), None, view, None)
            .expect("a region"));
        assert_eq!((pw, ph), (96, 64));
        let at = |x: usize, y: usize| whole[(y + 32) * w + x + 96];
        let mean = |px: &mut dyn Iterator<Item = [u8; 3]>| {
            let v: Vec<[u8; 3]> = px.collect();
            [0, 1, 2].map(|c| v.iter().map(|p| p[c] as f32).sum::<f32>() / v.len() as f32)
        };
        let means = (
            mean(&mut part.iter().copied()),
            mean(
                &mut (0..64)
                    .flat_map(|y| (0..96).map(move |x| (x, y)))
                    .map(|(x, y)| at(x, y)),
            ),
        );
        let apart = (0..64)
            .flat_map(|y| (0..96).map(move |x| (x, y)))
            .map(|(x, y)| {
                let (a, b) = (part[y * 96 + x], at(x, y));
                (0..3).map(|c| a[c].abs_diff(b[c])).max().unwrap()
            })
            .max()
            .unwrap();
        (means, apart)
    };
    // Converted: the same decode and pixels, but for the dither, which may round a level off.
    let (_, apart) = compare(View::CaptureConverted);
    assert!(apart <= 2, "converted: {apart}");
    // The negative: lit as the detail proxy, the whole as itself: within a few levels.
    let ((part, whole), _) = compare(View::CaptureNegative);
    for c in 0..3 {
        assert!(
            (part[c] - whole[c]).abs() < 4.0,
            "negative: {part:?} against {whole:?}"
        );
    }
    assert!(
        lab.previews
            .region(&key, rect, PixelSize::new(96, 64), None, View::Frame, None)
            .is_none(),
        "crop mode's view is shown whole: it has no regions"
    );
}

#[test]
fn a_view_gets_a_frame_at_exactly_the_pixels_it_shows_it_at() {
    let lab = lab(1);
    let (base, roll) = analyse(&lab, &[false]);
    let look = look(base, roll);
    // Turned a quarter, and straightened: the output is portrait, with a fractional crop.
    let mut edit = FrameEdit::default();
    edit.geometry.rotate90 = 1;
    edit.geometry.straighten = 1.5;
    tile_with(&lab, look.clone(), 1, edit, None);
    let key = ("s-1".into(), "default".into(), FrameId::for_index(1));
    let sized = |px: PixelSize, view| {
        lab.previews
            .sized(&key, px, 1, None, view)
            .map(|p| png_size(&p))
    };
    // The capture is 192 × 128: its proxies 96 × 64, the full-resolution frame 192 × 128.
    for px in [
        PixelSize::new(21, 31),
        PixelSize::new(43, 65),
        PixelSize::new(77, 115),
    ] {
        assert_eq!(
            sized(px, View::Final),
            Some((px.across, px.down)),
            "a view's box: from the proxies, then the decoded frame"
        );
    }
    assert_eq!(
        sized(PixelSize::new(500, 700), View::Final).map(|(w, h)| w < 500 && h < 700),
        Some(true),
        "never more than the frame's own"
    );
    for view in [View::Frame, View::CaptureNegative, View::CaptureConverted] {
        assert_eq!(
            sized(PixelSize::new(90, 61), view),
            Some((90, 61)),
            "{view:?}"
        );
    }
    // At a revision the frame has moved on from: what's kept, else out of date: nothing renders.
    tile_with(&lab, look, 2, FrameEdit::default(), None);
    assert!(
        lab.previews
            .sized(&key, PixelSize::new(43, 65), 1, None, View::Final)
            .is_some(),
        "kept"
    );
    assert!(
        lab.previews
            .sized(&key, PixelSize::new(44, 66), 1, None, View::Final)
            .is_none(),
        "stale"
    );
    assert!(lab
        .previews
        .sized(&key, PixelSize::new(65, 43), 2, None, View::Final)
        .is_some());
}

#[test]
fn a_view_at_its_own_size_is_kept_so_one_fetched_ahead_is_there_at_once() {
    let lab = lab(2);
    let (base, roll) = analyse(&lab, &[false, false]);
    lab.previews.render(
        "s-1".into(),
        "default".into(),
        source(&lab),
        look(base, roll),
        LabConfig::default(),
        vec![job(1, 1, 0), job(2, 1, 0)],
    );
    rendered(&lab, 1);
    let key = |i: u32| -> FrameKey { ("s-1".into(), "default".into(), FrameId::for_index(i)) };
    // More pixels than the proxies have: from the RAW; then frame 2's decode replaces it.
    let ahead = lab
        .previews
        .sized(&key(1), PixelSize::new(150, 100), 1, None, View::Final)
        .expect("made from the RAW");
    assert!(lab
        .previews
        .sized(&key(2), PixelSize::new(150, 100), 1, None, View::Final)
        .is_some());
    std::fs::rename(&lab.folder, lab.folder.with_file_name("roll moved")).unwrap();
    assert_eq!(
        lab.previews
            .sized(&key(1), PixelSize::new(150, 100), 1, None, View::Final),
        Some(ahead),
        "kept"
    );
    assert!(
        lab.previews
            .sized(&key(1), PixelSize::new(151, 101), 1, None, View::Final)
            .is_none(),
        "another size needs the RAW"
    );
}

/// Kept for the step, it leaves the frame on show its decode: zoomed in after, no new read (#333).
#[test]
fn the_next_frame_made_ahead_is_kept_and_leaves_the_frame_on_show_its_decode() {
    let lab = lab(2);
    let (base, roll) = analyse(&lab, &[false, false]);
    lab.previews.render(
        "s-1".into(),
        "default".into(),
        source(&lab),
        look(base, roll),
        LabConfig::default(),
        vec![job(1, 1, 0), job(2, 1, 0)],
    );
    rendered(&lab, 1);
    let key = |i: u32| -> FrameKey { ("s-1".into(), "default".into(), FrameId::for_index(i)) };
    // Frame 1 on show at its own size, from its decoded RAW; frame 2 ahead.
    assert!(lab
        .previews
        .sized(&key(1), PixelSize::new(150, 100), 1, None, View::Final)
        .is_some());
    let ahead = lab
        .previews
        .ahead(&key(2), PixelSize::new(150, 100), 1)
        .expect("made from the RAW");
    std::fs::rename(&lab.folder, lab.folder.with_file_name("roll moved")).unwrap();
    assert_eq!(
        lab.previews
            .sized(&key(2), PixelSize::new(150, 100), 1, None, View::Final),
        Some(ahead),
        "kept for the step"
    );
    assert!(
        lab.previews
            .sized(&key(1), PixelSize::new(151, 101), 1, None, View::Final)
            .is_some(),
        "frame 1's decode is still the one kept"
    );
}

/// Frames 1 and 2 of a two-frame roll rendered at `rev`, frame 1 corrected by `d`.
fn two_frames(lab: &Lab, rev: u64, d: i32) -> VariantLook {
    let (base, roll) = analyse(lab, &[false, false]);
    let look = look(base, roll);
    lab.previews.render(
        "s-1".into(),
        "default".into(),
        source(lab),
        look.clone(),
        LabConfig::default(),
        vec![job(1, rev, d), job(2, rev, 0)],
    );
    rendered(lab, rev);
    look
}

#[test]
fn a_correction_redraws_a_view_from_the_density_it_kept_as_rendering_it_again_would() {
    let key = |i: u32| -> FrameKey { ("s-1".into(), "default".into(), FrameId::for_index(i)) };
    // Corrected before its view was first asked for: rendered from the RAW.
    let fresh = lab(2);
    two_frames(&fresh, 1, -40);
    let expected = fresh
        .previews
        .sized(&key(1), PixelSize::new(150, 100), 1, None, View::Final)
        .expect("made from the RAW");
    // Corrected with the RAW gone and frame 2's decode in its place: from frame 1's kept density.
    let lab = lab(2);
    let look = two_frames(&lab, 1, 0);
    assert!(lab
        .previews
        .sized(&key(1), PixelSize::new(150, 100), 1, None, View::Final)
        .is_some_and(|png| png != expected));
    assert!(lab
        .previews
        .sized(&key(2), PixelSize::new(150, 100), 1, None, View::Final)
        .is_some());
    std::fs::rename(&lab.folder, lab.folder.with_file_name("roll moved")).unwrap();
    lab.previews.render(
        "s-1".into(),
        "default".into(),
        source(&lab),
        look.clone(),
        LabConfig::default(),
        vec![job(1, 2, -40)],
    );
    rendered(&lab, 2);
    assert!(
        lab.previews
            .sized(&key(1), PixelSize::new(150, 100), 2, None, View::Final)
            == Some(expected),
        "drawn from the density kept"
    );
    // A new crop is a new density: from the RAW again.
    let mut turned = job(1, 3, -40);
    turned.edit.geometry.rotate90 = 1;
    lab.previews.render(
        "s-1".into(),
        "default".into(),
        source(&lab),
        look,
        LabConfig::default(),
        vec![turned],
    );
    rendered(&lab, 3);
    assert!(lab
        .previews
        .sized(&key(1), PixelSize::new(100, 150), 3, None, View::Final)
        .is_none());
}

#[test]
fn a_thumbnail_is_its_long_edge_across_from_the_tile_proxy() {
    let lab = lab(1);
    let (base, roll) = analyse(&lab, &[false]);
    tile_with(&lab, look(base, roll), 1, FrameEdit::default(), None);
    let thumb = lab
        .previews
        .thumb("s-1", "f001", "look1", Duration::from_secs(5))
        .expect("a thumbnail");
    let size = jpeg_size(&thumb);
    // The frame is 192 × 128: its thumbnail is the tile proxy's 96 × 64, the largest it has.
    assert_eq!(size, (96, 64));
}

#[test]
fn fit_s_sharp_density_is_the_whole_view_at_its_scale_from_the_superpixel_decode_when_it_has_the_pixels(
) {
    let lab = lab(2);
    let (base, roll) = analyse(&lab, &[false, false]);
    let look = look(base, roll);
    lab.previews.render(
        "s-1".into(),
        "default".into(),
        source(&lab),
        look.clone(),
        LabConfig::default(),
        vec![job(1, 1, 0), job(2, 1, 0)],
    );
    rendered(&lab, 1);
    let key = |i: u32| -> FrameKey { ("s-1".into(), "default".into(), FrameId::for_index(i)) };
    let src = source(&lab);
    let digest = look.density_digest(
        &FrameId::for_index(1),
        &FrameEdit::default(),
        src.flat.as_deref(),
        &src.optics,
    );
    let rgb = |bytes: Vec<u8>| match halid_core::gpu::decode_density(&bytes) {
        Some(halid_core::DensityImage::Rgb(d)) => d,
        other => panic!("{other:?}"),
    };
    let sharp = |i: u32, px: PixelSize, ahead: bool| {
        rgb(lab
            .previews
            .sharp_density(&key(i), &digest, px, ahead)
            .expect("a density"))
    };
    let detail = |i: u32| rgb(lab.previews.density(&key(i)).expect("the detail density"));
    // The superpixel decode is the detail proxy's but for rounding; a demosaiced one is further.
    let apart = |a: &RgbImage, b: &RgbImage| {
        a.data
            .iter()
            .zip(&b.data)
            .flat_map(|(p, q)| (0..3).map(move |c| (p[c] - q[c]).abs()))
            .fold(0.0f32, f32::max)
    };
    let size = |d: &RgbImage| (d.width, d.height);

    // The synthetic captures are 192 × 128, each frame the whole of it.
    let half = sharp(1, PixelSize::new(96, 64), false);
    let full = sharp(1, PixelSize::new(192, 128), false);
    // The next frame's, made ahead, doesn't replace the decode of the frame on show.
    let ahead = sharp(2, PixelSize::new(96, 64), true);
    let halved = sharp(1, PixelSize::new(96, 64), false);
    assert_eq!(
        [size(&half), size(&full), size(&ahead), size(&halved)],
        [(96, 64), (192, 128), (96, 64), (96, 64)]
    );
    assert_eq!(
        size(&sharp(1, PixelSize::new(73, 49), false)),
        (73, 49),
        "the screen's own pixels"
    );
    assert!(
        apart(&half, &detail(1)) < 1e-3,
        "half: from the superpixels"
    );
    assert!(
        apart(&ahead, &detail(2)) < 1e-3,
        "ahead: from the next frame's superpixels"
    );
    assert!(
        apart(&halved, &detail(1)) > 2e-3,
        "halved: from the full-resolution frame, still kept"
    );
    // At a density key the frame has moved on from: out of date, nothing.
    assert!(lab
        .previews
        .sharp_density(&key(1), "an-older-key", PixelSize::new(96, 64), false)
        .is_none());
}

#[test]
fn the_clipping_masks_agree_with_the_statistics() {
    let lab = lab(1);
    let (base, roll) = analyse(&lab, &[false]);
    // Levels locked across the middle of the ramp: both its ends clip, at black and at white.
    let narrow = FrameEdit {
        levels: Some(Levels {
            lo: [0.45; 3],
            hi: [0.6; 3],
        }),
        ..FrameEdit::default()
    };
    let job = RenderFrame {
        edit: narrow,
        ..job(1, 1, 0)
    };
    lab.previews.render(
        "s-1".into(),
        "default".into(),
        source(&lab),
        look(base, roll),
        LabConfig::default(),
        vec![job],
    );
    let stats = rendered(&lab, 1);
    let key = ("s-1".into(), "default".into(), FrameId::for_index(1));
    let high = coverage(
        &lab.previews
            .clip_mask(&key, ClipEnd::Highlights)
            .expect("a mask"),
    );
    assert!(stats.clip_low > 0.05 && stats.clip_high > 0.05, "{stats:?}");
    assert!(
        (high - stats.clip_high).abs() < 0.03,
        "mask {high} vs statistics {}",
        stats.clip_high
    );
    let low = coverage(
        &lab.previews
            .clip_mask(&key, ClipEnd::Shadows)
            .expect("a mask"),
    );
    assert!(
        (low - stats.clip_low).abs() < 0.03,
        "mask {low} vs statistics {}",
        stats.clip_low
    );
}

#[test]
fn a_frame_pushed_far_lighter_clips_its_highlights() {
    let lab = lab(1);
    let (base, roll) = analyse(&lab, &[false]);
    let look = look(base, roll);
    lab.previews.render(
        "s-1".into(),
        "default".into(),
        source(&lab),
        look.clone(),
        LabConfig::default(),
        vec![job(1, 1, 0)],
    );
    let normal = rendered(&lab, 1);
    lab.previews.render(
        "s-1".into(),
        "default".into(),
        source(&lab),
        look.clone(),
        LabConfig::default(),
        vec![job(1, 2, -40)],
    );
    let lighter = rendered(&lab, 2);
    assert!(
        lighter.clip_high > normal.clip_high + 0.05,
        "{} vs {}",
        lighter.clip_high,
        normal.clip_high
    );
}

#[test]
fn the_gpus_density_and_look_render_the_detail_as_the_cpu_does() {
    let lab = lab(1);
    let (base, roll) = analyse(&lab, &[false]);
    let mut edit = FrameEdit::default();
    (edit.lab.d, edit.lab.c, edit.lab.s) = (3, -2, 5);
    edit.geometry.rotate90 = 1;
    tile_with(&lab, look(base, roll), 1, edit, None);
    let key = ("s-1".into(), "default".into(), FrameId::for_index(1));
    let density =
        halid_core::gpu::decode_density(&lab.previews.density(&key).expect("a density")).unwrap();
    let (lut, xf) =
        halid_core::gpu::decode_look(&lab.previews.look(&key, None).expect("a look")).unwrap();
    let cpu = lab.previews.detail_encoded(&key).expect("the detail");
    assert_eq!(density.dims(), (cpu.width, cpu.height));
    assert!(cpu.width < cpu.height, "turned a quarter");
    assert_eq!(
        halid_core::render::render_encoded(&density, &lut, &xf).data,
        cpu.data
    );
    // A before's look is another look of the same density.
    let (auto, _) =
        halid_core::gpu::decode_look(&lab.previews.look(&key, Some(BeforeShows::Auto)).unwrap())
            .unwrap();
    assert_ne!(auto, lut);
}

/// Its frames' captures, each `scene` on the synthetic film.
fn write_scene(
    lab: &Lab,
    scene: &[[f32; 3]],
    (w, h): (usize, usize),
    frames: u32,
) -> Vec<AnalyseFrame> {
    let negative = SyntheticFilm::c41().expose(scene, w, h, 0.4, 0.0);
    (1..=frames)
        .map(|i| {
            let file = format!("DSC_{i:04}.dng");
            halid_io::dng::write_linear(
                &lab.folder.join(&file),
                &negative,
                &Synthetic {
                    cfa: Cfa::Bayer,
                    make: "Halid",
                    model: "synthetic",
                    captured: None,
                    exposure: None,
                },
            )
            .unwrap();
            AnalyseFrame {
                frame: FrameId::for_index(i),
                file,
                geometry: Geometry::default(),
                skipped: false,
                find_blank: false,
            }
        })
        .collect()
}

fn analysed_with_stock(lab: &Lab, frames: Vec<AnalyseFrame>, stock: StockAxis) -> Fact {
    lab.previews.analyse(
        "s-1".into(),
        "default".into(),
        1,
        source(lab),
        look(None, None),
        frames,
        Some(stock),
    );
    collect(lab, |f| matches!(f, Fact::Analysed { .. }))
        .pop()
        .expect("an analysis")
}

fn a_stocks_axis() -> StockAxis {
    StockAxis {
        stock: "kodak-portra-400".into(),
        setup: "rig".into(),
        axis: NeutralAxis {
            offset: [0.02, 0.0, -0.03],
            slope: [0.8, 1.0, 1.2],
        },
    }
}

/// FR-LVL-07, #775: greys only in its shadows and lamps above them, so its stock's axis, and said so.
#[test]
fn a_roll_with_no_axis_of_its_own_takes_its_stocks() {
    let lab = lab(0);
    let (w, h) = (192, 128);
    let scene: Vec<[f32; 3]> = (0..w * h)
        .map(|i| {
            let v = (i % w) as f32 / w as f32;
            if (i / w) % 4 == 0 {
                [v, 0.6 * v, 0.05 * v]
            } else {
                [0.1 * v; 3]
            }
        })
        .collect();
    let frames = write_scene(&lab, &scene, (w, h), 3);
    let Fact::Analysed {
        roll,
        neutral_axis,
        stock_axis,
        ..
    } = analysed_with_stock(&lab, frames, a_stocks_axis())
    else {
        unreachable!()
    };
    assert_eq!((neutral_axis, stock_axis), (None, Some(a_stocks_axis())));
    let (roll, axis) = (roll.expect("levels"), a_stocks_axis().axis);
    for c in [0, 2] {
        assert!(
            (roll.lo[c] - axis.at(c, roll.lo[1])).abs() < 1e-5,
            "{roll:?}"
        );
        assert!(
            (roll.hi[c] - axis.at(c, roll.hi[1])).abs() < 1e-5,
            "{roll:?}"
        );
    }
}

#[test]
fn a_roll_with_its_own_axis_keeps_it_and_says_what_it_is() {
    let lab = lab(0);
    let (w, h) = (192, 128);
    let scene: Vec<[f32; 3]> = (0..w * h).map(|i| [(i % w) as f32 / w as f32; 3]).collect();
    let frames = write_scene(&lab, &scene, (w, h), 3);
    let Fact::Analysed {
        neutral_axis,
        stock_axis,
        ..
    } = analysed_with_stock(&lab, frames, a_stocks_axis())
    else {
        unreachable!()
    };
    assert!(neutral_axis.is_some());
    assert_eq!(stock_axis, None);
}
