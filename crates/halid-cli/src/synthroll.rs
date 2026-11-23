//! Synthetic negative rolls with a known expected positive, for the golden
//! harness and the exit-criterion demo.
//!
//! Each frame is a chart of patches given in normalised print exposure `N`
//! (0 = deepest shadow, 1 = brightest highlight), photographed through a
//! synthetic film ([`SyntheticFilm`]: orange mask plus known densities),
//! with known vignetting, mosaiced onto a Bayer or X-Trans CFA and written
//! as a 14-bit DNG. A matching flat-field frame is written too.
//!
//! Every chart contains large neutral N = 0 and N = 1 patches and nothing
//! outside that range, so the roll's 0.1% level percentiles land exactly on
//! them. The expected positive of every patch is then known in closed form
//! (see [`expected_encoded`]); it is computed here in `f64` straight from
//! the SPEC §8 formulas, independently of `halid-core`'s LUT and render code.

use std::path::{Path, PathBuf};

use anyhow::Result;
use halid_core::color::{mat_vec, OutputSpace};
use halid_core::model::{Format, RollId, RollMeta, Scan, ScanFile, ScanId};
use halid_core::synth::{CaptureSpec, SplitMix64, SyntheticFilm};
use halid_core::{FilmType, LabConfig, LabCorrection, PrintCurve};
use halid_io::dng::{self, CfaDng};
use halid_io::Overwrite;

pub const BLACK: u16 = 512;
pub const WHITE: u16 = 16383;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cfa {
    Bayer,
    XTrans,
}

/// A rectangular patch in full-resolution pixels, `[x0, x1) × [y0, y1)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Patch {
    pub x0: usize,
    pub y0: usize,
    pub x1: usize,
    pub y1: usize,
    pub n: [f32; 3],
}

#[derive(Clone, Debug, PartialEq)]
pub struct Chart {
    pub width: usize,
    pub height: usize,
    pub background: [f32; 3],
    pub patches: Vec<Patch>,
}

impl Chart {
    /// A chart: an 11-step grey scale, a row of colour patches that varies
    /// with `seed`, and large N = 0 / N = 1 neutral blocks.
    pub fn new(width: usize, height: usize, seed: u64) -> Chart {
        let mut rng = SplitMix64(seed);
        let mut patches = Vec::new();
        let (w, h) = (width as f32, height as f32);
        let px = |f: f32| (f * w) as usize;
        let py = |f: f32| (f * h) as usize;
        // Extremes: 10% of the frame each.
        patches.push(Patch {
            x0: px(0.04),
            y0: py(0.06),
            x1: px(0.29),
            y1: py(0.46),
            n: [0.0; 3],
        });
        patches.push(Patch {
            x0: px(0.71),
            y0: py(0.06),
            x1: px(0.96),
            y1: py(0.46),
            n: [1.0; 3],
        });
        // Grey scale.
        for i in 0..11 {
            let x0 = 0.04 + i as f32 * (0.92 / 11.0);
            patches.push(Patch {
                x0: px(x0 + 0.004),
                y0: py(0.52),
                x1: px(x0 + 0.92 / 11.0 - 0.004),
                y1: py(0.70),
                n: [i as f32 / 10.0; 3],
            });
        }
        // Colour patches.
        for i in 0..8 {
            let x0 = 0.04 + i as f32 * (0.92 / 8.0);
            let n = [
                0.15 + 0.7 * rng.next_f32(),
                0.15 + 0.7 * rng.next_f32(),
                0.15 + 0.7 * rng.next_f32(),
            ];
            patches.push(Patch {
                x0: px(x0 + 0.006),
                y0: py(0.76),
                x1: px(x0 + 0.92 / 8.0 - 0.006),
                y1: py(0.94),
                n,
            });
        }
        // Mid-tone colour in the centre block.
        patches.push(Patch {
            x0: px(0.33),
            y0: py(0.10),
            x1: px(0.67),
            y1: py(0.42),
            n: [0.62, 0.48, 0.35],
        });
        Chart {
            width,
            height,
            background: [0.45, 0.5, 0.55],
            patches,
        }
    }

    pub fn n_at(&self, x: usize, y: usize) -> [f32; 3] {
        self.patches
            .iter()
            .rev()
            .find(|p| x >= p.x0 && x < p.x1 && y >= p.y0 && y < p.y1)
            .map(|p| p.n)
            .unwrap_or(self.background)
    }

