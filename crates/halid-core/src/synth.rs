//! Synthetic negatives with known densities, for tests, benchmarks and the golden images.

use crate::detect;
use crate::geometry::Homography;
use crate::image::{Mask, RgbImage};

/// cos⁴-like vignetting: 1 at the centre, `1 − strength` in the corners.
pub fn radial_falloff(x: usize, y: usize, w: usize, h: usize, strength: f32) -> f32 {
    let dx = (x as f32 + 0.5 - w as f32 / 2.0) / (w as f32 / 2.0);
    let dy = (y as f32 + 0.5 - h as f32 / 2.0) / (h as f32 / 2.0);
    let r2 = (dx * dx + dy * dy) / 2.0;
    let a = 1.0 / (1.0 - strength).sqrt() - 1.0;
    1.0 / ((1.0 + a * r2) * (1.0 + a * r2))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SyntheticFilm {
    /// Base and mask transmittance, as the camera sees it.
    pub base: [f32; 3],
    /// Density above base at N = 0, the deepest shadow.
    pub lo: [f32; 3],
    /// Density above base at N = 1, the brightest highlight.
    pub hi: [f32; 3],
}

impl SyntheticFilm {
    /// Roughly Portra-like: strong orange mask, blue layer densest.
    pub fn c41() -> Self {
        Self {
            base: [0.84, 0.46, 0.27],
            lo: [0.08, 0.10, 0.12],
            hi: [1.15, 1.30, 1.45],
        }
    }

    pub fn bw() -> Self {
        Self {
            base: [0.78, 0.78, 0.78],
            lo: [0.10; 3],
            hi: [1.30; 3],
        }
    }

    #[inline]
    pub fn density(&self, n: [f32; 3]) -> [f32; 3] {
        [
            self.lo[0] + n[0] * (self.hi[0] - self.lo[0]),
            self.lo[1] + n[1] * (self.hi[1] - self.lo[1]),
            self.lo[2] + n[2] * (self.hi[2] - self.lo[2]),
        ]
    }

    #[inline]
    pub fn signal(&self, n: [f32; 3], illumination: f32) -> [f32; 3] {
        let d = self.density(n);
        [
            illumination * self.base[0] * 10f32.powf(-d[0]),
            illumination * self.base[1] * 10f32.powf(-d[1]),
            illumination * self.base[2] * 10f32.powf(-d[2]),
        ]
    }

    /// A scene in `N` to a linear stage-1 image.
    pub fn expose(
        &self,
        scene: &[[f32; 3]],
        w: usize,
        h: usize,
        exposure: f32,
        vignetting: f32,
    ) -> RgbImage {
        let data = scene
            .iter()
            .enumerate()
            .map(|(i, &n)| {
                let v = if vignetting > 0.0 {
                    radial_falloff(i % w, i / w, w, h, vignetting)
                } else {
                    1.0
                };
                self.signal(n, exposure * v)
            })
            .collect();
        RgbImage::from_vec(w, h, data)
    }

    pub fn flat(w: usize, h: usize, level: [f32; 3], vignetting: f32) -> RgbImage {
        let data = (0..w * h)
            .map(|i| {
                let v = radial_falloff(i % w, i / w, w, h, vignetting);
                [level[0] * v, level[1] * v, level[2] * v]
            })
            .collect();
        RgbImage::from_vec(w, h, data)
    }
}

/// Reproducible without a dependency.
#[derive(Clone, Debug)]
pub struct SplitMix64(pub u64);

impl SplitMix64 {
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in [0, 1).
    pub fn next_f32(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }
}

/// Colour blobs within `centre ± spread`, with black and white patches as shadow and specular.
pub fn textured_scene(w: usize, h: usize, seed: u64, centre: f32, spread: f32) -> Vec<[f32; 3]> {
    let mut rng = SplitMix64(seed);
    let blobs: Vec<([f32; 2], f32, [f32; 3])> = (0..24)
        .map(|_| {
            let pos = [rng.next_f32() * w as f32, rng.next_f32() * h as f32];
            let radius = (0.05 + 0.2 * rng.next_f32()) * w.min(h) as f32;
            let tint = [
                rng.next_f32() * 2.0 - 1.0,
                rng.next_f32() * 2.0 - 1.0,
                rng.next_f32() * 2.0 - 1.0,
            ];
            (pos, radius, tint)
        })
        .collect();
    let mut out = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let mut n = [centre; 3];
            for (pos, radius, tint) in &blobs {
                let dx = x as f32 - pos[0];
                let dy = y as f32 - pos[1];
                let g = (-(dx * dx + dy * dy) / (2.0 * radius * radius)).exp();
                for c in 0..3 {
                    n[c] += spread * 0.5 * g * tint[c];
                }
            }
            out.push(n.map(|v| v.clamp(centre - spread, centre + spread)));
        }
    }
    let side = ((w * h) as f32 * 0.01).sqrt() as usize;
    for y in 0..side.min(h) {
        for x in 0..side.min(w) {
            out[y * w + x] = [centre - spread; 3];
            out[(h - 1 - y) * w + (w - 1 - x)] = [centre + spread; 3];
        }
    }
    out
}

