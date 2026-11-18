//! Pipeline benchmarks (SPEC §12 "Performance and CI").
//!
//! * `tile_1024`: the keypress path on a ~1024 px grid tile (NFR-PERF-01,
//!   < 50 ms p95): bake the stages 6–8 LUT and run stages 6–10 to 8-bit.
//! * `detail_2560`: the same on the detail-view proxy (NFR-PERF-02,
//!   < 100 ms).
//! * `full_24mp`: stages 6–10 at 6000×4000 to 16-bit.
//! * `prepare`: stages 3–5 (cached per frame, not on the keypress path):
//!   plain, and `warped` at the detail size with perspective, straighten and
//!   k1, what a geometry change in Edit costs before stages 6–10
//!   (NFR-PERF-02).
//! * `detect`: frame detection (FR-GEO-01) on a capture's detail proxy, as
//!   an import runs it on every frame (NFR-PERF-04).

use std::hint::black_box;

use criterion::{criterion_group, criterion_main, BenchmarkId, Criterion};
use halid_core::color::{self, OutputSpace};
use halid_core::detect::{self, Prior};
use halid_core::geometry::{CornerOrigin, Corners, ScanOptics, Stage3};
use halid_core::lut::{self, LutParams};
use halid_core::pipeline::{frame_levels, LinearFrame, PrepareParams};
use halid_core::render::{self, ColorParams, OutputTransform};
use halid_core::synth::{textured_scene, CaptureSpec, SyntheticFilm};
use halid_core::{
    BwSource, ClipFractions, FilmType, Geometry, LabConfig, LabCorrection, PrintCurve,
};

fn cam() -> color::Mat3 {
    let cm = [
        [0.9376, -0.3276, -0.0386],
        [-0.4407, 1.2227, 0.2455],
        [-0.0654, 0.1343, 0.6548],
    ];
    color::camera_to_rec2020(&cm).unwrap()
}

fn linear(w: usize, h: usize) -> LinearFrame {
    let film = SyntheticFilm::c41();
    // Build the scene small and tile it: scene generation is not what we
    // measure.
    let (sw, sh) = (w.min(1024), h.min(683));
    let small = textured_scene(sw, sh, 1, 0.5, 0.5);
    let scene: Vec<[f32; 3]> = (0..w * h)
        .map(|i| small[(i / w % sh) * sw + (i % w % sw)])
        .collect();
    LinearFrame::new(film.expose(&scene, w, h, 0.9, 0.3), None, 1.0)
}

fn params(film: FilmType) -> PrepareParams<'static> {
    static GEOMETRY: std::sync::OnceLock<Geometry> = std::sync::OnceLock::new();
    with(
        film,
        GEOMETRY.get_or_init(Geometry::default),
        ScanOptics::default(),
    )
}

fn with(film: FilmType, geometry: &Geometry, optics: ScanOptics) -> PrepareParams<'_> {
    PrepareParams {
        stage3: Stage3::cropped(geometry, optics),
        base: SyntheticFilm::c41().base,
        film,
        bw_source: BwSource::Luminance,
        luma: color::camera_luma_weights(&cam()),
    }
}

/// A frame keystoned and turned by 1.5° on its capture, straightened by
/// 0.8°, through a lens with some distortion.
fn warped() -> (Geometry, ScanOptics) {
    let points = [
        [120.0, 90.0],
        [2470.0, 140.0],
        [2440.0, 1660.0],
        [95.0, 1610.0],
    ];
    let geometry = Geometry {
        corners: Some(Corners {
            points,
            origin: CornerOrigin::Detected,
        }),
        straighten: 0.8,
        ..Default::default()
    };
    (
        geometry,
        ScanOptics {
            k1: 0.01,
            aspect: Some(1.5),
            mirrored: false,
        },
    )
}

