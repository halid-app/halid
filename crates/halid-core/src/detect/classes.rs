//! The classes (stage 1): the capture at the size the frame is searched
//! at, as log density, each pixel the holder, light or film; and the
//! densities that tell them apart, the base's among them.

use super::base::{colour_at, detail_stride};
use crate::density::transmittance_to_density;
use crate::pipeline::LinearFrame;

/// Long edge of the image the frame is searched on.
const WORK_LONG_EDGE: usize = 640;
/// Light is at least this much thinner than the base (density). Light a
/// B&W base's 0.1 or so thinner is left as film: it makes no edge a frame's.
const LIGHT_BELOW_BASE: f32 = 0.15;
/// A holder is at least this much denser than the middle of the capture.
const HOLDER_ABOVE_FILM: f32 = 1.0;
/// A holder is plainly one, opaque, when it is at least this much denser
/// than the film's base. Dense film at the capture's border (the next
/// frame's picture, a fogged gap) is classed with the holder by its
/// density, but it is film: 1.1 to 1.6 above its base on real rolls shot
/// tight, where their holders are 2.2 to 2.6 above it.
const HOLDER_OPAQUE: f32 = 1.9;
/// Light the exposure didn't clip (see [`unclipped_light`]): its densities
/// spread no wider than this above the capture's thinnest half percent; at
/// most this share of the capture's film-like pixels, and at least this
/// share of it in the capture's outer eighth; and less than `LIGHT_GAP_SHARE`
/// of them in the `LIGHT_GAP` of density above it. Light through a C-41
/// base's sprocket holes sits 0.6 or so below the base, with 0.1–0.3% of
/// the capture to a 0.1 of density between (the holes' blurred edges).
const LIGHT_SPREAD: f32 = 0.1;
const LIGHT_SHARE: f32 = 0.15;
const LIGHT_AT_BORDER: f32 = 0.9;
const LIGHT_GAP: f32 = 0.2;
const LIGHT_GAP_SHARE: f32 = 0.01;
/// The thinnest common density is the base when it is within this of the
/// film's thinnest half percent.
const THIN_END: f32 = 0.05;

