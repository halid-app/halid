//! The roll's setup (stage 2): what one setup photographing a whole roll
//! makes the same on every capture, found from all of them at once. Pure
//! and fast: it reads only the captures' observations.
//!
//! - Its holder: plainly one, opaque, when it is on at least half the
//!   captures; then what is as dense as the holder all the way to a
//!   capture's border is the holder on every one of them.
//! - Its bounds: a line where the film starts or opens onto clear film,
//!   seen at the same place on at least half the captures, is a bound on
//!   all of them (the holder's edge, a hole row), never a frame's edge.
//! - The frame's size: the separations between lines that recur from
//!   capture to capture. A picture's lines fall anywhere, a frame's two
//!   edges a frame apart on every capture where both show, however the film
//!   was pushed along. Of the separations across and down that make the
//!   format's aspect and enough captures support, the smallest: a frame,
//!   not the frame with a rebate or a lip around it. Where only one way is
//!   supported (a holder hides the frame's ends), that one gives the other
//!   by the aspect. On a roll whose captures all show one picture, its own
//!   lines recur too, and the largest well-supported pair is the frame.
//! - Its skew: the setup's keystone and the film's bow turn a frame's
//!   opposite edges apart, the same on every capture, and two lines are a
//!   frame's pair only when they lie that way.
//! - Its margins: the film sits in a holder's channel, so the rebate
//!   between the holder and the picture is as wide on every capture. Where
//!   the captures with a pair agree on it, it places a frame whose own
//!   edge is too faint to find.
//! - Where the frames lie: from the captures with a pair of edges a frame
//!   apart, their middle and how far they stray; and, when they hardly
//!   stray, the roll's position for a capture that shows no edge.
//!
//! Lengths are in [`UNITS`](super::observe::UNITS) of a capture's short
//! side.

use serde::{Deserialize, Serialize};

use super::observe::{Candidate, Kind, Observation};
use super::place::{self, Mode};

/// Units either side of a bound line the roll counts it at, and within
/// which a capture's line is at the roll's bound.
const AT_BOUND: f32 = 3.0;
/// The least separation (units) the roll's votes count: a frame is far
/// bigger, and closer lines are a picture's or an edge's two sides.
const LEAST_SIZE: usize = 200;
/// Separations within this many units count as one, as the film's tilt
/// and a line's pixel snap vary them; and peaks of the votes nearer than
/// `PEAK_APART` are one.
const SMOOTH: usize = 2;
const PEAK_APART: usize = 10;
/// Two lines are a pair when their slopes differ by at most this: a
/// frame's opposite edges lie alike.
pub(super) const PAIR_SLOPE: f32 = 0.01;
/// The skews a roll may have (see [`Axis::skew`]), either way: a frame's
/// left and right edges turn 0.04 apart on an older holder's rolls, its top
/// and bottom 0.015. A roll has one when its votes there are at least
/// `SKEWED` times those with none.
const SKEWS: [f32; 4] = [0.01, 0.02, 0.03, 0.04];
const SKEWED: f32 = 1.5;
/// A size is supported when its votes reach this share of the captures,
/// at least `LEAST_VOTES` (but at most half the captures, so a roll of a
/// few, or of one, can tell its size from captures that agree).
const SUPPORT: f32 = 0.08;
const LEAST_VOTES: f32 = 3.0;
/// A size across and down fits the format when their ratio is within this
/// (log) of its aspect.
const FITS: f32 = 0.03;
/// An anchoring separation is at least this share of the opening between
/// the roll's bounds: a frame fills most of it.
const ANCHOR_SPAN: f32 = 0.6;
/// The roll's captures show one picture again and again when their
/// middles' densities spread (between quartiles) less than this, at the
/// median cell, over at least `REPEATS` captures. A roll of different
/// pictures spreads 0.2 or more (sevilla-repeat: one frame captured 23
/// times).
const SAME_PICTURE: f32 = 0.05;
const REPEATS: usize = 4;
/// The frames' place is told by the captures with a pair once at least
/// this many have one.
const PLACED: usize = 5;
/// A frame lies near the roll's frames when its middle is within three
/// spreads (MAD) of theirs, and at least this share of its size.
const NEAR_MIDDLE: f32 = 0.03;
/// The roll's position stands for a capture's when the frames' near ends
/// spread (MAD) at most this share of the size; and it is steady, sure
/// enough for a frame with a little support of its own, within `STEADY`.
/// The 2026 holder rolls hold their frames' ends to a few units.
const SETTLED: f32 = 0.02;
/// A capture's holder window is the roll's when its span is within this
/// share of the roll's median one, and the roll has one when at least
/// `HELD_LEAST` captures agree on it: the window is the holder's, the same
/// on every capture, where a picture's line would land anywhere.
const HELD_AGREE: f32 = 0.01;
const HELD_LEAST: usize = 5;
const STEADY: f32 = 0.004;