/// In the film's plane, in mm: the frame centred on the origin, the strip along `s`.
#[derive(Clone, Debug)]
pub struct CaptureSpec {
    pub width: usize,
    pub height: usize,
    /// The frame, mm, along the strip and across it.
    pub frame_mm: [f32; 2],
    pub film_mm: f32,
    pub gap_mm: f32,
    pub sprockets: bool,
    /// Centred on the frame but for `holder_offset_mm`; `None`: light shows past the film's edges.
    pub holder_mm: Option<[f32; 2]>,
    /// Along the strip and across it: an opening narrower than the frame hides that edge.
    pub holder_offset_mm: [f32; 2],
    /// Degrees clockwise against the frame.
    pub holder_turn: f32,
    /// A band just inside the opening's edge, out of focus, far denser than the film's base.
    pub lip_mm: f32,
    /// Capture pixels per mm at the frame's centre.
    pub px_per_mm: f32,
    /// The frame's centre, offset from the capture's, in pixels.
    pub offset: [f32; 2],
    /// The frame's turn as captured, degrees clockwise.
    pub angle: f32,
    /// How much longer the frame's right side is than its left, as a share of its height.
    pub keystone: f32,
    /// How far the frame's start runs on by the end of its height, mm, from 40% of the way: a bent gate.
    pub bend: f32,
    /// The strip runs down the capture rather than across it.
    pub vertical: bool,
    /// The pictures' N, spread about a centre: a spread of 0 is one tone.
    pub n_centre: f32,
    pub n_spread: f32,
    /// The share of each frame, from its start along the strip, at N = 0: a night sky.
    pub blank: f32,
    /// Density over the whole film: a fogged leader.
    pub fog: f32,
    /// Grain: noise in density, σ.
    pub grain: f32,
    /// The light's level: 1 is the white point, and brighter clips.
    pub light: f32,
    pub seed: u64,
}

/// A rendered [`CaptureSpec`], with the truth detection should find.
#[derive(Clone, Debug)]
pub struct SynthCapture {
    pub image: RgbImage,
    pub clipped: Mask,
    /// The frame's corners as captured, TL, TR, BR, BL, in pixels.
    pub corners: [[f32; 2]; 4],
    /// What shows of the frame, inset as [`detect::inset`] insets it, in pixels.
    pub crop: [[f32; 2]; 4],
    pub base: [f32; 3],
}

/// The holder's lip's density, above the light's.
const LIP_DENSITY: f32 = 1.5;

