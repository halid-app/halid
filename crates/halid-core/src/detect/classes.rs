//! What tells a capture's holder, light and film apart, as log density, on a small image.

use serde::{Deserialize, Serialize};

use super::base::{colour_at, detail_stride};
use crate::density::transmittance_to_density;
use crate::pipeline::LinearFrame;

const WORK_LONG_EDGE: usize = 640;
/// Light a B&W base's 0.1 or so thinner is left as film: it makes no frame's edge.
pub(super) const LIGHT_BELOW_BASE: f32 = 0.15;
/// A holder is at least this much denser than the middle of the capture.
const HOLDER_ABOVE_FILM: f32 = 1.0;
/// Above the base: dense film at a tight roll's border reads 1.1–1.6, its holders 2.2–2.6.
pub(super) const HOLDER_OPAQUE: f32 = 1.9;
/// Holes in a C-41 base let light 0.6 or so below it, with 0.1–0.3% of the capture between.
const LIGHT_SPREAD: f32 = 0.1;
const LIGHT_SHARE: f32 = 0.15;
const LIGHT_AT_BORDER: f32 = 0.9;
const LIGHT_GAP: f32 = 0.2;
const LIGHT_GAP_SHARE: f32 = 0.01;
/// The thinnest half percent, not the thinnest pixel, which a hot pixel or a pinhole would set.
const LIGHT_FROM: usize = 200;
/// The light values were set on a tight CineStill 400D roll, its holes in this outer eighth.
const LIGHT_BORDER: usize = 8;
/// The thinnest common density is the base when within this of the thinnest half percent.
const THIN_END: f32 = 0.05;

