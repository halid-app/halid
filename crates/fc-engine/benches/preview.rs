//! A keypress's preview (§9.4, NFR-PERF-01): stages 6–10 of a ~1024 px tile
//! from its cached density, its statistics, and the quality-90 JPEG the
//! webview gets. (`fc-core`'s `tile_1024` measures stages 6–10 alone.)

use std::hint::black_box;

use criterion::{criterion_group, criterion_main, Criterion};
use fc_core::model::{BaseMode, BaseSettings, LevelsSettings, VariantLook};
use fc_core::synth::{textured_scene, SyntheticFilm};
use fc_core::{FilmType, FrameEdit, Geometry, LabConfig, Levels, LinearFrame, PrepareParams};
use fc_engine::analysis::FrameMeta;
use fc_engine::previews::{render_frame, JPEG_QUALITY};

fn bench(c: &mut Criterion) {
    let (w, h) = (1024, 683);
    let film = SyntheticFilm::c41();
    let scene = textured_scene(w, h, 1, 0.5, 0.5);
    let tile = LinearFrame::new(film.expose(&scene, w, h, 0.9, 0.3), None, 1.0);
    let meta = FrameMeta {
        make: "bench".into(),
        model: "bench".into(),
        width: w * 2,
        height: h * 2,
        cam_to_2020: fc_core::color::IDENTITY,
        luma: [0.2627, 0.678, 0.0593],
        notes: Vec::new(),
    };
    let look = VariantLook {
        film_type: FilmType::C41,
        base: BaseSettings { mode: BaseMode::Manual, rgb: Some(film.base) },
        levels: LevelsSettings { roll: Some(Levels { lo: [0.1; 3], hi: [1.4; 3] }), ..Default::default() },
    };
    let mut edit = FrameEdit::default();
    edit.lab.d = 2;
    let settings = look.conversion_settings(&edit, None, LabConfig::default()).unwrap();
    let prepared = tile.prepare(&PrepareParams { geometry: &Geometry::default(), base: film.base, film: FilmType::C41, bw_source: settings.bw_source, luma: meta.luma });
    c.bench_function("tile_preview", |b| {
        b.iter(|| {
            let r = render_frame(black_box(&prepared), &meta, &settings, 1);
            fc_io::encode_jpeg(r.rgb.width as u32, r.rgb.height as u32, &r.rgb.data, JPEG_QUALITY, None).unwrap()
        })
    });
}

criterion_group!(benches, bench);
criterion_main!(benches);