fn keypress(c: &mut Criterion) {
    let cfg = LabConfig::default();
    let print = PrintCurve::default();
    let xf = OutputTransform::color(
        &ColorParams {
            cam_to_2020: cam(),
            ..Default::default()
        },
        OutputSpace::Srgb,
    );
    let lab = LabCorrection {
        d: 2,
        c: 1,
        m: -1,
        y: 0,
        k: 1,
        s: 0,
    };
    for (name, w, h) in [("tile_1024", 1024, 683), ("detail_2560", 2560, 1707)] {
        let prepared = linear(w, h).prepare(&params(FilmType::C41));
        let levels = frame_levels(&prepared.stats(true), ClipFractions::default(), None).unwrap();
        let p = LutParams {
            levels: &levels,
            lab: &lab,
            lab_config: &cfg,
            print: &print,
            film: FilmType::C41,
        };
        let mut g = c.benchmark_group(name);
        g.bench_function("lut_bake", |b| {
            b.iter(|| black_box(lut::bake(black_box(&p))))
        });
        g.bench_function("stages_6_10_u8", |b| {
            b.iter(|| {
                let lut = lut::bake(&p);
                black_box(render::render_u8(&prepared.density, &lut, &xf, 0))
            })
        });
        g.bench_function("stages_6_10_u16", |b| {
            b.iter(|| {
                let lut = lut::bake(&p);
                black_box(render::render_u16(&prepared.density, &lut, &xf))
            })
        });
        g.finish();
    }
}

fn stages_3_5(c: &mut Criterion) {
    let mut g = c.benchmark_group("prepare");
    g.sample_size(20);
    for (w, h) in [(1024usize, 683usize), (6000, 4000)] {
        let lin = linear(w, h);
        g.bench_with_input(
            BenchmarkId::new("stages_3_5", format!("{w}x{h}")),
            &lin,
            |b, lin| b.iter(|| black_box(lin.prepare(&params(FilmType::C41)))),
        );
    }
    let (geometry, optics) = warped();
    let lin = linear(2560, 1707);
    g.bench_function("warped/2560x1707", |b| {
        b.iter(|| black_box(lin.prepare(&with(FilmType::C41, &geometry, optics))))
    });
    // The same, as a view a third smaller asks for it: the Lanczos window a view minifies with (§9.4).
    g.bench_function("warped_sized/2560x1707_to_1707x1138", |b| {
        b.iter(|| {
            black_box(lin.prepare_sized(&with(FilmType::C41, &geometry, optics), [1707, 1138]))
        })
    });
    g.finish();
}

fn full_res(c: &mut Criterion) {
    let (w, h) = (6000, 4000);
    let prepared = linear(w, h).prepare(&params(FilmType::C41));
    let levels = frame_levels(&prepared.stats(true), ClipFractions::default(), None).unwrap();
    let cfg = LabConfig::default();
    let print = PrintCurve::default();
    let lab = LabCorrection::default();
    let p = LutParams {
        levels: &levels,
        lab: &lab,
        lab_config: &cfg,
        print: &print,
        film: FilmType::C41,
    };
    let xf = OutputTransform::color(
        &ColorParams {
            cam_to_2020: cam(),
            ..Default::default()
        },
        OutputSpace::Srgb,
    );
    let mut g = c.benchmark_group("full_24mp");
    g.sample_size(10);
    g.bench_function("stages_6_10_u16", |b| {
        b.iter(|| {
            let lut = lut::bake(&p);
            black_box(render::render_u16(&prepared.density, &lut, &xf))
        })
    });
    g.finish();
}

/// A 35mm frame in its holder, turned and keystoned a little, at the detail size.
fn detection(c: &mut Criterion) {
    let capture = CaptureSpec {
        angle: 1.2,
        keystone: 0.01,
        ..CaptureSpec::mm35(2560, 1707)
    }
    .render(&SyntheticFilm::c41());
    let frame = LinearFrame::new(capture.image, Some(capture.clipped), 0.5);
    let mut g = c.benchmark_group("detect");
    g.sample_size(20);
    g.bench_function("frame/2560x1707", |b| {
        b.iter(|| {
            black_box(detect::detect(
                black_box(&frame),
                Prior {
                    aspect: Some(1.5),
                    size: None,
                },
            ))
        })
    });
    g.finish();
}

criterion_group!(benches, keypress, stages_3_5, full_res, detection);
criterion_main!(benches);
