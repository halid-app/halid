//! Place (stage 3): a capture's frame, in its roll's setup. Each axis on
//! its own, the frame's two ends from the capture's lines and bounds:
//!
//! ```text
//! pair     two of its lines a frame apart
//! fills    the frame is at least as big as the opening between its
//!          bounds: it fills it, its ends hidden past them
//! margin   no pair, and the roll's frames lie a steady distance inside
//!          the holder: its ends that far inside the capture's holder
//! single   one line, the far end hidden at a bound, where the roll's
//!          frames lie
//! roll     no line where a frame could be: the roll's position, when its
//!          frames hardly stray
//! window   no frame size: the opening between the bounds
//! ```
//!
//! A single or roll placement is looked at again: lines too weak to count
//! on their own, where the frame's ends would be, make a pair or a single.
//!
//! Then each end that shows is found again at detail size by
//! [`refine_edge`], within the placement's tolerance of where it was put,
//! and keeps that place where refinement can't find it. An end the holder
//! or light hides is where the film starts, inside the holder's lip. The
//! crop is the format's aspect inside what shows ([`crop`](super::crop)),
//! each side moved in past what isn't picture ([`rim`](super::rim)), and
//! off the holder and light where they reach in over it
//! ([`mask`](super::mask)).
//!
//! Detection is sure of a frame when both axes are placed by a pair, or by
//! the roll's margins with an end of its own found there, or
//! fill an opening the holder, light or the capture's border makes, or lie
//! at a steady roll's position with a little support of their own. A
//! single end can be a line in the picture, so it is unsure.

use super::classes::Levels;
use super::crop::{self, Bound};
use super::lines::{capture_lines, corners_of, short_side, sides_of, Line};
use super::mask::Mask;
use super::observe::{Candidate, Kind, Observation, UNITS};
use super::refine::{refine_edge, Edge, LIP};
use super::rim;
use super::setup::{paired, tolerance, Setup};
use super::sides::Sides;
use super::Detection;
use crate::geometry::{CornerOrigin, Corners};
use crate::pipeline::LinearFrame;

/// A capture's bound lines are looked for in this share of it from each
/// side: a holder's window, a hole row, the film's edge.
const OUTER: f32 = 0.3;
/// Bound lines this close (units) are one edge, seen twice a little turned.
const SAME_BOUND: f32 = 6.0;
/// A line places a single end when at least this share of its stripes
/// support it.
const SINGLE: f32 = 0.6;
/// A single end is placed without the roll's frames to go by when at
/// least this share of the frame lies inside the bounds.
const OVERLAP: f32 = 0.85;
/// The look again takes a weak line at a predicted end with this support;
/// a roll placement is supported by one with `SUPPORTED`.
const AGAIN: f32 = 0.5;
const SUPPORTED: f32 = 0.3;
/// A frame filling the holder's window both ways is sure when the window's
/// aspect is within this share of the format's: an older holder's opening
/// is a little bigger than its format.
const HELD_SHAPE: f32 = 0.10;

/// How a frame was placed along one axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mode {
    Pair,
    Fills,
    Single,
    Roll {
        supported: bool,
    },
    /// Its ends lie the roll's margins inside the holder (see
    /// [`Axis::margins`](super::setup::Axis)), a frame apart.
    Margin,
    /// It fills the holder's window: the opening between two holder lines,
    /// the picture reaching both, as wide as the roll's such openings.
    Held,
    Window,
}

/// One end of a frame along an axis: where it crosses the middle of the
/// capture (units), its slope, and which way the density steps across it.
#[derive(Clone, Copy, Debug)]
pub(super) struct End {
    pub(super) at: f32,
    pub(super) slope: f32,
    pub(super) denser_inside: bool,
}

impl End {
    fn of(line: &Candidate) -> Self {
        Self {
            at: line.at,
            slope: line.slope,
            denser_inside: line.denser_inside,
        }
    }

    fn predicted(at: f32, slope: f32) -> Self {
        Self {
            at,
            slope,
            denser_inside: true,
        }
    }
}