    /// Patch interiors (shrunk by `margin` px) for comparisons away from
    /// demosaic edge effects, with their scene values.
    pub fn interiors(&self, margin: usize) -> Vec<Patch> {
        let mut out: Vec<Patch> = self
            .patches
            .iter()
            .filter(|p| p.x1 > p.x0 + 2 * margin && p.y1 > p.y0 + 2 * margin)
            .map(|p| Patch {
                x0: p.x0 + margin,
                y0: p.y0 + margin,
                x1: p.x1 - margin,
                y1: p.y1 - margin,
                n: p.n,
            })
            .collect();
        // A strip of background at the top.
        out.push(Patch {
            x0: margin,
            y0: margin.min(self.height / 50),
            x1: self.width - margin,
            y1: self.height / 25,
            n: self.background,
        });
        out
    }
}

/// A synthetic roll on disk.
#[derive(Clone, Debug)]
pub struct SynthRoll {
    pub roll_dir: PathBuf,
    pub flat: PathBuf,
    pub film: FilmType,
    pub synthetic_film: SyntheticFilm,
    pub charts: Vec<Chart>,
    pub files: Vec<PathBuf>,
}

#[derive(Clone, Debug)]
pub struct SynthSpec {
    pub film: FilmType,
    pub cfa: Cfa,
    pub frames: usize,
    pub width: usize,
    pub height: usize,
    /// Corner light loss, 0..1.
    pub vignetting: f32,
    /// Exposure of the film base's brightest channel relative to clipping.
    pub exposure: f32,
}

impl SynthSpec {
    pub fn c41(frames: usize, width: usize, height: usize) -> Self {
        Self {
            film: FilmType::C41,
            cfa: Cfa::Bayer,
            frames,
            width,
            height,
            vignetting: 0.35,
            exposure: 0.95,
        }
    }
}

/// Mosaic a linear image onto the CFA and scale to 14-bit DNG values.
fn mosaic(img: &halid_core::RgbImage, cfa: Cfa) -> (Vec<u16>, &'static [u8], (u16, u16)) {
    let (pattern, dim): (&'static [u8], (u16, u16)) = match cfa {
        Cfa::Bayer => (&dng::BAYER_RGGB, (2, 2)),
        Cfa::XTrans => (&dng::XTRANS, (6, 6)),
    };
    let (pr, pc) = (dim.0 as usize, dim.1 as usize);
    let w = img.width;
    let data = img
        .data
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let (x, y) = (i % w, i / w);
            let v = p[pattern[(y % pr) * pc + (x % pc)] as usize];
            (BLACK as f32 + v * (WHITE - BLACK) as f32)
                .round()
                .clamp(0.0, WHITE as f32) as u16
        })
        .collect();
    (data, pattern, dim)
}

/// Mosaic a linear stage-1 image onto `cfa` and write it as a 14-bit DNG
/// whose camera primaries are Rec.2020.
pub fn write_dng(path: &Path, img: &halid_core::RgbImage, cfa: Cfa, model: &str) -> Result<()> {
    let (data, pattern, dim) = mosaic(img, cfa);
    dng::write(
        path,
        &CfaDng {
            width: img.width as u32,
            height: img.height as u32,
            pattern,
            pattern_dim: dim,
            data: &data,
            black_levels: &[BLACK],
            black_repeat: (1, 1),
            white_level: WHITE,
            active_area: None,
            make: "Halid",
            model,
            // Camera primaries = Rec.2020, so the stage-9 matrix is identity
            // and the expected positive needs no camera model.
            color_matrix: halid_core::color::REC2020.xyz_to_rgb(),
            captured: None,
            exposure: None,
        },
        Overwrite::Replace,
    )?;
    Ok(())
}

