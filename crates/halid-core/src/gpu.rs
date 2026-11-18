//! GPU preview mode (FR-VIEW-05, §9.4): what the webview's WebGL2 renderer
//! is sent, and how its pixels are judged.
//!
//! The renderer runs stages 6–10 on a frame's stage 5 density, with the
//! lookup tables and the output transform baked here by the CPU path's own
//! code ([`Lut`], [`OutputTransform`]), so Rust stays the source of truth.
//! Both go over as little-endian binary:
//!
//! ```text
//! density  "FCDN" u32 version, width, height, channels; f32 × w·h·channels, rows top first
//!          (colour as 4 channels, the fourth unused: Metal uploads RGBA floats
//!          five times faster than RGB, which it has no texture for)
//! look     "FCLK" u32 version, channels, size, space, mono; f32 × 9 matrix (rows);
//!          channels × (f32 d0, f32 inv_step); channels × size f32 tables
//! ```
//!
//! The startup self-test and the parity tests (§12) share one judge:
//! [`parity`], the ΔE2000 between the renderer's read-back pixels and the
//! CPU's render of the same state.

use crate::color::{self, OutputSpace};
use crate::density::DensityImage;
use crate::image::{GrayImage, RgbImage};
use crate::lab::{LabConfig, LabCorrection};
use crate::levels::Levels;
use crate::lut::{self, Lut, LutParams};
use crate::model::FilmType;
use crate::print::PrintCurve;
use crate::render::{render_encoded, OutputTransform};

/// The formats' version: the renderer refuses any other. 2: colour
/// densities carry four channels.
pub const VERSION: u32 = 2;
const DENSITY_MAGIC: &[u8; 4] = b"FCDN";
const LOOK_MAGIC: &[u8; 4] = b"FCLK";

fn put_u32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn put_f32s(out: &mut Vec<u8>, vs: impl IntoIterator<Item = f32>) {
    for v in vs {
        out.extend_from_slice(&v.to_le_bytes());
    }
}

/// A frame's stage 5 density for the renderer.
pub fn encode_density(density: &DensityImage) -> Vec<u8> {
    let (w, h) = density.dims();
    let channels = match density {
        DensityImage::Rgb(_) => 4,
        DensityImage::Gray(_) => 1,
    };
    let mut out = Vec::with_capacity(20 + w * h * channels * 4);
    out.extend_from_slice(DENSITY_MAGIC);
    for v in [VERSION, w as u32, h as u32, channels as u32] {
        put_u32(&mut out, v);
    }
    match density {
        DensityImage::Rgb(img) => put_f32s(
            &mut out,
            img.data.iter().flat_map(|&[r, g, b]| [r, g, b, 0.0]),
        ),
        DensityImage::Gray(img) => put_f32s(&mut out, img.data.iter().copied()),
    }
    out
}

/// The look of a frame for the renderer: stages 6–8 baked, and stages 9–10.
pub fn encode_look(lut: &Lut, xf: &OutputTransform) -> Vec<u8> {
    let channels = lut.channels.len();
    let size = lut.channels.first().map_or(0, |c| c.table.len());
    let space = OutputSpace::ALL
        .iter()
        .position(|&s| s == xf.space)
        .expect("every space is listed") as u32;
    let mut out = Vec::with_capacity(60 + channels * (8 + size * 4));
    out.extend_from_slice(LOOK_MAGIC);
    for v in [VERSION, channels as u32, size as u32, space, xf.mono as u32] {
        put_u32(&mut out, v);
    }
    put_f32s(&mut out, xf.matrix.iter().flatten().copied());
    for c in &lut.channels {
        put_f32s(&mut out, [c.d0, c.inv_step]);
    }
    for c in &lut.channels {
        put_f32s(&mut out, c.table.iter().copied());
    }
    out
}

fn u32_at(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?))
}