impl CaptureSpec {
    /// The test roll's: the holder hides the holes, shows some rebate and neighbours' slivers.
    pub fn mm35(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            frame_mm: [36.0, 24.0],
            film_mm: 35.0,
            gap_mm: 2.0,
            sprockets: true,
            holder_mm: Some([41.0, 27.0]),
            holder_offset_mm: [0.0; 2],
            holder_turn: 0.0,
            lip_mm: 0.0,
            px_per_mm: width as f32 / 42.0,
            offset: [0.0; 2],
            angle: 0.0,
            keystone: 0.0,
            bend: 0.0,
            vertical: false,
            n_centre: 0.5,
            n_spread: 0.45,
            blank: 0.0,
            fog: 0.0,
            grain: 0.004,
            light: 1.1,
            seed: 1,
        }
    }

    /// 6×6 is 56 × 56 mm, 6×7 69.5 × 56.
    pub fn mm120(width: usize, height: usize, frame_mm: [f32; 2]) -> Self {
        let px_per_mm =
            (width as f32 / (frame_mm[0] + 8.0)).min(height as f32 / (frame_mm[1] + 8.0));
        Self {
            frame_mm,
            film_mm: 61.0,
            gap_mm: 4.0,
            sprockets: false,
            holder_mm: Some([frame_mm[0] + 5.0, 59.0]),
            px_per_mm,
            ..Self::mm35(width, height)
        }
    }

    /// The frame's size as captured, mm across and down, before the turn.
    fn local_size(&self) -> [f32; 2] {
        if self.vertical {
            [self.frame_mm[1], self.frame_mm[0]]
        } else {
            self.frame_mm
        }
    }

    pub fn corners(&self) -> [[f32; 2]; 4] {
        let [a, b] = self.local_size();
        let (ha, hb) = (a / 2.0 * self.px_per_mm, b / 2.0 * self.px_per_mm);
        let (left, right) = (
            hb * (1.0 - self.keystone / 2.0),
            hb * (1.0 + self.keystone / 2.0),
        );
        let (sin, cos) = self.angle.to_radians().sin_cos();
        let centre = [
            self.width as f32 / 2.0 + self.offset[0],
            self.height as f32 / 2.0 + self.offset[1],
        ];
        [[-ha, -left], [ha, -right], [ha, right], [-ha, left]]
            .map(|[x, y]| [centre[0] + cos * x - sin * y, centre[1] + sin * x + cos * y])
    }

    /// From the film's plane (mm, frame-aligned as captured) to the capture (pixels).
    fn homography(&self) -> Homography {
        let [a, b] = self.local_size() as [f32; 2];
        let q = self.corners().map(|p| [p[0] as f64, p[1] as f64]);
        let square = Homography::square_to(q);
        let to_unit = Homography([
            [1.0 / a as f64, 0.0, 0.5],
            [0.0, 1.0 / b as f64, 0.5],
            [0.0, 0.0, 1.0],
        ]);
        square.then_after(&to_unit)
    }

    /// Before grain; and whether it is film, which grain applies to.
    fn signal_at(
        &self,
        film: &SyntheticFilm,
        scenes: &[(i32, Vec<[f32; 3]>)],
        s: f32,
        t: f32,
    ) -> ([f32; 3], bool) {
        let light = [self.light; 3];
        if let Some([along, across]) = self.holder_mm {
            let [ds, dt] = self.holder_offset_mm;
            let (sin, cos) = self.holder_turn.to_radians().sin_cos();
            let (s, t) = (s - ds, t - dt);
            let (s, t) = ((s * cos + t * sin).abs(), (t * cos - s * sin).abs());
            if s > along / 2.0 || t > across / 2.0 {
                return (light.map(|v| v * 1e-4), false);
            }
            if s > along / 2.0 - self.lip_mm || t > across / 2.0 - self.lip_mm {
                return (light.map(|v| v * 10f32.powf(-LIP_DENSITY)), false);
            }
        }
        let edge = self.film_mm / 2.0;
        if t.abs() > edge {
            return (light, false);
        }
        if self.sprockets {
            // KS-1870: 2.794 × 1.981 mm holes every 4.75 mm, 2.01 mm in from the edge.
            let along = (s - 4.75 * (s / 4.75).round()).abs();
            if along < 1.397 && (edge - 2.01 - 1.981..edge - 2.01).contains(&t.abs()) {
                return (light, false);
            }
        }
        let [fw, fh] = self.frame_mm;
        let pitch = fw + self.gap_mm;
        let k = (s / pitch).round();
        let fs = s - k * pitch;
        let start = -fw / 2.0 - self.bend * ((t / fh + 0.1) / 0.6).max(0.0);
        let inside = (start..=fw / 2.0).contains(&fs) && t.abs() <= fh / 2.0;
        let density = if inside && fs - start < self.blank * fw {
            film.density([0.0; 3])
        } else if inside {
            let (_, scene) = scenes
                .iter()
                .find(|(i, _)| *i == k as i32)
                .expect("a scene per frame in view");
            let (sx, sy) = (
                ((fs / fw + 0.5) * SCENE_W as f32) as usize,
                ((t / fh + 0.5) * SCENE_H as f32) as usize,
            );
            film.density(scene[sy.min(SCENE_H - 1) * SCENE_W + sx.min(SCENE_W - 1)])
        } else {
            // Edge print outside the holes or the frame: marks 0.8 mm long, like lettering.
            let band = if self.sprockets {
                edge - 1.9..edge - 0.5
            } else {
                fh / 2.0 + 0.8..edge - 0.4
            };
            let slot = (s / 0.8).floor() as i64;
            let printed =
                band.contains(&t) && (slot.rem_euclid(5) % 2 == 0 || slot.rem_euclid(7) == 3);
            if printed {
                [0.8; 3]
            } else {
                [0.0; 3]
            }
        };
        (
            std::array::from_fn(|c| light[c] * film.base[c] * 10f32.powf(-density[c] - self.fog)),
            true,
        )
    }

    /// Render the capture, two by two samples a pixel.
    pub fn render(&self, film: &SyntheticFilm) -> SynthCapture {
        let to_film = self.homography().inverse();
        let pitch = self.frame_mm[0] + self.gap_mm;
        let reach = (self.width.max(self.height) as f32 / self.px_per_mm / pitch).ceil() as i32 + 1;
        let scenes: Vec<(i32, Vec<[f32; 3]>)> = (-reach..=reach)
            .map(|k| {
                let seed = self.seed.wrapping_add((k + 100) as u64);
                let mut rng = SplitMix64(seed ^ 0xde7a11);
                let detail = 0.15 * self.n_spread;
                let scene = textured_scene(SCENE_W, SCENE_H, seed, self.n_centre, self.n_spread)
                    .into_iter()
                    .map(|n| {
                        let d = detail * (2.0 * rng.next_f32() - 1.0);
                        n.map(|v| (v + d).clamp(0.0, 1.0))
                    })
                    .collect();
                (k, scene)
            })
            .collect();
        let mut rng = SplitMix64(self.seed ^ 0x5eed);
        let (w, h) = (self.width, self.height);
        let mut data = Vec::with_capacity(w * h);
        let mut clipped = Vec::with_capacity(w * h);
        for y in 0..h {
            for x in 0..w {
                // Box–Muller: one grain value per pixel.
                let (u1, u2) = (rng.next_f32().max(1e-7), rng.next_f32());
                let grain = 10f32.powf(
                    -self.grain * (-2.0 * u1.ln()).sqrt() * (std::f32::consts::TAU * u2).cos(),
                );
                let mut acc = [0f32; 3];
                for (dx, dy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
                    let [lx, ly] = to_film.apply([x as f64 + dx, y as f64 + dy]);
                    let (s, t) = if self.vertical {
                        (ly as f32, lx as f32)
                    } else {
                        (lx as f32, ly as f32)
                    };
                    let (v, is_film) = self.signal_at(film, &scenes, s, t);
                    let g = if is_film { grain } else { 1.0 };
                    for c in 0..3 {
                        acc[c] += v[c] * g / 4.0;
                    }
                }
                clipped.push(acc.iter().any(|&v| v > 1.0));
                data.push(acc.map(|v| v.min(1.0)));
            }
        }
        SynthCapture {
            image: RgbImage::from_vec(w, h, data),
            clipped: Mask::from_vec(w, h, clipped),
            corners: self.corners(),
            crop: self.crop(),
            base: film.base.map(|b| b * self.light),
        }
    }

    /// Each side the frame's edge, or the lip's opening or capture's border where either hides it.
    fn crop(&self) -> [[f32; 2]; 4] {
        let [a, b] = self.local_size();
        // The opening inside its lip, in the frame's own mm (across, down).
        let opening = self.holder_mm.map(|[along, across]| {
            let [ds, dt] = self.holder_offset_mm;
            let (half, centre, turn) = if self.vertical {
                ([across, along], [dt, ds], -self.holder_turn)
            } else {
                ([along, across], [ds, dt], self.holder_turn)
            };
            let r = half.map(|v| v / 2.0 - self.lip_mm);
            let (tan, cos) = (turn.to_radians().tan(), turn.to_radians().cos());
            // The opening's top or bottom (`out` −1 or 1) at `x`, its left or right at `y`.
            let tb = |out: f32, x: f32| centre[1] + out * r[1] / cos + tan * (x - centre[0]);
            let lr = |out: f32, y: f32| centre[0] + out * r[0] / cos - tan * (y - centre[1]);
            [
                tb(-1.0, -a / 2.0).max(tb(-1.0, a / 2.0)),
                lr(1.0, -b / 2.0).min(lr(1.0, b / 2.0)),
                tb(1.0, -a / 2.0).min(tb(1.0, a / 2.0)),
                lr(-1.0, -b / 2.0).max(lr(-1.0, b / 2.0)),
            ]
        });
        // Top, right, bottom, left: mm from the frame's centre along each outward axis.
        let frame = [-b / 2.0, a / 2.0, b / 2.0, -a / 2.0];
        let inward = [1.0, -1.0, -1.0, 1.0];
        let mut at = frame;
        let mut on_border = [false; 4];
        if let Some(o) = opening {
            for i in 0..4 {
                if (o[i] - frame[i]) * inward[i] >= 0.0 {
                    at[i] = o[i];
                }
            }
        }
        let h = self.homography();
        let px = |x: f32, y: f32| h.apply([x as f64, y as f64]).map(|v| v as f32);
        let mut sides = [
            [px(at[3], at[0]), px(at[1], at[0])],
            [px(at[1], at[0]), px(at[1], at[2])],
            [px(at[1], at[2]), px(at[3], at[2])],
            [px(at[3], at[2]), px(at[3], at[0])],
        ];
        let (w, hgt) = (self.width as f32, self.height as f32);
        let border = [
            [[0.0, 0.0], [w, 0.0]],
            [[w, 0.0], [w, hgt]],
            [[w, hgt], [0.0, hgt]],
            [[0.0, hgt], [0.0, 0.0]],
        ];
        for i in 0..4 {
            let mid = [
                (sides[i][0][0] + sides[i][1][0]) / 2.0,
                (sides[i][0][1] + sides[i][1][1]) / 2.0,
            ];
            let past = match i {
                0 => mid[1] < 0.0,
                1 => mid[0] > w,
                2 => mid[1] > hgt,
                _ => mid[0] < 0.0,
            };
            if past {
                sides[i] = border[i];
                on_border[i] = true;
            }
        }
        let meet = |p: [[f32; 2]; 2], q: [[f32; 2]; 2]| {
            let (d1, d2) = (
                [p[1][0] - p[0][0], p[1][1] - p[0][1]],
                [q[1][0] - q[0][0], q[1][1] - q[0][1]],
            );
            let den = d1[0] * d2[1] - d1[1] * d2[0];
            let t = ((q[0][0] - p[0][0]) * d2[1] - (q[0][1] - p[0][1]) * d2[0]) / den;
            [p[0][0] + t * d1[0], p[0][1] + t * d1[1]]
        };
        let shown = [
            meet(sides[3], sides[0]),
            meet(sides[0], sides[1]),
            meet(sides[1], sides[2]),
            meet(sides[2], sides[3]),
        ];
        detect::inset(shown, on_border)
    }
}