/// What one setup makes the same on every capture of a roll.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Setup {
    /// The format's aspect, across over down the way the frames lie on the
    /// captures (see [`along`]).
    pub(super) aspect: Option<f32>,
    /// The frame's size across and down, units.
    pub(super) size: Option<[f32; 2]>,
    /// Across and down: the bounds and the frames' place.
    pub(super) axes: [Axis; 2],
    /// The roll's holder is plainly one: it is on at least half the
    /// captures (see [`Levels::opaque`](super::classes::Levels)). A capture
    /// or two of a roll in a holder read otherwise, where a thin picture's
    /// glare lifts the holder's density.
    pub(super) opaque: bool,
}

/// The roll along one axis of its captures.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Axis {
    /// Where a bound line is seen on at least half the captures, units.
    pub(super) bounds: Vec<f32>,
    pub(super) place: Option<Place>,
    /// The median span of the captures' holder windows (see
    /// [`place::held`]), when enough of them agree on it.
    pub(super) held: Option<f32>,
    /// How much more the frames' far edge slopes than their near one: the
    /// setup's keystone and the film's bow turn a frame's opposite edges
    /// apart, the same on every capture (see [`SKEWS`]).
    pub(super) skew: f32,
    /// How far inside the holder (or the light past the film) the frames'
    /// near end and far end lie, where the roll's captures agree on it
    /// (see [`margin_of`]): the film sits in the holder's channel, so the
    /// rebate between the holder and the picture is as wide on every
    /// capture.
    pub(super) margins: [Option<f32>; 2],
}

impl Axis {
    /// A holder window of `span` is the roll's.
    pub(super) fn holds(&self, span: f32) -> bool {
        self.held
            .is_some_and(|m| (span / m - 1.0).abs() <= HELD_AGREE)
    }

    /// A holder window that shows `span` of itself, its far side past the
    /// capture's border, fits inside the roll's.
    pub(super) fn within(&self, span: f32) -> bool {
        self.held.is_some_and(|m| span <= m * (1.0 + HELD_AGREE))
    }
}

/// Where the roll's frames lie along one axis.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Place {
    /// The frames' median middle, and how far from it one may lie.
    pub(super) middle: f32,
    pub(super) reach: f32,
    /// The frames' median near end, when they spread little (see
    /// [`SETTLED`]).
    pub(super) near: Option<f32>,
    /// They hardly spread (see [`STEADY`]).
    pub(super) steady: bool,
}

/// The axis the strip runs along on captures of `extent` (0 across, 1
/// down): the capture's long side, as a strip is photographed.
pub(super) fn along(extent: [f32; 2]) -> usize {
    usize::from(extent[1] > extent[0])
}

/// How far (units) a line may lie from where a frame of length `size`
/// puts its edge: this share of it, at least `LEAST_TOLERANCE`. The film's
/// tilt and a frame's keystone move an edge's crossing of the middle by a
/// few units.
const TOLERANCE: f32 = 0.008;
const LEAST_TOLERANCE: f32 = 3.0;

pub(super) fn tolerance(size: f32) -> f32 {
    (TOLERANCE * size).max(LEAST_TOLERANCE)
}

