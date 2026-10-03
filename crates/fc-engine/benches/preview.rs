//! Previews and import (§9.4, §11):
//!
//! * `tile_preview`: a keypress's tile (NFR-PERF-01): stages 6–10 of a
//!   ~1024 px tile from its cached density, its statistics, and the
//!   quality-90 JPEG the webview gets. (`fc-core`'s `tile_1024` measures
//!   stages 6–10 alone.)
//! * `detail_preview`: the same for Edit's ~2560 px detail (NFR-PERF-02).
//! * `import_6_frames`: an import's analysis of six 24 MP frames from a cold
//!   cache (NFR-PERF-04): each frame decoded, its proxies made and written,
//!   then the roll's base and levels. The frames are the RAW file in
//!   `FC_BENCH_RAW` if set (e.g. a real 24 MP NEF), otherwise a synthetic
//!   6000×4000 Bayer DNG, which decodes faster than a compressed RAW.
//!
//! `examples/perf.rs` measures a whole 36-frame import on real files.

use std::hint::black_box;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

use criterion::{criterion_group, criterion_main, BatchSize, Criterion};
use fc_core::geometry::{ScanOptics, Stage3};
use fc_core::model::{BaseMode, BaseSettings, FrameId, LevelsSettings, VariantLook};
use fc_core::synth::{textured_scene, SyntheticFilm};
use fc_core::{FilmType, FrameEdit, Geometry, LabConfig, Levels, LinearFrame, PrepareParams};
use fc_engine::analysis::FrameMeta;
use fc_engine::previews::{render_frame, Previews, JPEG_QUALITY};
use fc_state::{AnalyseFrame, Fact, Source};

fn look(base: Option<[f32; 3]>) -> VariantLook {
    VariantLook {
        film_type: FilmType::C41,
        bw_source: Default::default(),
        base: BaseSettings { mode: if base.is_some() { BaseMode::Manual } else { BaseMode::Auto }, rgb: base, frame: None },
        levels: LevelsSettings { roll: Some(Levels { lo: [0.1; 3], hi: [1.4; 3] }), ..Default::default() },
    }
}

/// A render and its JPEG, at a size.
fn preview(c: &mut Criterion, name: &str, (w, h): (usize, usize)) {
    let film = SyntheticFilm::c41();
    let scene = textured_scene(w, h, 1, 0.5, 0.5);
    let frame = LinearFrame::new(film.expose(&scene, w, h, 0.9, 0.3), None, 1.0);
    let meta = FrameMeta {
        make: "bench".into(),
        model: "bench".into(),
        width: w * 2,
        height: h * 2,
        cam_to_2020: fc_core::color::IDENTITY,
        luma: [0.2627, 0.678, 0.0593],
        notes: Vec::new(),
    };
    let mut edit = FrameEdit::default();
    edit.lab.d = 2;
    let settings = look(Some(film.base)).conversion_settings(&edit, None, LabConfig::default(), ScanOptics::default()).unwrap();
    let prepared = frame.prepare(&PrepareParams { stage3: Stage3::cropped(&Geometry::default(), ScanOptics::default()), base: film.base, film: FilmType::C41, bw_source: settings.bw_source, luma: meta.luma });
    c.bench_function(name, |b| {
        b.iter(|| {
            let r = render_frame(black_box(&prepared), &meta, &settings, 1);
            fc_io::encode_jpeg(r.rgb.width as u32, r.rgb.height as u32, &r.rgb.data, JPEG_QUALITY, None).unwrap()
        })
    });
}

fn previews(c: &mut Criterion) {
    preview(c, "tile_preview", (1024, 683));
    preview(c, "detail_preview", (2560, 1707));
}

/// A 6000×4000 14-bit RGGB DNG of a synthetic negative.
fn synthetic_raw(path: &Path) {
    const BLACK: u16 = 512;
    const WHITE: u16 = 16383;
    let (w, h) = (6000, 4000);
    let film = SyntheticFilm::c41();
    let img = film.expose(&textured_scene(w, h, 3, 0.5, 0.5), w, h, 0.9, 0.3);
    let data: Vec<u16> = img
        .data
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let c = fc_io::dng::BAYER_RGGB[(i / w % 2) * 2 + i % w % 2] as usize;
            (BLACK as f32 + p[c].min(1.0) * (WHITE - BLACK) as f32).round() as u16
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
        make: "bench",
        model: "synthetic 24 MP",
        color_matrix: fc_core::color::REC2020.xyz_to_rgb(),
        captured: None,
    };
    fc_io::dng::write(path, &dng, fc_io::Overwrite::Replace).unwrap();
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
    let ext = source.extension().and_then(|e| e.to_str()).unwrap_or("dng").to_owned();
    let frames: Vec<AnalyseFrame> = (1..=FRAMES as u32)
        .map(|i| {
            let file = format!("DSC_{i:04}.{ext}");
            std::fs::copy(&source, folder.join(&file)).unwrap();
            AnalyseFrame { frame: FrameId::for_index(i), file, geometry: Geometry::default(), skipped: false }
        })
        .collect();
    let mut g = c.benchmark_group("import");
    g.sample_size(10);
    g.bench_function("import_6_frames", |b| {
        b.iter_batched(
            || tempfile::tempdir().unwrap(),
            |cache| {
                let (tx, rx) = mpsc::channel();
                let tx = std::sync::Mutex::new(tx);
                let previews = Previews::start(cache.path().to_owned(), 1, move |f| {
                    let _ = tx.lock().unwrap().send(f);
                });
                previews.analyse("s-1".into(), "default".into(), Source { folder: folder.clone(), flat: None, optics: Default::default() }, look(None), frames.clone());
                loop {
                    match rx.recv_timeout(Duration::from_secs(120)).expect("the analysis reports") {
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
    g.finish();
}

criterion_group!(benches, previews, import);
criterion_main!(benches);