/// A frame placed along one axis: its near end and its far.
#[derive(Clone, Copy, Debug)]
pub(super) struct Placed {
    pub(super) mode: Mode,
    pub(super) ends: [End; 2],
}

/// What bounds what shows of a frame at one end of an axis.
#[derive(Clone, Copy, Debug)]
pub(super) enum Limit {
    /// The capture's border.
    Border,
    /// A line the frame can't show past: one of [`Kind::bounds`]'s, or a
    /// line at the roll's bound.
    Line { end: End, kind: Kind },
}

impl Limit {
    /// The holder, light or the border: a frame filling the opening it
    /// makes is plainly cut by it.
    fn physical(self) -> bool {
        match self {
            Limit::Border => true,
            Limit::Line { kind, .. } => match kind {
                Kind::Holder | Kind::Light => true,
                Kind::Clear | Kind::Film => false,
            },
        }
    }
}

/// A capture's bounds along one axis: the innermost bound line in its outer
/// [`OUTER`] each side, or its border.
#[derive(Clone, Copy, Debug)]
pub(super) struct Bounds {
    lo: (f32, Limit),
    hi: (f32, Limit),
}

impl Bounds {
    fn of(obs: &Observation, setup: &Setup, axis: usize) -> Self {
        let lip = LIP * UNITS;
        let holders: Vec<f32> = obs
            .main(axis)
            .filter(|l| l.bounding() == Kind::Holder)
            .map(|l| l.at)
            .collect();
        Self::by(obs, axis, |l| match l.bounding() {
            Kind::Holder | Kind::Light => true,
            // Clear film is the geometry's where it recurs at the roll's
            // bound, or lies just inside the holder, a sliver of rebate
            // past its lip; elsewhere it could be the picture's.
            Kind::Clear => {
                setup.at_bound(axis, l) || holders.iter().any(|h| (l.at - h).abs() <= lip)
            }
            Kind::Film => setup.at_bound(axis, l),
        })
    }

    /// Where the film is cut off: the holder, light, or the border. With
    /// no frame size to go by, a line onto clear film could be the
    /// picture's.
    fn physical(obs: &Observation, axis: usize) -> Self {
        Self::by(obs, axis, |l| {
            matches!(l.bounding(), Kind::Holder | Kind::Light)
        })
    }

    /// The bounds by the lines `bounds` takes.
    fn by(obs: &Observation, axis: usize, bounds: impl Fn(&Candidate) -> bool) -> Self {
        let e = obs.extent[axis];
        // The holder's edge bounds as a line does where it makes none.
        let holder = [false, true].map(|far| obs.holder(axis, far));
        let lines: Vec<&Candidate> = obs
            .main(axis)
            .chain(holder.iter().flatten())
            .filter(|l| bounds(l))
            .collect();
        // The innermost bound line on a side; of the lines within
        // `SAME_BOUND` of it, one edge seen a little turned, the best
        // supported.
        let side = |outer: &dyn Fn(f32) -> bool, inner: &dyn Fn(f32, f32) -> bool, border: f32| {
            let on: Vec<&&Candidate> = lines.iter().filter(|l| outer(l.at)).collect();
            let Some(innermost) = on
                .iter()
                .map(|l| l.at)
                .reduce(|a, b| if inner(b, a) { b } else { a })
            else {
                return (border, Limit::Border);
            };
            let l = on
                .iter()
                .filter(|l| (l.at - innermost).abs() <= SAME_BOUND)
                .max_by(|a, b| a.support.total_cmp(&b.support))
                .expect("the innermost");
            (
                l.at,
                Limit::Line {
                    end: End::of(l),
                    kind: l.bounding(),
                },
            )
        };
        Bounds {
            lo: side(&|at| at < OUTER * e, &|a, b| a > b, 0.0),
            hi: side(&|at| at > (1.0 - OUTER) * e, &|a, b| a < b, e),
        }
    }

    pub(super) fn span(&self) -> f32 {
        self.hi.0 - self.lo.0
    }