impl Setup {
    /// The setup of a roll from its captures' observations, in a format of
    /// `aspect` (width over height in a horizontal strip, FR-LIB-04). A
    /// lone capture is a roll of one.
    pub fn solve<'a>(
        observations: impl IntoIterator<Item = &'a Observation>,
        aspect: Option<f32>,
    ) -> Self {
        let caps: Vec<&Observation> = observations.into_iter().collect();
        let opaque = caps.iter().filter(|c| c.opaque).count() * 2 >= caps.len().max(1);
        let read: Vec<Observation> = caps.iter().map(|c| c.in_roll(opaque)).collect();
        let caps: Vec<&Observation> = read.iter().collect();
        let Some(first) = caps.first() else {
            return Self {
                aspect,
                ..Self::default()
            };
        };
        let extent = first.extent;
        let along = along(extent);
        let aspect = aspect.map(|a| if along == 0 { a } else { 1.0 / a });
        let mut setup = Self {
            aspect,
            size: None,
            axes: [0, 1].map(|axis| Axis {
                bounds: roll_bounds(&caps, axis, extent[axis]),
                place: None,
                held: None,
                skew: 0.0,
                margins: [None; 2],
            }),
            opaque,
        };
        for axis in 0..2 {
            let spans: Vec<f32> = caps
                .iter()
                .filter_map(|c| match place::held(c, &setup, axis)? {
                    place::Held::Window(b) => Some(b.span()),
                    place::Held::PastBorder(_) => None,
                })
                .collect();
            setup.axes[axis].held = held_of(&spans);
        }
        let n = caps.len() as f32;
        let least = (SUPPORT * n).max(LEAST_VOTES).min(0.5 * n);
        // A peak needs a capture's worth of votes, or half a lone one's.
        let peaks = [0, 1].map(|axis| {
            let (skew, peaks) = skewed(&caps, &setup, axis, extent[axis], least.min(1.0));
            setup.axes[axis].skew = skew;
            peaks
        });
        let spans = [0, 1].map(|axis| span(&setup.axes[axis].bounds, extent[axis]));
        setup.size = aspect.and_then(|aspect| {
            choose(&peaks, spans, aspect, least, Pictures::of(&caps), 1 - along)
        });
        if let Some(size) = setup.size {
            for axis in 0..2 {
                let nears: Vec<f32> = caps
                    .iter()
                    .filter_map(|c| place::strong(c, &setup, axis, size[axis]))
                    .filter(|p| p.mode == Mode::Pair)
                    .map(|p| p.ends[0].at)
                    .collect();
                setup.axes[axis].place = place_of(&nears, size[axis]);
                let margins: Vec<[Option<f32>; 2]> = caps
                    .iter()
                    .filter_map(|c| place::margins(c, &setup, axis, size[axis]))
                    .collect();
                setup.axes[axis].margins =
                    [0, 1].map(|end| margin_of(margins.iter().filter_map(|m| m[end]), size[axis]));
            }
        }
        setup
    }

    /// The capture's line is at one of the roll's bounds.
    pub(super) fn at_bound(&self, axis: usize, line: &Candidate) -> bool {
        self.axes[axis]
            .bounds
            .iter()
            .any(|b| (line.at - b).abs() <= AT_BOUND)
    }

    /// A capture's lines along `axis` that may be a frame's edge: its own
    /// lines with film either side, away from the roll's bounds.
    pub(super) fn eligible<'a>(
        &'a self,
        obs: &'a Observation,
        axis: usize,
    ) -> impl Iterator<Item = &'a Candidate> {
        obs.main(axis)
            .filter(move |l| l.kind == Kind::Film && !self.at_bound(axis, l))
    }
}

