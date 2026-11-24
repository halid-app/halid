//! Full-resolution export benchmark (NFR-PERF-05: < 2 s per 24 MP frame).
//!
//! Source frame: the RAW file in `FC_BENCH_RAW` if set (e.g. a real 24 MP
//! NEF), otherwise a synthetic 6000×4000 Bayer DNG. Stages, all at full
//! resolution:
//!
//! * `decode`: rawler decode + black/white scaling + PPG demosaic (stage 1)
//! * `stages_2_10`: flat-field, geometry, base, density, LUT, colour, 16-bit
//! * `tiff_deflate`: 16-bit TIFF encode with Deflate + ICC (in memory)
//! * `end_to_end`: decode, stages 2–5, then stages 6–10 fused with the
//!   strip-parallel TIFF encoder, as `halid convert` does
//!
//! And `xtrans_24mp`: a synthetic 6000×4000 X-Trans DNG decoded at full
//! resolution with Markesteijn's 1 and 3 passes, the time the
//! choice of passes costs.

use std::hint::black_box;
use std::path::PathBuf;

use criterion::{criterion_group, criterion_main, Criterion};
use halid_cli::synthroll::{self, SynthSpec};
use halid_core::geometry::{ScanOptics, Stage3};
use halid_core::levels::frame_levels;
use halid_core::pipeline::PrepareParams;
use halid_core::{
    render, BwSource, ClipFractions, FilmType, FlatField, FlatFieldParams, Geometry, LabConfig,
    LabCorrection, OutputSpace,
};
use halid_io::TiffCompression;
use halid_raw::DecodeOptions;

struct Fixture {
    raw: PathBuf,
    flat: FlatField,
    _dir: Option<tempfile::TempDir>,
}

fn fixture() -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let synth = synthroll::write_roll(dir.path(), &SynthSpec::c41(1, 6000, 4000)).unwrap();
    let flat_proxy = halid_raw::decode_file(&synth.flat, &DecodeOptions::proxy()).unwrap();
    let flat = FlatField::from_linear(
        &flat_proxy.frame.image,
        Some(&flat_proxy.frame.clipped),
        (6000, 4000),
        FlatFieldParams::default(),
    )
    .unwrap();
    match std::env::var_os("FC_BENCH_RAW") {
        Some(p) => {
            eprintln!("export bench: using {}", PathBuf::from(&p).display());
            Fixture {
                raw: p.into(),
                flat,
                _dir: Some(dir),
            }
        }
        None => {
            eprintln!("export bench: using a synthetic 6000x4000 DNG (set FC_BENCH_RAW to use a real file)");
            Fixture {
                raw: synth.files[0].clone(),
                flat,
                _dir: Some(dir),
            }
        }
    }
}

fn export(c: &mut Criterion) {
    let fx = fixture();
    let geometry = Geometry::default();
    let icc = halid_io::icc::icc_bytes(OutputSpace::Srgb, halid_io::Channels::Rgb).unwrap();

    // Levels and base as the CLI would get them from the proxy analysis.
    let proxy = halid_raw::decode_file(&fx.raw, &DecodeOptions::proxy()).unwrap();
    let base = halid_core::detect::detect(
        &proxy
            .frame
            .downsample(halid_engine::analysis::DETAIL_LONG_EDGE),
        Default::default(),
    )
    .base
    .unwrap();
    let params = PrepareParams {
        stage3: Stage3::cropped(&geometry, ScanOptics::default()),
        base,
        film: FilmType::C41,
        bw_source: BwSource::Luminance,
        luma: proxy.info.luma_weights(),
    };
    let levels = frame_levels(
        &proxy.frame.downsample(1024).prepare(&params).stats(false),
        ClipFractions::default(),
        None,
    )
    .unwrap();
    let settings = halid_core::ConversionSettings {
        film: FilmType::C41,
        base,
        levels,
        lab: LabCorrection {
            d: 2,
            m: -1,
            ..Default::default()
        },
        lab_config: LabConfig::default(),
        print: Default::default(),
        geometry: geometry.clone(),
        optics: ScanOptics::default(),
        bw_source: BwSource::Luminance,
    };

    let stage_2_10 = |mut d: halid_raw::Decoded| {
        d.frame.apply_flat(&fx.flat);
        let prepared = d.frame.prepare(&params);
        let lut = settings.lut();
        let xf = settings.output_transform(&d.info.cam_to_rec2020(), OutputSpace::Srgb);
        let (w, h) = prepared.density.dims();
        (
            render::render_u16(&prepared.density, &lut, &xf),
            w as u32,
            h as u32,
        )
    };

    let mut g = c.benchmark_group("export_24mp");
    g.sample_size(10);
    g.bench_function("decode", |b| {
        b.iter(|| black_box(halid_raw::decode_file(&fx.raw, &DecodeOptions::full()).unwrap()))
    });
    let decoded = halid_raw::decode_file(&fx.raw, &DecodeOptions::full()).unwrap();
    eprintln!(
        "export bench: {}x{} {:?}",
        decoded.info.width, decoded.info.height, decoded.info.sensor
    );
    g.bench_function("stages_2_10", |b| {
        b.iter_batched(
            || decoded.clone(),
            |d| black_box(stage_2_10(d)),
            criterion::BatchSize::LargeInput,
        )
    });
    let (rgb, w, h) = stage_2_10(decoded.clone());
    g.bench_function("tiff_deflate", |b| {
        b.iter(|| {
            let mut buf = std::io::Cursor::new(Vec::new());
            halid_io::image_io::encode_tiff16(
                &mut buf,
                halid_io::Layout::rgb(w, h),
                &rgb,
                &halid_io::Embedded::icc(&icc),
                TiffCompression::Deflate,
            )
            .unwrap();
            black_box(buf)
        })
    });
    g.bench_function("end_to_end", |b| {
        b.iter(|| {
            let mut d = halid_raw::decode_file(&fx.raw, &DecodeOptions::full()).unwrap();
            d.frame.apply_flat(&fx.flat);
            let xf = settings.output_transform(&d.info.cam_to_rec2020(), OutputSpace::Srgb);
            let prepared = d.frame.into_prepared(&params);
            let lut = settings.lut();
            let (w, h) = prepared.density.dims();
            let mut buf = std::io::Cursor::new(Vec::new());
            halid_io::image_io::encode_tiff16_with(
                &mut buf,
                halid_io::Layout::rgb(w as u32, h as u32),
                &halid_io::Embedded::icc(&icc),
                TiffCompression::Deflate,
                |row0, strip| {
                    render::render_rows_u16(&prepared.density, &lut, &xf, row0, strip);
                    Ok(())
                },
            )
            .unwrap();
            black_box(buf)
        })
    });
    g.finish();
}

fn xtrans(c: &mut Criterion) {
    let dir = tempfile::tempdir().unwrap();
    let spec = SynthSpec {
        cfa: synthroll::Cfa::XTrans,
        ..SynthSpec::c41(1, 6000, 4000)
    };
    let roll = synthroll::write_roll(dir.path(), &spec).unwrap();
    let mut g = c.benchmark_group("xtrans_24mp");
    g.sample_size(10);
    for passes in [1, 3] {
        let opts = DecodeOptions {
            xtrans_passes: passes,
            ..DecodeOptions::full()
        };
        g.bench_function(format!("markesteijn_{passes}"), |b| {
            b.iter(|| black_box(halid_raw::decode_file(&roll.files[0], &opts).unwrap()))
        });
    }
    g.finish();
}

criterion_group!(benches, export, xtrans);
criterion_main!(benches);