    /// The slope of the bounds, a line's, or the mean of the two.
    fn slope(&self) -> f32 {
        let s = |l: Limit| match l {
            Limit::Border => None,
            Limit::Line { end, .. } => Some(end.slope),
        };
        match (s(self.lo.1), s(self.hi.1)) {
            (Some(a), Some(b)) => (a + b) / 2.0,
            (Some(a), None) | (None, Some(a)) => a,
            (None, None) => 0.0,
        }
    }
}

/// A frame of length `size` placed along `axis` by the capture's own lines
/// and bounds alone, when they place it: a pair, or the opening it fills.
pub(super) fn strong(obs: &Observation, setup: &Setup, axis: usize, size: f32) -> Option<Placed> {
    strong_in(obs, setup, axis, size, &Bounds::of(obs, setup, axis))
}

fn strong_in(
    obs: &Observation,
    setup: &Setup,
    axis: usize,
    size: f32,
    bounds: &Bounds,
) -> Option<Placed> {
    let tol = tolerance(size);
    let lines: Vec<&Candidate> = setup.eligible(obs, axis).collect();
    let pair = lines
        .iter()
        .flat_map(|a| lines.iter().map(move |b| (a, b)))
        .filter(|(a, b)| {
            b.at > a.at
                && paired(a, b, setup.axes[axis].skew)
                && ((b.at - a.at) - size).abs() <= tol
        })
        .max_by(|x, y| (x.0.support + x.1.support).total_cmp(&(y.0.support + y.1.support)));
    if let Some((a, b)) = pair {
        return Some(Placed {
            mode: Mode::Pair,
            ends: [End::of(a), End::of(b)],
        });
    }
    // Only the holder, light or the border cut the film off: a line onto
    // clear film inside a picture makes no opening a frame fills.
    let physical = bounds.lo.1.physical() && bounds.hi.1.physical();
    (physical && bounds.span() <= size + tol).then(|| {
        let middle = (bounds.lo.0 + bounds.hi.0) / 2.0;
        let slope = bounds.slope();
        Placed {
            mode: Mode::Fills,
            ends: [
                End::predicted(middle - size / 2.0, slope),
                End::predicted(middle + size / 2.0, slope),
            ],
        }
    })
}

/// How far inside the holder or the light a capture's frame lies at its
/// near and far end along `axis`, where a pair of its lines places it and
/// the holder or light shows there.
pub(super) fn margins(
    obs: &Observation,
    setup: &Setup,
    axis: usize,
    size: f32,
) -> Option<[Option<f32>; 2]> {
    let p = strong(obs, setup, axis, size).filter(|p| p.mode == Mode::Pair)?;
    let b = Bounds::physical(obs, axis);
    let line = |l: Limit| matches!(l, Limit::Line { .. });
    Some([
        line(b.lo.1).then(|| p.ends[0].at - b.lo.0),
        line(b.hi.1).then(|| b.hi.0 - p.ends[1].at),
    ])
}

/// A frame with no pair, by the roll's margins inside the capture's holder
/// or light, when they put its two ends a frame apart.
fn by_margins(obs: &Observation, setup: &Setup, axis: usize, size: f32) -> Option<Placed> {
    let b = Bounds::physical(obs, axis);
    let [lo, hi] = setup.axes[axis].margins;
    let at = |l: (f32, Limit), m: Option<f32>, inwards: f32| match l.1 {
        Limit::Line { .. } => m.map(|m| l.0 + inwards * m),
        Limit::Border => None,
    };
    let slope = b.slope();
    let placed = |near: f32| Placed {
        mode: Mode::Margin,
        ends: [
            End::predicted(near, slope),
            End::predicted(near + size, slope),
        ],
    };
    match (at(b.lo, lo, 1.0), at(b.hi, hi, -1.0)) {
        (Some(near), Some(far)) if ((far - near) - size).abs() <= tolerance(size) => {
            Some(placed((near + far - size) / 2.0))
        }
        _ => None,
    }
}