fn f32s(b: &[u8], from: usize, n: usize) -> Option<Vec<f32>> {
    let bytes = b.get(from..from + n * 4)?;
    Some(
        bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| f32::from_le_bytes(*c))
            .collect(),
    )
}

/// A density back from its format: the reference reading of it.
pub fn decode_density(b: &[u8]) -> Option<DensityImage> {
    if b.get(..4)? != DENSITY_MAGIC || u32_at(b, 4)? != VERSION {
        return None;
    }
    let (w, h, channels) = (
        u32_at(b, 8)? as usize,
        u32_at(b, 12)? as usize,
        u32_at(b, 16)? as usize,
    );
    let v = f32s(b, 20, w * h * channels)?;
    match channels {
        4 => Some(DensityImage::Rgb(RgbImage::from_vec(
            w,
            h,
            v.as_chunks::<4>()
                .0
                .iter()
                .map(|&[r, g, b, _]| [r, g, b])
                .collect(),
        ))),
        1 => Some(DensityImage::Gray(GrayImage::from_vec(w, h, v))),
        _ => None,
    }
}

/// A look back from its format: the reference reading of it.
pub fn decode_look(b: &[u8]) -> Option<(Lut, OutputTransform)> {
    if b.get(..4)? != LOOK_MAGIC || u32_at(b, 4)? != VERSION {
        return None;
    }
    let (channels, size) = (u32_at(b, 8)? as usize, u32_at(b, 12)? as usize);
    let space = OutputSpace::ALL.get(u32_at(b, 16)? as usize).copied()?;
    let mono = u32_at(b, 20)? != 0;
    let m = f32s(b, 24, 9)?;
    let ends = f32s(b, 60, channels * 2)?;
    let tables = f32s(b, 60 + channels * 8, channels * size)?;
    let lut = Lut {
        channels: (0..channels)
            .map(|c| lut::ChannelLut {
                d0: ends[c * 2],
                inv_step: ends[c * 2 + 1],
                table: tables[c * size..(c + 1) * size].to_vec(),
            })
            .collect(),
    };
    let matrix = [[m[0], m[1], m[2]], [m[3], m[4], m[5]], [m[6], m[7], m[8]]];
    Some((
        lut,
        OutputTransform {
            matrix,
            space,
            mono,
        },
    ))
}

/// What the self-test renders: a small patch of density and a look that
/// reach every part of the renderer (both ends of the tables and past them,
/// colour, saturation, the matrix), for C-41 or B&W.
pub struct Fixture {
    pub density: DensityImage,
    pub lut: Lut,
    pub xf: OutputTransform,
}

/// The self-test's patches: 64 × 48.
const FIXTURE: (usize, usize) = (64, 48);

impl Fixture {
    pub fn new(film: FilmType) -> Self {
        let (w, h) = FIXTURE;
        // Across, a negative's densities, 0 to 2.4 D, with the two columns
        // at each end past the tables' range (they reach about −3.4 to
        // 4.3 D); down, six bands each a different colour of negative.
        let at = |x: usize, y: usize| {
            let t = match x {
                0 => -4.5,
                1 => -3.8,
                _ if x == w - 2 => 5.0,
                _ if x == w - 1 => 5.5,
                _ => (x - 2) as f32 / (w - 5) as f32 * 2.4,
            };
            let band = (y * 6 / h) as f32;
            [
                t,
                t * (0.85 + 0.05 * band),
                t * (1.1 - 0.06 * band) + 0.02 * band,
            ]
        };
        let density = match film {
            FilmType::C41 => DensityImage::Rgb(RgbImage::from_vec(
                w,
                h,
                (0..w * h).map(|i| at(i % w, i / w)).collect(),
            )),
            FilmType::Bw => DensityImage::Gray(GrayImage::from_vec(
                w,
                h,
                (0..w * h).map(|i| at(i % w, i / w)[0]).collect(),
            )),
        };
        let lab = LabCorrection {
            d: 3,
            c: -2,
            m: 4,
            y: -5,
            k: 2,
            s: 6,
        };
        let lab_config = LabConfig::default();
        let levels = Levels {
            lo: [0.15, 0.2, 0.25],
            hi: [1.8, 1.75, 1.7],
        };
        let lut = lut::bake(&LutParams {
            levels: &levels,
            lab: &lab,
            lab_config: &lab_config,
            print: &PrintCurve::default(),
            film,
        });
        // A camera matrix that keeps white white, as camera_to_rec2020's do.
        let cam_to_2020 = [
            [1.62, -0.41, -0.21],
            [-0.18, 1.39, -0.21],
            [0.04, -0.36, 1.32],
        ];
        let xf = OutputTransform::for_film(
            film,
            &cam_to_2020,
            lab.saturation_factor(&lab_config),
            OutputSpace::Srgb,
        );
        Self { density, lut, xf }
    }

