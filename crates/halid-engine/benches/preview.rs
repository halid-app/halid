//! Previews and import (§9.4, §11; NFR-PERF-01, -02, -04); `FC_BENCH_RAW` names a real RAW.

use std::hint::black_box;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

use criterion::{criterion_group, criterion_main, BatchSize, Criterion};
use halid_core::geometry::{ScanOptics, Stage3};
use halid_core::model::{BaseMode, BaseSettings, FrameId, LevelsSettings, VariantLook};
use halid_core::synth::{textured_scene, SyntheticFilm};
use halid_core::{FilmType, FrameEdit, Geometry, LabConfig, Levels, LinearFrame, PrepareParams};
use halid_engine::analysis::FrameMeta;
use halid_engine::previews::{render_frame, PixelSize, Previews, Proxy, View};
use halid_engine::BeforeShows;
use halid_io::dng::{Cfa, Synthetic};
use halid_state::{AnalyseFrame, Fact, Source};

fn look(base: Option<[f32; 3]>) -> VariantLook {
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
        levels: LevelsSettings {
            roll: Some(Levels {
                lo: [0.1; 3],
                hi: [1.4; 3],
            }),
            ..Default::default()
        },
        recipe: None,
    }
}

/// A render and its PNG, at a size.
fn preview(c: &mut Criterion, name: &str, (w, h): (usize, usize)) {
    let film = SyntheticFilm::c41();
    let scene = textured_scene(w, h, 1, 0.5, 0.5);
    let frame = LinearFrame::new(film.expose(&scene, w, h, 0.9, 0.3), None, 1.0);
    let meta = FrameMeta {
        make: "bench".into(),
        model: "bench".into(),
        width: w * 2,
        height: h * 2,
        cam_to_2020: halid_core::color::IDENTITY,
        luma: [0.2627, 0.678, 0.0593],
        exposure: None,
        notes: Vec::new(),
    };
    let mut edit = FrameEdit::default();
    edit.lab.d = 2;
    let settings = look(Some(film.base))
        .conversion_settings(
            &FrameId::for_index(1),
            &edit,
            None,
            LabConfig::default(),
            ScanOptics::default(),
        )
        .unwrap();
    let prepared = frame.prepare(&PrepareParams {
        stage3: Stage3::cropped(&Geometry::default(), ScanOptics::default()),
        base: film.base,
        film: FilmType::C41,
        bw_source: settings.bw_source,
        luma: meta.luma,
    });
    c.bench_function(name, |b| {
        b.iter(|| {
            let r = render_frame(black_box(&prepared), &meta, &settings, 1);
            r.rgb.png().unwrap()
        })
    });
}

fn previews(c: &mut Criterion) {
    preview(c, "tile_preview", (1024, 683));
    preview(c, "detail_preview", (2560, 1707));
}

/// A 6000×4000 14-bit RGGB DNG of a synthetic negative.
fn synthetic_raw(path: &Path) {
    let (w, h) = (6000, 4000);
    let img = SyntheticFilm::c41().expose(&textured_scene(w, h, 3, 0.5, 0.5), w, h, 0.9, 0.3);
    halid_io::dng::write_linear(
        path,
        &img,
        &Synthetic {
            cfa: Cfa::Bayer,
            make: "bench",
            model: "synthetic 24 MP",
            captured: None,
            exposure: None,
        },
    )
    .unwrap();
}