/// The frame placed along `axis`, every way there is (see the module's doc).
pub(super) fn coarse(obs: &Observation, setup: &Setup, axis: usize) -> (Placed, Bounds) {
    // Only where the roll's frames don't show their own edges: elsewhere a
    // frame with none in view is a night frame, not one the holder hides.
    let held = held(obs, setup, axis)
        .filter(|_| setup.axes[axis].place.is_none())
        .and_then(|h| h.of_roll(setup, axis));
    let placed = match setup.size.map(|s| s[axis]) {
        Some(size) => {
            let bounds = Bounds::of(obs, setup, axis);
            let p = strong_in(obs, setup, axis, size, &bounds)
                .or_else(|| by_margins(obs, setup, axis, size))
                .unwrap_or_else(|| {
                    look_again(
                        obs,
                        setup,
                        axis,
                        size,
                        weak(obs, setup, axis, size, &bounds),
                    )
                });
            (p, bounds)
        }
        None => {
            let bounds = Bounds::physical(obs, axis);
            (window(&bounds), bounds)
        }
    };
    match held {
        // A frame not placed by its own two edges, in a window the roll's
        // holder makes: it fills it.
        Some(bounds) if placed.0.mode != Mode::Pair => (
            Placed {
                mode: Mode::Held,
                ..window(&bounds)
            },
            bounds,
        ),
        _ => placed,
    }
}

/// A capture's holder window along `axis`: the opening between its
/// innermost holder lines, with the picture reaching both. Inside a holder
/// line only its lip may lie, within [`LIP`] of the short side: the lip
/// reads as film, and its edges, or a sliver of rebate past it, make lines
/// that move with the picture from capture to capture, where the holder's
/// own don't. Refinement finds the lip's inner edge (`Edge::Holder`). One
/// side may be the capture's border, the window going on past it.
pub(super) fn held(obs: &Observation, setup: &Setup, axis: usize) -> Option<Held> {
    let lip = LIP * UNITS;
    let holders = Bounds::by(obs, axis, |l| l.bounding() == Kind::Holder);
    let bounds = Bounds::of(obs, setup, axis);
    let line = |l: Limit| matches!(l, Limit::Line { .. });
    let sides = usize::from(line(holders.lo.1)) + usize::from(line(holders.hi.1));
    // Nothing bounds the opening further in than the lip, no light (the
    // holes, the film's edge) is there, and no clear film lies inside it:
    // the picture reaches the holder.
    let lit = |l: Limit| {
        matches!(
            l,
            Limit::Line {
                kind: Kind::Light,
                ..
            }
        )
    };
    let lipped = bounds.lo.0 - holders.lo.0 <= lip
        && holders.hi.0 - bounds.hi.0 <= lip
        && !lit(bounds.lo.1)
        && !lit(bounds.hi.1);
    let clear_inside = obs
        .main(axis)
        .any(|l| l.kind == Kind::Clear && l.at > holders.lo.0 + lip && l.at < holders.hi.0 - lip);
    match sides {
        2 if lipped && !clear_inside => Some(Held::Window(holders)),
        1 if lipped && !clear_inside => Some(Held::PastBorder(holders)),
        _ => None,
    }
}

/// A capture's holder window (see [`held`]).
#[derive(Clone, Copy, Debug)]
pub(super) enum Held {
    /// The holder both sides.
    Window(Bounds),
    /// The holder one side, the capture's border the other.
    PastBorder(Bounds),
}

impl Held {
    /// The roll's holder window, as it shows on this capture: two-sided,
    /// as wide as the roll's; one-sided, no wider, its far side past the
    /// border.
    fn of_roll(self, setup: &Setup, axis: usize) -> Option<Bounds> {
        let roll = &setup.axes[axis];
        match self {
            Held::Window(b) => roll.holds(b.span()).then_some(b),
            Held::PastBorder(b) => roll.within(b.span()).then_some(b),
        }
    }
}

fn window(bounds: &Bounds) -> Placed {
    let slope = bounds.slope();
    Placed {
        mode: Mode::Window,
        ends: [
            End::predicted(bounds.lo.0, slope),
            End::predicted(bounds.hi.0, slope),
        ],
    }
}