/// Write a synthetic roll (frames `DSC_0001.dng` …) and `flat.dng` into
/// `dir`.
pub fn write_roll(dir: &Path, spec: &SynthSpec) -> Result<SynthRoll> {
    let roll_dir = dir.join("roll");
    std::fs::create_dir_all(&roll_dir)?;
    let film = match spec.film {
        FilmType::C41 => SyntheticFilm::c41(),
        FilmType::Bw => SyntheticFilm::bw(),
    };
    let model = match (spec.film, spec.cfa) {
        (FilmType::C41, Cfa::Bayer) => "synthetic C-41 Bayer",
        (FilmType::C41, Cfa::XTrans) => "synthetic C-41 X-Trans",
        (FilmType::Bw, Cfa::Bayer) => "synthetic B&W Bayer",
        (FilmType::Bw, Cfa::XTrans) => "synthetic B&W X-Trans",
    };
    // Whole CFA periods (6 covers Bayer and X-Trans), so decoding never has
    // to trim the frame and outputs line up with the charts.
    let (w, h) = (spec.width / 6 * 6, spec.height / 6 * 6);
    let mut charts = Vec::new();
    let mut files = Vec::new();
    for i in 0..spec.frames {
        let chart = Chart::new(w, h, 1000 + i as u64);
        let mut chart = chart;
        if spec.film == FilmType::Bw {
            // B&W film records one silver density, the same in every channel.
            chart.background = [chart.background[1]; 3];
            chart.patches.iter_mut().for_each(|p| p.n = [p.n[1]; 3]);
        }
        let scene: Vec<[f32; 3]> = (0..w * h).map(|j| chart.n_at(j % w, j / w)).collect();
        let img = film.expose(&scene, w, h, spec.exposure, spec.vignetting);
        let path = roll_dir.join(format!("DSC_{:04}.dng", i + 1));
        write_dng(&path, &img, spec.cfa, model)?;
        charts.push(chart);
        files.push(path);
    }
    // The flat: bare light source, brightest channel just below clipping.
    let flat_img = SyntheticFilm::flat(w, h, [0.9, 0.86, 0.82], spec.vignetting);
    let flat = dir.join("flat.dng");
    write_dng(&flat, &flat_img, spec.cfa, model)?;
    Ok(SynthRoll {
        roll_dir,
        flat,
        film: spec.film,
        synthetic_film: film,
        charts,
        files,
    })
}

/// A roll of synthetic captures (FR-GEO-01 fixtures), with what detection
/// should find on each.
#[derive(Clone, Debug)]
pub struct CaptureRoll {
    pub roll_dir: PathBuf,
    pub format: Format,
    pub frames: Vec<CaptureTruth>,
}

/// A capture's frame: its corners (TL, TR, BR, BL, full-resolution pixels),
/// the corners detection crops it to, and its film base's signal.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct CaptureTruth {
    pub file: String,
    pub corners: [[f32; 2]; 4],
    pub crop: [[f32; 2]; 4],
    pub base: [f32; 3],
}

/// Write a roll of `frames` captures laid out as `spec`, each shifted and
/// turned a little (by up to `spec.angle`, which stays within 2°): the
/// DNGs, the roll's format in `.halid/scan.json`, and `truth.json`.
pub fn write_capture_roll(
    dir: &Path,
    format: Format,
    spec: &CaptureSpec,
    frames: usize,
) -> Result<CaptureRoll> {
    let roll_dir = dir.join("roll");
    std::fs::create_dir_all(&roll_dir)?;
    let film = SyntheticFilm::c41();
    let spec = CaptureSpec {
        width: spec.width / 6 * 6,
        height: spec.height / 6 * 6,
        ..spec.clone()
    };
    let mut truth = Vec::with_capacity(frames);
    for i in 0..frames {
        let k = i as f32 - (frames as f32 - 1.0) / 2.0;
        let each = CaptureSpec {
            seed: spec.seed + i as u64,
            offset: [spec.offset[0] + 7.0 * k, spec.offset[1] - 5.0 * k],
            angle: spec.angle * (1.0 - 0.3 * (i % 3) as f32),
            ..spec.clone()
        };
        let capture = each.render(&film);
        let file = format!("CAP_{:04}.dng", i + 1);
        write_dng(
            &roll_dir.join(&file),
            &capture.image,
            Cfa::Bayer,
            "synthetic capture",
        )?;
        truth.push(CaptureTruth {
            file,
            corners: capture.corners,
            crop: capture.crop,
            base: capture.base,
        });
    }
    let names: Vec<String> = truth.iter().map(|t| t.file.clone()).collect();
    let mut meta = RollMeta::new(RollId::from("r-synthcapture"), "synthetic captures");
    meta.format = format;
    halid_io::ScanStore::new(&roll_dir, None).save_scan(&ScanFile::new(
        Scan::new(ScanId::from("s-synthcapture"), &names),
        meta,
    ))?;
    std::fs::write(
        roll_dir.join("truth.json"),
        serde_json::to_vec_pretty(&truth)?,
    )?;
    Ok(CaptureRoll {
        roll_dir,
        format,
        frames: truth,
    })
}