/// Where a bound line (one of a capture's own) is seen at the same place on
/// at least half the captures: each run of such positions, at its most
/// seen.
fn roll_bounds(caps: &[&Observation], axis: usize, extent: f32) -> Vec<f32> {
    let e = extent.round().max(0.0) as usize;
    let mut seen = vec![0usize; e + 1];
    let reach = AT_BOUND as i64;
    for c in caps {
        let mut marked = vec![false; e + 1];
        for l in c.main(axis).filter(|l| l.kind.bounds()) {
            let x = l.at.round() as i64;
            for q in x - reach..=x + reach {
                if (0..=e as i64).contains(&q) {
                    marked[q as usize] = true;
                }
            }
        }
        for (s, m) in seen.iter_mut().zip(marked) {
            *s += usize::from(m);
        }
    }
    let half = |s: usize| s * 2 >= caps.len();
    let mut out = Vec::new();
    let mut i = 0;
    while i <= e {
        if half(seen[i]) {
            let start = i;
            while i <= e && half(seen[i]) {
                i += 1;
            }
            let most = (start..i).max_by_key(|&j| (seen[j], std::cmp::Reverse(j)));
            out.extend(most.map(|j| j as f32));
        } else {
            i += 1;
        }
    }
    out
}

/// The opening between the roll's innermost bounds in the outer three
/// tenths each side (units), the capture's border where there are none.
fn span(bounds: &[f32], extent: f32) -> f32 {
    let lo = bounds
        .iter()
        .copied()
        .filter(|&b| b < 0.3 * extent)
        .fold(0.0, f32::max);
    let hi = bounds
        .iter()
        .copied()
        .filter(|&b| b > 0.7 * extent)
        .fold(extent, f32::min);
    hi - lo
}

/// The roll's votes for each separation (whole units) along `axis`: per
/// capture, its best pair of eligible lines within [`SMOOTH`] of that far
/// apart (the product of their weights), summed over the captures. A
/// capture votes once near a separation, however its lines snap.
fn votes(caps: &[&Observation], setup: &Setup, axis: usize, extent: f32, skew: f32) -> Vec<f32> {
    let len = extent.round().max(0.0) as usize;
    let mut sum = vec![0f32; len + 1];
    for c in caps {
        let lines: Vec<&Candidate> = setup.eligible(c, axis).collect();
        let mut best = vec![0f32; len + 1];
        for a in &lines {
            for b in &lines {
                if b.at <= a.at || !paired(a, b, skew) {
                    continue;
                }
                let sep = (b.at - a.at).round() as usize;
                for v in best
                    .iter_mut()
                    .take((sep + SMOOTH).min(len) + 1)
                    .skip(sep.saturating_sub(SMOOTH))
                {
                    *v = v.max(a.weight() * b.weight());
                }
            }
        }
        for (s, b) in sum.iter_mut().zip(best) {
            *s += b;
        }
    }
    sum
}

/// Two lines, `b` the further along, lie as a frame's opposite edges do on
/// a roll of `skew`.
pub(super) fn paired(a: &Candidate, b: &Candidate, skew: f32) -> bool {
    (b.slope - a.slope - skew).abs() <= PAIR_SLOPE + 1e-6
}

/// The roll's skew along `axis` and the peaks of its votes at it: of
/// [`SKEWS`], the one whose best peak has the most votes, none unless it
/// has [`SKEWED`] times the votes of no skew.
fn skewed(
    caps: &[&Observation],
    setup: &Setup,
    axis: usize,
    extent: f32,
    least: f32,
) -> (f32, Vec<Peak>) {
    let at = |skew: f32| peaks(&votes(caps, setup, axis, extent, skew), least);
    let best = |p: &[Peak]| p.first().map_or(0.0, |p| p.1);
    let plain = at(0.0);
    let most = SKEWS
        .iter()
        .flat_map(|&s| [s, -s])
        .map(|s| (s, at(s)))
        .max_by(|a, b| best(&a.1).total_cmp(&best(&b.1)));
    match most {
        Some((skew, peaks)) if best(&peaks) >= SKEWED * best(&plain) => (skew, peaks),
        _ => (0.0, plain),
    }
}

/// A separation the votes peak at, and its votes.
type Peak = (usize, f32);