/// A frame with no pair: one end at a line, the far end hidden at a bound,
/// where the roll's frames lie (or, without them, most of it inside the
/// bounds); else the roll's position; else the window.
fn weak(obs: &Observation, setup: &Setup, axis: usize, size: f32, bounds: &Bounds) -> Placed {
    let tol = tolerance(size);
    // Each with its line's weight.
    let mut hypotheses: Vec<(Placed, f32)> = Vec::new();
    for l in setup.eligible(obs, axis).filter(|l| l.support >= SINGLE) {
        // The line the near end, the far end hidden at the far bound; or
        // the far end, the near one hidden.
        if l.at + size >= bounds.hi.0 - tol {
            hypotheses.push((
                Placed {
                    mode: Mode::Single,
                    ends: [End::of(l), End::predicted(l.at + size, l.slope)],
                },
                l.weight(),
            ));
        }
        if l.at - size <= bounds.lo.0 + tol {
            hypotheses.push((
                Placed {
                    mode: Mode::Single,
                    ends: [End::predicted(l.at - size, l.slope), End::of(l)],
                },
                l.weight(),
            ));
        }
    }
    let near = |p: &Placed| p.ends[0].at;
    let place = setup.axes[axis].place;
    let chosen = match place {
        // Nearest the roll's frames.
        Some(place) => {
            let off = |p: &Placed| (near(p) + size / 2.0 - place.middle).abs();
            hypotheses
                .iter()
                .filter(|(p, _)| off(p) <= place.reach)
                .min_by(|a, b| off(&a.0).total_cmp(&off(&b.0)))
        }
        // Without them, of those mostly inside the bounds, the best
        // supported line, then the most inside.
        None => {
            let inside = |p: &Placed| {
                ((near(p) + size).min(bounds.hi.0) - near(p).max(bounds.lo.0)).max(0.0)
            };
            hypotheses
                .iter()
                .filter(|(p, _)| inside(p) >= OVERLAP * size)
                .max_by(|a, b| {
                    a.1.total_cmp(&b.1)
                        .then(inside(&a.0).total_cmp(&inside(&b.0)))
                })
        }
    };
    if let Some((p, _)) = chosen {
        return *p;
    }
    match place.and_then(|p| p.near) {
        Some(at) => Placed {
            mode: Mode::Roll { supported: false },
            ends: [End::predicted(at, 0.0), End::predicted(at + size, 0.0)],
        },
        None => window(bounds),
    }
}

/// A single or roll placement looked at again with the capture's weak lines
/// too: a pair where both ends have one, a single where one has.
fn look_again(obs: &Observation, setup: &Setup, axis: usize, size: f32, p: Placed) -> Placed {
    if !matches!(p.mode, Mode::Single | Mode::Roll { .. }) {
        return p;
    }
    let tol = tolerance(size);
    let near = |at: f32, least: f32| {
        obs.lines[axis]
            .iter()
            .filter(|l| {
                l.support >= least
                    && matches!(l.kind, Kind::Film | Kind::Clear)
                    && !setup.at_bound(axis, l)
                    && (l.at - at).abs() <= tol
            })
            .max_by(|a, b| a.support.total_cmp(&b.support))
    };
    let [a, b] = [p.ends[0].at, p.ends[1].at];
    match (near(a, AGAIN), near(b, AGAIN)) {
        (Some(x), Some(y)) if ((y.at - x.at) - size).abs() <= tol => Placed {
            mode: Mode::Pair,
            ends: [End::of(x), End::of(y)],
        },
        (Some(x), Some(y)) if x.support < y.support => Placed {
            mode: Mode::Single,
            ends: [End::predicted(y.at - size, y.slope), End::of(y)],
        },
        (Some(x), _) => Placed {
            mode: Mode::Single,
            ends: [End::of(x), End::predicted(x.at + size, x.slope)],
        },
        (None, Some(y)) => Placed {
            mode: Mode::Single,
            ends: [End::predicted(y.at - size, y.slope), End::of(y)],
        },
        (None, None) => match p.mode {
            Mode::Roll { .. } => Placed {
                mode: Mode::Roll {
                    supported: near(a, SUPPORTED).is_some() || near(b, SUPPORTED).is_some(),
                },
                ..p
            },
            _ => p,
        },
    }
}