    /// The CPU's render of it: what the renderer's pixels are judged by.
    pub fn render(&self) -> RgbImage {
        render_encoded(&self.density, &self.lut, &self.xf)
    }
}

/// How far a render's pixels are from the CPU's, in ΔE2000.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Parity {
    pub mean: f32,
    pub max: f32,
}

impl Parity {
    /// §12's limits: mean ≤ 0.5, max ≤ 2.0.
    pub const LIMITS: Parity = Parity {
        mean: 0.5,
        max: 2.0,
    };

    pub fn passes(&self) -> bool {
        self.mean <= Self::LIMITS.mean && self.max <= Self::LIMITS.max
    }
}

/// The ΔE2000 between 8-bit RGBA pixels (rows top first, as the renderer
/// reads them back) and the CPU's encoded render of the same state, both
/// sRGB. None when the sizes differ.
pub fn parity(rgba: &[u8], cpu: &RgbImage) -> Option<Parity> {
    if rgba.len() != cpu.data.len() * 4 || cpu.data.is_empty() {
        return None;
    }
    let (mut sum, mut max) = (0.0f64, 0.0f64);
    for (px, reference) in rgba.as_chunks::<4>().0.iter().zip(&cpu.data) {
        let gpu = [px[0], px[1], px[2]].map(|v| v as f32 / 255.0);
        let de = color::delta_e_2000(
            color::encoded_to_lab(OutputSpace::Srgb, gpu),
            color::encoded_to_lab(OutputSpace::Srgb, *reference),
        );
        sum += de;
        max = max.max(de);
    }
    Some(Parity {
        mean: (sum / cpu.data.len() as f64) as f32,
        max: max as f32,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u32_at(b: &[u8], i: usize) -> u32 {
        u32::from_le_bytes(b[i..i + 4].try_into().unwrap())
    }

    fn f32_at(b: &[u8], i: usize) -> f32 {
        f32::from_le_bytes(b[i..i + 4].try_into().unwrap())
    }

    /// The CPU render at 8 bits, as a renderer that matched it exactly would read it back.
    fn rgba(img: &RgbImage) -> Vec<u8> {
        img.data
            .iter()
            .flat_map(|p| {
                [p[0], p[1], p[2]]
                    .map(|v| (v * 255.0).round() as u8)
                    .into_iter()
                    .chain([255])
            })
            .collect()
    }

    #[test]
    fn the_formats_are_laid_out_as_documented() {
        let f = Fixture::new(FilmType::C41);
        let d = encode_density(&f.density);
        assert_eq!(&d[..4], b"FCDN");
        assert_eq!(
            [u32_at(&d, 4), u32_at(&d, 8), u32_at(&d, 12), u32_at(&d, 16)],
            [VERSION, 64, 48, 4]
        );
        assert_eq!(d.len(), 20 + 64 * 48 * 4 * 4);
        let DensityImage::Rgb(img) = &f.density else {
            unreachable!()
        };
        // Pixel (5, 7)'s green, rows top first.
        assert_eq!(
            f32_at(&d, 20 + ((7 * 64 + 5) * 4 + 1) * 4),
            img.data[7 * 64 + 5][1]
        );
        assert_eq!(f32_at(&d, 20 + ((7 * 64 + 5) * 4 + 3) * 4), 0.0);

        let l = encode_look(&f.lut, &f.xf);
        assert_eq!(&l[..4], b"FCLK");
        assert_eq!(
            [
                u32_at(&l, 4),
                u32_at(&l, 8),
                u32_at(&l, 12),
                u32_at(&l, 16),
                u32_at(&l, 20)
            ],
            [VERSION, 3, 4096, 0, 0]
        );
        assert_eq!(f32_at(&l, 24 + 4), f.xf.matrix[0][1]);
        assert_eq!(
            [f32_at(&l, 60 + 8), f32_at(&l, 60 + 12)],
            [f.lut.channels[1].d0, f.lut.channels[1].inv_step]
        );
        let tables = 60 + 3 * 8;
        assert_eq!(
            f32_at(&l, tables + (4096 * 2 + 10) * 4),
            f.lut.channels[2].table[10]
        );
        assert_eq!(l.len(), tables + 3 * 4096 * 4);

        let bw = Fixture::new(FilmType::Bw);
        assert_eq!(u32_at(&encode_density(&bw.density), 16), 1);
        assert_eq!(
            [
                u32_at(&encode_look(&bw.lut, &bw.xf), 8),
                u32_at(&encode_look(&bw.lut, &bw.xf), 20)
            ],
            [1, 1]
        );
    }

    #[test]
    fn the_formats_carry_everything_a_render_needs() {
        for film in [FilmType::C41, FilmType::Bw] {
            let f = Fixture::new(film);
            let density = decode_density(&encode_density(&f.density)).unwrap();
            let (lut, xf) = decode_look(&encode_look(&f.lut, &f.xf)).unwrap();
            assert_eq!((&lut, &xf), (&f.lut, &f.xf));
            assert_eq!(
                render_encoded(&density, &lut, &xf).data,
                f.render().data,
                "{film:?}"
            );
        }
        assert!(
            decode_look(b"FCDN").is_none()
                && decode_density(&encode_density(&Fixture::new(FilmType::Bw).density)[..30])
                    .is_none()
        );
    }

    #[test]
    fn the_fixture_reaches_past_both_ends_of_the_tables() {
        for film in [FilmType::C41, FilmType::Bw] {
            let f = Fixture::new(film);
            let DensityImage::Rgb(img) = &f.density else {
                continue;
            };
            for (c, ch) in f.lut.channels.iter().enumerate() {
                let end = ch.d0 + (ch.table.len() - 1) as f32 / ch.inv_step;
                assert!(
                    img.data.iter().any(|p| p[c] < ch.d0),
                    "{film:?} channel {c} below"
                );
                assert!(
                    img.data.iter().any(|p| p[c] > end),
                    "{film:?} channel {c} above"
                );
            }
        }
    }

    #[test]
    fn a_render_that_matches_passes_and_one_that_differs_does_not() {
        let f = Fixture::new(FilmType::C41);
        let cpu = f.render();
        // Rounding to 8 bits alone costs up to about 0.8 ΔE2000, in the
        // fixture's dark browns: under half of the 2.0 allowed.
        let same = parity(&rgba(&cpu), &cpu).unwrap();
        assert!(same.passes() && same.max < 1.0, "{same:?}");
        // One channel off by 6 levels everywhere: well past the limits.
        let mut off = rgba(&cpu);
        off.as_chunks_mut::<4>()
            .0
            .iter_mut()
            .for_each(|p| p[0] = p[0].saturating_add(6));
        assert!(!parity(&off, &cpu).unwrap().passes());
        assert_eq!(parity(&off[4..], &cpu), None, "a size that differs");
    }
}