#[inline]
pub(super) fn log_density(p: [f32; 3]) -> f32 {
    transmittance_to_density((p[0] + p[1] + p[2]) / 3.0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Class {
    Film,
    Holder,
    Light,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Levels {
    pub(super) base: f32,
    /// Infinite when no holder is in view.
    pub(super) holder: f32,
    /// Plainly a holder, so a frame's edge can hide under it.
    pub(super) opaque: bool,
}

impl Levels {
    fn of(l: &[f32], clipped: &[bool], w: usize, h: usize) -> Option<Self> {
        let median = |pixels: &mut dyn Iterator<Item = usize>| -> Option<f32> {
            let mut v: Vec<f32> = pixels.filter(|&i| !clipped[i]).map(|i| l[i]).collect();
            crate::image::median_in_place(&mut v)
        };
        let ring = (w.min(h) / 50).max(1);
        let sides = [
            median(&mut (0..ring * w)),
            median(&mut ((h - ring) * w..h * w)),
            median(&mut (0..h).flat_map(|y| (0..ring).map(move |x| y * w + x))),
            median(&mut (0..h).flat_map(|y| (w - ring..w).map(move |x| y * w + x))),
        ];
        let border = sides
            .into_iter()
            .flatten()
            .fold(f32::NEG_INFINITY, f32::max);
        let middle = median(
            &mut (h / 4..h * 3 / 4).flat_map(|y| (w / 4..w * 3 / 4).map(move |x| y * w + x)),
        )?;
        let holder = if border >= middle + HOLDER_ABOVE_FILM {
            middle + 0.8f32.max(0.5 * (border - middle))
        } else {
            f32::INFINITY
        };
        let is_film: Vec<bool> = l
            .iter()
            .zip(clipped)
            .map(|(&v, &c)| !c && v < holder)
            .collect();
        // A pixel beside light is part light, thinner than any film: left in, it'd be the thin end.
        let light = unclipped_light(l, &is_film, w, h).unwrap_or(f32::NEG_INFINITY);
        let lit = |i: usize| clipped[i] || l[i] < light;
        let mut film: Vec<f32> = (0..l.len())
            .filter(|&i| {
                let (x, y) = (i % w, i / w);
                is_film[i]
                    && !(y.saturating_sub(1)..(y + 2).min(h))
                        .any(|v| (x.saturating_sub(1)..(x + 2).min(w)).any(|u| lit(v * w + u)))
            })
            .map(|i| l[i])
            .collect();
        let common = thinnest_mode(&film)?;
        let k = film.len() / 200;
        let thin = *film.select_nth_unstable_by(k, f32::total_cmp).1;
        let base = if common - thin <= THIN_END {
            common
        } else {
            thin
        };
        Some(Self {
            base,
            holder,
            opaque: holder.is_finite() && border >= base + HOLDER_OPAQUE,
        })
    }

    /// One setup holds every frame of a roll, so the roll says whether its holder is one.
    pub(super) fn in_roll(self, opaque: bool) -> Self {
        Self { opaque, ..self }
    }

    pub(super) fn class(&self, l: f32, clipped: bool) -> Class {
        if clipped || l < self.base - LIGHT_BELOW_BASE {
            Class::Light
        } else if l >= self.holder {
            Class::Holder
        } else {
            Class::Film
        }
    }

    /// The median colour at the base's density: unlike the brightest film's, grain can't move it.
    pub(super) fn thinnest(&self, frame: &LinearFrame) -> Option<[f32; 3]> {
        let img = &frame.image;
        let stride = detail_stride(img);
        let film = (0..img.height)
            .step_by(stride)
            .flat_map(|y| {
                (0..img.width)
                    .step_by(stride)
                    .map(move |x| y * img.width + x)
            })
            .filter(|&i| !frame.clipped.data[i])
            .map(|i| (log_density(img.data[i]), img.data[i]));
        colour_at(film, self.base, 1)
    }
}

/// Taken for film, unclipped light would stand for the base, and every frame edge read as picture.
fn unclipped_light(l: &[f32], film: &[bool], w: usize, h: usize) -> Option<f32> {
    let mut v: Vec<f32> = l
        .iter()
        .zip(film)
        .filter(|&(_, &f)| f)
        .map(|(&x, _)| x)
        .collect();
    let n = v.len();
    if n < LIGHT_FROM {
        return None;
    }
    v.sort_by(f32::total_cmp);
    let top = v[n / LIGHT_FROM] + LIGHT_SPREAD;
    let below = |d: f32| v.partition_point(|&x| x < d);
    let (cluster, gap) = (below(top), below(top + LIGHT_GAP) - below(top));
    if cluster as f32 > LIGHT_SHARE * n as f32 || gap as f32 >= LIGHT_GAP_SHARE * n as f32 {
        return None;
    }
    let (bx, by) = (w / LIGHT_BORDER, h / LIGHT_BORDER);
    let at_border = |i: usize| {
        let (x, y) = (i % w, i / w);
        x < bx || x >= w - bx || y < by || y >= h - by
    };
    let light = (0..l.len()).filter(|&i| film[i] && l[i] < top);
    let at = light.clone().filter(|&i| at_border(i)).count();
    (at as f32 >= LIGHT_AT_BORDER * light.count() as f32).then_some(top + LIGHT_GAP / 2.0)
}

/// Its lowest value and its counts.
fn histogram(values: &[f32]) -> Option<(f32, Vec<f32>)> {
    let lo = values
        .iter()
        .copied()
        .filter(|v| v.is_finite())
        .fold(f32::INFINITY, f32::min);
    let hi = values
        .iter()
        .copied()
        .filter(|v| v.is_finite())
        .fold(f32::NEG_INFINITY, f32::max);
    if lo > hi {
        return None;
    }
    let n = (((hi - lo) / BIN) as usize + 1).min(4000);
    let mut hist = vec![0f32; n];
    for &v in values.iter().filter(|v| v.is_finite()) {
        hist[(((v - lo) / BIN) as usize).min(n - 1)] += 1.0;
    }
    let kernel = [1.0, 2.0, 3.0, 2.0, 1.0];
    Some((
        lo,
        (0..n)
            .map(|i| {
                (0..5)
                    .map(|k| {
                        (i + k)
                            .checked_sub(2)
                            .and_then(|j| hist.get(j))
                            .map_or(0.0, |&c| c * kernel[k])
                    })
                    .sum()
            })
            .collect(),
    ))
}

const BIN: f32 = 0.01;

fn peak_at(lo: f32, smooth: &[f32], i: usize) -> f32 {
    let n = smooth.len();
    let (a, b, c) = (
        smooth[i.saturating_sub(1)],
        smooth[i],
        smooth[(i + 1).min(n - 1)],
    );
    let den = a - 2.0 * b + c;
    let shift = if i > 0 && i + 1 < n && den < 0.0 {
        (0.5 * (a - c) / den).clamp(-0.5, 0.5)
    } else {
        0.0
    };
    lo + (i as f32 + 0.5 + shift) * BIN
}

pub(super) fn mode(values: &[f32]) -> Option<f32> {
    let (lo, smooth) = histogram(values)?;
    let i = (0..smooth.len()).max_by(|&a, &b| smooth[a].total_cmp(&smooth[b]))?;
    Some(peak_at(lo, &smooth, i))
}

fn thinnest_mode(values: &[f32]) -> Option<f32> {
    let (lo, smooth) = histogram(values)?;
    let n = smooth.len();
    let total: f32 = smooth.iter().sum();
    let mass = |i: usize| {
        smooth[i.saturating_sub(3)..(i + 4).min(n)]
            .iter()
            .sum::<f32>()
    };
    (0..n)
        .find(|&i| {
            smooth[i] > 0.0
                && smooth[i.saturating_sub(1)] <= smooth[i]
                && smooth[(i + 1).min(n - 1)] <= smooth[i]
                && mass(i) >= 0.03 * total
        })
        .or_else(|| (0..n).max_by(|&a, &b| smooth[a].total_cmp(&smooth[b])))
        .map(|i| peak_at(lo, &smooth, i))
}

impl Levels {
    /// At a small size, where the grain is averaged out.
    pub(super) fn of_frame(frame: &LinearFrame) -> Option<Self> {
        let small = frame.downsample(WORK_LONG_EDGE);
        let (w, h) = (small.image.width, small.image.height);
        if w < 16 || h < 16 {
            return None;
        }
        let l: Vec<f32> = small.image.data.iter().map(|&p| log_density(p)).collect();
        Levels::of(&l, &small.clipped.data, w, h)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn film_beside_clipped_light_is_not_the_bases_thin_end() {
        // Clipped light, a part-light column, a little rebate (too little to be common), picture.
        let (w, h) = (100, 100);
        let (mut l, mut clipped) = (vec![0.8f32; w * h], vec![false; w * h]);
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                match x {
                    0..10 => clipped[i] = true,
                    10 => l[i] = 0.2 + 0.35 * y as f32 / h as f32,
                    11..13 => l[i] = 0.6,
                    _ => l[i] += 0.002 * ((x + y) % 7) as f32,
                }
            }
        }
        let levels = Levels::of(&l, &clipped, w, h).expect("levels");
        assert!((levels.base - 0.6).abs() < 0.01, "{}", levels.base);
    }
}