fn import(c: &mut Criterion) {
    const FRAMES: usize = 6;
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("roll");
    std::fs::create_dir_all(&folder).unwrap();
    let source: PathBuf = match std::env::var_os("FC_BENCH_RAW") {
        Some(p) => p.into(),
        None => {
            let p = dir.path().join("synthetic.dng");
            synthetic_raw(&p);
            p
        }
    };
    let ext = source
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("dng")
        .to_owned();
    let frames: Vec<AnalyseFrame> = (1..=FRAMES as u32)
        .map(|i| {
            let file = format!("DSC_{i:04}.{ext}");
            std::fs::copy(&source, folder.join(&file)).unwrap();
            AnalyseFrame {
                frame: FrameId::for_index(i),
                file,
                geometry: Geometry::default(),
                skipped: false,
                find_blank: false,
            }
        })
        .collect();
    let mut g = c.benchmark_group("import");
    g.sample_size(10);
    g.bench_function("import_6_frames", |b| {
        b.iter_batched(
            || tempfile::tempdir().unwrap(),
            |cache| {
                let (tx, rx) = mpsc::channel();
                let previews = Previews::start(cache.path().to_owned(), 1, move |f| {
                    let _ = tx.send(f);
                });
                previews.analyse(
                    "s-1".into(),
                    "default".into(),
                    1,
                    Source {
                        folder: folder.clone(),
                        flat: None,
                        optics: Default::default(),
                    },
                    look(None),
                    frames.clone(),
                    None,
                );
                loop {
                    match rx
                        .recv_timeout(Duration::from_secs(120))
                        .expect("the analysis reports")
                    {
                        Fact::Analysed { .. } => break,
                        _ => continue,
                    }
                }
                previews.stop();
                cache
            },
            BatchSize::PerIteration,
        )
    });
    // Analysed again after a crop change, on a warm cache.
    let cache = tempfile::tempdir().unwrap();
    let (tx, rx) = mpsc::channel();
    let previews = Previews::start(cache.path().to_owned(), 1, move |f| {
        let _ = tx.send(f);
    });
    let source = Source {
        folder: folder.clone(),
        flat: None,
        optics: Default::default(),
    };
    let analysed = |frames: Vec<AnalyseFrame>| {
        previews.analyse(
            "s-1".into(),
            "default".into(),
            1,
            source.clone(),
            look(None),
            frames,
            None,
        );
        loop {
            if let Fact::Analysed { .. } = rx
                .recv_timeout(Duration::from_secs(120))
                .expect("the analysis reports")
            {
                break;
            }
        }
    };
    analysed(frames.clone());
    let mut n = 0;
    g.bench_function("reanalysis_6_frames", |b| {
        b.iter(|| {
            n += 1;
            let mut frames = frames.clone();
            frames[0].geometry.crop = Some(halid_core::geometry::Crop {
                x: 0.0,
                y: 0.0,
                w: 0.5 + 0.0001 * (n % 1000) as f32,
                h: 0.5,
            });
            analysed(frames);
        })
    });
    previews.stop();
    g.finish();
}

/// A crop change's detail render, through the previews' own queue.
fn crop_commit(c: &mut Criterion) {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("roll");
    std::fs::create_dir_all(&folder).unwrap();
    synthetic_raw(&folder.join("DSC_0001.dng"));
    let (tx, rx) = mpsc::channel();
    let previews = Previews::start(dir.path().join("cache"), 1, move |f| {
        let _ = tx.send(f);
    });
    let source = Source {
        folder: folder.clone(),
        flat: None,
        optics: Default::default(),
    };
    let frame = AnalyseFrame {
        frame: FrameId::for_index(1),
        file: "DSC_0001.dng".into(),
        geometry: Geometry::default(),
        skipped: false,
        find_blank: false,
    };
    previews.analyse(
        "s-1".into(),
        "default".into(),
        1,
        source.clone(),
        look(None),
        vec![frame],
        None,
    );
    let (base, roll) = loop {
        if let Fact::Analysed { base, roll, .. } = rx
            .recv_timeout(Duration::from_secs(120))
            .expect("the analysis reports")
        {
            break (base, roll);
        }
    };
    let look = VariantLook {
        base: BaseSettings {
            mode: BaseMode::Manual,
            rgb: base,
            frame: None,
            ..Default::default()
        },
        levels: LevelsSettings {
            roll,
            ..Default::default()
        },
        ..look(None)
    };
    let key = ("s-1".into(), "default".into(), FrameId::for_index(1));
    let mut rev = 0;
    let mut g = c.benchmark_group("crop");
    g.sample_size(20);
    g.bench_function("crop_commit", |b| {
        b.iter(|| {
            rev += 1;
            let mut edit = FrameEdit::default();
            edit.geometry.crop = Some(halid_core::geometry::Crop {
                x: 0.0,
                y: 0.0,
                w: 0.6 + 0.0001 * (rev % 1000) as f32,
                h: 0.6,
            });
            let job = halid_state::RenderFrame {
                frame: FrameId::for_index(1),
                index: 1,
                file: "DSC_0001.dng".into(),
                rev,
                edit,
                look: format!("look{rev}"),
            };
            previews.render(
                "s-1".into(),
                "default".into(),
                source.clone(),
                look.clone(),
                LabConfig::default(),
                vec![job],
            );
            previews
                .frame(
                    &key,
                    Proxy::Detail,
                    rev,
                    None,
                    View::Final,
                    Duration::from_secs(10),
                )
                .expect("the detail")
        })
    });
    g.finish();
    previews.stop();
}