/// The capture fixtures: 35mm in a holder that shows a little rebate and
/// the neighbouring frames; a 35mm strip down the capture with its holes in
/// view; 35mm in a holder that hides the frame's bottom edge, its lip in
/// view; 35mm shot
/// tight, the capture cutting the frame's sides; 35mm keystoned, a frame's
/// top and bottom 0.03 from parallel; 35mm with a strip of rebate inside
/// its holder's window all round; 6×6; 6×7, keystoned; and 6×7 a little
/// squarer than the format, in a holder turned on it that hides its bottom
/// edge further in than the format's aspect puts it.
pub fn write_capture_set(
    dir: &Path,
    width: usize,
    height: usize,
    frames: usize,
) -> Result<Vec<(String, CaptureRoll)>> {
    let square = width.min(height);
    let specs = [
        (
            "35mm",
            Format::Mm35,
            CaptureSpec {
                angle: 1.2,
                keystone: 0.01,
                ..CaptureSpec::mm35(width, height)
            },
        ),
        (
            "35mm-sprockets",
            Format::Mm35,
            CaptureSpec {
                vertical: true,
                holder_mm: Some([41.0, 34.0]),
                angle: -0.8,
                px_per_mm: height as f32 / 42.0,
                ..CaptureSpec::mm35(height, width)
            },
        ),
        (
            "35mm-hidden",
            Format::Mm35,
            CaptureSpec {
                holder_mm: Some([41.0, 25.0]),
                holder_offset_mm: [0.0, -1.5],
                lip_mm: 0.4,
                angle: 0.8,
                ..CaptureSpec::mm35(width, height)
            },
        ),
        (
            "35mm-tight",
            Format::Mm35,
            CaptureSpec {
                holder_mm: None,
                px_per_mm: width as f32 / 34.0,
                angle: -0.6,
                ..CaptureSpec::mm35(width, width * 33 / 34)
            },
        ),
        (
            "35mm-keystone",
            Format::Mm35,
            CaptureSpec {
                keystone: 0.045,
                ..CaptureSpec::mm35(width, height)
            },
        ),
        (
            "35mm-rebate",
            Format::Mm35,
            CaptureSpec {
                holder_mm: Some([38.0, 25.6]),
                lip_mm: 0.4,
                ..CaptureSpec::mm35(width, height)
            },
        ),
        (
            "6x6",
            Format::M66,
            CaptureSpec {
                angle: 0.6,
                ..CaptureSpec::mm120(square, square, [56.0, 56.0])
            },
        ),
        (
            "6x7",
            Format::M67,
            CaptureSpec {
                angle: -1.5,
                keystone: 0.012,
                ..CaptureSpec::mm120(width, height, [69.5, 56.0])
            },
        ),
        (
            "6x7-hidden",
            Format::M67,
            CaptureSpec {
                holder_mm: Some([72.0, 56.5]),
                holder_offset_mm: [0.0, -1.25],
                holder_turn: 0.5,
                angle: 0.7,
                ..CaptureSpec::mm120(width, height, [67.0, 56.0])
            },
        ),
    ];
    specs
        .into_iter()
        .map(|(name, format, spec)| {
            Ok((
                name.to_string(),
                write_capture_roll(&dir.join(name), format, &spec, frames)?,
            ))
        })
        .collect()
}

/// SPEC §8 stage 8 in `f64`, written out independently of `halid-core`: K's
/// `contrast` scales `N` about the curve's mid-grey before the curve.
fn print_positive(n: f64, print: &PrintCurve, contrast: f64) -> f64 {
    let n_m = mid_grey_n(print);
    print_k0(n_m + contrast * (n - n_m), print)
}

/// The print curve with no K.
fn print_k0(n: f64, print: &PrintCurve) -> f64 {
    let (g, n0) = (print.gamma as f64, print.n0 as f64);
    let logistic = |x: f64| 1.0 / (1.0 + (-g * (x - n0)).exp());
    let s = (logistic(n) - logistic(0.0)) / (logistic(1.0) - logistic(0.0));
    10f64.powf(-(print.dp_range as f64) * (1.0 - s))
}

