//! Frame detection (FR-GEO-01, -05, -06; FR-CONV-02): where a frame lies on
//! its capture, and its film base, from the flat-fielded detail proxy.
//!
//! A capture shows the frame with whatever is around it: the holder,
//! opaque; light through sprocket holes and past the film's edge; the
//! rebate and the gaps between frames, film with no picture, at its base;
//! and slivers of the neighbouring frames. Detection reads the capture as
//! log density, `L = −log10(mean RGB)`:
//!
//! ```text
//! 1. classes    the holder (dense, from the border in), light (clipped,
//!               or well below the base) and film, on a ~640 px image; the
//!               base is the thinnest of the film's common densities, once
//!               light the exposure didn't clip is set apart from them
//! 2. angle      the turn that makes the density profiles sharpest
//! 3. rectangle  four edges, each from the evidence along it: a step from
//!               thinner film outside to denser inside, or the film starting
//!               there; the format's aspect is the prior, and the scan's
//!               frame size, and which way round, once its other frames
//!               have told it; of rectangles the evidence scores alike, the
//!               one with the thinner film outside it, the rebate
//! 4. refine     each edge at detail size: its steps found along it, the
//!               line most of them support, and a robust line through
//!               those; the corners where lines meet
//! ```
//!
//! An edge's evidence is the t-statistic of the steps along it: a faint
//! edge that holds along the whole side (an underexposed frame) counts for
//! more than a strong one along part of it (the picture's own). The frame
//! is sure when every edge has evidence and the aspect fits; otherwise it
//! is unsure, and needs a check (CHECK CROP). An unsure frame with nothing
//! around it but film to the capture's border keeps only its edges against
//! the rebate, with the sprocket holes' light beyond: the others go to the
//! border, which can't cut the picture.
//!
//! One setup photographs a whole scan, so its frames are all the same size
//! on their captures, and the same way round ([`roll_size`]). A frame whose
//! edges are hard to see (a night frame) is found again with that size
//! ([`Detection::needs_size`]): its clear edges then place the faint ones.
//!
//! The base is sampled from the film just outside the frame: the most
//! common density there is the base's, whatever edge print, light or
//! neighbouring frame is there too. With no film outside the frame in view,
//! it is the film's thinnest common density, or failing that its thinnest
//! half percent, on the work image.

use serde::{Deserialize, Serialize};

use crate::density::transmittance_to_density;
use crate::geometry::{CornerOrigin, Corners, ScanOptics};
use crate::image::{median_rgb, RgbImage};
use crate::pipeline::LinearFrame;

/// Bumped when detection changes, so cached detections are made again.
pub const VERSION: u32 = 4;

/// Long edge of the image the frame is searched on.
const WORK_LONG_EDGE: usize = 640;
/// The turns searched, degrees either way.
const MAX_ANGLE: f32 = 4.0;
/// Light is at least this much thinner than the base (density). Light a
/// B&W base's 0.1 or so thinner is left as film: it makes no edge a frame's.
const LIGHT_BELOW_BASE: f32 = 0.15;
/// A holder is at least this much denser than the middle of the capture.
const HOLDER_ABOVE_FILM: f32 = 1.0;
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
/// What the film's starting counts for in the angle search, against
/// density steps.
const COVER_WEIGHT: f64 = 0.1;
/// Pixels either side of an edge its step is taken over, on the work image.
const STEP: usize = 2;
/// The t-statistic of an edge's steps that counts as full evidence.
const T_FULL: f64 = 12.0;
/// Density noise below which steps are not told apart (keeps the
/// t-statistic finite on clean edges).
const NOISE: f64 = 0.003;
/// How much evidence the film starting at an edge is worth: a little less
/// than a step, which is the frame's own edge.
const BOUNDARY: f32 = 0.9;
/// Film outside an edge this much denser than the base is a picture, not
/// the rebate or a gap: no edge (the band to `OUTSIDE_LIMIT` fades it out).
/// Generous: unclipped light can pass for the base, 0.3 below the rebate.
const OUTSIDE_EXCESS: f32 = 0.3;
const OUTSIDE_LIMIT: f32 = 0.4;
/// Film outside an edge with densities spread wider than this (between
/// its quartiles) is a picture: no edge (fading out to `OUTSIDE_SPREAD_LIMIT`).
const OUTSIDE_SPREAD: f32 = 0.08;
const OUTSIDE_SPREAD_LIMIT: f32 = 0.15;
/// The thinnest common density is the base when it is within this of the
/// film's thinnest half percent.
const THIN_END: f32 = 0.05;
/// Pixels within this of the base's density are sampled for its colour.
const AT_BASE: f32 = 0.02;
/// Film within this of the base, and as even, is the rebate.
const REBATE: f32 = 0.05;
/// The share of the film outside an edge, out to the capture's border,
/// that is light, past which its rebate is the rebate: sprocket holes.
const LIGHT_BEYOND_REBATE: f32 = 0.05;
/// What film starting at an edge is worth when the rebate is inside it:
/// below sure, for that is the rebate's edge (or a frame with no picture).
const REBATE_BOUNDARY: f32 = 0.5;
/// Evidence below which an edge is not a candidate, and below which a
/// frame's edge is unsure.
const CANDIDATE: f32 = 0.2;
const SURE: f32 = 0.5;
/// An edge's steps are at least this many times those a little either side.
const PROMINENCE: f32 = 2.0;
/// Edge positions kept per side.
const CANDIDATES: usize = 6;
/// The aspect error a format's frames stay within (gates differ a little).
const ASPECT_TOLERANCE: f32 = 0.03;
/// Score lost per unit of aspect error beyond the tolerance.
const ASPECT_WEIGHT: f32 = 25.0;
/// The size error a scan's frames stay within (they agree to 0.1% or so),
/// and the score lost per unit beyond it.
const SIZE_TOLERANCE: f32 = 0.01;
const SIZE_WEIGHT: f32 = 50.0;
/// How far the corners sit inside the frame's edges, as a fraction of its
/// short side: the crop never shows the edge.
pub const INSET: f32 = 0.003;
/// Detail pixels from a line within which a segment's step lies on it.
const ON_LINE: f32 = 1.5;
/// How far an edge at detail size may turn from its coarse rectangle's
/// (detail pixels across per pixel along): the frame's keystone, the lens,
/// and the coarse angle, which together reach 0.022 on real rolls. A line
/// turned further is the picture's.
const MAX_SLOPE: f32 = 0.03;
/// An edge at detail size holds when the steps of at least `SHARE` of its
/// segments lie on its line. A faint edge, where the picture is near the
/// base along much of it, shows a step in only some segments: it holds
/// when at least `AGREE` of the segments with a step have it on the line,
/// at least `SUPPORT` of them, spread over `SPAN` of the edge. A line in
/// the picture has its other segments step elsewhere.
const SHARE: f32 = 0.4;
const AGREE: f32 = 0.75;
const SUPPORT: usize = 6;
const SPAN: f32 = 0.75;
/// Of two lines that hold, the inner one is the edge when at least this
/// share of the outer one's segments support it.
const TIE: f32 = 0.9;

/// What detection knows of a frame's roll.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Prior {
    /// The format's aspect, width over height of a frame in a horizontal
    /// strip (FR-LIB-04). A frame may lie either way on its capture.
    pub aspect: Option<f32>,
    /// The frame's size on the capture, across it and down, in
    /// full-resolution pixels: the same for every frame of a scan, and the
    /// same way round, for one setup photographs them all (see
    /// [`roll_size`]).
    pub size: Option<[f32; 2]>,
}

impl Prior {
    pub fn of(optics: ScanOptics) -> Self {
        Self { aspect: optics.aspect, size: None }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Detection {
    /// The frame's corners on the capture, inset a little from its edges:
    /// `Detected`, or `Unsure` when an edge had little evidence or the
    /// aspect didn't fit. `None` when no film was found, or when the frame
    /// fills the capture.
    pub corners: Option<Corners>,
    /// The frame's film base sample (FR-CONV-02).
    pub base: Option<[f32; 3]>,
}

impl Detection {
    /// The frame's size across the capture and down, edge to edge (its
    /// corners' inset added back), in full-resolution pixels.
    pub fn size(&self) -> Option<[f32; 2]> {
        let c = self.corners?.points;
        let len = |a: [f32; 2], b: [f32; 2]| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt();
        let (w, h) = ((len(c[0], c[1]) + len(c[3], c[2])) / 2.0, (len(c[0], c[3]) + len(c[1], c[2])) / 2.0);
        let inset = 2.0 * INSET * w.min(h) / (1.0 - 2.0 * INSET);
        Some([w + inset, h + inset])
    }

    /// Whether the frame is to be found again with its roll's frame size:
    /// detection was unsure, or found a frame of another size.
    pub fn needs_size(&self, size: [f32; 2]) -> bool {
        match (self.corners, self.size()) {
            (Some(c), Some(own)) => c.origin != CornerOrigin::Detected || size_error(own, size) > SIZE_TOLERANCE,
            _ => true,
        }
    }
}

/// A scan's frame size across the capture and down, from its sure
/// detections, once at least two agree on it: the median of their long
/// sides and of their short, to the pixel, the way round most of them lie.
/// Each holds where a sure detection or two is wrong.
pub fn roll_size<'a>(detections: impl IntoIterator<Item = &'a Detection>) -> Option<[f32; 2]> {
    let sizes: Vec<[f32; 2]> = detections.into_iter().filter(|d| d.corners.is_some_and(|c| c.origin == CornerOrigin::Detected)).filter_map(Detection::size).collect();
    if sizes.len() < 2 {
        return None;
    }
    let median = |side: fn(f32, f32) -> f32| crate::image::median_in_place(&mut sizes.iter().map(|s| side(s[0], s[1])).collect::<Vec<_>>()).map(f32::round);
    let (long, short) = (median(f32::max)?, median(f32::min)?);
    let across = 2 * sizes.iter().filter(|s| s[0] >= s[1]).count() >= sizes.len();
    Some(if across { [long, short] } else { [short, long] })
}

/// How far a frame's size (across, down) is from another's, as the larger
/// of the log ratios of their sides.
fn size_error(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] / b[0]).ln().abs().max((a[1] / b[1]).ln().abs())
}