/// The votes' peaks from [`LEAST_SIZE`] up with at least `least` votes, the
/// most voted first, none within [`PEAK_APART`] of a bigger one.
fn peaks(votes: &[f32], least: f32) -> Vec<Peak> {
    let mut idx: Vec<usize> = (LEAST_SIZE..votes.len())
        .filter(|&i| {
            let l = i.checked_sub(1).map_or(f32::MIN, |j| votes[j]);
            let r = votes.get(i + 1).copied().unwrap_or(f32::MIN);
            votes[i] >= least && votes[i] >= l && votes[i] >= r
        })
        .collect();
    idx.sort_by(|a, b| votes[*b].total_cmp(&votes[*a]).then(a.cmp(b)));
    let mut out: Vec<Peak> = Vec::new();
    for i in idx {
        if out.iter().all(|o| o.0.abs_diff(i) >= PEAK_APART) {
            out.push((i, votes[i]));
        }
    }
    out
}

/// What a roll's captures show, as the votes on its frame size see it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pictures {
    /// Different pictures: only the frame's edges recur.
    Different,
    /// One picture again and again (see [`SAME_PICTURE`]): its own lines
    /// recur as the frame's edges do.
    Repeated,
    /// A lone capture: nothing recurs, and its own lines' support is all
    /// there is to go by.
    Lone,
}

impl Pictures {
    fn of(caps: &[&Observation]) -> Self {
        match caps.len() {
            1 => Pictures::Lone,
            _ if repeated(caps) => Pictures::Repeated,
            _ => Pictures::Different,
        }
    }
}

/// Whether the roll's captures show one picture again and again (see
/// [`SAME_PICTURE`]).
fn repeated(caps: &[&Observation]) -> bool {
    if caps.len() < REPEATS {
        return false;
    }
    let cells = caps.iter().map(|c| c.middle.len()).min().unwrap_or(0);
    let mut spreads: Vec<f32> = (0..cells)
        .map(|i| {
            let mut v: Vec<f32> = caps.iter().map(|c| c.middle[i]).collect();
            v.sort_by(f32::total_cmp);
            let q = |p: f32| v[((v.len() - 1) as f32 * p).round() as usize];
            q(0.75) - q(0.25)
        })
        .collect();
    crate::image::median_in_place(&mut spreads).is_some_and(|m| m < SAME_PICTURE)
}

/// The frame's size across and down (units) from the peaks of the roll's
/// votes on each axis, the openings between its bounds (`spans`), the
/// format's `aspect` (across over down), the least votes a supported size
/// has, what the captures show, and the axis across the strip (`across`),
/// where a frame's top and bottom usually both show.
fn choose(
    peaks: &[Vec<Peak>; 2],
    spans: [f32; 2],
    aspect: f32,
    least: f32,
    pictures: Pictures,
    across: usize,
) -> Option<[f32; 2]> {
    let (px, py) = (&peaks[0], &peaks[1]);
    // Fits are compared smallest first (by area, then across).
    let mut fits: Vec<(Peak, Peak)> = px
        .iter()
        .flat_map(|&x| py.iter().map(move |&y| (x, y)))
        .filter(|(x, y)| ((x.0 as f32 / y.0 as f32) / aspect).ln().abs() <= FITS)
        .collect();
    fits.sort_by_key(|(x, y)| (x.0 * y.0, x.0));
    let size = |(x, y): (Peak, Peak)| [x.0 as f32, y.0 as f32];
    let supported = |(x, y): &&(Peak, Peak)| x.1 >= least && y.1 >= least;
    // The most supported pair, the smallest of those alike (`max_by` takes
    // the last of equals: `fits` reversed).
    let most = |fits: &[(Peak, Peak)]| {
        fits.iter()
            .rev()
            .filter(supported)
            .max_by(|a, b| (a.0 .1 * a.1 .1).total_cmp(&(b.0 .1 * b.1 .1)))
            .copied()
    };
    match pictures {
        Pictures::Different => {
            if let Some(&fit) = fits.iter().find(supported) {
                return Some(size(fit));
            }
        }
        // The picture's lines recur as much as the frame's edges, and lie
        // inside them: the most supported pair, the largest of those alike.
        // Recurring, they can't anchor a size.
        Pictures::Repeated => {
            return fits
                .iter()
                .filter(supported)
                .max_by(|a, b| (a.0 .1 * a.1 .1).total_cmp(&(b.0 .1 * b.1 .1)))
                .map(|&f| size(f));
        }
        Pictures::Lone => {
            if let Some(fit) = most(&fits) {
                return Some(size(fit));
            }
        }
    }
    // One axis anchors the other: the smallest supported separation that
    // fills most of the opening (alone, the best supported of those, then
    // the smallest), and the other by the aspect, or the peak there within
    // the fit of it.
    for axis in [across, 1 - across] {
        let anchors = peaks[axis]
            .iter()
            .filter(|p| p.1 >= least && p.0 as f32 >= ANCHOR_SPAN * spans[axis]);
        let anchor = match pictures {
            Pictures::Lone => anchors
                .max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)))
                .map(|p| p.0),
            Pictures::Different | Pictures::Repeated => anchors.min_by_key(|p| p.0).map(|p| p.0),
        };
        let Some(anchor) = anchor else {
            continue;
        };
        let other = match axis {
            0 => anchor as f32 / aspect,
            _ => anchor as f32 * aspect,
        };
        let partner = peaks[1 - axis]
            .iter()
            .filter(|p| (p.0 as f32 / other - 1.0).abs() <= FITS)
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map_or(other, |p| p.0 as f32);
        let mut s = [0.0; 2];
        s[axis] = anchor as f32;
        s[1 - axis] = partner;
        return Some(s);
    }
    None
}