/// Expected encoded output for scene value `n` (stages 6–10 with auto
/// levels landing exactly on N = 0 and N = 1, identity camera matrix and
/// neutral adjustments).
pub fn expected_encoded(
    n: [f32; 3],
    film_type: FilmType,
    lab: &LabCorrection,
    cfg: &LabConfig,
    space: OutputSpace,
) -> [f32; 3] {
    let print = PrintCurve::default();
    // Stages 6–7 written out from §8 rather than taken from halid-core, so a
    // sign error there can't cancel out here: Δ_c = s_D·d + s_col·k_c with
    // k_R = c, k_G = m, k_B = y (B&W uses d only), in print density at
    // mid-grey, so N' = N − Δ/g with g the curve's slope there.
    let sd = cfg.step_density as f64 * lab.d as f64;
    let sc = cfg.step_color as f64;
    let delta: [f64; 3] = match film_type {
        FilmType::C41 => [
            sd + sc * lab.c as f64,
            sd + sc * lab.m as f64,
            sd + sc * lab.y as f64,
        ],
        FilmType::Bw => [sd; 3],
    };
    let contrast = (cfg.step_contrast as f64).powi(lab.k);
    let gain = mid_grey_gain(&print);
    let n_prime = |c: usize| n[c] as f64 - delta[c] / gain;
    match film_type {
        FilmType::C41 => {
            let p = [0, 1, 2].map(|c| print_positive(n_prime(c), &print, contrast));
            let out = mat_vec(&space.from_rec2020(), p);
            out.map(|v| space.encode(v as f32))
        }
        FilmType::Bw => {
            // Neutral film: every channel carries the same N.
            let p = print_positive(n_prime(1), &print, contrast);
            [space.encode(p as f32); 3]
        }
    }
}

/// The print curve's slope at mid-grey, `−dD_p/dN` where `P = 0.18`: found
/// numerically, apart from halid-core's closed form.
fn mid_grey_gain(print: &PrintCurve) -> f64 {
    let density = |n: f64| -print_k0(n, print).log10();
    let (n, h) = (mid_grey_n(print), 1e-6);
    (density(n - h) - density(n + h)) / (2.0 * h)
}

/// Where the curve with no K prints mid-grey (`P = 0.18`), by bisection.
fn mid_grey_n(print: &PrintCurve) -> f64 {
    let (mut lo, mut hi) = (-1.0, 2.0);
    for _ in 0..100 {
        let n = 0.5 * (lo + hi);
        if print_k0(n, print) < 0.18 {
            lo = n
        } else {
            hi = n
        }
    }
    0.5 * (lo + hi)
}

/// The synthetic fixture set, by name: a C-41 Bayer roll of `c41_frames`
/// frames, a 4-frame C-41 X-Trans roll and a 4-frame B&W roll.
pub fn fixture_specs(
    width: usize,
    height: usize,
    c41_frames: usize,
) -> [(&'static str, SynthSpec); 3] {
    [
        ("c41-bayer", SynthSpec::c41(c41_frames, width, height)),
        (
            "c41-xtrans",
            SynthSpec {
                cfa: Cfa::XTrans,
                frames: 4,
                ..SynthSpec::c41(4, width, height)
            },
        ),
        (
            "bw-bayer",
            SynthSpec {
                film: FilmType::Bw,
                frames: 4,
                ..SynthSpec::c41(4, width, height)
            },
        ),
    ]
}

/// Write the whole synthetic fixture set used by `golden synth` and the
/// exit-criterion demo ([`fixture_specs`], the C-41 Bayer roll of `frames`
/// frames), each roll with its flat.
pub fn write_fixture_set(
    dir: &Path,
    width: usize,
    height: usize,
    frames: usize,
) -> Result<Vec<(String, SynthRoll)>> {
    fixture_specs(width, height, frames)
        .into_iter()
        .map(|(name, spec)| {
            let sub = dir.join(name);
            Ok((name.to_string(), write_roll(&sub, &spec)?))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chart_stays_in_unit_range_with_big_extremes() {
        let c = Chart::new(1200, 800, 1);
        let area = |n: f32| {
            let mut count = 0;
            for y in 0..c.height {
                for x in 0..c.width {
                    let v = c.n_at(x, y);
                    assert!(v.iter().all(|&t| (0.0..=1.0).contains(&t)));
                    if v == [n; 3] {
                        count += 1;
                    }
                }
            }
            count as f32 / (c.width * c.height) as f32
        };
        assert!(area(0.0) > 0.05 && area(1.0) > 0.05);
    }

    #[test]
    fn expected_matches_spec_anchors() {
        let cfg = LabConfig::default();
        let zero = LabCorrection::default();
        // N = 1 → paper white; N = 0 → D_p = Dp_range.
        let white = expected_encoded([1.0; 3], FilmType::C41, &zero, &cfg, OutputSpace::Srgb);
        assert!(white.iter().all(|v| (v - 1.0).abs() < 1e-5), "{white:?}");
        let black = expected_encoded([0.0; 3], FilmType::C41, &zero, &cfg, OutputSpace::Srgb);
        let lin = OutputSpace::Srgb.decode(black[1]);
        assert!((lin - 10f32.powf(-PrintCurve::default().dp_range)).abs() < 1e-5);
    }
}