/// Detection is sure of the frame along this axis (see the module's doc).
fn sure(placed: &Placed, setup: &Setup, axis: usize) -> bool {
    match placed.mode {
        Mode::Pair => true,
        Mode::Fills => true,
        Mode::Roll { supported } => supported && setup.axes[axis].place.is_some_and(|p| p.steady),
        Mode::Held => true,
        // Sure only with an end of its own found there (see `place`).
        Mode::Margin => false,
        Mode::Single | Mode::Window => false,
    }
}

/// What shows of the frame at one end of an axis.
#[derive(Clone, Copy, Debug)]
enum Shown {
    /// The frame's own edge.
    Edge(End),
    /// A bound line inside it.
    Hidden(End, Kind),
    /// The capture's border.
    Border,
}

/// What shows at the frame's near end (`hi` false) or far end along an axis.
fn shown(placed: &Placed, bounds: &Bounds, hi: bool) -> Shown {
    let (end, (at, limit)) = if hi {
        (placed.ends[1], bounds.hi)
    } else {
        (placed.ends[0], bounds.lo)
    };
    // Past the bound, further from the capture's middle.
    let beyond = if hi { end.at >= at } else { end.at <= at };
    match (placed.mode, limit) {
        // Both ends are lines on the capture: they show, and a bound line
        // between them is the picture's. But for the holder or light: no
        // film shows past where it starts, and an end there or further out
        // is hidden at it (the holder's own soft edge can be one of a pair,
        // a frame apart from the edge across).
        (
            Mode::Pair,
            Limit::Line {
                end: bound,
                kind: kind @ (Kind::Holder | Kind::Light),
            },
        ) if beyond => Shown::Hidden(bound, kind),
        (Mode::Pair, _) => Shown::Edge(end),
        (Mode::Window | Mode::Held, Limit::Border) => Shown::Border,
        (Mode::Window | Mode::Held, Limit::Line { end, kind }) => Shown::Hidden(end, kind),
        (_, Limit::Border) if beyond => Shown::Border,
        (_, Limit::Line { end, kind }) if beyond => Shown::Hidden(end, kind),
        _ => Shown::Edge(end),
    }
}