/// A capture pixel's log density, `L` (see the module's doc).
#[inline]
pub(super) fn log_density(p: [f32; 3]) -> f32 {
    transmittance_to_density((p[0] + p[1] + p[2]) / 3.0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Class {
    Film,
    Holder,
    Light,
    /// Outside the capture.
    Outside,
}

/// The densities that tell the classes apart.
#[derive(Clone, Copy, Debug)]
pub(super) struct Levels {
    /// The film base's log density: the thinnest common density, when that
    /// is the film's thin end; with no film at its base in view, the
    /// film's thinnest half percent.
    pub(super) base: f32,
    /// The holder is at least this dense (infinite when none is in view).
    pub(super) holder: f32,
    /// The holder is plainly one (see [`HOLDER_OPAQUE`]), so a frame's edge
    /// can hide under it.
    pub(super) opaque: bool,
}

impl Levels {
    /// From a capture's log densities: a holder is the densest side of the
    /// border, when it is far denser than the middle of the capture; the
    /// base is the thinnest density common on the film, which the rebate,
    /// the gaps and the picture's deepest shadows share.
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
        let mut film: Vec<f32> = l
            .iter()
            .zip(&is_film)
            .filter(|&(_, &f)| f)
            .map(|(&v, _)| v)
            .collect();
        if let Some(light) = unclipped_light(l, &is_film, w, h) {
            film.retain(|&v| v >= light);
        }
        let common = thinnest_mode(&film)?;
        // The thinnest common density is the base when it is the film's thin
        // end (the rebate, or a frame with nothing on it); otherwise no base
        // is in view, and the film's thinnest half percent (on the work
        // image, where the grain is averaged out) stands for it.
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

    /// A pixel's class by its density alone (the holder is also found from
    /// the border in, on the work image).
    pub(super) fn class(&self, l: f32, clipped: bool) -> Class {
        if clipped || l < self.base - LIGHT_BELOW_BASE {
            Class::Light
        } else if l >= self.holder {
            Class::Holder
        } else {
            Class::Film
        }
    }

    /// The base for a frame with no film outside it in view: the median
    /// colour of the film at the base's density (see [`Levels::of`]).
    /// Unlike the brightest film's, it holds however grainy the film, and
    /// whatever scratches let light through.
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

/// The density below which film-like pixels (`film`) are light the exposure
/// didn't clip, through sprocket holes or past the film's edge, or `None`
/// when there is none. Such light reads as a thin cluster of its own, even
/// as light is, a small share of the capture and nearly all at its border.
/// Next to none of the film lies just above it, for no film is thinner than
/// its base. Taken for film, it would stand for the base, and every step
/// from the rebate into the frame would look like a picture's.
fn unclipped_light(l: &[f32], film: &[bool], w: usize, h: usize) -> Option<f32> {
    let mut v: Vec<f32> = l
        .iter()
        .zip(film)
        .filter(|&(_, &f)| f)
        .map(|(&x, _)| x)
        .collect();
    let n = v.len();
    if n < 200 {
        return None;
    }
    v.sort_by(f32::total_cmp);
    let top = v[n / 200] + LIGHT_SPREAD;
    let below = |d: f32| v.partition_point(|&x| x < d);
    let (cluster, gap) = (below(top), below(top + LIGHT_GAP) - below(top));
    if cluster as f32 > LIGHT_SHARE * n as f32 || gap as f32 >= LIGHT_GAP_SHARE * n as f32 {
        return None;
    }
    let at_border = |i: usize| {
        let (x, y) = (i % w, i / w);
        x < w / 8 || x >= w - w / 8 || y < h / 8 || y >= h - h / 8
    };
    let light = (0..l.len()).filter(|&i| film[i] && l[i] < top);
    let at = light.clone().filter(|&i| at_border(i)).count();
    (at as f32 >= LIGHT_AT_BORDER * light.count() as f32).then_some(top + LIGHT_GAP / 2.0)
}

/// A smoothed histogram of densities, 0.01 to a bin: its lowest value and
/// its counts.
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

/// A histogram peak's density, between bins by a parabola through it and
/// its neighbours.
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

/// The most common value, to 0.01 (densities).
pub(super) fn mode(values: &[f32]) -> Option<f32> {
    let (lo, smooth) = histogram(values)?;
    let i = (0..smooth.len()).max_by(|&a, &b| smooth[a].total_cmp(&smooth[b]))?;
    Some(peak_at(lo, &smooth, i))
}

/// The thinnest common value: the lowest peak holding at least 3% of the
/// values within 0.03 of it.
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

/// The capture as log density at the size the frame is searched at, each
/// pixel classed.
pub(super) struct Plane {
    pub(super) w: usize,
    pub(super) h: usize,
    /// Detail pixels per work pixel.
    pub(super) k: f32,
    /// Work pixels per full-resolution pixel.
    pub(super) scale: f32,
    pub(super) l: Vec<f32>,
    pub(super) class: Vec<Class>,
    pub(super) levels: Levels,
}

impl Plane {
    pub(super) fn new(frame: &LinearFrame) -> Option<Self> {
        let small = frame.downsample(WORK_LONG_EDGE);
        let factor = frame
            .image
            .width
            .max(frame.image.height)
            .div_ceil(WORK_LONG_EDGE)
            .max(1);
        let (w, h) = (small.image.width, small.image.height);
        if w < 16 || h < 16 {
            return None;
        }
        let l: Vec<f32> = small.image.data.iter().map(|&p| log_density(p)).collect();
        let levels = Levels::of(&l, &small.clipped.data, w, h)?;
        let mut class: Vec<Class> = l
            .iter()
            .zip(&small.clipped.data)
            .map(|(&v, &c)| {
                if levels.class(v, c) == Class::Light {
                    Class::Light
                } else {
                    Class::Film
                }
            })
            .collect();
        // The holder: dense, and reaching the border.
        if levels.holder.is_finite() {
            let dense = |i: usize| l[i] >= levels.holder;
            let mut stack: Vec<usize> = (0..w)
                .flat_map(|x| [x, (h - 1) * w + x])
                .chain((0..h).flat_map(|y| [y * w, y * w + w - 1]))
                .filter(|&i| dense(i))
                .collect();
            while let Some(i) = stack.pop() {
                if class[i] == Class::Holder {
                    continue;
                }
                class[i] = Class::Holder;
                let (x, y) = (i % w, i / w);
                let next = [
                    (x > 0).then(|| i - 1),
                    (x + 1 < w).then(|| i + 1),
                    (y > 0).then(|| i - w),
                    (y + 1 < h).then(|| i + w),
                ];
                stack.extend(
                    next.into_iter()
                        .flatten()
                        .filter(|&j| class[j] != Class::Holder && dense(j)),
                );
            }
        }
        Some(Self {
            w,
            h,
            k: factor as f32,
            scale: frame.scale / factor as f32,
            l,
            class,
            levels,
        })
    }
}