/// A synthetic 24 MP frame rendered once and analysed: its key, its density's digest, the previews.
fn rendered() -> (
    tempfile::TempDir,
    Previews,
    (
        halid_core::model::ScanId,
        halid_core::model::VariantId,
        FrameId,
    ),
    String,
) {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("roll");
    std::fs::create_dir_all(&folder).unwrap();
    synthetic_raw(&folder.join("DSC_0001.dng"));
    let (tx, rx) = mpsc::channel();
    let previews = Previews::start(dir.path().join("cache"), 1, move |f| {
        let _ = tx.send(f);
    });
    let source = Source {
        folder,
        flat: None,
        optics: Default::default(),
    };
    let frame = AnalyseFrame {
        frame: FrameId::for_index(1),
        file: "DSC_0001.dng".into(),
        geometry: Geometry::default(),
        skipped: false,
        find_blank: false,
    };
    previews.analyse(
        "s-1".into(),
        "default".into(),
        1,
        source.clone(),
        look(None),
        vec![frame],
        None,
    );
    let (base, roll) = loop {
        if let Fact::Analysed { base, roll, .. } = rx
            .recv_timeout(Duration::from_secs(120))
            .expect("the analysis reports")
        {
            break (base, roll);
        }
    };
    let look = VariantLook {
        base: BaseSettings {
            mode: BaseMode::Manual,
            rgb: base,
            frame: None,
            ..Default::default()
        },
        levels: LevelsSettings {
            roll,
            ..Default::default()
        },
        ..look(None)
    };
    let job = halid_state::RenderFrame {
        frame: FrameId::for_index(1),
        index: 1,
        file: "DSC_0001.dng".into(),
        rev: 1,
        edit: FrameEdit::default(),
        look: "look".into(),
    };
    let digest = look.density_digest(
        &job.frame,
        &job.edit,
        source.flat.as_deref(),
        &source.optics,
    );
    previews.render(
        "s-1".into(),
        "default".into(),
        source,
        look,
        LabConfig::default(),
        vec![job],
    );
    let key = ("s-1".into(), "default".into(), FrameId::for_index(1));
    previews
        .frame(
            &key,
            Proxy::Detail,
            1,
            None,
            View::Final,
            Duration::from_secs(60),
        )
        .expect("the detail");
    (dir, previews, key, digest)
}

/// At 100%, a 512×512 piece from the middle; fit on a 2× screen, the whole frame at its pixels.
fn region(c: &mut Criterion) {
    let (_dir, previews, key, digest) = rendered();
    let rect = halid_core::geometry::Crop {
        x: 0.45,
        y: 0.43,
        w: 512.0 / 6000.0,
        h: 512.0 / 4000.0,
    };
    previews
        .region(
            &key,
            rect,
            PixelSize::new(512, 512),
            None,
            View::Final,
            None,
        )
        .expect("a region");
    let mut g = c.benchmark_group("region");
    g.sample_size(20);
    g.bench_function("region_100", |b| {
        b.iter(|| {
            black_box(
                previews
                    .region(
                        &key,
                        rect,
                        PixelSize::new(512, 512),
                        None,
                        View::Final,
                        None,
                    )
                    .expect("a region"),
            )
        })
    });
    // Strip on a 2× screen, 1140 × 760, with its before, which isn't kept: every run renders it.
    let before = Some(BeforeShows::Auto);
    g.bench_function("sized_strip", |b| {
        b.iter(|| {
            black_box(
                previews
                    .sized(&key, PixelSize::new(1140, 760), 1, before, View::Final)
                    .expect("a strip's frame"),
            )
        })
    });
    previews
        .sharp_density(&key, &digest, PixelSize::new(2100, 1400), false)
        .expect("fit's sharp density");
    g.bench_function("sharp_fit", |b| {
        b.iter(|| {
            black_box(
                previews
                    .sharp_density(&key, &digest, PixelSize::new(2100, 1400), false)
                    .expect("fit's sharp density"),
            )
        })
    });
    previews
        .sized(&key, PixelSize::new(2100, 1400), 1, before, View::Final)
        .expect("fit's picture");
    g.bench_function("fit_correction", |b| {
        b.iter(|| {
            black_box(
                previews
                    .sized(&key, PixelSize::new(2100, 1400), 1, before, View::Final)
                    .expect("fit's picture"),
            )
        })
    });
    g.finish();
    previews.stop();
}

criterion_group!(benches, previews, import, crop_commit, region);
criterion_main!(benches);