/// Place the frame on its capture (its detail proxy, as observed) in its
/// roll's setup.
pub(super) fn place(
    frame: &LinearFrame,
    levels: &Levels,
    obs: &Observation,
    setup: &Setup,
) -> Detection {
    let (obs, levels) = (&obs.in_roll(setup.opaque), &levels.in_roll(setup.opaque));
    let (x, bx) = coarse(obs, setup, 0);
    let (y, by) = coarse(obs, setup, 1);
    // A frame that fills the holder's window both ways has the format's
    // shape, near enough.
    let held_shape = match (x.mode, y.mode, setup.aspect) {
        (Mode::Held, Mode::Held, Some(aspect)) => match (setup.axes[0].held, setup.axes[1].held) {
            (Some(x), Some(y)) => ((x / y) / aspect).ln().abs() <= HELD_SHAPE.ln_1p(),
            _ => false,
        },
        _ => true,
    };
    let shown = Sides {
        top: shown(&y, &by, false),
        right: shown(&x, &bx, true),
        bottom: shown(&y, &by, true),
        left: shown(&x, &bx, false),
    };
    let (w, h) = (frame.image.width as f32, frame.image.height as f32);
    // Detail pixels per unit.
    let q = w.min(h) / UNITS;
    let middle = [w / 2.0, h / 2.0];
    let line_of = |end: End, axis: usize| {
        let at = end.at * q;
        let (a, b) = match axis {
            0 => (
                [at - end.slope * middle[1], 0.0],
                [at + end.slope * middle[1], h],
            ),
            _ => (
                [0.0, at - end.slope * middle[0]],
                [w, at + end.slope * middle[0]],
            ),
        };
        Line::through(a, b, middle)
    };
    let capture = capture_lines(frame);
    let axis = Sides {
        top: 1,
        right: 0,
        bottom: 1,
        left: 0,
    };
    let coarse_lines = shown
        .zip(axis)
        .zip(capture)
        .map(|((s, axis), border)| match s {
            Shown::Edge(end) | Shown::Hidden(end, _) => line_of(end, axis),
            Shown::Border => border,
        });
    // Each end that shows found again within the placement's tolerance.
    let size = setup.size.unwrap_or([obs.extent[0], obs.extent[1]]);
    let reach = Sides {
        top: size[1],
        right: size[0],
        bottom: size[1],
        left: size[0],
    }
    .map(|s| (tolerance(s) * q).ceil() as i32);
    let lip = (LIP * short_side(&coarse_lines)).ceil() as i32;
    let ends = sides_of(corners_of(&coarse_lines));
    let lines = shown
        .zip(coarse_lines)
        .zip(ends.zip(reach))
        .map(|((s, line), ([a, b], reach))| {
            let edge = match s {
                Shown::Edge(end) => Edge::Step {
                    denser_inside: end.denser_inside,
                },
                Shown::Hidden(_, Kind::Holder) if levels.opaque => Edge::Holder { lip },
                Shown::Hidden(_, Kind::Holder | Kind::Light) => Edge::Boundary,
                Shown::Hidden(_, Kind::Clear | Kind::Film) | Shown::Border => return (line, false),
            };
            let within = match edge {
                Edge::Holder { lip } => reach + lip,
                Edge::Step { .. } | Edge::Boundary => reach,
            } as f32;
            // Refinement that leaves the placement's window at either end
            // of the edge disagrees with it: a line through part of the
            // edge, turned.
            refine_edge(frame, levels, a, b, line, edge, reach)
                .filter(|r| [a, b].iter().all(|&p| r.inside(p).abs() <= within + 1.0))
                .map_or((line, false), |r| (r, matches!(edge, Edge::Step { .. })))
        });
    // A frame's own edge found again where it was placed.
    let found = lines.map(|l| l.1);
    let lines = lines.map(|l| l.0);
    // Margins place an axis for sure when one of its ends shows there: the
    // holder and the roll alone could put a frame where this one isn't.
    let sure_along = |placed: &Placed, axis: usize, ends: [bool; 2]| match placed.mode {
        Mode::Margin => ends[0] || ends[1],
        _ => sure(placed, setup, axis),
    };
    let sure = sure_along(&x, 0, [found.left, found.right])
        && sure_along(&y, 1, [found.top, found.bottom])
        && held_shape;
    let bounds = shown.map(|s| match s {
        Shown::Edge(_) => Bound::Edge,
        Shown::Hidden(..) => Bound::Hidden,
        Shown::Border => Bound::Border,
    });
    let base = super::base::rebate_base(frame, levels, &lines).or_else(|| levels.thinnest(frame));
    // The frame fills the capture: placed past it every way, or, with no
    // size on the roll, nothing in view cuts the film off.
    if (sure || setup.size.is_none()) && bounds.iter().all(|&b| b == Bound::Border) {
        return Detection {
            corners: None,
            base,
        };
    }
    // The crop, and each side of it moved in to where only the picture
    // shows; then the format's aspect inside that.
    let rim = rim::settled(
        frame,
        levels,
        crop::cropped(lines, bounds, setup.aspect),
        bounds,
    );
    let shaped = |lines| match setup.aspect {
        Some(aspect) => crop::to_aspect(lines, aspect),
        None => lines,
    };
    // No crop leaves the capture: a side placed past its border, a frame
    // apart from an edge that shows, comes back to it.
    let crop = shaped(crop::within(shaped(rim), &capture));
    // Nor does it hold the holder or light, however ragged their edge,
    // where they reach in over a side: it keeps the crop's inset from
    // them, as from a line. Within the lip's reach of where the side was
    // placed: what goes on further in is the picture's, a highlight as
    // dense as the holder that touches it, and the side stays.
    let short = short_side(&crop);
    let crop = Mask::of(frame, levels)
        .clear(crop, crop::INSET * short, LIP * short)
        .map_or(crop, shaped);
    let points = corners_of(&crop).map(|p| [p[0] / frame.scale, p[1] / frame.scale]);
    let origin = if sure {
        CornerOrigin::Detected
    } else {
        CornerOrigin::Unsure
    };
    Detection {
        corners: Some(Corners { points, origin }),
        base,
    }
}