const SCENE_W: usize = 240;
const SCENE_H: usize = 160;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn falloff_anchors() {
        let (w, h) = (1001, 801);
        assert!((radial_falloff(500, 400, w, h, 0.4) - 1.0).abs() < 1e-5);
        assert!((radial_falloff(0, 0, w, h, 0.4) - 0.6).abs() < 3e-3);
    }

    #[test]
    fn a_capture_maps_the_frame_to_its_corners() {
        let spec = CaptureSpec {
            angle: 1.5,
            keystone: 0.02,
            ..CaptureSpec::mm35(420, 300)
        };
        let h = spec.homography();
        let [a, b] = spec.local_size();
        for (p, q) in [
            [-a / 2.0, -b / 2.0],
            [a / 2.0, -b / 2.0],
            [a / 2.0, b / 2.0],
            [-a / 2.0, b / 2.0],
        ]
        .iter()
        .zip(spec.corners())
        {
            let m = h.apply([p[0] as f64, p[1] as f64]);
            assert!(
                (m[0] - q[0] as f64).abs() < 1e-3 && (m[1] - q[1] as f64).abs() < 1e-3,
                "{m:?} vs {q:?}"
            );
            let back = h.inverse().apply(m);
            assert!((back[0] - p[0] as f64).abs() < 1e-4 && (back[1] - p[1] as f64).abs() < 1e-4);
        }
        let c = spec.render(&SyntheticFilm::c41());
        assert!(c.image.get(2, 2)[1] < 1e-3);
        let rebate = spec.homography().apply([0.0, -12.7]);
        let p = *c.image.get(rebate[0] as usize, rebate[1] as usize);
        assert!(
            p.iter()
                .zip(c.base)
                .all(|(v, b)| (v / b - 1.0).abs() < 0.05),
            "{p:?} vs {:?}",
            c.base
        );
    }

    #[test]
    fn film_signal_is_base_at_zero_density() {
        let f = SyntheticFilm {
            lo: [0.0; 3],
            ..SyntheticFilm::c41()
        };
        assert_eq!(f.signal([0.0; 3], 1.0), f.base);
    }
}
