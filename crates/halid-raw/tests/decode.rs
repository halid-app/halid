//! Stage 1 end to end: synthetic DNGs written by `halid_io::dng`, decoded by
//! rawler through `halid-raw`.

use halid_io::dng::{self, CfaDng};
use halid_io::Overwrite;
use halid_raw::{
    decode_file, embedded_preview, glance, probe_file, scan_exif, DecodeOptions, RawError, Sensor,
};

const BLACK: u16 = 512;
const WHITE: u16 = 16383;
/// Every fixture's EXIF capture time.
const CAPTURED: &str = "2026:09:22 14:02:31";
/// And its exposure: 1/320 s at f/5.6, ISO 200.
const EXPOSED: halid_core::model::Exposure = halid_core::model::Exposure {
    time: 1.0 / 320.0,
    aperture: Some(5.6),
    iso: Some(200),
};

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

/// Layout of a synthetic DNG beyond its CFA.
struct Layout<'a> {
    /// DNG `ActiveArea` (top, left, bottom, right); `None` = whole image.
    active: Option<[u32; 4]>,
    /// Black-level repeat pattern (rows, cols) and values, anchored at the
    /// active area's top-left corner as DNG specifies.
    black: (&'a [u16], (u16, u16)),
}

const PLAIN: Layout<'static> = Layout {
    active: None,
    black: (&[BLACK], (1, 1)),
};

fn write_fixture(
    dir: &std::path::Path,
    name: &str,
    pattern: &[u8],
    dim: (u16, u16),
    w: usize,
    h: usize,
    layout: &Layout,
) -> std::path::PathBuf {
    let (pr, pc) = (dim.0 as usize, dim.1 as usize);
    let [top, left, bottom, right] = layout
        .active
        .map(|a| a.map(|v| v as usize))
        .unwrap_or([0, 0, h, w]);
    let (blacks, (br, bc)) = (
        layout.black.0,
        (layout.black.1 .0 as usize, layout.black.1 .1 as usize),
    );
    let data: Vec<u16> = (0..w * h)
        .map(|i| {
            let (x, y) = (i % w, i / w);
            if x < left || x >= right || y < top || y >= bottom {
                return BLACK; // masked border
            }
            // CFA and black pattern both start at the active area's corner.
            let (ax, ay) = (x - left, y - top);
            let c = pattern[(ay % pr) * pc + (ax % pc)] as usize;
            let black = match blacks {
                [] => 0.0,
                _ => blacks[(ay % br) * bc + (ax % bc)] as f32,
            };
            let v = scene(x, w)[c];
            (black + v * (WHITE as f32 - black))
                .round()
                .clamp(0.0, WHITE as f32) as u16
        })
        .collect();
    // XYZ→camera = XYZ→Rec.2020, so the camera matrix comes out as identity.
    let cm = halid_core::color::REC2020.xyz_to_rgb();
    let path = dir.join(name);
    dng::write(
        &path,
        &CfaDng {
            width: w as u32,
            height: h as u32,
            pattern,
            pattern_dim: dim,
            data: &data,
            black_levels: blacks,
            black_repeat: layout.black.1,
            white_level: WHITE,
            active_area: layout.active,
            make: "Synthetic",
            model: name,
            color_matrix: cm,
            captured: Some(CAPTURED),
            exposure: Some(EXPOSED),
            preview: None,
        },
        Overwrite::Replace,
    )
    .unwrap();
    path
}

fn check_bands(img: &halid_core::RgbImage, clipped: &halid_core::Mask, tol: f32) {
    let w = img.width;
    let y = img.height / 2;
    for band in 0..4 {
        // Sample the middle of each band, away from the edges.
        let x = (band * 2 + 1) * w / 10;
        let expect = scene(x * 1000 / w, 1000);
        let got = img.get(x, y);
        for c in 0..3 {
            assert!(
                (got[c] - expect[c]).abs() < tol,
                "band {band} channel {c}: {got:?} vs {expect:?}"
            );
        }
        assert!(!clipped.get(x, y));
    }
    assert!(*clipped.get(w - 3, y), "saturated band is flagged");
}