/// Detect the frame on a capture (its flat-fielded proxy, ideally the
/// detail one).
pub fn detect(frame: &LinearFrame, prior: Prior) -> Detection {
    let Some(plane) = Plane::new(frame) else { return Detection { corners: None, base: None } };
    let Some(found) = plane.find(prior) else { return Detection { corners: None, base: plane.levels.thinnest(frame) } };
    let mut quad = refine(frame, &plane, &found);
    let sure = found.sure && quad.refined;
    if !sure && found.film_to_border {
        // With nothing around the frame, an unsure edge inside the capture
        // could cut the picture, and the capture's border can't. Only edges
        // against the rebate and its holes stay; the others go to the border.
        let capture = capture_lines(frame);
        for i in (0..4).filter(|&i| !found.held[i]) {
            (quad.lines[i], quad.border[i]) = (capture[i], true);
        }
    }
    let base = rebate_base(frame, &plane.levels, &quad.lines).or_else(|| plane.levels.thinnest(frame));
    if quad.border.iter().all(|&b| b) {
        // The frame fills the capture: no corners when sure of it.
        let [w, h] = [frame.image.width as f32 / frame.scale, frame.image.height as f32 / frame.scale];
        let whole = Corners { points: [[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]], origin: CornerOrigin::Unsure };
        return Detection { corners: (!sure).then_some(whole), base };
    }
    let short = short_side(&quad.lines);
    let inset: [Line; 4] = std::array::from_fn(|i| if quad.border[i] { quad.lines[i] } else { quad.lines[i].moved(INSET * short) });
    let points = corners_of(&inset).map(|p| [p[0] / frame.scale, p[1] / frame.scale]);
    let origin = if sure { CornerOrigin::Detected } else { CornerOrigin::Unsure };
    Detection { corners: Some(Corners { points, origin }), base }
}

/// The corners detection reports for a frame whose edges meet at `quad`
/// (TL, TR, BR, BL): inset by [`INSET`] of its short side.
pub fn inset(quad: [[f32; 2]; 4]) -> [[f32; 2]; 4] {
    let lines = Quad::lines_of(quad);
    let short = short_side(&lines);
    corners_of(&lines.map(|l| l.moved(INSET * short)))
}

/// What a region of a capture lies on (FR-GEO-05; the base eyedropper,
/// FR-CONV-03).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum Surface {
    /// The unexposed film around the frame: the film base.
    Rebate,
    /// The frame's picture.
    Image,
    /// A sprocket hole, or other light.
    Hole,
    /// The film holder.
    Holder,
}

/// The base eyedropper's sample of a region of a capture (`[x, y, w, h]`,
/// full-resolution pixels) whose frame lies inside `quad` (or fills the
/// capture): what the region lies on (the holder or light when most of it
/// is, else the rebate outside the frame or the picture inside it), and
/// the base there as [`base_outside`] takes it, when there is film.
pub fn sample_region(frame: &LinearFrame, quad: Option<[[f32; 2]; 4]>, region: [f32; 4]) -> Option<(Surface, Option<[f32; 3]>)> {
    let plane = Plane::new(frame)?;
    let s = frame.scale;
    let img = &frame.image;
    let [x, y, w, h] = region.map(|v| v * s);
    let (x0, y0) = ((x.max(0.0)) as usize, (y.max(0.0)) as usize);
    let (x1, y1) = (((x + w).ceil() as usize).min(img.width), ((y + h).ceil() as usize).min(img.height));
    let (mut holder, mut light, mut film) = (0, 0, Vec::new());
    for py in y0..y1 {
        for px in x0..x1 {
            let i = py * img.width + px;
            let l = log_density(img.data[i]);
            match plane.levels.class(l, frame.clipped.data[i]) {
                Class::Holder => holder += 1,
                Class::Light => light += 1,
                _ => film.push((l, img.data[i])),
            }
        }
    }
    let total = holder + light + film.len();
    if total == 0 {
        return None;
    }
    let centre = [(x + w / 2.0), (y + h / 2.0)];
    let inside = quad.is_none_or(|q| Quad::lines_of(q.map(|p| [p[0] * s, p[1] * s])).iter().all(|l| l.inside(centre) >= 0.0));
    let on = if holder * 2 > total {
        Surface::Holder
    } else if light * 2 > total {
        Surface::Hole
    } else if inside {
        Surface::Image
    } else {
        Surface::Rebate
    };
    // The base: the region's most common film density, as a rebate's.
    Some((on, base_of(&film, 1)))
}

/// A frame's film base sample from outside `quad` (full-resolution
/// pixels): its corners placed by hand, say.
pub fn base_outside(frame: &LinearFrame, quad: [[f32; 2]; 4]) -> Option<[f32; 3]> {
    let plane = Plane::new(frame)?;
    let q = quad.map(|p| [p[0] * frame.scale, p[1] * frame.scale]);
    let lines = Quad::lines_of(q);
    rebate_base(frame, &plane.levels, &lines).or_else(|| plane.levels.thinnest(frame))
}

// ---- levels and classes ----------------------------------------------------

