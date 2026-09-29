//! Stage 1 end to end: synthetic DNGs written by `fc_io::dng`, decoded by
//! rawler through `fc-raw`.

use fc_io::dng::{self, CfaDng};
use fc_io::Overwrite;
use fc_raw::{decode_file, DecodeOptions, Sensor};

const BLACK: u16 = 512;
const WHITE: u16 = 16383;

/// Linear value of the synthetic scene: four vertical colour bands and a
/// clipped band on the right.
fn scene(x: usize, w: usize) -> [f32; 3] {
    match x * 5 / w {
        0 => [0.60, 0.30, 0.10],
        1 => [0.20, 0.50, 0.25],
        2 => [0.05, 0.10, 0.40],
        3 => [0.30, 0.30, 0.30],
        _ => [1.20, 1.20, 1.20],
    }
}

fn write_fixture(dir: &std::path::Path, name: &str, pattern: &[u8], dim: (u16, u16), w: usize, h: usize) -> std::path::PathBuf {
    let (pr, pc) = (dim.0 as usize, dim.1 as usize);
    let data: Vec<u16> = (0..w * h)
        .map(|i| {
            let (x, y) = (i % w, i / w);
            let c = pattern[(y % pr) * pc + (x % pc)] as usize;
            let v = scene(x, w)[c];
            (BLACK as f32 + v * (WHITE - BLACK) as f32).round().clamp(0.0, WHITE as f32) as u16
        })
        .collect();
    // XYZ→camera = XYZ→Rec.2020, so the camera matrix comes out as identity.
    let cm = fc_core::color::REC2020.xyz_to_rgb();
    let path = dir.join(name);
    dng::write(
        &path,
        &CfaDng {
            width: w as u32,
            height: h as u32,
            pattern,
            pattern_dim: dim,
            data: &data,
            black_level: BLACK,
            white_level: WHITE,
            make: "Synthetic",
            model: name,
            color_matrix: cm,
        },
        Overwrite::Replace,
    )
    .unwrap();
    path
}

fn check_bands(img: &fc_core::RgbImage, clipped: &fc_core::Mask, tol: f32) {
    let w = img.width;
    let y = img.height / 2;
    for band in 0..4 {
        // Sample the middle of each band, away from the edges.
        let x = (band * 2 + 1) * w / 10;
        let expect = scene(x * 1000 / w, 1000);
        let got = img.get(x, y);
        for c in 0..3 {
            assert!((got[c] - expect[c]).abs() < tol, "band {band} channel {c}: {got:?} vs {expect:?}");
        }
        assert!(!clipped.get(x, y));
    }
    assert!(*clipped.get(w - 3, y), "saturated band is flagged");
}

#[test]
fn bayer_dng_proxy_and_full() {
    let dir = tempfile::tempdir().unwrap();
    let path = write_fixture(dir.path(), "bayer.dng", &dng::BAYER_RGGB, (2, 2), 600, 400);
    let proxy = decode_file(&path, &DecodeOptions::proxy()).unwrap();
    let full = decode_file(&path, &DecodeOptions::full()).unwrap();
    assert_eq!(proxy.info.sensor, Sensor::Bayer);
    assert_eq!(proxy.info.cfa, "RGGB");
    assert_eq!((full.info.width, full.info.height), (600, 400));
    assert_eq!((proxy.frame.image.width, proxy.frame.image.height), (300, 200));
    assert_eq!((full.frame.image.width, full.frame.image.height), (600, 400));
    assert_eq!(proxy.frame.scale, 0.5);
    assert_eq!(full.frame.scale, 1.0);
    check_bands(&proxy.frame.image, &proxy.frame.clipped, 2e-4);
    check_bands(&full.frame.image, &full.frame.clipped, 2e-4);
    // The colour matrix round-trips: camera = Rec.2020 → identity.
    let m = proxy.info.cam_to_rec2020();
    for i in 0..3 {
        for j in 0..3 {
            assert!((m[i][j] - if i == j { 1.0 } else { 0.0 }).abs() < 1e-4, "{m:?}");
        }
    }
    assert_eq!(proxy.info.matrix_illuminant.as_deref(), Some("D65"));
}

#[test]
fn xtrans_dng_proxy_and_full() {
    let dir = tempfile::tempdir().unwrap();
    let path = write_fixture(dir.path(), "xtrans.dng", &dng::XTRANS, (6, 6), 600, 402);
    let proxy = decode_file(&path, &DecodeOptions::proxy()).unwrap();
    let full = decode_file(&path, &DecodeOptions::full()).unwrap();
    assert_eq!(proxy.info.sensor, Sensor::XTrans);
    assert_eq!((proxy.frame.image.width, proxy.frame.image.height), (200, 134));
    assert_eq!((full.frame.image.width, full.frame.image.height), (600, 402));
    assert!((proxy.frame.scale - 1.0 / 3.0).abs() < 1e-7);
    check_bands(&proxy.frame.image, &proxy.frame.clipped, 2e-4);
    check_bands(&full.frame.image, &full.frame.clipped, 2e-3);
}

/// Decode real RAW files when `FC_RAW_SAMPLES` points at a folder of them
/// (e.g. CC0 samples from raw.pixls.us). Every file must either decode
/// consistently or fail with an error; nothing may panic.
#[test]
fn real_samples_if_available() {
    let Some(dir) = std::env::var_os("FC_RAW_SAMPLES") else {
        eprintln!("FC_RAW_SAMPLES not set; skipping");
        return;
    };
    let mut entries: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).filter(|p| p.is_file()).collect();
    entries.sort();
    let (mut ok, mut failed) = (0, 0);
    for path in entries {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        match decode_file(&path, &DecodeOptions::proxy()) {
            Ok(p) => {
                let full = decode_file(&path, &DecodeOptions::full()).expect("proxy decoded, so full must too");
                let n = p.info.sensor.block();
                assert_eq!(full.frame.image.width, p.frame.image.width * n, "{name}");
                assert_eq!(full.frame.image.height, p.frame.image.height * n, "{name}");
                assert!(p.frame.image.data.iter().all(|px| px.iter().all(|v| v.is_finite())), "{name}");
                let mean: f64 = p.frame.image.data.iter().map(|px| px[1] as f64).sum::<f64>() / p.frame.image.len() as f64;
                println!(
                    "OK   {name:40} {:?} {:>5}x{:<5} proxy {:>4}x{:<4} matrix {:<4} clipped {:.3}% meanG {mean:.3}",
                    p.info.sensor,
                    full.frame.image.width,
                    full.frame.image.height,
                    p.frame.image.width,
                    p.frame.image.height,
                    p.info.matrix_illuminant.as_deref().unwrap_or("none"),
                    100.0 * p.frame.clipped.count() as f64 / p.frame.clipped.len() as f64,
                );
                ok += 1;
            }
            Err(e) => {
                println!("FAIL {name:40} {e}");
                failed += 1;
            }
        }
    }
    println!("decoded {ok}, failed {failed}");
}