/// The roll's holder window along an axis: the median span of its
/// captures' (see [`place::held`]), when at least [`HELD_LEAST`] of them are
/// within [`HELD_AGREE`] of it.
fn held_of(spans: &[f32]) -> Option<f32> {
    let m = crate::image::median_in_place(&mut spans.to_vec())?;
    let agree = spans
        .iter()
        .filter(|s| (*s / m - 1.0).abs() <= HELD_AGREE)
        .count();
    (agree >= HELD_LEAST).then_some(m)
}

/// The roll's margin at one end of an axis, from its captures' (`margins`,
/// see [`place::margins`]): their median, when at least [`PLACED`] of them
/// show one and they spread (MAD) no wider than a line may lie from a
/// frame's edge.
fn margin_of(margins: impl Iterator<Item = f32>, size: f32) -> Option<f32> {
    let v: Vec<f32> = margins.collect();
    if v.len() < PLACED {
        return None;
    }
    let median = |v: &[f32]| crate::image::median_in_place(&mut v.to_vec());
    let m = median(&v)?;
    let spread = 1.4826 * median(&v.iter().map(|x| (x - m).abs()).collect::<Vec<_>>())?;
    (spread <= tolerance(size)).then_some(m)
}

/// Where the roll's frames lie along one axis, from the near ends of the
/// captures that place theirs by a pair, once there are enough.
fn place_of(nears: &[f32], size: f32) -> Option<Place> {
    if nears.len() < PLACED {
        return None;
    }
    let median = |v: &[f32]| crate::image::median_in_place(&mut v.to_vec());
    let mad = |v: &[f32]| {
        let m = median(v)?;
        Some(1.4826 * median(&v.iter().map(|x| (x - m).abs()).collect::<Vec<_>>())?)
    };
    let middles: Vec<f32> = nears.iter().map(|x| x + size / 2.0).collect();
    let spread = mad(nears)?;
    Some(Place {
        middle: median(&middles)?,
        reach: (3.0 * mad(&middles)?).max(NEAR_MIDDLE * size),
        near: (spread <= SETTLED * size).then(|| median(nears)).flatten(),
        steady: spread <= STEADY * size,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rolls_margin_is_its_captures_when_they_agree() {
        let near = [18.0, 16.0, 18.0, 20.0, 18.0, 16.0];
        assert_eq!(margin_of(near.into_iter(), 780.0), Some(18.0));
        // Too few captures, or margins that stray as the film is pushed
        // along.
        assert_eq!(margin_of(near.into_iter().take(4), 780.0), None);
        let strays = [10.0, 60.0, 35.0, 90.0, 20.0, 75.0];
        assert_eq!(margin_of(strays.into_iter(), 780.0), None);
    }
}