#[test]
fn bayer_dng_proxy_and_full() {
    let dir = tempfile::tempdir().unwrap();
    let path = write_fixture(
        dir.path(),
        "bayer.dng",
        &dng::BAYER_RGGB,
        (2, 2),
        600,
        400,
        &PLAIN,
    );
    let proxy = decode_file(&path, &DecodeOptions::proxy()).unwrap();
    let full = decode_file(&path, &DecodeOptions::full()).unwrap();
    assert_eq!(proxy.info.sensor, Sensor::Bayer);
    assert_eq!(proxy.info.cfa, "RGGB");
    assert_eq!((full.info.width, full.info.height), (600, 400));
    assert_eq!(
        (proxy.frame.image.width, proxy.frame.image.height),
        (300, 200)
    );
    assert_eq!(
        (full.frame.image.width, full.frame.image.height),
        (600, 400)
    );
    assert_eq!(proxy.frame.scale, 0.5);
    assert_eq!(full.frame.scale, 1.0);
    check_bands(&proxy.frame.image, &proxy.frame.clipped, 2e-4);
    check_bands(&full.frame.image, &full.frame.clipped, 2e-4);
    // The colour matrix round-trips: camera = Rec.2020 → identity.
    let m = proxy.info.cam_to_rec2020();
    for i in 0..3 {
        for j in 0..3 {
            assert!(
                (m[i][j] - if i == j { 1.0 } else { 0.0 }).abs() < 1e-4,
                "{m:?}"
            );
        }
    }
    assert_eq!(proxy.info.matrix_illuminant.as_deref(), Some("D65"));
}

/// A synthetic RAW embeds a preview, as a camera's does: the folder's
/// thumbnail and the frame's preview are it, and the RAW image decodes as
/// it would without it, at its own size.
#[test]
fn a_synthetic_raws_preview_is_found_beside_its_raw_image() {
    let dir = tempfile::tempdir().unwrap();
    let (w, h) = (600, 400);
    let scene_image =
        halid_core::RgbImage::from_vec(w, h, (0..w * h).map(|i| scene(i % w, w)).collect());
    let path = dir.path().join("synthetic.dng");
    let synthetic = dng::Synthetic {
        cfa: dng::Cfa::Bayer,
        make: "Halid",
        model: "synthetic",
        captured: None,
        exposure: None,
    };
    dng::write_linear(&path, &scene_image, &synthetic).unwrap();
    // A third of the size, the smallest whole share within 256 px, its
    // values sRGB-encoded.
    let srgb = |v: f32| (halid_core::color::OutputSpace::Srgb.encode(v) * 255.0).round() as u8;
    let thumbnail = glance(&path).unwrap().thumbnail.expect("a thumbnail");
    assert_eq!((thumbnail.width, thumbnail.height), (200, 133));
    assert_eq!(&thumbnail.rgb[..3], &scene(0, w).map(srgb));
    let preview = embedded_preview(&path, 1024).unwrap().expect("a preview");
    assert_eq!((preview.width, preview.height), (200, 133));
    let full = decode_file(&path, &DecodeOptions::full()).unwrap();
    assert_eq!(
        (full.frame.image.width, full.frame.image.height),
        (600, 400)
    );
    check_bands(&full.frame.image, &full.frame.clipped, 2e-4);
}

#[test]
fn xtrans_dng_proxy_and_full() {
    let dir = tempfile::tempdir().unwrap();
    let path = write_fixture(
        dir.path(),
        "xtrans.dng",
        &dng::XTRANS,
        (6, 6),
        600,
        402,
        &PLAIN,
    );
    let proxy = decode_file(&path, &DecodeOptions::proxy()).unwrap();
    let full = decode_file(&path, &DecodeOptions::full()).unwrap();
    assert_eq!(proxy.info.sensor, Sensor::XTrans);
    assert_eq!(
        (proxy.frame.image.width, proxy.frame.image.height),
        (200, 134)
    );
    assert_eq!(
        (full.frame.image.width, full.frame.image.height),
        (600, 402)
    );
    assert!((proxy.frame.scale - 1.0 / 3.0).abs() < 1e-7);
    check_bands(&proxy.frame.image, &proxy.frame.clipped, 2e-4);
    check_bands(&full.frame.image, &full.frame.clipped, 2e-3);
}