/// A capture pixel's log density, `L` (see the module's doc).
#[inline]
fn log_density(p: [f32; 3]) -> f32 {
    transmittance_to_density((p[0] + p[1] + p[2]) / 3.0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Class {
    Film,
    Holder,
    Light,
    /// Outside the capture.
    Outside,
}

/// The densities that tell the classes apart.
#[derive(Clone, Copy, Debug)]
struct Levels {
    /// The film base's log density: the thinnest common density, when that
    /// is the film's thin end; with no film at its base in view, the
    /// film's thinnest half percent.
    base: f32,
    /// The holder is at least this dense (infinite when none is in view).
    holder: f32,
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
        let border = sides.into_iter().flatten().fold(f32::NEG_INFINITY, f32::max);
        let middle = median(&mut (h / 4..h * 3 / 4).flat_map(|y| (w / 4..w * 3 / 4).map(move |x| y * w + x)))?;
        let holder = if border >= middle + HOLDER_ABOVE_FILM { middle + 0.8f32.max(0.5 * (border - middle)) } else { f32::INFINITY };
        let is_film: Vec<bool> = l.iter().zip(clipped).map(|(&v, &c)| !c && v < holder).collect();
        let mut film: Vec<f32> = l.iter().zip(&is_film).filter(|&(_, &f)| f).map(|(&v, _)| v).collect();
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
        Some(Self { base: if common - thin <= THIN_END { common } else { thin }, holder })
    }

    /// A pixel's class by its density alone (the holder is also found from
    /// the border in, on the work image).
    fn class(&self, l: f32, clipped: bool) -> Class {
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
    fn thinnest(&self, frame: &LinearFrame) -> Option<[f32; 3]> {
        let img = &frame.image;
        let stride = detail_stride(img);
        let film = (0..img.height)
            .step_by(stride)
            .flat_map(|y| (0..img.width).step_by(stride).map(move |x| y * img.width + x))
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
    let mut v: Vec<f32> = l.iter().zip(film).filter(|&(_, &f)| f).map(|(&x, _)| x).collect();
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
    let lo = values.iter().copied().filter(|v| v.is_finite()).fold(f32::INFINITY, f32::min);
    let hi = values.iter().copied().filter(|v| v.is_finite()).fold(f32::NEG_INFINITY, f32::max);
    if lo > hi {
        return None;
    }
    let n = (((hi - lo) / BIN) as usize + 1).min(4000);
    let mut hist = vec![0f32; n];
    for &v in values.iter().filter(|v| v.is_finite()) {
        hist[(((v - lo) / BIN) as usize).min(n - 1)] += 1.0;
    }
    let kernel = [1.0, 2.0, 3.0, 2.0, 1.0];
    Some((lo, (0..n).map(|i| (0..5).map(|k| (i + k).checked_sub(2).and_then(|j| hist.get(j)).map_or(0.0, |&c| c * kernel[k])).sum()).collect()))
}

const BIN: f32 = 0.01;

/// A histogram peak's density, between bins by a parabola through it and
/// its neighbours.
fn peak_at(lo: f32, smooth: &[f32], i: usize) -> f32 {
    let n = smooth.len();
    let (a, b, c) = (smooth[i.saturating_sub(1)], smooth[i], smooth[(i + 1).min(n - 1)]);
    let den = a - 2.0 * b + c;
    let shift = if i > 0 && i + 1 < n && den < 0.0 { (0.5 * (a - c) / den).clamp(-0.5, 0.5) } else { 0.0 };
    lo + (i as f32 + 0.5 + shift) * BIN
}

/// The most common value, to 0.01 (densities).
fn mode(values: &[f32]) -> Option<f32> {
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
    let mass = |i: usize| smooth[i.saturating_sub(3)..(i + 4).min(n)].iter().sum::<f32>();
    (0..n)
        .find(|&i| smooth[i] > 0.0 && smooth[i.saturating_sub(1)] <= smooth[i] && smooth[(i + 1).min(n - 1)] <= smooth[i] && mass(i) >= 0.03 * total)
        .or_else(|| (0..n).max_by(|&a, &b| smooth[a].total_cmp(&smooth[b])))
        .map(|i| peak_at(lo, &smooth, i))
}

// ---- the work image ----------------------------------------------------------

/// The capture as log density at the size the frame is searched at, each
/// pixel classed.
struct Plane {
    w: usize,
    h: usize,
    /// Detail pixels per work pixel.
    k: f32,
    /// Work pixels per full-resolution pixel.
    scale: f32,
    l: Vec<f32>,
    class: Vec<Class>,
    levels: Levels,
}

impl Plane {
    fn new(frame: &LinearFrame) -> Option<Self> {
        let small = frame.downsample(WORK_LONG_EDGE);
        let factor = frame.image.width.max(frame.image.height).div_ceil(WORK_LONG_EDGE).max(1);
        let (w, h) = (small.image.width, small.image.height);
        if w < 16 || h < 16 {
            return None;
        }
        let l: Vec<f32> = small.image.data.iter().map(|&p| log_density(p)).collect();
        let levels = Levels::of(&l, &small.clipped.data, w, h)?;
        let mut class: Vec<Class> = l.iter().zip(&small.clipped.data).map(|(&v, &c)| if levels.class(v, c) == Class::Light { Class::Light } else { Class::Film }).collect();
        // The holder: dense, and reaching the border.
        if levels.holder.is_finite() {
            let dense = |i: usize| l[i] >= levels.holder;
            let mut stack: Vec<usize> = (0..w).flat_map(|x| [x, (h - 1) * w + x]).chain((0..h).flat_map(|y| [y * w, y * w + w - 1])).filter(|&i| dense(i)).collect();
            while let Some(i) = stack.pop() {
                if class[i] == Class::Holder {
                    continue;
                }
                class[i] = Class::Holder;
                let (x, y) = (i % w, i / w);
                let next = [(x > 0).then(|| i - 1), (x + 1 < w).then(|| i + 1), (y > 0).then(|| i - w), (y + 1 < h).then(|| i + w)];
                stack.extend(next.into_iter().flatten().filter(|&j| class[j] != Class::Holder && dense(j)));
            }
        }
        Some(Self { w, h, k: factor as f32, scale: frame.scale / factor as f32, l, class, levels })
    }

    /// How sharp the film's density profiles are with the capture turned
    /// back by `theta`: square steps summed across both axes.
    fn sharpness(&self, theta: f32) -> f64 {
        let (sin, cos) = theta.to_radians().sin_cos();
        let (cx, cy) = (self.w as f32 / 2.0, self.h as f32 / 2.0);
        let reach = ((self.w * self.w + self.h * self.h) as f32).sqrt() as usize / 2 + 2;
        let n = 2 * reach;
        let (mut su, mut nu, mut sv, mut nv) = (vec![0f64; n], vec![0u32; n], vec![0f64; n], vec![0u32; n]);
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
            let p: Vec<f64> = s.iter().zip(c).map(|(&s, &c)| if c > 0 { s / c as f64 } else { 0.0 }).collect();
            let density: f64 = (STEP..p.len() - STEP).map(|i| (c[i + STEP].min(c[i - STEP]) as f64 / full) * (p[i + STEP] - p[i - STEP]).powi(2)).sum();
            let cover: f64 = (STEP..c.len() - STEP).map(|i| ((c[i + STEP] as f64 - c[i - STEP] as f64) / full).powi(2)).sum();
            density + COVER_WEIGHT * cover
        };
        score(&su, &nu) + score(&sv, &nv)
    }

    /// The turn that makes the profiles sharpest, degrees.
    fn angle(&self) -> f32 {
        let best = |from: f32, to: f32, step: f32| {
            let n = ((to - from) / step).round() as i32;
            (0..=n).map(|i| from + i as f32 * step).map(|a| (a, self.sharpness(a))).max_by(|a, b| a.1.total_cmp(&b.1)).map_or(0.0, |(a, _)| a)
        };
        let coarse = best(-MAX_ANGLE, MAX_ANGLE, 0.5);
        let fine = best(coarse - 0.5, coarse + 0.5, 0.1);
        best(fine - 0.1, fine + 0.1, 0.02)
    }

    /// The best rectangle on the capture turned back by its angle.
    fn find(&self, prior: Prior) -> Option<Found> {
        if !self.class.contains(&Class::Film) {
            return None;
        }
        let theta = self.angle();
        let r = Raster::new(self, theta);
        let vertical = Evidence::new(r.w, r.h, |e, a| r.at(e, a), self.levels.base);
        let horizontal = Evidence::new(r.h, r.w, |e, a| r.at(a, e), self.levels.base);
        // Candidates from the middle of the capture, where the frame is.
        let band = |len: usize| ((len as f32 * 0.3) as usize, (len as f32 * 0.7) as usize);
        let (rows, cols) = (band(r.h), band(r.w));
        let mut left = vertical.candidates(0, r.w / 2, rows, 1);
        let mut right = vertical.candidates(r.w / 2, r.w, rows, -1);
        let mut top = horizontal.candidates(0, r.h / 2, cols, 1);
        let mut bottom = horizontal.candidates(r.h / 2, r.h, cols, -1);
        // With the frame's size known, each side's best edges say where the
        // opposite one is, however faint.
        let size = prior.size.map(|s| s.map(|v| v * self.scale));
        if let Some([across, down]) = size {
            // The frame `d` across from each of `from`'s best edges.
            let implied = |from: &[Candidate], ev: &Evidence, to: &[Candidate], band, inside: i8, d: f32| -> Vec<Candidate> {
                from.iter()
                    .take(3)
                    .map(|c| c.e as f32 - inside as f32 * d)
                    .filter(|&e| e >= 0.0 && e <= ev.across as f32)
                    .map(|e| e.round() as usize)
                    .filter(|&e| !to.iter().any(|c| c.e.abs_diff(e) <= 2))
                    .map(|e| ev.candidate(e, band, inside))
                    .collect()
            };
            let (l, rt) = (implied(&right, &vertical, &left, rows, 1, across), implied(&left, &vertical, &right, rows, -1, across));
            let (t, b) = (implied(&bottom, &horizontal, &top, cols, 1, down), implied(&top, &horizontal, &bottom, cols, -1, down));
            left.extend(l);
            right.extend(rt);
            top.extend(t);
            bottom.extend(b);
        }
        let min_size = (self.w.min(self.h) as f32 * 0.25) as usize;
        let mut best: Option<Found> = None;
        for l in &left {
            for rt in &right {
                for t in &top {
                    for b in &bottom {
                        let (width, height) = (rt.e.saturating_sub(l.e), b.e.saturating_sub(t.e));
                        if width < min_size || height < min_size {
                            continue;
                        }
                        let trim = |a: usize, b: usize| {
                            let m = (b - a) / 20 + STEP;
                            (a + m, b.saturating_sub(m).max(a + m + 1))
                        };
                        let (span_v, span_h) = (trim(t.e, b.e), trim(l.e, rt.e));
                        let ev = [
                            vertical.at(l, span_v, 1),
                            horizontal.at(t, span_h, 1),
                            vertical.at(rt, span_v, -1),
                            horizontal.at(b, span_h, -1),
                        ];
                        // A frame cut by the capture's border shows less of
                        // itself across that way, never more.
                        let cut = |a: &Candidate, b: &Candidate| [a, b].iter().any(|c| c.kind() == Kind::Border);
                        let shown = Shown { w: width as f32, h: height as f32, cut_w: cut(l, rt), cut_h: cut(t, b) };
                        let aspect_error = prior.aspect.map(|a| shown.aspect_error(a));
                        let size_error = size.map(|s| shown.size_error(s));
                        let penalty = aspect_error.map_or(0.0, |e| (e - ASPECT_TOLERANCE).max(0.0) * ASPECT_WEIGHT)
                            + size_error.map_or(0.0, |e| (e - SIZE_TOLERANCE).max(0.0) * SIZE_WEIGHT);
                        let score = ev.iter().sum::<f32>() - penalty;
                        let outside = [t, rt, b, l].map(|c| (c.e, c.level));
                        if best.as_ref().is_none_or(|f| score > f.score || (score == f.score && thinner_outside(&outside, &f.outside))) {
                            let sure = ev.iter().all(|&e| e >= SURE) && aspect_error.is_none_or(|e| e <= ASPECT_TOLERANCE) && size_error.is_none_or(|e| e <= SIZE_TOLERANCE);
                            let kinds = [t, rt, b, l].map(Candidate::kind);
                            // (`ev` runs left, top, right, bottom.)
                            let edges = [t, rt, b, l];
                            let held = std::array::from_fn(|i| kinds[i] == Kind::Border || (kinds[i] == Kind::Step && edges[i].rebate_outside && ev[(i + 1) % 4] >= SURE));
                            let rect = [l.e, t.e, rt.e, b.e].map(|e| e as f32);
                            best = Some(Found { score, sure, kinds, held, corners: r.corners(rect), outside, film_to_border: false });
                        }
                    }
                }
            }
        }
        // Whether the film reaches the capture's border on every side (along
        // at least half of it, the rebate inside or not).
        let film_to_border = [&left, &top, &right, &bottom].iter().all(|side| side.iter().any(|c| c.border >= 0.5 * start_weight(true)));
        best.map(|f| Found { film_to_border, ..f })
    }
}

/// How much of a frame a rectangle shows: its size, and whether the
/// capture's border cuts it across (`cut_w`) or down (`cut_h`).
struct Shown {
    w: f32,
    h: f32,
    cut_w: bool,
    cut_h: bool,
}

impl Shown {
    /// How far `shown` is from `expected` (log ratio): a cut side may come
    /// up short, but never over.
    fn side_error(shown: f32, expected: f32, cut: bool) -> f32 {
        let e = (shown / expected).ln();
        if cut {
            e.max(0.0)
        } else {
            e.abs()
        }
    }

    /// How far it is from a format's aspect, either way up.
    fn aspect_error(&self, format: f32) -> f32 {
        let fit = |aspect: f32| match (self.cut_w, self.cut_h) {
            (false, false) => (self.w / self.h / aspect).ln().abs(),
            (true, false) => Self::side_error(self.w, aspect * self.h, true),
            (false, true) => Self::side_error(self.h, self.w / aspect, true),
            (true, true) => 0.0,
        };
        fit(format).min(fit(1.0 / format))
    }

    /// How far it is from a frame size, across and down.
    fn size_error(&self, [w, h]: [f32; 2]) -> f32 {
        Self::side_error(self.w, w, self.cut_w).max(Self::side_error(self.h, h, self.cut_h))
    }
}

/// Whether a rectangle (`a`, each edge's place and the film's density just
/// outside it) has thinner film outside it than another (`b`) the evidence
/// scores the same, by more than [`REBATE`] over the edges where they
/// differ: the film outside a frame is the rebate, where a line in the
/// picture beside the frame's edge has the picture outside it.
fn thinner_outside(a: &[(usize, Option<f32>); 4], b: &[(usize, Option<f32>); 4]) -> bool {
    let mut by = 0.0;
    for (&(_, la), &(_, lb)) in a.iter().zip(b).filter(|(x, y)| x.0 != y.0) {
        match (la, lb) {
            (Some(la), Some(lb)) => by += lb - la,
            _ => return false,
        }
    }
    by > REBATE
}

/// The work image turned back by an angle, so the frame's edges run along
/// its rows and columns. Large enough to hold the whole capture.
struct Raster {
    w: usize,
    h: usize,
    l: Vec<f32>,
    class: Vec<Class>,
    /// Raster to work coordinates: about the centres, by the angle.
    sin: f32,
    cos: f32,
    centre: [f32; 2],
    work_centre: [f32; 2],
    k: f32,
}

impl Raster {
    fn new(p: &Plane, theta: f32) -> Self {
        let (sin, cos) = theta.to_radians().sin_cos();
        let (pw, ph) = (p.w as f32, p.h as f32);
        let w = (pw * cos.abs() + ph * sin.abs()).ceil() as usize;
        let h = (pw * sin.abs() + ph * cos.abs()).ceil() as usize;
        let mut r = Self { w, h, l: vec![f32::NAN; w * h], class: vec![Class::Outside; w * h], sin, cos, centre: [w as f32 / 2.0, h as f32 / 2.0], work_centre: [pw / 2.0, ph / 2.0], k: p.k };
        for v in 0..h {
            for u in 0..w {
                let [x, y] = r.to_work([u as f32 + 0.5, v as f32 + 0.5]);
                let (fx, fy) = (x - 0.5, y - 0.5);
                if fx < 0.0 || fy < 0.0 || fx > pw - 1.0 || fy > ph - 1.0 {
                    continue;
                }
                let (x0, y0) = (fx as usize, fy as usize);
                let (x1, y1) = ((x0 + 1).min(p.w - 1), (y0 + 1).min(p.h - 1));
                let (ax, ay) = (fx - x0 as f32, fy - y0 as f32);
                let at = |x: usize, y: usize| y * p.w + x;
                let near = at(if ax < 0.5 { x0 } else { x1 }, if ay < 0.5 { y0 } else { y1 });
                let i = v * w + u;
                r.class[i] = p.class[near];
                let four = [at(x0, y0), at(x1, y0), at(x0, y1), at(x1, y1)];
                if r.class[i] == Class::Film && four.iter().all(|&j| p.class[j] == Class::Film) {
                    let [a, b, c, d] = four.map(|j| p.l[j]);
                    r.l[i] = (a * (1.0 - ax) + b * ax) * (1.0 - ay) + (c * (1.0 - ax) + d * ax) * ay;
                } else if r.class[i] == Class::Film {
                    r.l[i] = p.l[near];
                }
            }
        }
        r
    }

    /// A raster point on the work image.
    fn to_work(&self, p: [f32; 2]) -> [f32; 2] {
        let (du, dv) = (p[0] - self.centre[0], p[1] - self.centre[1]);
        [self.work_centre[0] + du * self.cos - dv * self.sin, self.work_centre[1] + du * self.sin + dv * self.cos]
    }

    fn at(&self, u: usize, v: usize) -> (f32, Class) {
        let i = v * self.w + u;
        (self.l[i], self.class[i])
    }

    /// A rectangle's corners (left, top, right, bottom edges), TL, TR, BR,
    /// BL, in detail pixels.
    fn corners(&self, [l, t, r, b]: [f32; 4]) -> [[f32; 2]; 4] {
        [[l, t], [r, t], [r, b], [l, b]].map(|p| self.to_work(p).map(|v| v * self.k))
    }
}

/// What makes an edge an edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// A step from thinner film outside to denser inside.
    Step,
    /// The film starts there: the holder or light is outside.
    Boundary,
    /// The film goes on past the capture's border: the frame's edge is out
    /// of view, and the capture's border is the frame's.
    Border,
}

/// The best rectangle: its corners in detail pixels, TL, TR, BR, BL.
struct Found {
    score: f32,
    sure: bool,
    /// Top, right, bottom, left, as a [`Quad`]'s lines.
    kinds: [Kind; 4],
    /// Which edges can't cut the picture, in the same order: the capture's
    /// border, or a step with a sure frame's evidence from the rebate, with
    /// its sprocket holes' light beyond.
    held: [bool; 4],
    corners: [[f32; 2]; 4],
    /// Each edge's place on the raster, and the film's density just outside
    /// it, in the same order.
    outside: [(usize, Option<f32>); 4],
    /// The film reaches the capture's border on every side: nothing around
    /// the frame tells its edges.
    film_to_border: bool,
}

/// An edge position worth trying, with its evidence across the middle band.
#[derive(Clone, Copy, Debug)]
struct Candidate {
    e: usize,
    step: f32,
    boundary: f32,
    /// The film starts at the capture's border: the frame goes on past it.
    border: f32,
    /// How much the film outside looks like the rebate or a gap (0–1).
    outside: f32,
    /// The film's density just outside, when there is film there.
    level: Option<f32>,
    /// Film starts here (or at the capture's border), with rebate a little
    /// inside.
    rebate_inside: bool,
    /// The rebate outside, with light beyond it (see [`Evidence::rebate_outside`]).
    rebate_outside: bool,
}

impl Candidate {
    /// How much the film starting here counts for, from the holder or light
    /// or from the capture's border.
    fn start(&self) -> f32 {
        self.boundary.max(self.border)
    }

    /// Its evidence, whatever makes it an edge.
    fn evidence(&self) -> f32 {
        self.step.max(self.start())
    }

    /// What makes it an edge, by its strongest evidence.
    fn kind(&self) -> Kind {
        if self.border > self.step.max(self.boundary) {
            Kind::Border
        } else if self.boundary > self.step {
            Kind::Boundary
        } else {
            Kind::Step
        }
    }
}

/// What film starting at an edge is worth: less with the rebate inside it
/// (see [`REBATE_BOUNDARY`]).
fn start_weight(rebate_inside: bool) -> f32 {
    BOUNDARY * if rebate_inside { REBATE_BOUNDARY } else { 1.0 }
}

/// The evidence for edges across one axis of a raster: at each position
/// `e` across (an edge between pixels `e − 1` and `e`), sums along it, so
/// any stretch of an edge is read at once.
struct Evidence {
    across: usize,
    along: usize,
    /// Per position, prefix sums along: the step (denser at higher `e`),
    /// its square, how many steps, and film starting there going up (`up`)
    /// or down (`down`) from the holder or light, or from the capture's
    /// border (`up_border`, `down_border`).
    s1: Vec<f64>,
    s2: Vec<f64>,
    n: Vec<u32>,
    up: Vec<u32>,
    down: Vec<u32>,
    up_border: Vec<u32>,
    down_border: Vec<u32>,
    /// The base's density, which the rebate and the gaps are at.
    base: f32,
    /// The raster, across by along.
    pixel: Vec<(f32, Class)>,
}

impl Evidence {
    fn new(across: usize, along: usize, at: impl Fn(usize, usize) -> (f32, Class), base: f32) -> Self {
        let stride = along + 1;
        let size = (across + 1) * stride;
        let (mut s1, mut s2, mut n) = (vec![0f64; size], vec![0f64; size], vec![0u32; size]);
        let [mut up, mut down, mut up_border, mut down_border] = [(); 4].map(|_| vec![0u32; size]);
        let mut pixel = vec![(f32::NAN, Class::Outside); across * along];
        for a in 0..along {
            for e in 0..across {
                pixel[e * along + a] = at(e, a);
            }
        }
        let film = |e: usize, a: usize| pixel[e * along + a].1 == Class::Film;
        let border = |e: Option<usize>, a: usize| e.is_none_or(|e| e >= across || pixel[e * along + a].1 == Class::Outside);
        // The step at each position: the mean of the `STEP` pixels after it
        // less the mean of those before, all film.
        let raw: Vec<Option<f64>> = (0..=across)
            .flat_map(|e| (0..along).map(move |a| (e, a)))
            .map(|(e, a)| {
                (e >= STEP && e + STEP <= across && (e - STEP..e + STEP).all(|x| film(x, a))).then(|| {
                    let mean = |r: std::ops::Range<usize>| r.map(|x| pixel[x * along + a].0 as f64).sum::<f64>() / STEP as f64;
                    mean(e..e + STEP) - mean(e - STEP..e)
                })
            })
            .collect();
        for e in 0..=across {
            for a in 0..along {
                let i = e * stride + a;
                let (mut d, mut c) = (0.0, 0);
                if let Some(step) = raw[e * along + a] {
                    d = step;
                    c = 1;
                }
                let starts_up = (e == 0 || !film(e - 1, a)) && e + STEP <= across && (e..e + STEP).all(|x| film(x, a));
                let starts_down = (e == across || !film(e, a)) && e >= STEP && (e - STEP..e).all(|x| film(x, a));
                let (border_up, border_down) = (border(e.checked_sub(1), a), border(Some(e), a));
                s1[i + 1] = s1[i] + d;
                s2[i + 1] = s2[i] + d * d;
                n[i + 1] = n[i] + c;
                up[i + 1] = up[i] + (starts_up && !border_up) as u32;
                down[i + 1] = down[i] + (starts_down && !border_down) as u32;
                up_border[i + 1] = up_border[i] + (starts_up && border_up) as u32;
                down_border[i + 1] = down_border[i] + (starts_down && border_down) as u32;
            }
        }
        Self { across, along, s1, s2, n, up, down, up_border, down_border, base, pixel }
    }

    /// The t-statistic of the steps at `e` over `a0..a1`, positive when the
    /// side `inside` (+1: higher `e`) is denser.
    fn t(&self, e: usize, (a0, a1): (usize, usize), inside: i8) -> f32 {
        let (i0, i1) = (e * (self.along + 1) + a0, e * (self.along + 1) + a1);
        let n = (self.n[i1] - self.n[i0]) as f64;
        if n < 0.25 * (a1 - a0) as f64 || n < 4.0 {
            return 0.0;
        }
        let m = (self.s1[i1] - self.s1[i0]) / n;
        let var = ((self.s2[i1] - self.s2[i0]) / n - m * m).max(0.0);
        (inside as f64 * m * n.sqrt() / (var + NOISE * NOISE).sqrt()) as f32
    }

    /// How much of `a0..a1` the film starts at `e` (give or take a pixel)
    /// going towards `inside`: from the holder or light, or (`border`) from
    /// the capture's border.
    fn starts(&self, e: usize, (a0, a1): (usize, usize), inside: i8, border: bool) -> f32 {
        let counts = match (inside > 0, border) {
            (true, false) => &self.up,
            (false, false) => &self.down,
            (true, true) => &self.up_border,
            (false, true) => &self.down_border,
        };
        let stride = self.along + 1;
        let near = e.saturating_sub(1)..=(e + 1).min(self.across);
        let c: u32 = near.map(|x| counts[x * stride + a1] - counts[x * stride + a0]).sum();
        (c as f32 / (a1 - a0) as f32).min(1.0)
    }

    /// The film's densities in a strip along `e` over the band: `WIDTH`
    /// pixels from `gap` pixels out of the frame (`outward`) or into it.
    fn strip(&self, e: usize, (a0, a1): (usize, usize), inside: i8, outward: bool, gap: usize) -> Vec<f32> {
        const WIDTH: usize = 4;
        let up = (inside > 0) != outward;
        let range = if up { (e + gap).min(self.across)..(e + gap + WIDTH).min(self.across) } else { e.saturating_sub(gap + WIDTH)..e.saturating_sub(gap) };
        range.flat_map(|x| (a0..a1).map(move |a| (x, a))).map(|(x, a)| self.pixel[x * self.along + a]).filter(|p| p.1 == Class::Film).map(|p| p.0).collect()
    }

    /// How much the film just outside an edge (its median density and the
    /// spread between its quartiles) looks like the rebate or a gap (0–1):
    /// near the base, and even.
    fn outside(&self, film: Option<(f32, f32)>) -> f32 {
        let Some((median, spread)) = film else { return 1.0 };
        let level = ((OUTSIDE_LIMIT - (median - self.base)) / (OUTSIDE_LIMIT - OUTSIDE_EXCESS)).clamp(0.0, 1.0);
        let even = ((OUTSIDE_SPREAD_LIMIT - spread) / (OUTSIDE_SPREAD_LIMIT - OUTSIDE_SPREAD)).clamp(0.0, 1.0);
        level * even
    }

    /// Whether the film just outside `e`, all along the band, is at the
    /// base and even, with light beyond it out to the capture's border: the
    /// rebate and its sprocket holes. A picture's own dark, even part, or a
    /// night sky, can be at the base too, but has no light past it.
    fn rebate_outside(&self, e: usize, band: (usize, usize), inside: i8) -> bool {
        let at_base = quartiles(self.strip(e, band, inside, true, STEP)).is_some_and(|(median, spread)| median <= self.base + REBATE && spread <= REBATE);
        let beyond = if inside > 0 { 0..e } else { e.min(self.across)..self.across };
        let (mut light, mut all) = (0, 0);
        for p in beyond.flat_map(|x| (band.0..band.1).map(move |a| (x, a))).map(|(x, a)| self.pixel[x * self.along + a].1) {
            light += (p == Class::Light) as usize;
            all += (p != Class::Outside) as usize;
        }
        at_base && light as f32 >= LIGHT_BEYOND_REBATE * all as f32
    }

    /// Whether there is rebate a little inside `e`, all along the band: film
    /// at the base, and even (the rebate, or the gap past a sliver of the
    /// next frame). Film starting at `e` is then not the frame's edge (or
    /// the frame has nothing on it there).
    fn rebate_inside(&self, e: usize, band: (usize, usize), inside: i8) -> bool {
        // From past the holder's edge, blurred by the scanning lens, to an
        // eighth of the way across.
        let reach = self.across / 8;
        (2 * STEP + 1..reach).step_by(2).any(|gap| quartiles(self.strip(e, band, inside, false, gap)).is_some_and(|(median, spread)| median <= self.base + REBATE && spread <= REBATE))
    }

    /// The best edge positions in `from..to`, for a frame on side `inside`.
    fn candidates(&self, from: usize, to: usize, band: (usize, usize), inside: i8) -> Vec<Candidate> {
        let all: Vec<Candidate> = (from..=to.min(self.across)).map(|e| self.candidate(e, band, inside)).collect();
        // A step, not a slope: its steps stand out from those a little either
        // side, where shading (the picture's, or the light's falloff) would
        // step as much.
        let t = |e: usize| self.t(e, band, inside).max(0.0);
        let sharp = |c: &Candidate| c.step <= c.start() || t(c.e) >= PROMINENCE * t(c.e.saturating_sub(3 * STEP)).max(t((c.e + 3 * STEP).min(self.across)));
        let mut peaks: Vec<Candidate> = all
            .iter()
            .enumerate()
            .filter(|(i, c)| c.evidence() >= CANDIDATE && all[i.saturating_sub(2)..(i + 3).min(all.len())].iter().all(|o| o.evidence() <= c.evidence()) && sharp(c))
            .map(|(_, c)| *c)
            .collect();
        peaks.sort_by(|a, b| b.evidence().total_cmp(&a.evidence()));
        peaks.dedup_by(|a, b| a.e.abs_diff(b.e) <= 2);
        // Where the film starts always stays a candidate.
        let start = peaks.iter().filter(|c| c.start() > c.step).max_by(|a, b| a.start().total_cmp(&b.start())).copied();
        peaks.truncate(CANDIDATES);
        if let Some(start) = start.filter(|s| !peaks.iter().any(|c| c.e == s.e)) {
            peaks.push(start);
        }
        if peaks.is_empty() {
            // No edge at all: the far end, for an unsure frame.
            let e = if inside > 0 { from } else { to.min(self.across) };
            peaks.push(Candidate { e, step: 0.0, boundary: 0.0, border: 0.0, outside: 0.0, level: None, rebate_inside: false, rebate_outside: false });
        }
        peaks
    }

    /// The evidence of the steps at `e` over a span, as far as the film
    /// outside them is the rebate's or a gap's (`outside`).
    fn step(&self, e: usize, span: (usize, usize), inside: i8, outside: f32) -> f32 {
        (self.t(e, span, inside) as f64 / T_FULL).clamp(0.0, 1.0) as f32 * outside
    }

    /// An edge at `e`, read across the band.
    fn candidate(&self, e: usize, band: (usize, usize), inside: i8) -> Candidate {
        let film = quartiles(self.strip(e, band, inside, true, STEP));
        let outside = self.outside(film);
        let (starts, border) = (self.starts(e, band, inside, false), self.starts(e, band, inside, true));
        let rebate_inside = starts.max(border) > 0.0 && self.rebate_inside(e, band, inside);
        let weight = start_weight(rebate_inside);
        let rebate_outside = self.rebate_outside(e, band, inside);
        Candidate { e, step: self.step(e, band, inside, outside), boundary: weight * starts, border: weight * border, outside, level: film.map(|f| f.0), rebate_inside, rebate_outside }
    }

    /// A candidate's evidence along `span`: its steps there (as far as the
    /// film outside it, across the band, is the rebate's or a gap's), or
    /// the film starting there.
    fn at(&self, c: &Candidate, span: (usize, usize), inside: i8) -> f32 {
        let starts = self.starts(c.e, span, inside, false).max(self.starts(c.e, span, inside, true));
        self.step(c.e, span, inside, c.outside).max(start_weight(c.rebate_inside) * starts)
    }
}

/// The median and the spread between the quartiles.
fn quartiles(mut v: Vec<f32>) -> Option<(f32, f32)> {
    if v.len() < 8 {
        return None;
    }
    v.sort_by(f32::total_cmp);
    let at = |q: f32| v[((v.len() - 1) as f32 * q).round() as usize];
    Some((at(0.5), at(0.75) - at(0.25)))
}

// ---- refinement at detail size -------------------------------------------------

/// A line `{p : n · p = d}`, its normal `n` pointing into the frame.
#[derive(Clone, Copy, Debug)]
struct Line {
    n: [f32; 2],
    d: f32,
}

impl Line {
    /// Through `a` and `b`, with the frame on the side of `inside`.
    fn through(a: [f32; 2], b: [f32; 2], inside: [f32; 2]) -> Self {
        let (tx, ty) = (b[0] - a[0], b[1] - a[1]);
        let len = (tx * tx + ty * ty).sqrt().max(1e-6);
        let mut n = [-ty / len, tx / len];
        if n[0] * (inside[0] - a[0]) + n[1] * (inside[1] - a[1]) < 0.0 {
            n = [-n[0], -n[1]];
        }
        Self { n, d: n[0] * a[0] + n[1] * a[1] }
    }

    /// How far `p` is inside.
    fn inside(&self, p: [f32; 2]) -> f32 {
        self.n[0] * p[0] + self.n[1] * p[1] - self.d
    }

    /// Moved inwards by `by`.
    fn moved(self, by: f32) -> Self {
        Self { d: self.d + by, ..self }
    }
}

fn intersect(a: Line, b: Line) -> [f32; 2] {
    let det = a.n[0] * b.n[1] - a.n[1] * b.n[0];
    if det.abs() < 1e-9 {
        return [f32::NAN; 2];
    }
    [(a.d * b.n[1] - b.d * a.n[1]) / det, (a.n[0] * b.d - b.n[0] * a.d) / det]
}

/// TL, TR, BR, BL from the top, right, bottom and left lines.
fn corners_of(lines: &[Line; 4]) -> [[f32; 2]; 4] {
    let [top, right, bottom, left] = *lines;
    [intersect(left, top), intersect(top, right), intersect(right, bottom), intersect(bottom, left)]
}

/// A frame's four edges in detail pixels: top, right, bottom, left.
struct Quad {
    lines: [Line; 4],
    /// Which are the capture's border: the frame goes on past it.
    border: [bool; 4],
    /// Every edge's step was found along it.
    refined: bool,
}

impl Quad {
    fn lines_of(q: [[f32; 2]; 4]) -> [Line; 4] {
        let centre = [(q[0][0] + q[1][0] + q[2][0] + q[3][0]) / 4.0, (q[0][1] + q[1][1] + q[2][1] + q[3][1]) / 4.0];
        [Line::through(q[0], q[1], centre), Line::through(q[1], q[2], centre), Line::through(q[2], q[3], centre), Line::through(q[3], q[0], centre)]
    }

}

/// The shortest side of the frame whose edges are `lines`.
fn short_side(lines: &[Line; 4]) -> f32 {
    let c = corners_of(lines);
    let len = |a: [f32; 2], b: [f32; 2]| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt();
    (0..4).map(|i| len(c[i], c[(i + 1) % 4])).fold(f32::INFINITY, f32::min)
}

/// The detail image's log density at a point (bilinear), when it is film.
fn sample(frame: &LinearFrame, levels: &Levels, p: [f32; 2]) -> Option<f32> {
    let img = &frame.image;
    let (fx, fy) = (p[0] - 0.5, p[1] - 0.5);
    if fx < 0.0 || fy < 0.0 || fx > (img.width - 1) as f32 || fy > (img.height - 1) as f32 {
        return None;
    }
    let (x0, y0) = (fx as usize, fy as usize);
    let (x1, y1) = ((x0 + 1).min(img.width - 1), (y0 + 1).min(img.height - 1));
    let (ax, ay) = (fx - x0 as f32, fy - y0 as f32);
    let four = [(x0, y0), (x1, y0), (x0, y1), (x1, y1)];
    if four.iter().any(|&(x, y)| frame.clipped.data[y * img.width + x]) {
        return None;
    }
    let [a, b, c, d] = four.map(|(x, y)| {
        let p = img.data[y * img.width + x];
        (p[0] + p[1] + p[2]) / 3.0
    });
    let l = log_density([(a * (1.0 - ax) + b * ax) * (1.0 - ay) + (c * (1.0 - ax) + d * ax) * ay; 3]);
    (levels.class(l, false) == Class::Film).then_some(l)
}

/// Each edge found again at detail size ([`refine_edge`]), or left where
/// the coarse search put it when it can't be.
fn refine(frame: &LinearFrame, plane: &Plane, found: &Found) -> Quad {
    let c = found.corners;
    let coarse = Quad::lines_of(c);
    let reach = ((STEP + 3) as f32 * plane.k).ceil() as i32;
    let capture = capture_lines(frame);
    let mut refined = true;
    // Top, right, bottom, left, from corner to corner.
    let lines = std::array::from_fn(|i| {
        let kind = found.kinds[i];
        if kind == Kind::Border {
            return capture[i];
        }
        match refine_edge(frame, &plane.levels, c[i], c[(i + 1) % 4], coarse[i], kind, reach) {
            Some(line) => line,
            None => {
                refined = false;
                coarse[i]
            }
        }
    });
    Quad { lines, border: found.kinds.map(|k| k == Kind::Border), refined }
}

/// The capture's own border, in detail pixels: top, right, bottom, left.
fn capture_lines(frame: &LinearFrame) -> [Line; 4] {
    let (w, h) = (frame.image.width as f32, frame.image.height as f32);
    [Line { n: [0.0, 1.0], d: 0.0 }, Line { n: [-1.0, 0.0], d: -w }, Line { n: [0.0, -1.0], d: -h }, Line { n: [1.0, 0.0], d: 0.0 }]
}

/// One edge from `a` to `b` found again, or `None` when too little of it
/// could be:
///
/// - each segment along it keeps its biggest step across it (or where the
///   film starts), of those from film near the rebate outside the edge: a
///   step from far denser film is a line in the picture, close to the
///   edge and along it;
/// - the edge is the line the most segments support; of two that hold
///   about as well, the inner one, so the crop never shows the edge
///   between them;
/// - a robust line through the steps on it, which holds when enough
///   segments lie on it; or, for a faint edge, when most of the steps
///   found lie on it, spread along the edge.
fn refine_edge(frame: &LinearFrame, levels: &Levels, a: [f32; 2], b: [f32; 2], line: Line, kind: Kind, reach: i32) -> Option<Line> {
    const SEGMENT: f32 = 24.0;
    const HALF: usize = 3;
    let (tx, ty) = (b[0] - a[0], b[1] - a[1]);
    let len = (tx * tx + ty * ty).sqrt();
    let t = [tx / len, ty / len];
    let n = line.n;
    let segments = ((len * 0.84) / SEGMENT).floor().max(1.0) as usize;
    let offsets: Vec<f32> = (-reach..=reach).map(|d| d as f32).collect();
    let mut points: Vec<Point> = Vec::new();
    // The outermost film across each segment: the rebate or a gap.
    let mut rebate: Vec<f32> = Vec::new();
    for seg in 0..segments {
        let s0 = len * 0.08 + seg as f32 * SEGMENT;
        let s = s0 + SEGMENT / 2.0;
        // The profile across the edge, averaged along the segment.
        let profile: Vec<Option<f32>> = offsets
            .iter()
            .map(|&d| {
                let (mut sum, mut count, mut total) = (0.0, 0, 0);
                let mut along = 0.0;
                while along < SEGMENT {
                    let s = s0 + along;
                    let p = [a[0] + t[0] * s + n[0] * d, a[1] + t[1] * s + n[1] * d];
                    total += 1;
                    if let Some(l) = sample(frame, levels, p) {
                        sum += l;
                        count += 1;
                    }
                    along += 2.0;
                }
                (count * 2 > total).then(|| sum / count as f32)
            })
            .collect();
        match kind {
            // Film starting: the first film going inwards.
            Kind::Boundary => {
                let start = (1..profile.len()).find(|&j| profile[j - 1].is_none() && profile[j..(j + HALF).min(profile.len())].iter().all(Option::is_some));
                points.extend(start.map(|j| Point { seg, s, d: offsets[j] - 0.5, step: 0.0, outside: None }));
            }
            Kind::Border => unreachable!("the capture's border needs no finding"),
            Kind::Step => {
                rebate.extend(profile.iter().flatten().next());
                // The step between samples `j − 1` and `j`, where `HALF` of
                // them are film on either side.
                let step: Vec<Option<f32>> = (0..profile.len())
                    .map(|j| {
                        let outer: Option<f32> = profile.get(j.checked_sub(HALF)?..j)?.iter().copied().sum();
                        let inner: Option<f32> = profile.get(j..j + HALF)?.iter().copied().sum();
                        Some((inner? - outer?) / HALF as f32)
                    })
                    .collect();
                for (j, &v) in step.iter().enumerate() {
                    let Some(v) = v else { continue };
                    let (l, r) = (j.checked_sub(1).and_then(|i| step[i]), step.get(j + 1).copied().flatten());
                    if v <= 2.0 * NOISE as f32 || l.is_some_and(|l| l > v) || r.is_some_and(|r| r > v) {
                        continue;
                    }
                    // Placed between samples by a parabola.
                    let shift = match (l, r) {
                        (Some(l), Some(r)) if l - 2.0 * v + r < 0.0 => (0.5 * (l - r) / (l - 2.0 * v + r)).clamp(-0.5, 0.5),
                        _ => 0.0,
                    };
                    let outside = profile[j - HALF..j].iter().flatten().sum::<f32>() / HALF as f32;
                    points.push(Point { seg, s, d: offsets[j] - 0.5 + shift, step: v, outside: Some(outside) });
                }
            }
        }
    }
    // Each segment keeps its biggest step of those from film near the
    // rebate's (or a gap's) level.
    let rebate = crate::image::median_in_place(&mut rebate);
    points.retain(|p| p.outside.zip(rebate).is_none_or(|(o, level)| o <= level + OUTSIDE_EXCESS));
    points.sort_by(|p, q| p.seg.cmp(&q.seg).then(q.step.total_cmp(&p.step)));
    points.dedup_by_key(|p| p.seg);
    let (best, support) = consensus(&points)?;
    let inner: Vec<Point> = points.iter().filter(|p| p.d - best.at(p.s) > 2.0 * ON_LINE).copied().collect();
    let along = match consensus(&inner) {
        Some((fit, n)) if n as f32 >= TIE * support as f32 => fit,
        _ => best,
    };
    // A robust line through the steps near it.
    let placed: Vec<(f32, f32)> = points.iter().filter(|p| (p.d - along.at(p.s)).abs() <= 2.0 * ON_LINE).map(|p| (p.s, p.d)).collect();
    let fit = robust_line(&placed)?;
    let on: Vec<f32> = placed.iter().filter(|p| (p.1 - fit.at(p.0)).abs() <= ON_LINE).map(|p| p.0).collect();
    let span = on.last().zip(on.first()).map_or(0.0, |(last, first)| last - first);
    let faint = on.len() as f32 >= AGREE * points.len() as f32 && on.len() >= SUPPORT && span >= SPAN * segments as f32 * SEGMENT;
    let holds = fit.c1.abs() <= MAX_SLOPE && (on.len() as f32 >= SHARE * segments as f32 || faint);
    holds.then(|| {
        let p0 = [a[0] + n[0] * fit.c0, a[1] + n[1] * fit.c0];
        let p1 = [a[0] + t[0] * len + n[0] * fit.at(len), a[1] + t[1] * len + n[1] * fit.at(len)];
        let centre_side = [p0[0] + n[0], p0[1] + n[1]];
        Line::through(p0, p1, centre_side)
    })
}

/// A step found across an edge at detail size: in segment `seg`, centred
/// `s` along the edge, `d` across it (detail pixels inwards of the coarse
/// edge), with its height and the film's density just outside it (`None`
/// where the film starts).
#[derive(Clone, Copy, Debug)]
struct Point {
    seg: usize,
    s: f32,
    d: f32,
    step: f32,
    outside: Option<f32>,
}

/// A line across an edge, `d = c0 + c1·s`.
#[derive(Clone, Copy, Debug)]
struct Fit {
    c0: f32,
    c1: f32,
}

impl Fit {
    fn at(&self, s: f32) -> f32 {
        self.c0 + self.c1 * s
    }
}

/// The line the most segments support, their steps within [`ON_LINE`] of
/// it (the larger steps break a tie): through the steps of two segments
/// (`points`, a segment's each), within [`MAX_SLOPE`] of the coarse edge;
/// and how many segments it has.
fn consensus(points: &[Point]) -> Option<(Fit, usize)> {
    let mut best: Option<(usize, f32, Fit)> = None;
    for (i, p) in points.iter().enumerate() {
        for q in &points[i + 1..] {
            let c1 = (q.d - p.d) / (q.s - p.s);
            if c1.abs() > MAX_SLOPE {
                continue;
            }
            let fit = Fit { c0: p.d - c1 * p.s, c1 };
            let (segments, steps) = points.iter().filter(|o| (o.d - fit.at(o.s)).abs() <= ON_LINE).fold((0, 0.0), |(n, sum), o| (n + 1, sum + o.step));
            if best.is_none_or(|(n, sum, _)| (segments, steps) > (n, sum)) {
                best = Some((segments, steps, fit));
            }
        }
    }
    best.map(|(n, _, fit)| (fit, n))
}

/// `d = c0 + c1·s` through points (`(s, d)`), reweighted (Tukey's
/// biweight) so stray points don't pull it.
fn robust_line(points: &[(f32, f32)]) -> Option<Fit> {
    if points.len() < 4 {
        return None;
    }
    let mut w = vec![1f32; points.len()];
    let (mut c0, mut c1) = (0.0, 0.0);
    for _ in 0..12 {
        let sw: f32 = w.iter().sum();
        if sw <= 0.0 {
            return None;
        }
        let ms = points.iter().zip(&w).map(|(p, w)| p.0 * w).sum::<f32>() / sw;
        let md = points.iter().zip(&w).map(|(p, w)| p.1 * w).sum::<f32>() / sw;
        let sxx: f32 = points.iter().zip(&w).map(|(p, w)| w * (p.0 - ms).powi(2)).sum();
        let sxy: f32 = points.iter().zip(&w).map(|(p, w)| w * (p.0 - ms) * (p.1 - md)).sum();
        c1 = if sxx > 0.0 { sxy / sxx } else { 0.0 };
        c0 = md - c1 * ms;
        let mut r: Vec<f32> = points.iter().map(|p| (p.1 - c0 - c1 * p.0).abs()).collect();
        let scale = (1.4826 * crate::image::median_in_place(&mut r.clone())?).max(0.5);
        let c = 4.685 * scale;
        for (wi, ri) in w.iter_mut().zip(r.drain(..)) {
            *wi = if ri < c { (1.0 - (ri / c).powi(2)).powi(2) } else { 0.0 };
        }
    }
    Some(Fit { c0, c1 })
}

// ---- the base ------------------------------------------------------------------

/// The base from the film just outside a frame's edges (detail pixels): the
/// most common density there, and the median colour of the pixels at it.
fn rebate_base(frame: &LinearFrame, levels: &Levels, lines: &[Line; 4]) -> Option<[f32; 3]> {
    let short = short_side(lines);
    if !short.is_finite() {
        return None;
    }
    let (near, far) = (0.01 * short + 2.0, 0.12 * short);
    let img = &frame.image;
    let stride = detail_stride(img);
    let mut found: Vec<(f32, [f32; 3])> = Vec::new();
    for y in (0..img.height).step_by(stride) {
        for x in (0..img.width).step_by(stride) {
            let p = [x as f32 + 0.5, y as f32 + 0.5];
            let out = lines.iter().map(|l| -l.inside(p)).fold(f32::NEG_INFINITY, f32::max);
            if !(near..=far).contains(&out) {
                continue;
            }
            let i = y * img.width + x;
            let l = log_density(img.data[i]);
            if levels.class(l, frame.clipped.data[i]) == Class::Film {
                found.push((l, img.data[i]));
            }
        }
    }
    if found.len() < 64 {
        return None;
    }
    base_of(&found, 32)
}

/// The base of film (log densities, and colours) around a frame: its most
/// common density, a rebate's, and the median colour at it, from at least
/// `min` pixels.
fn base_of(film: &[(f32, [f32; 3])], min: usize) -> Option<[f32; 3]> {
    let m = mode(&film.iter().map(|f| f.0).collect::<Vec<_>>())?;
    colour_at(film.iter().copied(), m, min)
}

/// The median colour of the film within [`AT_BASE`] of a density, from at
/// least `min` pixels.
fn colour_at(film: impl IntoIterator<Item = (f32, [f32; 3])>, density: f32, min: usize) -> Option<[f32; 3]> {
    let at: Vec<[f32; 3]> = film.into_iter().filter(|f| (f.0 - density).abs() <= AT_BASE).map(|f| f.1).collect();
    if at.len() < min {
        return None;
    }
    median_rgb(&at)
}

/// The step between the pixels of a detail image the base is sampled
/// from: about 1.5 Mpx of them.
fn detail_stride(img: &RgbImage) -> usize {
    ((img.width * img.height) as f32 / 1_500_000.0).sqrt().floor().max(1.0) as usize
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synth::{CaptureSpec, SyntheticFilm};

    /// A synthetic capture as a detail proxy of a capture twice its size.
    fn proxy(spec: &CaptureSpec, film: &SyntheticFilm) -> (LinearFrame, crate::synth::SynthCapture) {
        let c = spec.render(film);
        (LinearFrame::new(c.image.clone(), Some(c.clipped.clone()), 0.5), c)
    }

    /// The true corners, inset as detection insets its own, in detail pixels.
    fn inset_truth(c: &crate::synth::SynthCapture) -> [[f32; 2]; 4] {
        inset(c.corners)
    }

    fn worst_corner(d: &Detection, c: &crate::synth::SynthCapture) -> f32 {
        let found = d.corners.expect("corners").points.map(|p| [p[0] * 0.5, p[1] * 0.5]);
        found.iter().zip(inset_truth(c)).map(|(a, b)| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()).fold(0.0, f32::max)
    }

    fn assert_found(spec: CaptureSpec, aspect: f32) {
        assert_found_with(spec, aspect, true);
    }

    fn assert_found_with(spec: CaptureSpec, aspect: f32, base_in_view: bool) {
        let film = SyntheticFilm::c41();
        let (frame, truth) = proxy(&spec, &film);
        let spec = &spec;
        let d = detect(&frame, Prior { aspect: Some(aspect), size: None });
        let worst = worst_corner(&d, &truth);
        assert!(worst <= 2.0, "corners off by {worst:.2} px: {:?} vs {:?}", d.corners, truth.corners);
        assert_eq!(d.corners.unwrap().origin, CornerOrigin::Detected, "sure");
        let base = d.base.expect("a base");
        if base_in_view {
            assert!(base.iter().zip(truth.base).all(|(b, t)| (b / t - 1.0).abs() < 0.005), "{base:?} vs {:?}", truth.base);
        } else {
            // The thinnest film: the picture's deepest shadows.
            let shadow = SyntheticFilm::c41().signal([spec.n_centre - spec.n_spread; 3], spec.light);
            assert!((log_density(base) - log_density(shadow)).abs() < 0.08, "{base:?} vs {shadow:?}");
        }
    }

    #[test]
    fn a_35mm_frame_in_its_holder() {
        assert_found(CaptureSpec::mm35(1260, 900), 1.5);
    }

    #[test]
    fn a_turned_keystoned_35mm_frame() {
        assert_found(CaptureSpec { angle: 1.7, keystone: 0.015, offset: [12.0, -9.0], ..CaptureSpec::mm35(1260, 900) }, 1.5);
        assert_found(CaptureSpec { angle: -2.0, ..CaptureSpec::mm35(1260, 900) }, 1.5);
    }

    #[test]
    fn a_35mm_strip_down_the_capture_with_its_holes_in_view() {
        let spec = CaptureSpec { vertical: true, holder_mm: Some([41.0, 34.0]), px_per_mm: 900.0 / 42.0, ..CaptureSpec::mm35(900, 1260) };
        assert_found(spec, 1.5);
    }

    #[test]
    fn medium_format_frames() {
        assert_found(CaptureSpec { angle: 0.8, ..CaptureSpec::mm120(1100, 1100, [56.0, 56.0]) }, 1.0);
        assert_found(CaptureSpec { angle: -1.2, keystone: 0.01, ..CaptureSpec::mm120(1300, 1040, [69.5, 56.0]) }, 69.5 / 56.0);
    }

    #[test]
    fn a_holder_tight_on_the_frame() {
        // (A picture dark and even all along an edge would be unsure: it
        // can't be told from the rebate.)
        let spec = CaptureSpec { holder_mm: Some([36.0, 24.0]), n_centre: 0.6, ..CaptureSpec::mm35(1260, 900) };
        assert_found_with(spec, 1.5, false);
    }

    #[test]
    fn a_thin_dark_frame_with_faint_edges() {
        // Shadows 0.03 above the base, and a picture barely above that.
        let film = SyntheticFilm { lo: [0.03; 3], ..SyntheticFilm::c41() };
        let spec = CaptureSpec { n_centre: 0.05, n_spread: 0.05, ..CaptureSpec::mm35(1260, 900) };
        let (frame, truth) = proxy(&spec, &film);
        let d = detect(&frame, Prior { aspect: Some(1.5), size: None });
        assert!(worst_corner(&d, &truth) <= 2.0, "{:?} vs {:?}", d.corners, truth.corners);
    }

    #[test]
    fn a_night_frame_with_no_edge_needs_a_check() {
        let film = SyntheticFilm { lo: [0.0; 3], ..SyntheticFilm::c41() };
        let spec = CaptureSpec { n_centre: 0.0, n_spread: 0.0, ..CaptureSpec::mm35(1260, 900) };
        let (frame, truth) = proxy(&spec, &film);
        let d = detect(&frame, Prior { aspect: Some(1.5), size: None });
        assert_eq!(d.corners.expect("still corners: the film").origin, CornerOrigin::Unsure);
        let base = d.base.expect("a base");
        assert!(base.iter().zip(truth.base).all(|(b, t)| (b / t - 1.0).abs() < 0.01), "{base:?} vs {:?}", truth.base);
    }

    #[test]
    fn a_rolls_frame_size_lies_the_way_most_of_its_frames_do() {
        let sure = |w: f32, h: f32| Detection { corners: Some(Corners { points: [[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]], origin: CornerOrigin::Detected }), base: None };
        // Four sure frames, two of them wrong: one with the holes in, one the
        // other way round (a dark frame's window taken for it). Medians across
        // and down would make the frames too tall; the long and short sides'
        // hold, and the roll lies the way most of its frames do.
        let [across, down] = roll_size(&[sure(4860.0, 3200.0), sure(4900.0, 3180.0), sure(5130.0, 3640.0), sure(2490.0, 3640.0)]).unwrap();
        assert!((across / 4900.0 - 1.0).abs() < 0.01 && (down / 3210.0 - 1.0).abs() < 0.01, "{across} × {down}");
        let [across, down] = roll_size(&[sure(3200.0, 4860.0), sure(3180.0, 4900.0), sure(3640.0, 5130.0), sure(3640.0, 2490.0)]).unwrap();
        assert!((across / 3210.0 - 1.0).abs() < 0.01 && (down / 4900.0 - 1.0).abs() < 0.01, "down the capture: {across} × {down}");
    }

    #[test]
    fn a_frame_with_two_blank_edges_is_found_from_its_rolls_frame_size() {
        // A night frame whose left part has nothing on it: on its own, the
        // gap and the sliver beside it pass for the frame.
        let film = SyntheticFilm { lo: [0.0; 3], ..SyntheticFilm::c41() };
        let roll: Vec<CaptureSpec> = (0..4).map(|i| CaptureSpec { seed: 7 + i, offset: [i as f32 * 9.0 - 12.0, 4.0 - i as f32 * 3.0], ..CaptureSpec::mm35(1260, 900) }).collect();
        let night = CaptureSpec { blank: 0.4, n_centre: 0.15, n_spread: 0.15, ..roll[1].clone() };
        let prior = Prior { aspect: Some(1.5), size: None };
        let found: Vec<Detection> = roll.iter().map(|spec| detect(&proxy(spec, &film).0, prior)).collect();
        let size = roll_size(&found).expect("the roll's sure frames agree");
        let (frame, truth) = proxy(&night, &film);
        let alone = detect(&frame, prior);
        assert!(alone.needs_size(size), "{alone:?}");
        let again = detect(&frame, Prior { size: Some(size), ..prior });
        // Its blank edge is placed by the size alone: to within a work pixel.
        assert!(worst_corner(&again, &truth) <= 4.0, "{:?} vs {:?}", again.corners, truth.corners);
        assert!(!again.needs_size(size) || again.corners.unwrap().origin == CornerOrigin::Unsure);
    }

    #[test]
    fn a_frame_that_fills_the_capture_is_the_whole_capture() {
        let spec = CaptureSpec { holder_mm: None, px_per_mm: 1260.0 / 32.0, ..CaptureSpec::mm35(1260, 900) };
        let d = detect(&proxy(&spec, &SyntheticFilm::c41()).0, Prior { aspect: Some(1.5), size: None });
        assert_eq!(d.corners, None);
        assert!(d.base.is_some());
    }

    #[test]
    fn a_frame_cut_by_the_capture_keeps_the_captures_border() {
        // 34 mm of the frame's 36 across, with the rebate above and below.
        let spec = CaptureSpec { px_per_mm: 1260.0 / 34.0, ..CaptureSpec::mm35(1260, 900) };
        let (frame, truth) = proxy(&spec, &SyntheticFilm::c41());
        let d = detect(&frame, Prior { aspect: Some(1.5), size: None });
        let c = d.corners.expect("corners").points.map(|p| [p[0] * 0.5, p[1] * 0.5]);
        let inset = inset_truth(&truth);
        assert!(c.iter().all(|p| p[0] < 0.01 || p[0] > 1259.99), "the capture's sides: {c:?}");
        assert!((c[0][1] - inset[0][1]).abs() <= 2.0 && (c[2][1] - inset[2][1]).abs() <= 2.0, "the frame's top and bottom: {c:?} vs {inset:?}");
    }

    /// A 35 mm frame shot tight, with no holder: the strip fills the capture
    /// from border to border, its holes in view along the top and bottom,
    /// with the light through them left unclipped (#277).
    fn tight(width: usize) -> CaptureSpec {
        CaptureSpec { holder_mm: None, px_per_mm: width as f32 / 40.0, light: 0.9, ..CaptureSpec::mm35(width, (width as f32 * 33.0 / 40.0) as usize) }
    }

    /// A C-41 mask as dense as a real roll's under its light: 0.66 above it
    /// in mean density, where the light through the holes is far thinner
    /// than any film.
    fn dense_mask() -> SyntheticFilm {
        SyntheticFilm { base: [0.45, 0.15, 0.05], ..SyntheticFilm::c41() }
    }

    #[test]
    fn unclipped_light_through_the_holes_is_not_the_base() {
        let spec = tight(1260);
        let (frame, truth) = proxy(&spec, &dense_mask());
        let d = detect(&frame, Prior { aspect: Some(1.5), size: None });
        assert_eq!(d.corners.expect("corners").origin, CornerOrigin::Detected, "{:?}", d.corners);
        assert!(worst_corner(&d, &truth) <= 2.0, "{:?} vs {:?}", d.corners, inset_truth(&truth));
        let base = d.base.expect("a base");
        assert!(base.iter().zip(truth.base).all(|(b, t)| (b / t - 1.0).abs() < 0.005), "{base:?} vs {:?}", truth.base);
    }

    #[test]
    fn an_unsure_frame_with_film_to_the_border_keeps_its_edges_along_the_holes() {
        // A frame 3% smaller than its roll's frames: unsure. With nothing
        // around it but film to the capture's border, its top and bottom stay
        // where they were found, against the rebate and its holes; its sides,
        // against the gaps, which a picture's dark part could pass for, go to
        // the border. Not the whole capture, holes and all.
        let spec = tight(1260);
        let (frame, truth) = proxy(&spec, &dense_mask());
        // Full-resolution pixels: the capture is this proxy at twice the size.
        let roll = [36.0, 24.0].map(|mm| mm * spec.px_per_mm * 2.0 * 1.03);
        let d = detect(&frame, Prior { aspect: Some(1.5), size: Some(roll) });
        let corners = d.corners.expect("corners");
        assert_eq!(corners.origin, CornerOrigin::Unsure);
        let c = corners.points.map(|p| [p[0] * 0.5, p[1] * 0.5]);
        let inset = inset_truth(&truth);
        assert!(c.iter().all(|p| p[0] < 0.01 || p[0] > 1259.99), "the capture's sides: {c:?}");
        assert!((0..4).all(|i| (c[i][1] - inset[i][1]).abs() <= 2.0), "the frame's top and bottom: {c:?} vs {inset:?}");
    }

    #[test]
    fn a_placed_frames_base_comes_from_outside_it() {
        let film = SyntheticFilm::c41();
        let spec = CaptureSpec::mm35(1260, 900);
        let (frame, truth) = proxy(&spec, &film);
        let quad = truth.corners.map(|p| [p[0] * 2.0, p[1] * 2.0]);
        let base = base_outside(&frame, quad).expect("a base");
        assert!(base.iter().zip(truth.base).all(|(b, t)| (b / t - 1.0).abs() < 0.005), "{base:?} vs {:?}", truth.base);
    }

    #[test]
    fn the_eyedropper_tells_what_its_region_lies_on() {
        let film = SyntheticFilm::c41();
        let spec = CaptureSpec { holder_mm: Some([41.0, 34.0]), ..CaptureSpec::mm35(1260, 900) };
        let (frame, truth) = proxy(&spec, &film);
        let quad = Some(truth.corners.map(|p| [p[0] * 2.0, p[1] * 2.0]));
        // Full-resolution pixels: the capture is this proxy at twice the size.
        let at = |mm: [f32; 2]| {
            let ppm = spec.px_per_mm * 2.0;
            [1260.0 + mm[0] * ppm - 20.0, 900.0 + mm[1] * ppm - 20.0, 40.0, 40.0]
        };
        let (on, base) = sample_region(&frame, quad, at([0.0, -12.7])).unwrap();
        assert_eq!(on, Surface::Rebate);
        let base = base.expect("film there");
        assert!(base.iter().zip(truth.base).all(|(b, t)| (b / t - 1.0).abs() < 0.005), "{base:?} vs {:?}", truth.base);
        assert_eq!(sample_region(&frame, quad, at([5.0, 3.0])).unwrap().0, Surface::Image);
        // The holder shows past the strip's ends (its opening is 41 mm long).
        assert_eq!(sample_region(&frame, quad, at([20.8, 0.0])).unwrap().0, Surface::Holder);
        // A hole, 2.01 mm in from the film's edge, centred on a 4.75 mm pitch.
        assert_eq!(sample_region(&frame, quad, [1260.0 - 30.0 + 4.75 * spec.px_per_mm * 2.0, 900.0 + 14.5 * spec.px_per_mm * 2.0 - 15.0, 30.0, 30.0]).map(|s| s.0), Some(Surface::Hole));
    }

    /// The rows where a horizontal edge across a detail image of log
    /// densities `density(x, y)` is found again, at its two ends, from a
    /// coarse edge along row `coarse` with the frame below it: 720 pixels
    /// long, in 25 segments.
    fn refined_rows(density: impl Fn(usize, usize) -> f32, coarse: f32) -> Option<[f32; 2]> {
        let (w, h) = (800, 120);
        let data = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).map(|(x, y)| [10f32.powf(-density(x, y)); 3]).collect();
        let frame = LinearFrame::new(RgbImage::from_vec(w, h, data), None, 1.0);
        let levels = Levels { base: 0.3, holder: f32::INFINITY };
        let (a, b) = ([40.0, coarse], [760.0, coarse]);
        let found = refine_edge(&frame, &levels, a, b, Line::through(a, b, [400.0, 120.0]), Kind::Step, 15)?;
        Some([a[0], b[0]].map(|x| (found.d - found.n[0] * x) / found.n[1]))
    }

    /// The segment of [`refined_rows`]'s edge that column `x` lies in.
    fn segment(x: usize) -> i32 {
        ((x as f32 - 40.0 - 720.0 * 0.08) / 24.0).floor() as i32
    }

    fn assert_rows(found: Option<[f32; 2]>, row: f32) {
        let found = found.expect("the edge holds");
        assert!(found.iter().all(|y| (y - row).abs() < 0.5), "found along rows {found:?}, not {row}");
    }

    #[test]
    fn a_faint_edge_seen_in_a_third_of_its_segments_holds() {
        // #293: a picture at the base along most of the edge, a little
        // denser in every third stretch: a step in under the two fifths of
        // the segments an edge otherwise needs, but all of them on it.
        let edge = refined_rows(|x, y| if y >= 60 && segment(x).rem_euclid(3) == 0 { 0.33 } else { 0.3 }, 62.0);
        assert_rows(edge, 60.0);
    }

    #[test]
    fn of_two_lines_that_hold_about_as_well_the_inner_one_is_the_edge() {
        // #293: two steps a few pixels apart, the outer one the bigger in
        // one segment more than the inner: the crop never shows the band
        // between them.
        let edge = refined_rows(|x, y| if y < 54 { 0.3 } else if y < 60 { 0.5 } else if segment(x) % 2 == 0 { 0.57 } else { 1.0 }, 57.0);
        assert_rows(edge, 60.0);
    }

    #[test]
    fn a_line_in_the_picture_beside_the_edge_is_not_the_edge() {
        // #293: a picture line just inside the frame's edge and along it
        // (a shelf, a ledge), the bigger step in every segment, but from
        // film far denser than the rebate.
        let edge = refined_rows(|_, y| if y < 56 { 0.3 } else if y < 64 { 0.7 } else { 1.3 }, 60.0);
        assert_rows(edge, 56.0);
    }

    #[test]
    fn a_line_in_the_picture_inside_the_frames_edge_doesnt_take_its_place() {
        // #393: 30 px inside the frame's right edge, a line in the picture (a
        // wall's joint), the film between them only a little denser than
        // the rebate. Both are full steps, and either makes a frame of the
        // format's aspect: the frame's edge is the one with the rebate
        // outside it.
        let (w, h) = (1280, 960);
        let frame = [[184.0, 180.0], [1096.0, 180.0], [1096.0, 780.0], [184.0, 780.0]];
        let density = |x: usize, y: usize| match (x, y) {
            (184..1066, 180..780) => 0.9,
            (1066..1096, 180..780) => 0.5,
            _ => 0.3,
        };
        let data = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).map(|(x, y)| [10f32.powf(-density(x, y)); 3]).collect();
        let d = detect(&LinearFrame::new(RgbImage::from_vec(w, h, data), None, 1.0), Prior { aspect: Some(1.5), size: None });
        let corners = d.corners.expect("corners");
        assert_eq!(corners.origin, CornerOrigin::Detected);
        let worst = corners.points.iter().zip(inset(frame)).map(|(a, b)| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()).fold(0.0, f32::max);
        assert!(worst <= 2.0, "corners off by {worst:.1} px: {:?}", corners.points);
    }

    #[test]
    fn modes_and_aspects() {
        let v: Vec<f32> = (0..1000).map(|i| if i % 3 == 0 { 2.0 + i as f32 * 1e-4 } else { 1.0 }).collect();
        assert!((mode(&v).unwrap() - 1.0).abs() < 0.01);
        let whole = |w, h| Shown { w, h, cut_w: false, cut_h: false };
        assert!(whole(2.0, 3.0).aspect_error(1.5) < 1e-6, "either way up");
        assert!((whole(1.6, 1.0).aspect_error(1.5) - (1.6f32 / 1.5).ln()).abs() < 1e-6);
        let cut = Shown { cut_w: true, ..whole(1.2, 1.0) };
        assert_eq!(cut.aspect_error(1.5), 0.0, "cut short across");
        assert!((Shown { cut_w: true, ..whole(1.8, 1.0) }.aspect_error(1.5) - 0.2f32.ln_1p()).abs() < 1e-6, "but never longer");
    }
}
