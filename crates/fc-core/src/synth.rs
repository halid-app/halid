//! Synthetic negatives with known densities, for tests, benchmarks and the
//! golden harness in `fc-cli`. Pure computation, no I/O.
//!
//! A synthetic film is described by its base (orange mask) transmittance
//! `B`, and per channel the density above base at the scene's darkest and
//! brightest points (`lo`, `hi`). A scene is given directly in normalised
//! print-exposure units `N` (0 = deepest shadow, 1 = brightest highlight), so
//! the expected positive of every pixel is known in closed form:
//!
//! ```text
//! D_c = lo_c + N_c · (hi_c − lo_c)      (density above base)
//! I_c = illumination · B_c · 10^(−D_c)  (linear camera signal, stage 1)
//! ```

use crate::image::RgbImage;

/// Relative illumination with natural (cos⁴-like) vignetting: 1 at the
/// centre, `1 − strength` in the corners.
pub fn radial_falloff(x: usize, y: usize, w: usize, h: usize, strength: f32) -> f32 {
    let dx = (x as f32 + 0.5 - w as f32 / 2.0) / (w as f32 / 2.0);
    let dy = (y as f32 + 0.5 - h as f32 / 2.0) / (h as f32 / 2.0);
    let r2 = (dx * dx + dy * dy) / 2.0;
    let a = 1.0 / (1.0 - strength).sqrt() - 1.0;
    1.0 / ((1.0 + a * r2) * (1.0 + a * r2))
}

/// Density characteristics of a synthetic film.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SyntheticFilm {
    /// Film base + mask transmittance per channel, as seen by the camera.
    pub base: [f32; 3],
    /// Density above base at N = 0 (the scene's deepest shadow).
    pub lo: [f32; 3],
    /// Density above base at N = 1 (the scene's brightest highlight).
    pub hi: [f32; 3],
}

impl SyntheticFilm {
    /// Roughly Portra-like: strong orange mask, blue layer densest.
    pub fn c41() -> Self {
        Self { base: [0.84, 0.46, 0.27], lo: [0.08, 0.10, 0.12], hi: [1.15, 1.30, 1.45] }
    }

    /// A B&W negative: neutral grey base.
    pub fn bw() -> Self {
        Self { base: [0.78, 0.78, 0.78], lo: [0.10; 3], hi: [1.30; 3] }
    }

    #[inline]
    pub fn density(&self, n: [f32; 3]) -> [f32; 3] {
        [
            self.lo[0] + n[0] * (self.hi[0] - self.lo[0]),
            self.lo[1] + n[1] * (self.hi[1] - self.lo[1]),
            self.lo[2] + n[2] * (self.hi[2] - self.lo[2]),
        ]
    }

    /// Linear camera signal for scene value `n` under `illumination`.
    #[inline]
    pub fn signal(&self, n: [f32; 3], illumination: f32) -> [f32; 3] {
        let d = self.density(n);
        [
            illumination * self.base[0] * 10f32.powf(-d[0]),
            illumination * self.base[1] * 10f32.powf(-d[1]),
            illumination * self.base[2] * 10f32.powf(-d[2]),
        ]
    }

    /// Render a scene (given in N) to a linear stage-1 image.
    pub fn expose(&self, scene: &[[f32; 3]], w: usize, h: usize, exposure: f32, vignetting: f32) -> RgbImage {
        let data = scene
            .iter()
            .enumerate()
            .map(|(i, &n)| {
                let v = if vignetting > 0.0 { radial_falloff(i % w, i / w, w, h, vignetting) } else { 1.0 };
                self.signal(n, exposure * v)
            })
            .collect();
        RgbImage::from_vec(w, h, data)
    }

    /// A flat-field frame of the bare light source with the same vignetting.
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

/// Small deterministic PRNG (SplitMix64) so synthetic scenes are
/// reproducible without a dependency.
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

/// A textured "photographic" scene in N: smooth blobs of colour over a
/// mid-tone background, with values spanning roughly
/// `[centre − spread, centre + spread]`. Every scene contains a small
/// neutral black and white patch so its extremes are neutral, like a real
/// photograph with a deep shadow and a specular highlight.
pub fn textured_scene(w: usize, h: usize, seed: u64, centre: f32, spread: f32) -> Vec<[f32; 3]> {
    let mut rng = SplitMix64(seed);
    let blobs: Vec<([f32; 2], f32, [f32; 3])> = (0..24)
        .map(|_| {
            let pos = [rng.next_f32() * w as f32, rng.next_f32() * h as f32];
            let radius = (0.05 + 0.2 * rng.next_f32()) * w.min(h) as f32;
            let tint = [rng.next_f32() * 2.0 - 1.0, rng.next_f32() * 2.0 - 1.0, rng.next_f32() * 2.0 - 1.0];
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
    // Neutral extremes, 1% of the frame each.
    let side = ((w * h) as f32 * 0.01).sqrt() as usize;
    for y in 0..side.min(h) {
        for x in 0..side.min(w) {
            out[y * w + x] = [centre - spread; 3];
            out[(h - 1 - y) * w + (w - 1 - x)] = [centre + spread; 3];
        }
    }
    out
}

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
    fn film_signal_is_base_at_zero_density() {
        let f = SyntheticFilm { lo: [0.0; 3], ..SyntheticFilm::c41() };
        assert_eq!(f.signal([0.0; 3], 1.0), f.base);
    }
}