/// An odd ActiveArea origin and a per-position black level. DNG anchors both
/// the CFA pattern and the black-level pattern at the active area's corner;
/// getting either origin wrong swaps colours or black offsets between
/// channels.
#[test]
fn bayer_dng_with_active_area_and_black_pattern() {
    let dir = tempfile::tempdir().unwrap();
    let layout = Layout {
        active: Some([1, 3, 399, 597]),
        black: (&[500, 510, 520, 530], (2, 2)),
    };
    let path = write_fixture(
        dir.path(),
        "bayer-aa.dng",
        &dng::BAYER_RGGB,
        (2, 2),
        600,
        400,
        &layout,
    );
    let proxy = decode_file(&path, &DecodeOptions::proxy()).unwrap();
    let full = decode_file(&path, &DecodeOptions::full()).unwrap();
    // The crop starts on the superpixel grid inside the active area: (4, 2).
    assert_eq!(
        (full.frame.image.width, full.frame.image.height),
        (592, 396)
    );
    assert_eq!(
        (proxy.frame.image.width, proxy.frame.image.height),
        (296, 198)
    );
    check_bands(&proxy.frame.image, &proxy.frame.clipped, 2e-4);
    check_bands(&full.frame.image, &full.frame.clipped, 2e-4);
}

/// X-Trans with an active area offset from the sensor origin: the 3×3
/// superpixel phase must be found on the shifted pattern.
#[test]
fn xtrans_dng_with_active_area() {
    let dir = tempfile::tempdir().unwrap();
    let layout = Layout {
        active: Some([2, 1, 400, 599]),
        black: (&[BLACK], (1, 1)),
    };
    let path = write_fixture(
        dir.path(),
        "xtrans-aa.dng",
        &dng::XTRANS,
        (6, 6),
        600,
        402,
        &layout,
    );
    let proxy = decode_file(&path, &DecodeOptions::proxy()).unwrap();
    let full = decode_file(&path, &DecodeOptions::full()).unwrap();
    let (fw, fh) = (full.frame.image.width, full.frame.image.height);
    assert_eq!(
        (fw, fh),
        (proxy.frame.image.width * 3, proxy.frame.image.height * 3)
    );
    assert!(
        (594..=598).contains(&fw) && (394..=398).contains(&fh),
        "{fw}x{fh}"
    );
    check_bands(&proxy.frame.image, &proxy.frame.clipped, 2e-4);
    check_bands(&full.frame.image, &full.frame.clipped, 2e-3);
}

/// The camera and capture time come from the metadata alone (FR-LIB-05,
/// FR-EXP-07), for every fixture's layout; the exposure with the decode
/// too.
#[test]
fn every_fixture_glances_its_camera_capture_time_and_exposure() {
    let dir = tempfile::tempdir().unwrap();
    let aa = Layout {
        active: Some([1, 3, 399, 597]),
        black: (&[500, 510, 520, 530], (2, 2)),
    };
    let fixtures = [
        write_fixture(
            dir.path(),
            "bayer.dng",
            &dng::BAYER_RGGB,
            (2, 2),
            600,
            400,
            &PLAIN,
        ),
        write_fixture(
            dir.path(),
            "xtrans.dng",
            &dng::XTRANS,
            (6, 6),
            600,
            402,
            &PLAIN,
        ),
        write_fixture(
            dir.path(),
            "bayer-aa.dng",
            &dng::BAYER_RGGB,
            (2, 2),
            600,
            400,
            &aa,
        ),
        write_fixture(
            dir.path(),
            "xtrans-aa.dng",
            &dng::XTRANS,
            (6, 6),
            600,
            402,
            &Layout {
                active: Some([2, 1, 400, 599]),
                black: (&[BLACK], (1, 1)),
            },
        ),
    ];
    for path in fixtures {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let g = glance(&path).unwrap();
        assert_eq!(g.captured, "2026-09-22T14:02:31".parse().ok(), "{name}");
        assert_eq!(
            g.camera.as_deref(),
            Some(format!("Synthetic {name}").as_str())
        );
        assert_eq!(g.thumbnail, None, "the fixtures embed no preview");
        assert_eq!(
            g.exposure,
            Some(EXPOSED),
            "what an import compares (FR-IMP-10)"
        );
        assert_eq!(
            decode_file(&path, &DecodeOptions::proxy())
                .unwrap()
                .info
                .exposure,
            Some(EXPOSED),
            "what each frame's base follows (FR-CONV-02)"
        );
        let exif = scan_exif(&path).unwrap();
        assert_eq!(
            (exif.make.as_str(), exif.model.as_str(), exif.scanned),
            ("Synthetic", name.as_str(), g.captured),
            "what an export copies (FR-EXP-07)"
        );
        assert_eq!(
            (
                exif.exposure_time.map(|t| t.num as f32 / t.den as f32),
                exif.iso
            ),
            (Some(EXPOSED.time), Some(200))
        );
    }
}

