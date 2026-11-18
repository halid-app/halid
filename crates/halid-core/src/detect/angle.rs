//! The angle (stage 2): the turn that makes the film's density profiles
//! sharpest.

use super::classes::{Class, Plane};
use super::evidence::STEP;

/// The turns searched, degrees either way.
const MAX_ANGLE: f32 = 4.0;
/// What the film's starting counts for in the angle search, against
/// density steps.
const COVER_WEIGHT: f64 = 0.1;

impl Plane {
    /// How sharp the film's density profiles are with the capture turned
    /// back by `theta`: square steps summed across both axes.
    fn sharpness(&self, theta: f32) -> f64 {
        let (sin, cos) = theta.to_radians().sin_cos();
        let (cx, cy) = (self.w as f32 / 2.0, self.h as f32 / 2.0);
        let reach = ((self.w * self.w + self.h * self.h) as f32).sqrt() as usize / 2 + 2;
        let n = 2 * reach;
        let (mut su, mut nu, mut sv, mut nv) =
            (vec![0f64; n], vec![0u32; n], vec![0f64; n], vec![0u32; n]);
        for y in 0..self.h {
            for x in 0..self.w {
                let i = y * self.w + x;
                if self.class[i] != Class::Film {
                    continue;
                }
                let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
                let u = (dx * cos + dy * sin + reach as f32) as usize;
                let v = (-dx * sin + dy * cos + reach as f32) as usize;
                su[u] += self.l[i] as f64;
                nu[u] += 1;
                sv[v] += self.l[i] as f64;
                nv[v] += 1;
            }
        }
        // Each density step weighed by how fully film covers its bins, so
        // the bins the holder's edge cuts across don't count; and the steps
        // in that cover, where the film starts (a holder tight on the frame).
        let score = |s: &[f64], c: &[u32]| {
            let full = c.iter().copied().max().unwrap_or(0).max(1) as f64;
            let p: Vec<f64> = s
                .iter()
                .zip(c)
                .map(|(&s, &c)| if c > 0 { s / c as f64 } else { 0.0 })
                .collect();
            let density: f64 = (STEP..p.len() - STEP)
                .map(|i| {
                    (c[i + STEP].min(c[i - STEP]) as f64 / full)
                        * (p[i + STEP] - p[i - STEP]).powi(2)
                })
                .sum();
            let cover: f64 = (STEP..c.len() - STEP)
                .map(|i| ((c[i + STEP] as f64 - c[i - STEP] as f64) / full).powi(2))
                .sum();
            density + COVER_WEIGHT * cover
        };
        score(&su, &nu) + score(&sv, &nv)
    }

    /// The turn that makes the profiles sharpest, degrees.
    pub(super) fn angle(&self) -> f32 {
        let best = |from: f32, to: f32, step: f32| {
            let n = ((to - from) / step).round() as i32;
            (0..=n)
                .map(|i| from + i as f32 * step)
                .map(|a| (a, self.sharpness(a)))
                .max_by(|a, b| a.1.total_cmp(&b.1))
                .map_or(0.0, |(a, _)| a)
        };
        let coarse = best(-MAX_ANGLE, MAX_ANGLE, 0.5);
        let fine = best(coarse - 0.5, coarse + 0.5, 0.1);
        best(fine - 0.1, fine + 0.1, 0.02)
    }
}