/// A file that can't be opened says why: one that isn't there isn't taken
/// for one that isn't a RAW (#338). One that opens but doesn't decode is.
#[test]
fn a_file_that_cant_be_opened_says_why() {
    let dir = tempfile::tempdir().unwrap();
    let gone = dir.path().join("_1122942.RW2");
    for e in [
        decode_file(&gone, &DecodeOptions::proxy()).err(),
        probe_file(&gone).err(),
        glance(&gone).err(),
    ] {
        assert!(
            matches!(&e, Some(RawError::Io { error, .. }) if error.kind() == std::io::ErrorKind::NotFound),
            "{e:?}"
        );
    }
    let notes = dir.path().join("notes.RW2");
    std::fs::write(&notes, b"not a RAW file").unwrap();
    let e = decode_file(&notes, &DecodeOptions::proxy()).err();
    assert!(matches!(e, Some(RawError::Decode { .. })), "{e:?}");
}

/// A DNG whose black level has no values parses, but can't be decoded: it
/// says why, where it panicked scaling its pixels.
#[test]
fn a_dng_with_no_black_level_fails_its_decode() {
    let dir = tempfile::tempdir().unwrap();
    let path = write_fixture(
        dir.path(),
        "no-black.dng",
        &dng::BAYER_RGGB,
        (2, 2),
        64,
        64,
        &Layout {
            active: None,
            black: (&[], (0, 0)),
        },
    );
    for e in [
        decode_file(&path, &DecodeOptions::proxy()).err(),
        decode_file(&path, &DecodeOptions::full()).err(),
        probe_file(&path).err(),
    ] {
        assert!(
            matches!(&e, Some(RawError::Unsupported { what, .. }) if what.contains("black")),
            "{e:?}"
        );
    }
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
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.is_file())
        .collect();
    entries.sort();
    let (mut ok, mut failed) = (0, 0);
    for path in entries {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let at = glance(&path).map(|g| {
            (
                g.camera,
                g.captured,
                g.thumbnail.map(|t| (t.width, t.height)),
            )
        });
        println!("     {name:40} {at:?}");
        println!("     {name:40} {:?}", scan_exif(&path));
        match decode_file(&path, &DecodeOptions::proxy()) {
            Ok(p) => {
                let full = decode_file(&path, &DecodeOptions::full())
                    .expect("proxy decoded, so full must too");
                let n = p.info.sensor.block();
                assert_eq!(full.frame.image.width, p.frame.image.width * n, "{name}");
                assert_eq!(full.frame.image.height, p.frame.image.height * n, "{name}");
                assert!(
                    p.frame
                        .image
                        .data
                        .iter()
                        .all(|px| px.iter().all(|v| v.is_finite())),
                    "{name}"
                );
                let mean: f64 = p
                    .frame
                    .image
                    .data
                    .iter()
                    .map(|px| px[1] as f64)
                    .sum::<f64>()
                    / p.frame.image.len() as f64;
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
