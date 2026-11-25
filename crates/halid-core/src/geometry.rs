//! Stage 3: geometry (§8, FR-GEO-01–04, FR-LENS-04, -05).
//!
//! One resample on linear data. Each output pixel is traced back through a
//! chain of coordinate spaces, all in full-resolution pixels:
//!
//! ```text
//! output ─ rotate 90° / flip ─▶ crop ─▶ straightened frame ─ straighten ─▶ frame
//!        ─ corners (perspective) ─▶ undistorted capture ─ k1 ─▶ capture
//! ```
//!
//! * **Capture:** the RAW as decoded, uncropped. A frame's [`Corners`] are
//!   here.
//! * **Undistorted capture:** the capture without its lens's radial
//!   distortion, the scan setup's `k1` (FR-LENS-05).
//! * **Frame:** the corners mapped to a W × H rectangle, W and H the mean
//!   lengths of opposite sides. With [`Perspective::Auto`] a homography does
//!   it, straightening the film and its keystone (FR-LENS-04, FR-GEO-06);
//!   with [`Perspective::Off`] a turn about the corners' centre, keeping the
//!   keystone. A frame without corners is the whole capture.
//! * **Straightened frame:** the frame turned clockwise by `straighten`
//!   about its centre (FR-GEO-04), on the same W × H canvas.
//! * **Crop:** a rectangle in the straightened frame at the format's aspect,
//!   inside the picture (FR-GEO-02). Without one, the largest such
//!   rectangle, centred.
//! * **Output:** the crop, turned by quarter turns and flipped (FR-GEO-03),
//!   as exact pixel permutations after the resample, so they never move the
//!   crop. A scan whose setup captures film mirrored flips every frame back
//!   here, and the frame's own flip goes on top: each undoes the other.
//!
//! [`Resolved`] is the chain for one capture, and [`InverseMap`] runs it for
//! an image at a scale (a proxy passes its `scale`, proxy pixels per
//! full-resolution pixel). The UI never does this maths: a [`FrameLayout`]
//! tells it where the overlays sit in the images it shows, in normalised
//! coordinates, and [`Resolved::crop_from_view`] takes a crop back.

use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::color::{self, Mat3};
use crate::edges::Edges;
use crate::image::{Image, Mask, RgbImage};

/// Per-frame geometry, as stored in a variant file (§9.6).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase", default)]
pub struct Geometry {
    /// Where the frame lies on the capture (FR-GEO-01). `None` until it has
    /// been detected or placed: the whole capture.
    pub corners: Option<Corners>,
    /// Rectify the frame from its corners (FR-LENS-04).
    pub perspective: Perspective,
    /// Degrees, clockwise positive, ±10 (FR-GEO-04), in the frame's own
    /// orientation: before the flip, so a flip mirrors the frame and never
    /// tilts it. On a flipped output it shows the other way
    /// ([`Self::shown_straighten`]).
    pub straighten: f32,
    /// The crop in the straightened frame (FR-GEO-02). `None`: the largest
    /// one at the format's aspect.
    pub crop: Option<Crop>,
    /// Quarter turns clockwise (FR-GEO-03), before the flip, like
    /// `straighten`: on a flipped output they show the other way
    /// ([`Self::shown_turns`]). Any integer; taken mod 4.
    pub rotate90: i32,
    /// Horizontal flip (FR-GEO-03), applied after `rotate90`: it mirrors
    /// the output left to right as it is shown, portrait or landscape. On a
    /// mirrored scan ([`ScanOptics::mirrored`]) it undoes the scan's flip.
    pub flip: bool,
    /// Its corners, placed by hand, teach the run of its roll they lie in
    /// the frame's size: detection places the frames of the run it isn't
    /// sure of by them (FR-GEO-11). One frame of a variant at most; left
    /// out when off.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub teaches: bool,
}

/// A frame's four corners on its capture.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Corners {
    /// TL, TR, BR, BL as captured, in full-resolution source pixels.
    pub points: [[f32; 2]; 4],
    pub origin: CornerOrigin,
}

/// Where a frame's corners came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum CornerOrigin {
    /// Found by frame detection (FR-GEO-01).
    Detected,
    /// Found by frame detection, which wasn't sure of them: the frame's crop
    /// needs a check (CHECK CROP).
    Unsure,
    /// Placed by hand, or set with `halid --crop`. Detection never replaces
    /// them unless asked to.
    Placed,
}

/// Whether a frame is rectified from its corners (FR-LENS-04).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum Perspective {
    /// The corners are mapped to a rectangle: keystone and rotation both
    /// corrected.
    #[default]
    Auto,
    /// The best-fitting rotated rectangle: rotation corrected, keystone kept.
    Off,
}

/// A crop rectangle, normalised to the straightened frame: `x` and `y` are
/// its top-left corner, `w` and `h` its size, all in 0–1.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Crop {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// What a crop drawn by hand holds on to as it is fitted inside the
/// picture at its aspect (FR-GEO-02, crop mode).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum CropHold {
    /// Its centre: it shrinks about it as little as it takes. A crop set
    /// from outside.
    #[default]
    Centre,
    /// Its size: the box was moved, so it stops at the picture's edge and
    /// slides along it.
    Size,
    /// One of its sides, on its line in the frame view (`at` is x for left
    /// and right, y for top and bottom): the opposite edge was dragged, so
    /// this side stays on its line and the box grows from it as far as it
    /// can, sliding along it when it must.
    Side { side: CropSide, at: f32 },
    /// A point of it, in the frame view: a corner was dragged, so the
    /// opposite one stays where it is and the box stops growing at the
    /// picture's edge.
    Point { at: [f32; 2] },
}

/// How the frame view is turned and flipped: a box drawn in it is in its
/// coordinates (FR-GEO-03, -04).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ViewTurn {
    pub rotate90: i32,
    pub flip: bool,
}

/// A side of a crop box, as the frame view shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum CropSide {
    Left,
    Right,
    Top,
    Bottom,
}

/// How far, in pixels, a held side or a box at the largest size may read
/// outside the picture and still count as on it: they come from boxes
/// fitted before, through the view's `f32` coordinates, which are off by
/// far less than this.
const SLACK: f64 = 1e-3;

/// What [`Resolved::crop_px`] keeps of a crop, in the straightened frame's
/// pixels.
#[derive(Clone, Copy, Debug)]
enum Keep {
    /// The largest crop, centred.
    Largest,
    Centre,
    Size,
    /// A side on the line where coordinate `k` is `v`.
    Line {
        k: usize,
        v: f64,
    },
    Point(P2),
}

impl Crop {
    /// The whole straightened frame.
    pub const WHOLE: Crop = Crop {
        x: 0.0,
        y: 0.0,
        w: 1.0,
        h: 1.0,
    };

    /// TL, TR, BR, BL.
    fn corners(&self) -> [P2; 4] {
        Rect {
            x: self.x as f64,
            y: self.y as f64,
            w: self.w as f64,
            h: self.h as f64,
        }
        .corners()
    }

    /// The box around points.
    fn bounds(points: impl IntoIterator<Item = P2>) -> Crop {
        let (mut x0, mut y0, mut x1, mut y1) = (
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        );
        for p in points {
            (x0, y0, x1, y1) = (x0.min(p[0]), y0.min(p[1]), x1.max(p[0]), y1.max(p[1]));
        }
        Crop {
            x: x0 as f32,
            y: y0 as f32,
            w: (x1 - x0) as f32,
            h: (y1 - y0) as f32,
        }
    }
}

impl ViewTurn {
    /// Its quarter turns, then its flip, on normalised coordinates of the
    /// straightened frame (as a point is seen in the frame view).
    fn orient(self, p: P2) -> P2 {
        let mut p = p;
        for _ in 0..self.rotate90.rem_euclid(4) {
            p = [1.0 - p[1], p[0]];
        }
        if self.flip {
            [1.0 - p[0], p[1]]
        } else {
            p
        }
    }

    /// The inverse of [`Self::orient`].
    fn unorient(self, p: P2) -> P2 {
        let mut p = if self.flip { [1.0 - p[0], p[1]] } else { p };
        for _ in 0..self.rotate90.rem_euclid(4) {
            p = [p[1], 1.0 - p[0]];
        }
        p
    }

    /// A crop as this view shows it.
    fn oriented(self, crop: Crop) -> Crop {
        Crop::bounds(crop.corners().map(|p| self.orient(p)))
    }

    /// A crop drawn in this view, un-turned: in the straightened frame.
    fn unoriented(self, view: Crop) -> Crop {
        Crop::bounds(view.corners().map(|p| self.unorient(p)))
    }
}

/// What stage 3 needs from the scan rather than the frame: the lens's
/// distortion and the format's aspect.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ScanOptics {
    /// The lens's radial distortion, from the scan's copy of its setup
    /// (FR-LENS-05): a point at radius `r` from the capture's centre (as a
    /// fraction of its half-diagonal) is captured at `r·(1 + k1·r²)`.
    /// Positive is pincushion, negative barrel.
    pub k1: f32,
    /// The format's frame, width over height as it lies in the strip
    /// (FR-LIB-04). `None` for other formats: the frame's own.
    pub aspect: Option<f32>,
    /// The captures are mirror images of the film, from the scan's copy of
    /// its setup: every frame's output is flipped back (FR-GEO-03). Left out
    /// when off, so the looks of scans that aren't keep their digests
    /// (§9.4).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub mirrored: bool,
}

/// How much of the straightened frame an image shows (§9.4 views).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Extent {
    /// The crop: what a frame renders as.
    #[default]
    Crop,
    /// The whole straightened frame, uncropped: crop mode's view.
    Frame,
    /// Part of the crop, as the final view shows it (turned and flipped),
    /// normalised to it: a zoomed view's region at full resolution.
    Region(Crop),
}

/// Everything stage 3 does to one frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stage3<'a> {
    pub geometry: &'a Geometry,
    pub optics: ScanOptics,
    pub extent: Extent,
}

impl<'a> Stage3<'a> {
    /// A frame as it renders: cropped.
    pub fn cropped(geometry: &'a Geometry, optics: ScanOptics) -> Self {
        Self {
            geometry,
            optics,
            extent: Extent::Crop,
        }
    }
}

type P2 = [f64; 2];

fn sub(a: P2, b: P2) -> P2 {
    [a[0] - b[0], a[1] - b[1]]
}
fn add(a: P2, b: P2) -> P2 {
    [a[0] + b[0], a[1] + b[1]]
}
fn mul(a: P2, k: f64) -> P2 {
    [a[0] * k, a[1] * k]
}
fn len(a: P2) -> f64 {
    a[0].hypot(a[1])
}

/// A rectangle in pixels: its top-left corner, and its size.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Rect {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

impl Rect {
    /// `w` × `h`, centred on `c`.
    fn centred(c: P2, w: f64, h: f64) -> Self {
        Self {
            x: c[0] - w / 2.0,
            y: c[1] - h / 2.0,
            w,
            h,
        }
    }

    /// TL, TR, BR, BL.
    fn corners(&self) -> [P2; 4] {
        let Rect { x, y, w, h } = *self;
        [[x, y], [x + w, y], [x + w, y + h], [x, y + h]]
    }

    /// Scaled by `s` about `p`.
    fn scaled_about(&self, p: P2, s: f64) -> Self {
        Self {
            x: p[0] + (self.x - p[0]) * s,
            y: p[1] + (self.y - p[1]) * s,
            w: self.w * s,
            h: self.h * s,
        }
    }
}

/// Radial distortion about the capture's centre (FR-LENS-05).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Lens {
    k1: f64,
    centre: P2,
    /// 1 / half-diagonal².
    inv_r2: f64,
}

impl Lens {
    fn new(k1: f32, capture: P2) -> Option<Self> {
        (k1 != 0.0).then(|| Self {
            k1: k1 as f64,
            centre: mul(capture, 0.5),
            inv_r2: 4.0 / (capture[0].powi(2) + capture[1].powi(2)),
        })
    }

    /// Where an undistorted point was captured.
    fn distort(&self, u: P2) -> P2 {
        let d = sub(u, self.centre);
        let r2 = (d[0] * d[0] + d[1] * d[1]) * self.inv_r2;
        add(self.centre, mul(d, 1.0 + self.k1 * r2))
    }

    /// Where a captured point lies undistorted (fixed-point iteration; |k1|
    /// is small, so it converges in a few steps).
    fn undistort(&self, p: P2) -> P2 {
        let d = sub(p, self.centre);
        let mut u = d;
        for _ in 0..30 {
            let r2 = (u[0] * u[0] + u[1] * u[1]) * self.inv_r2;
            u = mul(d, 1.0 / (1.0 + self.k1 * r2));
        }
        add(self.centre, u)
    }
}

/// A plane-to-plane homography, as a 3 × 3 matrix on `[x, y, 1]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Homography(pub(crate) Mat3);

impl Homography {
    /// The unit square's TL, TR, BR, BL to `q` (Heckbert's square-to-quad).
    pub(crate) fn square_to(q: [P2; 4]) -> Self {
        let [p0, p1, p2, p3] = q;
        let (dx1, dy1) = (p1[0] - p2[0], p1[1] - p2[1]);
        let (dx2, dy2) = (p3[0] - p2[0], p3[1] - p2[1]);
        let (dx3, dy3) = (p0[0] - p1[0] + p2[0] - p3[0], p0[1] - p1[1] + p2[1] - p3[1]);
        let den = dx1 * dy2 - dx2 * dy1;
        let (g, h) = if den == 0.0 {
            (0.0, 0.0)
        } else {
            ((dx3 * dy2 - dx2 * dy3) / den, (dx1 * dy3 - dx3 * dy1) / den)
        };
        Self([
            [p1[0] - p0[0] + g * p1[0], p3[0] - p0[0] + h * p3[0], p0[0]],
            [p1[1] - p0[1] + g * p1[1], p3[1] - p0[1] + h * p3[1], p0[1]],
            [g, h, 1.0],
        ])
    }

    /// `self` after `first`.
    pub(crate) fn then_after(&self, first: &Homography) -> Self {
        Self(color::mat_mul(&self.0, &first.0))
    }

    pub(crate) fn inverse(&self) -> Self {
        let m = self.0;
        let cof = |r: usize, c: usize| {
            let (r0, r1) = ((r + 1) % 3, (r + 2) % 3);
            let (c0, c1) = ((c + 1) % 3, (c + 2) % 3);
            m[r0][c0] * m[r1][c1] - m[r0][c1] * m[r1][c0]
        };
        let det: f64 = (0..3).map(|c| m[0][c] * cof(0, c)).sum();
        Self(std::array::from_fn(|i| {
            std::array::from_fn(|j| cof(j, i) / det)
        }))
    }

    pub(crate) fn apply(&self, p: P2) -> P2 {
        let m = self.0;
        let w = m[2][0] * p[0] + m[2][1] * p[1] + m[2][2];
        [
            (m[0][0] * p[0] + m[0][1] * p[1] + m[0][2]) / w,
            (m[1][0] * p[0] + m[1][1] * p[1] + m[1][2]) / w,
        ]
    }

    /// Where it takes the origin, when all it does to the unit square is
    /// scale it to a `size` rectangle and move it.
    fn translation(&self, size: P2) -> Option<P2> {
        const EPS: f64 = 1e-9;
        let [[a, b, c], [d, e, f], [g, h, _]] = self.0;
        (g.abs() < EPS
            && h.abs() < EPS
            && (a - size[0]).abs() < EPS
            && b.abs() < EPS
            && d.abs() < EPS
            && (e - size[1]).abs() < EPS)
            .then_some([c, f])
    }
}

/// How the frame lies on the undistorted capture.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Placement {
    /// From the unit square: the frame scaled to 1 × 1.
    Projective(Homography),
    /// Turned by an angle about `centre`, the frame's centre landing on it.
    Turned { centre: P2, cos: f64, sin: f64 },
}

impl Placement {
    /// A frame point (in its W × H rectangle) on the undistorted capture.
    fn map(&self, f: P2, size: P2) -> P2 {
        match *self {
            Placement::Projective(h) => h.apply([f[0] / size[0], f[1] / size[1]]),
            Placement::Turned { centre, cos, sin } => {
                let o = sub(f, mul(size, 0.5));
                add(centre, [cos * o[0] - sin * o[1], sin * o[0] + cos * o[1]])
            }
        }
    }

    /// The frame-to-capture offset when the placement is only a shift by
    /// whole frame pixels (no scale, turn or keystone), for exact crops.
    fn translation(&self, size: P2) -> Option<P2> {
        const EPS: f64 = 1e-9;
        match *self {
            Placement::Projective(h) => h.translation(size),
            Placement::Turned { centre, cos, sin } => {
                ((cos - 1.0).abs() < EPS && sin.abs() < EPS).then(|| sub(centre, mul(size, 0.5)))
            }
        }
    }
}

/// A frame's geometry resolved against its capture: the whole chain, in
/// full-resolution pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Resolved {
    capture: P2,
    /// The frame's corners as captured (the whole capture without any).
    corners: [P2; 4],
    lens: Option<Lens>,
    placement: Placement,
    /// The frame's size, W × H.
    frame: P2,
    /// The straightening the resample does: `straighten`, in the frame's own
    /// orientation, before the turns and the flip.
    cos: f64,
    sin: f64,
    /// The crop's aspect, width over height.
    aspect: f64,
    /// The crop in the straightened frame, in pixels.
    crop: Rect,
    /// The output's quarter turns, and its flip: the frame's, on top of its
    /// scan's mirror.
    turn: ViewTurn,
}

impl Geometry {
    /// The frame's corners in source pixels, when it has any.
    pub fn quad(&self) -> Option<[[f32; 2]; 4]> {
        self.corners.map(|c| c.points)
    }

    /// Whether the output is mirrored: the frame's flip on top of its scan's
    /// mirror ([`ScanOptics::mirrored`]).
    pub fn flipped(&self, mirrored: bool) -> bool {
        self.flip != mirrored
    }

    /// `straighten` as the output shows it, clockwise positive: a mirror
    /// reverses a turn (FR-GEO-04).
    pub fn shown_straighten(&self, mirrored: bool) -> f32 {
        if self.flipped(mirrored) {
            0.0 - self.straighten // never −0
        } else {
            self.straighten
        }
    }

    /// Straighten by `degrees` as the output shows them.
    pub fn set_shown_straighten(&mut self, degrees: f32, mirrored: bool) {
        self.straighten = if self.flipped(mirrored) {
            0.0 - degrees
        } else {
            degrees
        };
    }

    /// The quarter turns clockwise as the output shows them, 0–3: `]` adds
    /// one, `[` takes one away (FR-GEO-03).
    pub fn shown_turns(&self, mirrored: bool) -> i32 {
        (if self.flipped(mirrored) {
            -self.rotate90
        } else {
            self.rotate90
        })
        .rem_euclid(4)
    }

    /// Turn by `turns` quarter turns clockwise as the output shows them.
    pub fn set_shown_turns(&mut self, turns: i32, mirrored: bool) {
        self.rotate90 = (if self.flipped(mirrored) {
            -turns
        } else {
            turns
        })
        .rem_euclid(4);
    }

    /// Whether it is the geometry a frame is found with: corners detected
    /// (or none), rectified, not straightened, turned or flipped, and the
    /// largest crop.
    pub fn is_default(&self) -> bool {
        self.corners
            .is_none_or(|c| c.origin != CornerOrigin::Placed)
            && self.perspective == Perspective::Auto
            && self.straighten == 0.0
            && self.crop.is_none()
            && self.rotate90.rem_euclid(4) == 0
            && !self.flip
    }

    /// What the roll's statistics see of the frame (FR-LVL-05): where it
    /// lies on its capture, detected or placed, and whether it teaches its
    /// run; not how the hand frames it (perspective, straighten, crop, turns,
    /// flip), so framing one frame leaves the roll's levels, and the other
    /// frames, as they are.
    pub fn for_roll(&self) -> Geometry {
        Geometry {
            corners: self.corners,
            teaches: self.teaches,
            ..Geometry::default()
        }
    }

    /// Take a detection's corners (FR-GEO-01): corners placed by hand stay,
    /// and any others follow the detection. Whether they changed.
    pub fn take_detected(&mut self, corners: Option<Corners>) -> bool {
        debug_assert!(
            corners.is_none_or(|c| c.origin != CornerOrigin::Placed),
            "detection never places corners"
        );
        if self
            .corners
            .is_some_and(|c| c.origin == CornerOrigin::Placed)
            || self.corners == corners
        {
            return false;
        }
        self.corners = corners;
        true
    }

    /// Corners placed by hand (or with `halid --crop`) at an axis-aligned
    /// rectangle `x0,y0`–`x1,y1`.
    pub fn placed_rect(x0: f32, y0: f32, x1: f32, y1: f32) -> Corners {
        Corners {
            points: [[x0, y0], [x1, y0], [x1, y1], [x0, y1]],
            origin: CornerOrigin::Placed,
        }
    }

    /// The chain for a capture of `capture` full-resolution pixels.
    pub fn resolve(&self, capture: [f64; 2], optics: ScanOptics) -> Resolved {
        let lens = Lens::new(optics.k1, capture);
        let corners: [P2; 4] = match self.quad() {
            Some(q) => q.map(|p| [p[0] as f64, p[1] as f64]),
            None => [[0.0, 0.0], [capture[0], 0.0], capture, [0.0, capture[1]]],
        };
        let q = match self.quad() {
            Some(_) => corners.map(|p| lens.map_or(p, |l| l.undistort(p))),
            None => corners,
        };
        let [tl, tr, br, bl] = q;
        let frame = [
            (len(sub(tr, tl)) + len(sub(br, bl))) / 2.0,
            (len(sub(bl, tl)) + len(sub(br, tr))) / 2.0,
        ]
        .map(|v| v.max(1.0));
        let placement = match (self.perspective, self.quad()) {
            (Perspective::Off, Some(_)) => {
                // The frame's x axis: its top and bottom edges, and its left
                // and right edges turned back by 90°, averaged.
                let unit = |v: P2| mul(v, 1.0 / len(v).max(1e-12));
                let turn_back = |v: P2| [v[1], -v[0]];
                let axis = [
                    unit(sub(tr, tl)),
                    unit(sub(br, bl)),
                    unit(turn_back(sub(bl, tl))),
                    unit(turn_back(sub(br, tr))),
                ]
                .into_iter()
                .fold([0.0, 0.0], add);
                let phi = axis[1].atan2(axis[0]);
                Placement::Turned {
                    centre: mul(q.into_iter().fold([0.0, 0.0], add), 0.25),
                    cos: phi.cos(),
                    sin: phi.sin(),
                }
            }
            _ => Placement::Projective(Homography::square_to(q)),
        };
        let flip = self.flipped(optics.mirrored);
        let (sin, cos) = (self.straighten as f64).to_radians().sin_cos();
        let own = frame[0] / frame[1];
        let long = optics
            .aspect
            .map_or(own.max(1.0 / own), |a| (a as f64).max(1.0 / a as f64));
        // The format's aspect in the frame's own orientation: the quarter turns turn it.
        let landscape = own >= 1.0;
        let mut r = Resolved {
            capture,
            corners,
            lens,
            placement,
            frame,
            cos,
            sin,
            aspect: if landscape { long } else { 1.0 / long },
            crop: Rect::default(),
            turn: ViewTurn {
                rotate90: self.rotate90,
                flip,
            },
        };
        r.crop = r.crop_px(
            self.crop.unwrap_or(Crop::WHOLE),
            if self.crop.is_none() {
                Keep::Largest
            } else {
                Keep::Centre
            },
        );
        r
    }
}

impl Resolved {
    /// The frame's size in full-resolution pixels, W × H.
    pub fn frame_size(&self) -> [f64; 2] {
        self.frame
    }

    /// The crop as stored: normalised to the straightened frame.
    pub fn crop(&self) -> Crop {
        self.normalised(self.crop)
    }

    /// A rectangle in the straightened frame, normalised to it.
    fn normalised(&self, r: Rect) -> Crop {
        Crop {
            x: (r.x / self.frame[0]) as f32,
            y: (r.y / self.frame[1]) as f32,
            w: (r.w / self.frame[0]) as f32,
            h: (r.h / self.frame[1]) as f32,
        }
    }

    /// A rectangle in the straightened frame as the frame view shows it:
    /// normalised, turned and flipped.
    fn shown(&self, r: Rect) -> Crop {
        self.turn.oriented(self.normalised(r))
    }

    /// A straightened-frame point in the frame (undoing the straightening).
    fn unstraighten(&self, p: P2) -> P2 {
        let c = mul(self.frame, 0.5);
        add(c, self.unturn(sub(p, c)))
    }

    /// [`Self::unstraighten`] on an offset: the turn alone.
    fn unturn(&self, d: P2) -> P2 {
        [
            self.cos * d[0] + self.sin * d[1],
            -self.sin * d[0] + self.cos * d[1],
        ]
    }

    /// A frame point in the straightened frame.
    fn straighten(&self, f: P2) -> P2 {
        let c = mul(self.frame, 0.5);
        let d = sub(f, c);
        add(
            c,
            [
                self.cos * d[0] - self.sin * d[1],
                self.sin * d[0] + self.cos * d[1],
            ],
        )
    }

    /// Where a straightened-frame point was captured.
    pub fn source_of(&self, p: [f64; 2]) -> [f64; 2] {
        let u = self.placement.map(self.unstraighten(p), self.frame);
        self.lens.map_or(u, |l| l.distort(u))
    }

    /// Whether a straightened-frame point shows the picture.
    fn inside(&self, p: P2) -> bool {
        let f = self.unstraighten(p);
        const EPS: f64 = 1e-6;
        f[0] >= -EPS && f[1] >= -EPS && f[0] <= self.frame[0] + EPS && f[1] <= self.frame[1] + EPS
    }

    /// A crop in pixels, at the crop's aspect and inside the picture, keeping
    /// what `keep` says: the largest centred one; `crop` moved and shrunk
    /// about its centre as little as it takes; `crop` at its size, moved in
    /// as little as it takes; or `crop` shrunk about a point of it. A crop
    /// set from outside is clamped, never refused.
    fn crop_px(&self, crop: Crop, keep: Keep) -> Rect {
        let [fw, fh] = self.frame;
        let (c, s) = (self.cos.abs(), self.sin.abs());
        let a = self.aspect;
        // The largest centred crop: its corners, turned back into the frame,
        // stay within it.
        let w = (fw / (c + s / a)).min(fh / (s + c / a));
        let biggest = Rect {
            x: (fw - w) / 2.0,
            y: (fh - w / a) / 2.0,
            w,
            h: w / a,
        };
        if matches!(keep, Keep::Largest) {
            return biggest;
        }
        let [x, y, cw, ch] = [
            crop.x as f64 * fw,
            crop.y as f64 * fh,
            crop.w as f64 * fw,
            crop.h as f64 * fh,
        ];
        // The aspect, keeping the area.
        let w = (cw * ch * a).sqrt().min(biggest.w);
        let h = w / a;
        if w.is_nan() || w <= 0.0 {
            return biggest;
        }
        let mut centre = [x + cw / 2.0, y + ch / 2.0];
        let held = match keep {
            Keep::Size => self.slid(centre, w, h),
            Keep::Line { k, v } => self.grown_from(k, v, centre, w, h),
            Keep::Point(p) => {
                let p = self.onto_picture(p);
                // The point keeps its place in the box as the box takes the aspect.
                let t = [
                    ((p[0] - x) / cw).clamp(0.0, 1.0),
                    ((p[1] - y) / ch).clamp(0.0, 1.0),
                ];
                self.scaled_about(
                    p,
                    Rect {
                        x: p[0] - t[0] * w,
                        y: p[1] - t[1] * h,
                        w,
                        h,
                    },
                    SLACK,
                )
            }
            _ => None,
        };
        if let Some(b) = held {
            return b;
        }
        let mid = mul(self.frame, 0.5);
        if !self.inside(centre) {
            // Towards the frame's centre until it is in the picture.
            let (mut lo, mut hi) = (0.0, 1.0);
            for _ in 0..40 {
                let t = (lo + hi) / 2.0;
                if self.inside(add(mid, mul(sub(centre, mid), t))) {
                    lo = t;
                } else {
                    hi = t;
                }
            }
            centre = add(mid, mul(sub(centre, mid), lo));
        }
        self.scaled_about(centre, Rect::centred(centre, w, h), 0.0)
            .unwrap_or(biggest)
    }

    /// The picture's nearest point to `p`. A held corner comes from a box
    /// fitted before, through the view's `f32` coordinates: on a tilted
    /// picture's edge it can read as a hair outside.
    fn onto_picture(&self, p: P2) -> P2 {
        let f = self.unstraighten(p);
        self.straighten([
            f[0].clamp(0.0, self.frame[0]),
            f[1].clamp(0.0, self.frame[1]),
        ])
    }

    /// Where the centre of a box of this size can be with every corner in
    /// the picture: unstraightened, each corner is the centre plus a fixed
    /// offset, so it's a rectangle there, `lo` to `hi`. None when the box
    /// is too big.
    fn room(&self, w: f64, h: f64) -> Option<(P2, P2)> {
        let offsets = Rect::centred([0.0, 0.0], w, h)
            .corners()
            .map(|q| self.unturn(q));
        let (mut lo, mut hi) = ([0.0; 2], [0.0; 2]);
        for k in 0..2 {
            lo[k] = offsets.iter().map(|v| -v[k]).fold(f64::MIN, f64::max);
            hi[k] = offsets
                .iter()
                .map(|v| self.frame[k] - v[k])
                .fold(f64::MAX, f64::min);
            if lo[k] > hi[k] + SLACK {
                return None;
            }
            hi[k] = hi[k].max(lo[k]);
        }
        Some((lo, hi))
    }

    /// The box of this size nearest to `centre` with every corner in the
    /// picture, if there is one: the turn keeps distances, so the nearest
    /// centre is clamped into its room.
    fn slid(&self, centre: P2, w: f64, h: f64) -> Option<Rect> {
        let (lo, hi) = self.room(w, h)?;
        let f = self.unstraighten(centre);
        let c = self.straighten([f[0].clamp(lo[0], hi[0]), f[1].clamp(lo[1], hi[1])]);
        Some(Rect::centred(c, w, h))
    }

    /// The largest box up to this size with a side on the line where
    /// coordinate `k` is `v`, on `centre`'s side of it, slid along the line
    /// as little as it takes from `centre`. Smaller boxes fit wherever a
    /// larger one does (the picture is convex), so the size is bisected.
    fn grown_from(&self, k: usize, v: f64, centre: P2, w: f64, h: f64) -> Option<Rect> {
        let (o, dir) = (1 - k, if centre[k] >= v { 1.0 } else { -1.0 });
        let at = |s: f64| -> Option<Rect> {
            let size = [w * s, h * s];
            let (lo, hi) = self.room(size[0], size[1])?;
            // The centre slides along a line: c(t), its other coordinate t.
            let mut c = [0.0; 2];
            c[k] = v + dir * size[k] / 2.0;
            let a = self.unstraighten(c);
            let mut e = [0.0; 2];
            e[o] = 1.0;
            let b = self.unturn(e);
            let (mut t0, mut t1) = (f64::MIN, f64::MAX);
            for j in 0..2 {
                if b[j].abs() < 1e-12 {
                    if a[j] < lo[j] - SLACK || a[j] > hi[j] + SLACK {
                        return None;
                    }
                } else {
                    let (p, q) = ((lo[j] - a[j]) / b[j], (hi[j] - a[j]) / b[j]);
                    (t0, t1) = (t0.max(p.min(q)), t1.min(p.max(q)));
                }
            }
            if t0 > t1 + SLACK {
                return None;
            }
            c[o] = centre[o].clamp(t0, t1.max(t0));
            Some(Rect::centred(c, size[0], size[1]))
        };
        if let Some(b) = at(1.0) {
            return Some(b);
        }
        let (mut lo, mut hi, mut best) = (0.0, 1.0, None);
        for _ in 0..50 {
            let s = (lo + hi) / 2.0;
            match at(s) {
                Some(b) => (lo, best) = (s, Some(b)),
                None => hi = s,
            }
        }
        best.filter(|b| b.w > 1e-6)
    }

    /// `b` scaled about `p` as far as it can go, up to its size, with every
    /// corner in the picture, to `slack` pixels; none smaller than a pixel.
    /// `p` must be in the picture. A held corner on a tilted picture's edge
    /// can have the box's own corner a hair from it, pointing out: [`SLACK`]
    /// keeps that from stopping the box dead.
    fn scaled_about(&self, p: P2, b: Rect, slack: f64) -> Option<Rect> {
        let fp = self.unstraighten(p);
        let mut scale: f64 = 1.0;
        for q in b.corners() {
            let v = self.unturn(sub(q, p));
            for k in 0..2 {
                if v[k] > 0.0 {
                    scale = scale.min((self.frame[k] - fp[k] + slack) / v[k]);
                } else if v[k] < 0.0 {
                    scale = scale.min((fp[k] + slack) / -v[k]);
                }
            }
        }
        (scale.is_finite() && b.w * scale >= 1.0).then(|| b.scaled_about(p, scale))
    }

    /// `crop` clamped as a crop set from outside is: at the crop's aspect,
    /// inside the picture.
    pub fn clamp(&self, crop: Crop) -> Crop {
        self.normalised(self.crop_px(crop, Keep::Centre))
    }

    /// Where the overlays sit in the views the UI shows, with the corners
    /// detection found (which the frame keeps unless they were placed) and
    /// the edges it found (FR-GEO-09).
    pub fn layout(&self, detected: Option<&Corners>, edges: Option<&Edges>) -> FrameLayout {
        let swap = self.turn.rotate90.rem_euclid(2) == 1;
        let turn = |s: P2| if swap { [s[1], s[0]] } else { s };
        let norm = |p: P2| [p[0] / self.frame[0], p[1] / self.frame[1]];
        // The capture view shows the RAW as captured.
        let to_capture = |p: [f64; 2]| {
            [
                (p[0] / self.capture[0]) as f32,
                (p[1] / self.capture[1]) as f32,
            ]
        };
        let picture = [
            [0.0, 0.0],
            [self.frame[0], 0.0],
            self.frame,
            [0.0, self.frame[1]],
        ]
        .map(|f| {
            let p = self.turn.orient(norm(self.straighten(f)));
            [p[0] as f32, p[1] as f32]
        });
        let [cw, ch] = turn([self.crop.w, self.crop.h]);
        let corners = self.corners.map(to_capture);
        FrameLayout {
            capture_size: self.capture.map(|v| v as f32),
            corners,
            base_probe: base_probe(corners),
            detected: detected.map(|c| c.points.map(|p| to_capture([p[0] as f64, p[1] as f64]))),
            edges: edges.map_or_else(Default::default, |e| {
                e.clone().map(|side| {
                    side.into_iter()
                        .map(|s| s.map(|p| to_capture([p[0] as f64, p[1] as f64])))
                        .collect()
                })
            }),
            frame_size: turn(self.frame).map(|v| v as f32),
            crop: self.shown(self.crop),
            picture,
            output_size: [cw as f32, ch as f32],
            turn: self.view_turn(),
        }
    }

    /// A crop drawn in the frame view as the frame would keep it, in the
    /// frame view: at the crop's aspect, inside the picture, holding what
    /// the hand did (`hold`). The box and its hold are read in the view as
    /// it was turned when they were drawn (`drawn_in`). Without one, the largest: the crop the
    /// detected frame gives. Crop mode's draft.
    pub fn fit_view_crop(&self, view: Option<Crop>, hold: CropHold, drawn_in: ViewTurn) -> Crop {
        // Read in the view it was drawn in, which may have turned since; the
        // answer is in the frame view as it is.
        let fitted = match view {
            None => self.crop_px(Crop::WHOLE, Keep::Largest),
            Some(v) => {
                let keep = match hold {
                    CropHold::Centre => Keep::Centre,
                    CropHold::Size => Keep::Size,
                    CropHold::Side { side, at } => {
                        // The side's line in the view, un-turned: one coordinate stays put.
                        let at = at as f64;
                        let ends = match side {
                            CropSide::Left | CropSide::Right => [[at, 0.0], [at, 1.0]],
                            CropSide::Top | CropSide::Bottom => [[0.0, at], [1.0, at]],
                        }
                        .map(|p| drawn_in.unorient(p));
                        let k = if (ends[0][0] - ends[1][0]).abs() < 1e-9 {
                            0
                        } else {
                            1
                        };
                        Keep::Line {
                            k,
                            v: ends[0][k] * self.frame[k],
                        }
                    }
                    CropHold::Point { at } => {
                        let p = drawn_in.unorient([at[0] as f64, at[1] as f64]);
                        Keep::Point([p[0] * self.frame[0], p[1] * self.frame[1]])
                    }
                };
                self.crop_px(drawn_in.unoriented(v), keep)
            }
        };
        self.shown(fitted)
    }

    /// How the frame view is turned and flipped now.
    pub fn view_turn(&self) -> ViewTurn {
        self.turn
    }

    /// A region of the final view (normalised to the crop as shown, turned
    /// and flipped) in the straightened frame, in pixels.
    fn region(&self, view: Crop) -> Rect {
        let Rect { x, y, w, h } = self.crop;
        let r = self.crop_from_view(view);
        let [rx, ry, rw, rh] = [r.x, r.y, r.w, r.h].map(|v| (v as f64).clamp(0.0, 1.0));
        Rect {
            x: x + rx * w,
            y: y + ry * h,
            w: rw.min(1.0 - rx) * w,
            h: rh.min(1.0 - ry) * h,
        }
    }

    /// A crop drawn in the frame view, as stored: un-turned, and as drawn.
    /// The frame fits it inside the picture as it renders (at its aspect,
    /// about its centre), so a crop a straighten shrank grows back when
    /// straightened back (FR-GEO-02).
    pub fn crop_from_view(&self, view: Crop) -> Crop {
        self.turn.unoriented(view)
    }

    /// What `extent` shows of the straightened frame, in pixels.
    fn extent_rect(&self, extent: Extent) -> Rect {
        match extent {
            Extent::Crop => self.crop,
            Extent::Frame => Rect {
                x: 0.0,
                y: 0.0,
                w: self.frame[0],
                h: self.frame[1],
            },
            Extent::Region(view) => self.region(view),
        }
    }

    /// `extent`'s size as the output shows it, turned, in full-resolution
    /// pixels: what a view's size in pixels is a scale of (§9.4).
    pub fn shown_size(&self, extent: Extent) -> [f64; 2] {
        let r = self.extent_rect(extent);
        if self.turn.rotate90.rem_euclid(2) == 1 {
            [r.h, r.w]
        } else {
            [r.w, r.h]
        }
    }

    /// The map for an output of exactly `size` pixels, before the turns,
    /// showing `extent`: a view's ([`apply_sized`]).
    fn sized_map(&self, size: [usize; 2], extent: Extent) -> InverseMap {
        let Rect { x, y, w, h } = self.extent_rect(extent);
        let [out_w, out_h] = size.map(|v| v.max(1));
        let scale = [out_w as f64 / w.max(1e-9), out_h as f64 / h.max(1e-9)];
        InverseMap {
            out_w,
            out_h,
            origin: [x, y],
            scale,
            resolved: self.clone(),
            exact: None,
        }
    }

    /// The map for an image of this capture at `scale` image pixels per
    /// full-resolution pixel, showing `extent`.
    pub fn inverse_map(&self, scale: f32, extent: Extent) -> InverseMap {
        let scale = scale as f64;
        let Rect { x, y, w, h } = self.extent_rect(extent);
        // A region is asked for in whole pixels (a 512 px tile) through
        // normalised coordinates, which round: the nearest size, not one short.
        let whole = |v: f64| {
            if matches!(extent, Extent::Region(_)) {
                v.round()
            } else {
                v.floor()
            }
        };
        let out_w = whole(w * scale).max(1.0) as usize;
        let out_h = whole(h * scale).max(1.0) as usize;
        // A crop that is only a shift by whole image pixels copies them.
        let exact = (self.lens.is_none() && self.sin == 0.0 && self.cos == 1.0)
            .then(|| self.placement.translation(self.frame))
            .flatten()
            .map(|t| [(t[0] + x) * scale, (t[1] + y) * scale])
            .filter(|o| o.iter().all(|v| *v >= 0.0 && (v - v.round()).abs() < 1e-6))
            .map(|o| (o[0].round() as usize, o[1].round() as usize));
        InverseMap {
            out_w,
            out_h,
            origin: [x, y],
            scale: [scale; 2],
            resolved: self.clone(),
            exact,
        }
    }
}

/// Where a frame's overlays sit in the images the UI shows (§9.4 views), in
/// normalised 0–1 coordinates of each image.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct FrameLayout {
    /// The capture view (the RAW as captured): its size in full-resolution
    /// pixels.
    pub capture_size: [f32; 2],
    /// The frame's corners in the capture view, TL, TR, BR, BL.
    pub corners: [[f32; 2]; 4],
    /// Where the base eyedropper starts (FR-CONV-03), in the capture view:
    /// on the film's edge above the frame.
    pub base_probe: Crop,
    /// Where detection found the frame, in the capture view: what "Detect
    /// frame again" goes back to. None before detection has run, or when it
    /// found no film.
    pub detected: Option<[[f32; 2]; 4]>,
    /// The lines detection found on the capture that could be the frame's
    /// sides, in the capture view, per side (top, right, bottom, left): what
    /// corners moved by hand are fitted to (FR-GEO-09). Empty before
    /// detection has run.
    pub edges: Edges,
    /// The frame view (the straightened frame, uncropped, turned and
    /// flipped as the output is): its size in full-resolution pixels.
    pub frame_size: [f32; 2],
    /// The crop, in the frame view.
    pub crop: Crop,
    /// The picture's outline in the frame view, TL, TR, BR, BL of the frame
    /// as straightened: a crop stays inside it.
    pub picture: [[f32; 2]; 4],
    /// The output's size in full-resolution pixels.
    pub output_size: [f32; 2],
    /// How the frame view is turned and flipped: the frame's quarter turns,
    /// and its flip on top of its scan's mirror.
    pub turn: ViewTurn,
}

/// Where the base eyedropper starts on a frame with these corners (TL, TR,
/// BR, BL, normalised in the capture view): just outside its top edge, on
/// the rebate, before any sprocket holes or the holder further out. A
/// sampler's rectangle is never under a hundredth of the view.
fn base_probe(corners: [[f32; 2]; 4]) -> Crop {
    const MIN: f64 = 0.01;
    let [tl, tr, ..] = corners.map(|p| p.map(f64::from));
    let top = tl[1].min(tr[1]);
    let (w, h) = (0.08, (top * 0.3).clamp(MIN, 0.02));
    let centre = [(tl[0] + tr[0]) / 2.0, top - (top * 0.35).min(0.025)];
    let x = (centre[0] - w / 2.0).clamp(0.0, 1.0 - w);
    let y = (centre[1] - h / 2.0).clamp(0.0, 1.0 - h);
    Crop {
        x: x as f32,
        y: y as f32,
        w: w as f32,
        h: h as f32,
    }
}

/// The resolved map for one image: output pixel → source pixel.
#[derive(Clone, Debug, PartialEq)]
pub struct InverseMap {
    /// Output size before the 90° turns.
    pub out_w: usize,
    pub out_h: usize,
    /// The output's origin in the straightened frame (full-resolution).
    origin: P2,
    /// Output pixels per full-resolution pixel, across and down: the same
    /// but for a view's size ([`apply_sized`]), which can differ by a pixel.
    scale: [f64; 2],
    resolved: Resolved,
    /// The image pixel the output starts at, when it is an exact copy.
    pub exact: Option<(usize, usize)>,
}

impl InverseMap {
    /// Where output pixel centre (`x + 0.5`, `y + 0.5`) was captured, in
    /// full-resolution pixels, before the 90° turns and the flip.
    #[inline]
    fn capture_of(&self, x: usize, y: usize) -> [f64; 2] {
        let p = [
            self.origin[0] + (x as f64 + 0.5) / self.scale[0],
            self.origin[1] + (y as f64 + 0.5) / self.scale[1],
        ];
        self.resolved.source_of(p)
    }
}

/// Apply stage 3 to a linear image and its exclusion mask, at the image's
/// own scale.
///
/// Output pixels whose source position falls outside the image, or whose
/// bilinear footprint touches an excluded pixel, are excluded.
pub fn apply(stage: &Stage3, img: &RgbImage, excluded: &Mask, scale: f32) -> (RgbImage, Mask) {
    apply_at(stage, img, excluded, scale, scale)
}

/// [`apply`] with the output at `out_scale` output pixels per
/// full-resolution pixel, for an image at `scale` image pixels per
/// full-resolution pixel: an export at a long edge (§9.5), made smaller as a
/// view is ([`resample`]).
pub fn apply_at(
    stage: &Stage3,
    img: &RgbImage,
    excluded: &Mask,
    scale: f32,
    out_scale: f32,
) -> (RgbImage, Mask) {
    let capture = [
        img.width as f64 / scale as f64,
        img.height as f64 / scale as f64,
    ];
    let resolved = stage.geometry.resolve(capture, stage.optics);
    let map = resolved.inverse_map(out_scale, stage.extent);
    let (w, h) = (map.out_w, map.out_h);
    let exact = map.exact.filter(|_| scale == out_scale);
    let (out, mask) =
        if let Some((ox, oy)) = exact.filter(|&(ox, oy)| ox < img.width && oy < img.height) {
            let w = w.min(img.width - ox);
            let h = h.min(img.height - oy);
            let mut data = Vec::with_capacity(w * h);
            let mut m = Vec::with_capacity(w * h);
            for y in 0..h {
                let start = (oy + y) * img.width + ox;
                data.extend_from_slice(&img.data[start..start + w]);
                m.extend_from_slice(&excluded.data[start..start + w]);
            }
            (RgbImage::from_vec(w, h, data), Mask::from_vec(w, h, m))
        } else {
            resample(&map, img, excluded, scale)
        };
    let turn = resolved.view_turn();
    (oriented(out, turn), oriented(mask, turn))
}

/// Like [`apply`], but takes ownership, so an identity geometry costs no
/// copy of a full-resolution frame.
pub fn apply_owned(stage: &Stage3, img: RgbImage, excluded: Mask, scale: f32) -> (RgbImage, Mask) {
    let capture = [
        img.width as f64 / scale as f64,
        img.height as f64 / scale as f64,
    ];
    let map = stage
        .geometry
        .resolve(capture, stage.optics)
        .inverse_map(scale, stage.extent);
    if map.exact == Some((0, 0)) && (map.out_w, map.out_h) == (img.width, img.height) {
        // The whole image: turned and flipped, or moved as it is.
        let turn = map.resolved.view_turn();
        (oriented(img, turn), oriented(excluded, turn))
    } else {
        apply(stage, &img, &excluded, scale)
    }
}

/// Stage 3 for a view (§9.4): `stage`'s extent at exactly `size` pixels as
/// shown (turned and flipped), from an image at `scale` image pixels per
/// full-resolution pixel ([`resample`]). Exclusion is as [`apply`]'s.
pub fn apply_sized(
    stage: &Stage3,
    img: &RgbImage,
    excluded: &Mask,
    scale: f32,
    size: [usize; 2],
) -> (RgbImage, Mask) {
    let capture = [
        img.width as f64 / scale as f64,
        img.height as f64 / scale as f64,
    ];
    let resolved = stage.geometry.resolve(capture, stage.optics);
    let turn = resolved.view_turn();
    let before_turns = if turn.rotate90.rem_euclid(2) == 1 {
        [size[1], size[0]]
    } else {
        size
    };
    let (out, mask) = resample(
        &resolved.sized_map(before_turns, stage.extent),
        img,
        excluded,
        scale,
    );
    (oriented(out, turn), oriented(mask, turn))
}

/// Each output pixel of `map` from an image at `scale` image pixels per
/// full-resolution pixel, before the turns. Where the image has more pixels
/// than the output, each output pixel weighs the image under it with a
/// Lanczos-3 window stretched to its footprint: it keeps the detail the
/// output can show and drops what would alias. At the image's own scale or
/// above it samples bilinearly, so a full-size export, the proxies' renders
/// and 100% are the image's pixels as they always were.
fn resample(map: &InverseMap, img: &RgbImage, excluded: &Mask, scale: f32) -> (RgbImage, Mask) {
    let (w, h) = (map.out_w, map.out_h);
    let scale = scale as f64;
    // Image pixels per output pixel: the window's stretch, the same both
    // ways, whichever way the frame lies on its capture.
    let footprint = map.scale.iter().map(|&s| scale / s).fold(0.0, f64::max);
    let mut data = vec![[0.0; 3]; w * h];
    let mut m = vec![false; w * h];
    data.par_chunks_mut(w)
        .zip(m.par_chunks_mut(w))
        .enumerate()
        .for_each(|(y, (row, mrow))| {
            if footprint > ONE_TO_ONE {
                let mut window = Window::default();
                for x in 0..w {
                    let [sx, sy] = mul(map.capture_of(x, y), scale);
                    // Excluded as the bilinear sample there is: four of the window's many taps.
                    let (bilinear, out) = sample_bilinear(img, excluded, sx, sy);
                    (row[x], mrow[x]) = if outside(img, sx, sy) {
                        (bilinear, out)
                    } else {
                        (window.sample(img, sx, sy, footprint), out)
                    };
                }
            } else {
                for x in 0..w {
                    let [sx, sy] = mul(map.capture_of(x, y), scale);
                    (row[x], mrow[x]) = sample_bilinear(img, excluded, sx, sy);
                }
            }
        });
    (RgbImage::from_vec(w, h, data), Mask::from_vec(w, h, m))
}

/// Image pixels per output pixel up to which stage 3 samples bilinearly: a
/// view's tile of a fractional crop, asked for in whole pixels, is a hair
/// off the image's own scale.
const ONE_TO_ONE: f64 = 1.01;

/// Lanczos-3: a view's minifying window (§9.4), tabulated: `KERNEL_STEPS`
/// to a lobe put each tap's weight within 0.00034 of the window's (its
/// steepest slope, 1.37, over a step), a tenth of an 8-bit level, in a
/// table of 12,289 values.
const LOBES: f64 = 3.0;
const KERNEL_STEPS: f64 = 4096.0;
static KERNEL: std::sync::LazyLock<Vec<f32>> = std::sync::LazyLock::new(|| {
    (0..=(LOBES * KERNEL_STEPS) as usize)
        .map(|i| {
            let x = i as f64 / KERNEL_STEPS;
            if x == 0.0 {
                return 1.0;
            }
            let px = std::f64::consts::PI * x;
            (LOBES * px.sin() * (px / LOBES).sin() / (px * px)) as f32
        })
        .collect()
});

fn lanczos(t: f64) -> f32 {
    let t = t.abs();
    if t >= LOBES {
        0.0
    } else {
        KERNEL[(t * KERNEL_STEPS) as usize]
    }
}

/// A Lanczos window's weights along each axis, kept from one output pixel
/// to the next.
#[derive(Default)]
struct Window {
    x: Vec<f32>,
    y: Vec<f32>,
}

impl Window {
    /// The weights round continuous position `c` (pixel centres at +0.5) of
    /// a window stretched `stretch` times: the first pixel they start at.
    fn weights(c: f64, stretch: f64, out: &mut Vec<f32>) -> isize {
        let c = c - 0.5;
        let reach = LOBES * stretch;
        let first = (c - reach).ceil() as isize;
        let last = (c + reach).floor() as isize;
        let per = 1.0 / stretch;
        out.clear();
        out.extend((first..=last).map(|i| lanczos((i as f64 - c) * per)));
        first
    }

    /// The image at (`sx`, `sy`), seen by an output pixel `stretch` image
    /// pixels across. Edge pixels repeat beyond the edge; light can't be
    /// negative, so the window's undershoot stops at 0.
    fn sample(&mut self, img: &RgbImage, sx: f64, sy: f64, stretch: f64) -> [f32; 3] {
        let x0 = Self::weights(sx, stretch, &mut self.x);
        let y0 = Self::weights(sy, stretch, &mut self.y);
        let (w, h) = (img.width as isize, img.height as isize);
        let across = x0 >= 0 && x0 + self.x.len() as isize <= w;
        let weigh = |r: [f32; 3], (p, &wx): (&[f32; 3], &f32)| {
            [r[0] + wx * p[0], r[1] + wx * p[1], r[2] + wx * p[2]]
        };
        let mut acc = [0f32; 3];
        for (j, &wy) in self.y.iter().enumerate() {
            let y = (y0 + j as isize).clamp(0, h - 1) as usize;
            let row = &img.data[y * img.width..(y + 1) * img.width];
            // Inside the image, as nearly every window is, without a clamp per pixel.
            let r = if across {
                row[x0 as usize..x0 as usize + self.x.len()]
                    .iter()
                    .zip(&self.x)
                    .fold([0.0; 3], weigh)
            } else {
                self.x
                    .iter()
                    .enumerate()
                    .map(|(i, wx)| (&row[(x0 + i as isize).clamp(0, w - 1) as usize], wx))
                    .fold([0.0; 3], weigh)
            };
            for c in 0..3 {
                acc[c] += wy * r[c];
            }
        }
        let total = self.x.iter().sum::<f32>() * self.y.iter().sum::<f32>();
        acc.map(|v| (v / total).max(0.0))
    }
}

/// Whether a continuous source position lies outside the image.
#[inline]
fn outside(img: &RgbImage, sx: f64, sy: f64) -> bool {
    !(sx >= 0.0 && sy >= 0.0 && sx <= img.width as f64 && sy <= img.height as f64)
}

/// Bilinear sample at continuous source position (pixel centres at +0.5).
/// Always inlined: it's the export's inner loop, which with two callers
/// LLVM leaves out of line, a quarter slower.
#[inline(always)]
fn sample_bilinear(img: &RgbImage, excluded: &Mask, sx: f64, sy: f64) -> ([f32; 3], bool) {
    let (w, h) = (img.width as f64, img.height as f64);
    if outside(img, sx, sy) {
        return ([0.0; 3], true);
    }
    let fx = (sx - 0.5).clamp(0.0, w - 1.0);
    let fy = (sy - 0.5).clamp(0.0, h - 1.0);
    let x0 = fx.floor() as usize;
    let y0 = fy.floor() as usize;
    let x1 = (x0 + 1).min(img.width - 1);
    let y1 = (y0 + 1).min(img.height - 1);
    let tx = (fx - x0 as f64) as f32;
    let ty = (fy - y0 as f64) as f32;
    let idx = |x: usize, y: usize| y * img.width + x;
    let (a, b, c, d) = (
        img.data[idx(x0, y0)],
        img.data[idx(x1, y0)],
        img.data[idx(x0, y1)],
        img.data[idx(x1, y1)],
    );
    let mut p = [0f32; 3];
    for ch in 0..3 {
        let top = a[ch] + (b[ch] - a[ch]) * tx;
        let bot = c[ch] + (d[ch] - c[ch]) * tx;
        p[ch] = top + (bot - top) * ty;
    }
    let m = excluded.data[idx(x0, y0)]
        || (tx > 0.0 && excluded.data[idx(x1, y0)])
        || (ty > 0.0 && excluded.data[idx(x0, y1)])
        || (tx > 0.0 && ty > 0.0 && excluded.data[idx(x1, y1)]);
    (p, m)
}

/// Mirror left to right (exact pixel permutation).
pub fn flip_h<T: Copy + Send + Sync>(img: &Image<T>) -> Image<T> {
    permuted(
        img,
        ViewTurn {
            rotate90: 0,
            flip: true,
        },
    )
}

/// Rotate by `quarter_turns × 90°` clockwise (exact pixel permutation).
pub fn rotate90<T: Copy + Send + Sync>(img: &Image<T>, quarter_turns: i32) -> Image<T> {
    permuted(
        img,
        ViewTurn {
            rotate90: quarter_turns,
            flip: false,
        },
    )
}

/// An image turned and flipped as the output is (FR-GEO-03); one that
/// isn't comes back as it is, uncopied.
fn oriented<T: Copy + Send + Sync>(img: Image<T>, turn: ViewTurn) -> Image<T> {
    if turn.rotate90.rem_euclid(4) == 0 && !turn.flip {
        img
    } else {
        permuted(&img, turn)
    }
}

/// A copy of an image turned by quarter turns clockwise, then flipped: one
/// pass, each output pixel read from where the turns and the flip take it.
fn permuted<T: Copy + Send + Sync>(img: &Image<T>, turn: ViewTurn) -> Image<T> {
    let (w, h) = (img.width, img.height);
    let turns = turn.rotate90.rem_euclid(4);
    let (ow, oh) = if turns % 2 == 1 { (h, w) } else { (w, h) };
    let source = |x: usize, y: usize| {
        let x = if turn.flip { ow - 1 - x } else { x };
        match turns {
            0 => y * w + x,
            // Clockwise: out(x, y) = in(y, h − 1 − x).
            1 => (h - 1 - x) * w + y,
            2 => (h - 1 - y) * w + (w - 1 - x),
            // Counter-clockwise: out(x, y) = in(w − 1 − y, x).
            _ => x * w + (w - 1 - y),
        }
    };
    Image::from_vec(
        ow,
        oh,
        (0..ow * oh)
            .into_par_iter()
            .map(|i| img.data[source(i % ow, i / ow)])
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_base_eyedropper_starts_on_the_rebate_above_the_frame() {
        let near = |a: Crop, b: [f32; 4]| {
            [a.x, a.y, a.w, a.h]
                .iter()
                .zip(b)
                .all(|(a, b)| (a - b).abs() < 1e-6)
        };
        let frame = |top: f32| [[0.2, top], [0.8, top], [0.8, 0.9], [0.2, 0.9]];
        // Centred over the frame, a fortieth of the view above its top edge.
        let probe = base_probe(frame(0.1));
        assert!(near(probe, [0.46, 0.065, 0.08, 0.02]), "{probe:?}");
        // Over a frame at the view's top, it stays inside the view.
        let probe = base_probe(frame(0.0));
        assert!(near(probe, [0.46, 0.0, 0.08, 0.01]), "{probe:?}");
    }

    const NONE: ScanOptics = ScanOptics {
        k1: 0.0,
        aspect: None,
        mirrored: false,
    };

    fn run(g: &Geometry, img: &RgbImage, scale: f32) -> (RgbImage, Mask) {
        apply(
            &Stage3::cropped(g, NONE),
            img,
            &Mask::none(img.width, img.height),
            scale,
        )
    }

    fn gradient(w: usize, h: usize) -> RgbImage {
        RgbImage::from_vec(
            w,
            h,
            (0..w * h)
                .map(|i| [(i % w) as f32, (i / w) as f32, 1.0])
                .collect(),
        )
    }

    #[test]
    fn identity_is_exact() {
        let img = gradient(40, 30);
        let (out, m) = run(&Geometry::default(), &img, 1.0);
        assert_eq!(out, img);
        assert_eq!(m.count(), 0);
    }

    #[test]
    fn owned_identity_is_a_move_and_matches_apply() {
        let img = gradient(40, 30);
        let ptr = img.data.as_ptr();
        let g = Geometry::default();
        let (out, _) = apply_owned(&Stage3::cropped(&g, NONE), img, Mask::none(40, 30), 1.0);
        assert_eq!(out.data.as_ptr(), ptr, "no copy");
        let g = Geometry {
            rotate90: 1,
            corners: Some(Geometry::placed_rect(5.0, 4.0, 25.0, 20.0)),
            ..Default::default()
        };
        let img = gradient(40, 30);
        assert_eq!(
            apply_owned(
                &Stage3::cropped(&g, NONE),
                img.clone(),
                Mask::none(40, 30),
                1.0
            ),
            run(&g, &img, 1.0)
        );
    }

    #[test]
    fn integer_corners_crop_exactly() {
        let img = gradient(40, 30);
        let g = Geometry {
            corners: Some(Geometry::placed_rect(5.0, 4.0, 25.0, 20.0)),
            ..Default::default()
        };
        let (out, _) = run(&g, &img, 1.0);
        assert_eq!((out.width, out.height), (20, 16));
        assert_eq!(out.get(0, 0), &[5.0, 4.0, 1.0]);
        assert_eq!(out.get(19, 15), &[24.0, 19.0, 1.0]);
    }

    fn sized(
        g: &Geometry,
        extent: Extent,
        img: &RgbImage,
        scale: f32,
        size: [usize; 2],
    ) -> (RgbImage, Mask) {
        apply_sized(
            &Stage3 {
                geometry: g,
                optics: NONE,
                extent,
            },
            img,
            &Mask::none(img.width, img.height),
            scale,
            size,
        )
    }

    /// Vertical stripes of `period` image pixels, between 0.2 and 0.8.
    fn grating(w: usize, h: usize, period: f64) -> RgbImage {
        RgbImage::from_vec(
            w,
            h,
            (0..w * h)
                .map(|i| {
                    [(0.5 + 0.3 * (std::f64::consts::TAU * ((i % w) as f64 + 0.5) / period).sin())
                        as f32; 3]
                })
                .collect(),
        )
    }

    /// How far a row's values swing about their mean, away from the ends.
    fn swing(img: &RgbImage) -> f32 {
        let row: Vec<f32> = (8..img.width - 8)
            .map(|x| img.get(x, img.height / 2)[0])
            .collect();
        let mean = row.iter().sum::<f32>() / row.len() as f32;
        row.iter().map(|v| (v - mean).abs()).fold(0.0, f32::max)
    }

    #[test]
    fn a_view_gets_exactly_the_pixels_it_shows() {
        let img = gradient(300, 200);
        let turned = Geometry {
            rotate90: 1,
            corners: Some(Geometry::placed_rect(10.5, 7.25, 290.0, 190.0)),
            ..Default::default()
        };
        for (g, size) in [
            (Geometry::default(), [123, 82]),
            (turned.clone(), [61, 93]),
            (
                Geometry {
                    straighten: 3.0,
                    ..Default::default()
                },
                [151, 101],
            ),
        ] {
            let (out, mask) = sized(&g, Extent::Crop, &img, 1.0, size);
            assert_eq!([out.width, out.height], size, "{g:?}");
            assert_eq!([mask.width, mask.height], size);
        }
        // A region: the tile's own pixels, however its normalised rect rounds.
        let (out, _) = sized(
            &turned,
            Extent::Region(Crop {
                x: 0.25,
                y: 0.5,
                w: 0.33,
                h: 0.25,
            }),
            &img,
            1.0,
            [37, 29],
        );
        assert_eq!([out.width, out.height], [37, 29]);
    }

    #[test]
    fn a_view_at_the_images_own_scale_shows_the_exports_pixels() {
        let img = gradient(300, 200);
        let turned = Geometry {
            rotate90: 3,
            corners: Some(Geometry::placed_rect(5.0, 4.0, 285.0, 190.0)),
            ..Default::default()
        };
        let tilted = Geometry {
            straighten: 2.5,
            ..Default::default()
        };
        for g in [Geometry::default(), turned, tilted] {
            let export = run(&g, &img, 1.0);
            let view = sized(
                &g,
                Extent::Crop,
                &img,
                1.0,
                [export.0.width, export.0.height],
            );
            if g.straighten == 0.0 {
                assert_eq!(view, export, "{g:?}");
            }
            // A fractional crop in whole pixels is a hair off its scale: sampled as the export is, not windowed.
            let (a, b) = (view.0.get(80, 90)[0], export.0.get(80, 90)[0]);
            assert!((a - b).abs() < 0.5, "{g:?}: {a} against {b}");
        }
    }

    #[test]
    fn a_smaller_view_keeps_what_it_can_show_and_drops_what_would_alias() {
        // A third of the size: stripes of 16 image pixels are 5.3 output
        // pixels, well inside what the output can show; stripes of 2.5 are
        // 0.83, past its Nyquist limit of 2, where one sample every third
        // pixel turns them into a false pattern of 5 output pixels at full
        // strength.
        let (w, h) = (420, 42);
        let g = Geometry::default();
        let (coarse, _) = sized(&g, Extent::Crop, &grating(w, h, 16.0), 1.0, [w / 3, h / 3]);
        assert!(
            swing(&coarse) > 0.27,
            "the detail it can show stays: {}",
            swing(&coarse)
        );
        let fine = grating(w, h, 2.5);
        let sampled = RgbImage::from_vec(
            w / 3,
            h / 3,
            (0..(w / 3) * (h / 3))
                .map(|i| *fine.get(i % (w / 3) * 3 + 1, i / (w / 3) * 3 + 1))
                .collect(),
        );
        assert!(
            swing(&sampled) > 0.25,
            "a point sample aliases: {}",
            swing(&sampled)
        );
        let (windowed, _) = sized(&g, Extent::Crop, &fine, 1.0, [w / 3, h / 3]);
        assert!(
            swing(&windowed) < 0.03,
            "the window drops it: {}",
            swing(&windowed)
        );
    }

    #[test]
    fn an_export_at_a_long_edge_drops_what_would_alias_as_a_view_does() {
        // #316: it took one bilinear sample per output pixel.
        let (w, h) = (420, 42);
        let fine = grating(w, h, 2.5);
        let (export, _) = apply_at(
            &Stage3::cropped(&Geometry::default(), NONE),
            &fine,
            &Mask::none(w, h),
            1.0,
            1.0 / 3.0,
        );
        assert_eq!([export.width, export.height], [w / 3, h / 3]);
        assert!(swing(&export) < 0.03, "{}", swing(&export));
        let (coarse, _) = apply_at(
            &Stage3::cropped(&Geometry::default(), NONE),
            &grating(w, h, 16.0),
            &Mask::none(w, h),
            1.0,
            1.0 / 3.0,
        );
        assert!(swing(&coarse) > 0.27, "{}", swing(&coarse));
    }

    #[test]
    fn a_smaller_view_of_light_is_never_negative() {
        // A bright hole on black film: the window's undershoot beside it.
        let (w, h) = (90, 30);
        let img = RgbImage::from_vec(
            w,
            h,
            (0..w * h)
                .map(|i| {
                    if (40..50).contains(&(i % w)) {
                        [1.0; 3]
                    } else {
                        [0.0; 3]
                    }
                })
                .collect(),
        );
        let (out, _) = sized(&Geometry::default(), Extent::Crop, &img, 1.0, [37, 12]);
        assert!(out.data.iter().flatten().all(|&v| v >= 0.0));
        assert!(out.data.iter().flatten().any(|&v| v > 0.5));
    }

    #[test]
    fn corners_scale_to_a_proxy() {
        let img = gradient(20, 15);
        let g = Geometry {
            corners: Some(Geometry::placed_rect(10.0, 8.0, 30.0, 24.0)),
            ..Default::default()
        };
        let (out, _) = run(&g, &img, 0.5);
        assert_eq!((out.width, out.height), (10, 8));
        assert_eq!(out.get(0, 0), &[5.0, 4.0, 1.0]);
    }

    #[test]
    fn rotate90_and_flip() {
        let img = Image::from_vec(3, 2, vec![1, 2, 3, 4, 5, 6]);
        // 1 2 3      cw:  4 1
        // 4 5 6           5 2
        //                 6 3
        assert_eq!(rotate90(&img, 1).data, vec![4, 1, 5, 2, 6, 3]);
        assert_eq!(rotate90(&img, -1).data, vec![3, 6, 2, 5, 1, 4]);
        assert_eq!(rotate90(&img, 2).data, vec![6, 5, 4, 3, 2, 1]);
        assert_eq!(rotate90(&rotate90(&img, 1), 3), img);
        assert_eq!(flip_h(&img).data, vec![3, 2, 1, 6, 5, 4]);
    }

    /// A 400×300 frame with a horizontal band tilted counter-clockwise by 2°
    /// (it rises to the right).
    fn ccw_tilted_band() -> RgbImage {
        let (w, h) = (400, 300);
        let theta = 2f64.to_radians();
        let (cx, cy) = (200.0, 150.0);
        let data = (0..w * h)
            .map(|i| {
                let (x, y) = ((i % w) as f64 + 0.5 - cx, (i / w) as f64 + 0.5 - cy);
                let yr = x * theta.sin() + y * theta.cos();
                let v = if yr.abs() < 20.0 { 1.0 } else { 0.0 };
                [v, v, v]
            })
            .collect();
        RgbImage::from_vec(w, h, data)
    }

    /// The band is horizontal: the same rows are lit at the left and right.
    fn assert_band_is_level(out: &RgbImage) {
        let lit = |x: usize| {
            (0..out.height)
                .filter(|&y| out.get(x, y)[0] > 0.5)
                .collect::<Vec<_>>()
        };
        let (l, r) = (lit(10), lit(out.width - 10));
        assert!((l.len() as i64 - r.len() as i64).abs() <= 1);
        assert!(
            (l[0] as i64 - r[0] as i64).abs() <= 1,
            "{:?} vs {:?}",
            l.first(),
            r.first()
        );
    }

    #[test]
    fn straightening_stays_inside_and_levels_a_tilted_edge() {
        // Turning clockwise by 2° straightens a 2° counter-clockwise tilt.
        let img = ccw_tilted_band();
        let g = Geometry {
            straighten: 2.0,
            ..Default::default()
        };
        let (out, mask) = run(&g, &img, 1.0);
        assert!(out.width < img.width && out.height < img.height);
        assert_eq!(
            mask.count(),
            0,
            "the crop never samples outside the picture"
        );
        assert_band_is_level(&out);
        // The largest crop at the frame's own aspect: 400 × 300 → 4:3.
        assert!(
            (out.width as f64 / out.height as f64 - 4.0 / 3.0).abs() < 0.01,
            "{}×{}",
            out.width,
            out.height
        );
    }

    #[test]
    fn a_flip_mirrors_the_output_left_to_right_as_shown_at_every_turn() {
        // A small image with one bright pixel near its top left.
        let mut img = RgbImage::from_vec(8, 6, vec![[0.0; 3]; 48]);
        img.data[6 + 1] = [1.0; 3];
        let bright = |out: &RgbImage| {
            let i = out
                .data
                .iter()
                .position(|p| p[0] > 0.5)
                .expect("the bright pixel");
            (i % out.width, i / out.width)
        };
        for rotate90 in 0..4 {
            let (plain, _) = run(
                &Geometry {
                    rotate90,
                    ..Default::default()
                },
                &img,
                1.0,
            );
            let (flipped, _) = run(
                &Geometry {
                    rotate90,
                    flip: true,
                    ..Default::default()
                },
                &img,
                1.0,
            );
            let ((x, y), (fx, fy)) = (bright(&plain), bright(&flipped));
            assert_eq!(
                (fx, fy),
                (plain.width - 1 - x, y),
                "rot {rotate90}: left to right, at the same height"
            );
        }
    }

    #[test]
    fn straightening_as_shown_levels_a_flipped_frame() {
        // Captured mirrored: flipped back, the band shows a 2°
        // counter-clockwise tilt, so 2° clockwise as shown straightens it,
        // whichever flip it is.
        let img = flip_h(&ccw_tilted_band());
        for (flip, mirrored) in [(true, false), (false, true)] {
            let mut g = Geometry {
                flip,
                ..Default::default()
            };
            g.set_shown_straighten(2.0, mirrored);
            assert_eq!(
                (g.straighten, g.shown_straighten(mirrored)),
                (-2.0, 2.0),
                "kept before the flip"
            );
            let (out, _) = apply(
                &Stage3::cropped(&g, ScanOptics { mirrored, ..NONE }),
                &img,
                &Mask::none(img.width, img.height),
                1.0,
            );
            assert_band_is_level(&out);
        }
    }

    #[test]
    fn a_flip_mirrors_the_frame_and_never_tilts_or_turns_it() {
        let img = ccw_tilted_band();
        let g = Geometry {
            straighten: 2.0,
            rotate90: 1,
            ..Default::default()
        };
        let (plain, _) = run(&g, &img, 1.0);
        for (flip, mirrored) in [(true, false), (false, true)] {
            let g = Geometry { flip, ..g.clone() };
            let (out, _) = apply(
                &Stage3::cropped(&g, ScanOptics { mirrored, ..NONE }),
                &img,
                &Mask::none(img.width, img.height),
                1.0,
            );
            assert_eq!(
                out.data,
                flip_h(&plain).data,
                "flip {flip}, mirrored {mirrored}"
            );
        }
    }

    #[test]
    fn turns_as_shown_go_clockwise_on_a_flipped_frame_too() {
        let img = gradient(8, 6);
        for (flip, mirrored) in [(false, false), (true, false), (false, true), (true, true)] {
            let with = |turns| {
                let mut g = Geometry {
                    flip,
                    ..Default::default()
                };
                g.set_shown_turns(turns, mirrored);
                assert_eq!(g.shown_turns(mirrored), turns.rem_euclid(4));
                apply(
                    &Stage3::cropped(&g, ScanOptics { mirrored, ..NONE }),
                    &img,
                    &Mask::none(img.width, img.height),
                    1.0,
                )
                .0
            };
            let unturned = with(0);
            for turns in [1, 2, 3, -1] {
                assert_eq!(
                    with(turns).data,
                    rotate90(&unturned, turns).data,
                    "flip {flip}, mirrored {mirrored}, {turns} turns"
                );
            }
        }
    }

    #[test]
    fn a_mirrored_scan_flips_every_frame_back_and_a_frame_flip_undoes_it() {
        let img = gradient(8, 6);
        let mirrored = ScanOptics {
            mirrored: true,
            ..NONE
        };
        let with = |g: &Geometry, optics| {
            apply(
                &Stage3::cropped(g, optics),
                &img,
                &Mask::none(img.width, img.height),
                1.0,
            )
            .0
            .data
        };
        for rotate90 in 0..4 {
            let g = Geometry {
                rotate90,
                ..Default::default()
            };
            let flipped = Geometry {
                flip: true,
                ..g.clone()
            };
            assert_eq!(
                with(&g, mirrored),
                with(&flipped, NONE),
                "rot {rotate90}: the scan's flip is the frame's"
            );
            assert_eq!(
                with(&flipped, mirrored),
                with(&g, NONE),
                "rot {rotate90}: and the frame's undoes it"
            );
        }
        // An identity geometry still flips.
        let g = Geometry::default();
        let (out, _) = apply_owned(
            &Stage3::cropped(&g, mirrored),
            img.clone(),
            Mask::none(img.width, img.height),
            1.0,
        );
        assert_eq!(out.data, flip_h(&img).data);
    }

    #[test]
    fn a_mirrored_scan_never_moves_the_crop_and_its_view_shows_the_flip() {
        let g = Geometry {
            corners: Some(Geometry::placed_rect(0.0, 0.0, 3000.0, 2000.0)),
            crop: Some(Crop {
                x: 0.1,
                y: 0.2,
                w: 0.4,
                h: 0.4,
            }),
            rotate90: 1,
            ..Default::default()
        };
        let plain = g.resolve([3000.0, 2000.0], NONE);
        let mirrored = g.resolve(
            [3000.0, 2000.0],
            ScanOptics {
                mirrored: true,
                ..NONE
            },
        );
        assert_eq!(mirrored.crop(), plain.crop());
        assert_eq!(
            mirrored.layout(None, None).turn,
            ViewTurn {
                rotate90: 1,
                flip: true
            }
        );
        let flipped = Geometry { flip: true, ..g }.resolve(
            [3000.0, 2000.0],
            ScanOptics {
                mirrored: true,
                ..NONE
            },
        );
        assert_eq!(
            flipped.layout(None, None).turn,
            ViewTurn {
                rotate90: 1,
                flip: false
            }
        );
    }

    /// A capture whose pixels hold the frame position they show, under a
    /// frame-to-capture map: what a resample of the frame must give back.
    fn capture_of(w: usize, h: usize, to_frame: impl Fn(P2) -> P2) -> RgbImage {
        RgbImage::from_vec(
            w,
            h,
            (0..w * h)
                .map(|i| {
                    let f = to_frame([(i % w) as f64 + 0.5, (i / w) as f64 + 0.5]);
                    [f[0] as f32, f[1] as f32, 1.0]
                })
                .collect(),
        )
    }

    /// The largest error, in frame pixels, between what each output pixel
    /// shows and where it is, over pixels not excluded.
    fn worst(out: &RgbImage, mask: &Mask, origin: P2, per_px: f64) -> f64 {
        let mut worst: f64 = 0.0;
        for y in 0..out.height {
            for x in 0..out.width {
                if mask.data[y * out.width + x] {
                    continue;
                }
                let v = out.get(x, y);
                let want = [
                    origin[0] + (x as f64 + 0.5) * per_px,
                    origin[1] + (y as f64 + 0.5) * per_px,
                ];
                worst = worst.max((v[0] as f64 - want[0]).hypot(v[1] as f64 - want[1]));
            }
        }
        worst
    }

    #[test]
    fn a_keystoned_turned_frame_comes_out_rectangular() {
        // A 600 × 400 frame, turned by 3° and keystoned, on an 800 × 600
        // capture: a homography the tests define themselves.
        let (fw, fh) = (600.0, 400.0);
        let t = 3f64.to_radians();
        let g = Homography([
            [t.cos(), -t.sin(), 110.0],
            [t.sin(), t.cos(), 80.0],
            [0.00012, -0.00008, 1.0],
        ]);
        let to_frame = g.inverse();
        let img = capture_of(800, 600, |p| to_frame.apply(p));
        let corners = [[0.0, 0.0], [fw, 0.0], [fw, fh], [0.0, fh]].map(|f| g.apply(f));
        // The frame's size from the corners: mean lengths of opposite sides.
        let w = (len(sub(corners[1], corners[0])) + len(sub(corners[2], corners[3]))) / 2.0;
        let h = (len(sub(corners[3], corners[0])) + len(sub(corners[2], corners[1]))) / 2.0;
        let geometry = Geometry {
            corners: Some(Corners {
                points: corners.map(|p| p.map(|v| v as f32)),
                origin: CornerOrigin::Detected,
            }),
            crop: Some(Crop::WHOLE),
            ..Default::default()
        };
        // At full resolution: the corners are in the image's own pixels.
        let scale: f32 = 1.0;
        let r = geometry.resolve([800.0, 600.0], NONE);
        let (out, mask) = apply(
            &Stage3 {
                geometry: &geometry,
                optics: NONE,
                extent: Extent::Frame,
            },
            &img,
            &Mask::none(800, 600),
            scale,
        );
        // Each output pixel shows the frame point it stands for, scaled from
        // the resolved frame (W × H) to the true one (600 × 400).
        let [rw, rh] = r.frame_size();
        let mut worst_px: f64 = 0.0;
        for y in 2..out.height - 2 {
            for x in 2..out.width - 2 {
                if mask.data[y * out.width + x] {
                    continue;
                }
                let v = out.get(x, y);
                let want = [
                    (x as f64 + 0.5) / scale as f64 / rw * fw,
                    (y as f64 + 0.5) / scale as f64 / rh * fh,
                ];
                worst_px = worst_px
                    .max((v[0] as f64 - want[0]).hypot(v[1] as f64 - want[1]) * scale as f64);
            }
        }
        assert!(
            (r.frame_size()[0] - w).abs() < 1e-3 && (r.frame_size()[1] - h).abs() < 1e-3,
            "{:?} vs {w} × {h}",
            r.frame_size()
        );
        assert!(worst_px < 0.5, "off by {worst_px:.3} output pixels");
    }

    #[test]
    fn perspective_off_turns_the_frame_but_keeps_the_keystone() {
        // A rectangle turned by 2° about its centre: Off and Auto agree.
        let (cx, cy, t) = (400.0f64, 300.0f64, 2f64.to_radians());
        let rect = [
            [-250.0, -150.0],
            [250.0, -150.0],
            [250.0, 150.0],
            [-250.0, 150.0],
        ]
        .map(|[x, y]: [f64; 2]| {
            [
                (cx + x * t.cos() - y * t.sin()) as f32,
                (cy + x * t.sin() + y * t.cos()) as f32,
            ]
        });
        let at = |perspective, points| {
            Geometry {
                corners: Some(Corners {
                    points,
                    origin: CornerOrigin::Placed,
                }),
                perspective,
                ..Default::default()
            }
            .resolve([800.0, 600.0], NONE)
        };
        let (auto, off) = (at(Perspective::Auto, rect), at(Perspective::Off, rect));
        for p in [[0.0, 0.0], [500.0, 0.0], [250.0, 150.0], [500.0, 300.0]] {
            let (a, o) = (auto.source_of(p), off.source_of(p));
            assert!(
                (a[0] - o[0]).abs() < 1e-3 && (a[1] - o[1]).abs() < 1e-3,
                "{a:?} {o:?}"
            );
        }
        // Keystoned: Off keeps the frame's top edge where the corners' turn
        // puts it, so the keystone stays in the picture.
        let key = [
            [300.0, 100.0],
            [500.0, 100.0],
            [560.0, 400.0],
            [240.0, 400.0],
        ];
        let off = at(Perspective::Off, key);
        let auto = at(Perspective::Auto, key);
        assert!(
            (auto.source_of([0.0, 0.0])[0] - 300.0).abs() < 1e-6,
            "Auto: the frame's corner on the corner"
        );
        assert!(
            (off.source_of([0.0, 0.0])[0] - 300.0).abs() > 10.0,
            "Off: a rectangle, not the keystoned quad"
        );
    }

    /// The undistorted position of a captured point under the tests' own
    /// k1 model, by bisection on the radius.
    fn undistorted(p: P2, k1: f64, centre: P2, half_diag: f64) -> P2 {
        let d = sub(p, centre);
        let rd = len(d) / half_diag;
        if rd == 0.0 {
            return p;
        }
        let (mut lo, mut hi) = (0.0, 2.0 * rd + 1.0);
        for _ in 0..60 {
            let ru = (lo + hi) / 2.0;
            if ru * (1.0 + k1 * ru * ru) < rd {
                lo = ru;
            } else {
                hi = ru;
            }
        }
        add(centre, mul(d, lo / rd))
    }

    #[test]
    fn a_known_k1_is_removed() {
        for k1 in [0.08, -0.06] {
            let (w, h) = (640usize, 480usize);
            let centre = [w as f64 / 2.0, h as f64 / 2.0];
            let half = (w as f64).hypot(h as f64) / 2.0;
            let img = capture_of(w, h, |p| undistorted(p, k1, centre, half));
            let optics = ScanOptics {
                k1: k1 as f32,
                ..NONE
            };
            let g = Geometry {
                crop: Some(Crop::WHOLE),
                ..Default::default()
            };
            let (out, mask) = apply(
                &Stage3 {
                    geometry: &g,
                    optics,
                    extent: Extent::Frame,
                },
                &img,
                &Mask::none(w, h),
                1.0,
            );
            assert_eq!((out.width, out.height), (w, h));
            assert!(mask.count() < w * h / 2, "most of it is in the picture");
            let err = worst(&out, &mask, [0.0, 0.0], 1.0);
            assert!(err < 0.5, "k1 {k1}: off by {err:.3} px");
        }
    }

    /// Every corner of the crop, turned back into the frame, is in it.
    fn crop_is_inside(r: &Resolved) -> bool {
        r.crop.corners().into_iter().all(|p| r.inside(p))
    }

    #[test]
    fn the_crop_keeps_the_formats_aspect_and_the_picture_at_every_angle() {
        let corners = Some(Geometry::placed_rect(100.0, 80.0, 3700.0, 2480.0));
        for aspect in [Some(1.5), Some(1.0), Some(0.74), None] {
            for tenths in -100..=100 {
                let g = Geometry {
                    corners,
                    straighten: tenths as f32 / 10.0,
                    ..Default::default()
                };
                let r = g.resolve([4000.0, 2667.0], ScanOptics { aspect, ..NONE });
                assert!(crop_is_inside(&r), "{aspect:?} {tenths}");
                let a = r.crop.w / r.crop.h;
                assert!((a - r.aspect).abs() < 1e-9, "aspect {a} vs {}", r.aspect);
                let long = a.max(1.0 / a);
                let want = aspect.map_or(3600.0 / 2400.0, |v: f32| (v as f64).max(1.0 / v as f64));
                assert!((long - want).abs() < 1e-6, "{long} vs {want}");
                // The frame's own orientation: it's wider than tall.
                assert!(a >= 1.0);
            }
        }
    }

    /// A frame 3000 × 2000 that fills its capture, cropped at 3:2.
    fn placed_3000x2000(g: Geometry) -> Resolved {
        Geometry {
            corners: Some(Geometry::placed_rect(0.0, 0.0, 3000.0, 2000.0)),
            ..g
        }
        .resolve(
            [3000.0, 2000.0],
            ScanOptics {
                aspect: Some(1.5),
                ..NONE
            },
        )
    }

    /// Two crops agree to `tol` in every coordinate.
    fn assert_crops_close(a: Crop, b: Crop, tol: f32, what: &str) {
        for (u, v) in [(a.x, b.x), (a.y, b.y), (a.w, b.w), (a.h, b.h)] {
            assert!((u - v).abs() < tol, "{what}: {a:?} vs {b:?}");
        }
    }

    #[test]
    fn a_crop_set_from_outside_is_clamped_not_refused() {
        let r = placed_3000x2000(Geometry {
            straighten: 4.0,
            ..Default::default()
        });
        let mut probe = r.clone();
        for crop in [
            Crop {
                x: 0.4,
                y: 0.4,
                w: 0.2,
                h: 0.2,
            },
            Crop {
                x: -0.5,
                y: -0.5,
                w: 2.0,
                h: 2.0,
            },
            Crop {
                x: 0.9,
                y: 0.0,
                w: 0.5,
                h: 0.3,
            },
            Crop {
                x: 1.5,
                y: 1.5,
                w: 0.1,
                h: 0.1,
            },
        ] {
            let c = r.clamp(crop);
            // Pixels are rounded through f32: a hair of tolerance.
            probe.crop = Rect {
                x: c.x as f64 * 3000.0,
                y: c.y as f64 * 2000.0,
                w: c.w as f64 * 3000.0 * (1.0 - 1e-6),
                h: c.h as f64 * 2000.0 * (1.0 - 1e-6),
            };
            assert!(crop_is_inside(&probe), "{crop:?} → {c:?}");
            assert!(
                ((c.w as f64 * 3000.0) / (c.h as f64 * 2000.0) - 1.5).abs() < 1e-4,
                "{c:?}"
            );
        }
        // A crop already inside, at the aspect, stays as it is.
        let inside = r.clamp(Crop {
            x: 0.3,
            y: 0.3,
            w: 0.3,
            h: 0.3,
        });
        assert_eq!(r.clamp(inside), inside);
    }

    /// A frame 3000 × 2000, straightened by `straighten`, with a 3:2 crop
    /// set in the middle; the view isn't turned, so view and frame agree.
    fn crop_mode(straighten: f32) -> (Resolved, Crop) {
        let r = placed_3000x2000(Geometry {
            straighten,
            crop: Some(Crop {
                x: 0.35,
                y: 0.35,
                w: 0.3,
                h: 0.3,
            }),
            ..Default::default()
        });
        let draft = r.layout(None, None).crop;
        (r, draft)
    }

    /// Whether a crop in the view (not turned) is in the picture, to a hair.
    fn shows_only_picture(r: &Resolved, c: Crop) -> bool {
        let mut probe = r.clone();
        probe.crop = Rect {
            x: c.x as f64 * 3000.0,
            y: c.y as f64 * 2000.0,
            w: c.w as f64 * 3000.0 * (1.0 - 1e-6),
            h: c.h as f64 * 2000.0 * (1.0 - 1e-6),
        };
        crop_is_inside(&probe)
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-5
    }

    #[test]
    fn a_moved_crop_keeps_its_size_and_slides_along_the_edge() {
        for straighten in [0.0, 3.0, -2.5] {
            let (r, draft) = crop_mode(straighten);
            // Far to the right and a little down.
            let moved = Crop {
                x: draft.x + 0.6,
                y: draft.y + 0.05,
                ..draft
            };
            let fit = r.fit_view_crop(Some(moved), CropHold::Size, r.view_turn());
            assert!(
                close(fit.w, draft.w) && close(fit.h, draft.h),
                "{straighten}°: the same size, {draft:?} → {fit:?}"
            );
            assert!(shows_only_picture(&r, fit), "{straighten}°: {fit:?}");
            assert!(
                fit.x > draft.x + 0.1 && fit.x < moved.x,
                "{straighten}°: as far right as it goes, {fit:?}"
            );
            if straighten == 0.0 {
                assert!(close(fit.x + fit.w, 1.0), "at the right edge: {fit:?}");
                assert!(
                    close(fit.y, moved.y),
                    "and down as far as it was moved: {fit:?}"
                );
                let further = r.fit_view_crop(
                    Some(Crop {
                        x: moved.x + 0.2,
                        ..moved
                    }),
                    CropHold::Size,
                    r.view_turn(),
                );
                assert_eq!(further, fit, "pushing on doesn't change it");
            }
        }
    }

    #[test]
    fn a_dragged_edge_grows_the_box_from_the_opposite_side_sliding_along_it() {
        for straighten in [0.0, 2.0] {
            let (r, draft) = crop_mode(straighten);
            // Moved up against the top first, so growing about its middle would hit the top at once.
            let high = r.fit_view_crop(
                Some(Crop { y: 0.0, ..draft }),
                CropHold::Size,
                r.view_turn(),
            );
            let grown = |w: f32| high.h * w / high.w;
            // The right edge pushed far out: the left side holds its line.
            let (w, mid) = (high.w + 0.9, high.y + high.h / 2.0);
            let pushed = Crop {
                x: high.x,
                y: mid - grown(w) / 2.0,
                w,
                h: grown(w),
            };
            let fit = r.fit_view_crop(
                Some(pushed),
                CropHold::Side {
                    side: CropSide::Left,
                    at: high.x,
                },
                r.view_turn(),
            );
            assert!(
                close(fit.x, high.x),
                "{straighten}°: the left side stays, {fit:?}"
            );
            assert!(
                shows_only_picture(&r, fit) && close((fit.w * 3000.0) / (fit.h * 2000.0), 1.5),
                "{straighten}°: {fit:?}"
            );
            // Holding the left edge's middle instead stops as soon as the top is reached.
            let middle = r.fit_view_crop(
                Some(pushed),
                CropHold::Point { at: [high.x, mid] },
                r.view_turn(),
            );
            assert!(
                fit.w > middle.w + 0.1,
                "{straighten}°: slides down to grow, {fit:?} vs {middle:?}"
            );
            if straighten == 0.0 {
                assert!(
                    close(fit.x + fit.w, 1.0) && close(fit.y, 0.0),
                    "to the right edge, still at the top: {fit:?}"
                );
            }
        }
    }

    #[test]
    fn a_held_side_stays_on_its_line_in_a_turned_and_flipped_view() {
        for (rotate90, flip) in [(1, false), (2, true), (3, true)] {
            let r = placed_3000x2000(Geometry {
                straighten: 1.0,
                crop: Some(Crop {
                    x: 0.35,
                    y: 0.35,
                    w: 0.3,
                    h: 0.3,
                }),
                rotate90,
                flip,
                ..Default::default()
            });
            let draft = r.layout(None, None).crop;
            // The bottom edge pushed far down: the top side holds its line.
            let h = draft.h + 0.9;
            let w = draft.w * h / draft.h;
            let pushed = Crop {
                x: draft.x + draft.w / 2.0 - w / 2.0,
                y: draft.y,
                w,
                h,
            };
            let fit = r.fit_view_crop(
                Some(pushed),
                CropHold::Side {
                    side: CropSide::Top,
                    at: draft.y,
                },
                r.view_turn(),
            );
            assert!(
                close(fit.y, draft.y) && fit.h > draft.h + 0.05,
                "rot {rotate90} flip {flip}: {draft:?} → {fit:?}"
            );
            // In the picture at the aspect: fitting it again changes nothing.
            let again = r.fit_view_crop(Some(fit), CropHold::Centre, r.view_turn());
            assert_crops_close(fit, again, 1e-4, &format!("rot {rotate90} flip {flip}"));
        }
    }

    /// At a tilt the largest box touches the picture's edges with its
    /// corners, and the view's `f32` puts them a hair either side. Held,
    /// they stay where they are and the box can't grow: it doesn't shrink
    /// or wander off.
    #[test]
    fn a_corner_or_side_held_on_a_tilted_pictures_edge_stays_put() {
        for straighten in [3.0, -3.0, 0.7, -0.7] {
            let r = placed_3000x2000(Geometry {
                straighten,
                ..Default::default()
            });
            let largest = r.layout(None, None).crop;
            let same = |c: Crop, what: &str| {
                assert_crops_close(largest, c, 1e-5, &format!("{straighten}° {what}"))
            };
            let (x0, y0, x1, y1) = (
                largest.x,
                largest.y,
                largest.x + largest.w,
                largest.y + largest.h,
            );
            let (w, h) = (largest.w + 0.2, largest.h + 0.2);
            // Each corner held, the opposite one dragged well out.
            for (at, out) in [
                ([x0, y0], Crop { x: x0, y: y0, w, h }),
                (
                    [x1, y0],
                    Crop {
                        x: x1 - w,
                        y: y0,
                        w,
                        h,
                    },
                ),
                (
                    [x1, y1],
                    Crop {
                        x: x1 - w,
                        y: y1 - h,
                        w,
                        h,
                    },
                ),
                (
                    [x0, y1],
                    Crop {
                        x: x0,
                        y: y1 - h,
                        w,
                        h,
                    },
                ),
            ] {
                same(
                    r.fit_view_crop(Some(out), CropHold::Point { at }, r.view_turn()),
                    &format!("corner {at:?}"),
                );
            }
            // Each side held, the opposite edge pushed well out.
            let mid = |a: f32, b: f32, len: f32| (a + b) / 2.0 - len / 2.0;
            for (side, at, out) in [
                (
                    CropSide::Left,
                    x0,
                    Crop {
                        x: x0,
                        y: mid(y0, y1, h),
                        w,
                        h,
                    },
                ),
                (
                    CropSide::Right,
                    x1,
                    Crop {
                        x: x1 - w,
                        y: mid(y0, y1, h),
                        w,
                        h,
                    },
                ),
                (
                    CropSide::Top,
                    y0,
                    Crop {
                        x: mid(x0, x1, w),
                        y: y0,
                        w,
                        h,
                    },
                ),
                (
                    CropSide::Bottom,
                    y1,
                    Crop {
                        x: mid(x0, x1, w),
                        y: y1 - h,
                        w,
                        h,
                    },
                ),
            ] {
                same(
                    r.fit_view_crop(Some(out), CropHold::Side { side, at }, r.view_turn()),
                    &format!("{side:?} side"),
                );
            }
        }
    }

    #[test]
    fn a_box_drawn_before_the_view_turned_lands_where_that_crop_is_now() {
        let at = |rotate90, flip| {
            placed_3000x2000(Geometry {
                straighten: 2.0,
                rotate90,
                flip,
                ..Default::default()
            })
        };
        let before = at(0, false);
        let drawn = before.fit_view_crop(
            Some(Crop {
                x: 0.2,
                y: 0.15,
                w: 0.5,
                h: 0.5,
            }),
            CropHold::Centre,
            before.view_turn(),
        );
        let kept = before.crop_from_view(drawn);
        for (rotate90, flip) in [(1, false), (2, false), (3, true), (0, true)] {
            let after = at(rotate90, flip);
            let fit = after.fit_view_crop(Some(drawn), CropHold::Centre, before.view_turn());
            let now = after.crop_from_view(fit);
            assert_crops_close(kept, now, 1e-5, &format!("rot {rotate90} flip {flip}"));
        }
    }

    #[test]
    fn a_dragged_corner_stops_at_the_picture_and_the_opposite_one_stays() {
        for straighten in [0.0, 2.0] {
            let (r, draft) = crop_mode(straighten);
            let w = draft.w + 0.9;
            let dragged = Crop {
                w,
                h: draft.h * w / draft.w,
                ..draft
            };
            let fit = r.fit_view_crop(
                Some(dragged),
                CropHold::Point {
                    at: [draft.x, draft.y],
                },
                r.view_turn(),
            );
            assert!(
                close(fit.x, draft.x) && close(fit.y, draft.y),
                "{straighten}°: the corner stays, {fit:?}"
            );
            assert!(
                fit.w > draft.w + 0.05 && shows_only_picture(&r, fit),
                "{straighten}°: {fit:?}"
            );
        }
    }

    #[test]
    fn a_box_moved_bigger_than_the_picture_is_the_largest_crop() {
        let (r, _) = crop_mode(4.0);
        let (fit, largest) = (
            r.fit_view_crop(
                Some(Crop {
                    x: -0.1,
                    y: -0.1,
                    w: 1.2,
                    h: 1.2,
                }),
                CropHold::Size,
                r.view_turn(),
            ),
            r.fit_view_crop(None, CropHold::Size, r.view_turn()),
        );
        assert_crops_close(fit, largest, 1e-5, "moved");
    }

    #[test]
    fn view_coordinates_round_trip_through_every_turn_and_flip() {
        for rotate90 in 0..4 {
            for flip in [false, true] {
                let g = Geometry {
                    corners: Some(Geometry::placed_rect(50.0, 40.0, 3050.0, 2040.0)),
                    straighten: -1.5,
                    crop: Some(Crop {
                        x: 0.2,
                        y: 0.25,
                        w: 0.4,
                        h: 0.4,
                    }),
                    rotate90,
                    flip,
                    ..Default::default()
                };
                let r = g.resolve(
                    [3200.0, 2200.0],
                    ScanOptics {
                        aspect: Some(1.5),
                        ..NONE
                    },
                );
                let stored = r.crop();
                let layout = r.layout(None, None);
                let back = r.crop_from_view(layout.crop);
                assert_crops_close(stored, back, 1e-5, &format!("rot {rotate90} flip {flip}"));
                // A quarter turn swaps the view's sides.
                let [vw, vh] = layout.frame_size;
                assert_eq!(vw > vh, rotate90 % 2 == 0, "rot {rotate90}: {vw}×{vh}");
                assert!(layout
                    .corners
                    .iter()
                    .flatten()
                    .all(|v| (0.0..=1.0).contains(v)));
                // Crop mode's draft fits as the crop is kept: a crop drawn
                // where it is stays put, one too big comes back inside.
                let fit = r.fit_view_crop(Some(layout.crop), CropHold::Centre, r.view_turn());
                assert_crops_close(
                    fit,
                    layout.crop,
                    1e-5,
                    &format!("rot {rotate90} flip {flip}"),
                );
                let mut wide = r.clone();
                wide.crop = wide.crop_px(
                    r.crop_from_view(r.fit_view_crop(
                        Some(Crop {
                            x: -0.2,
                            y: 0.0,
                            w: 1.4,
                            h: 1.0,
                        }),
                        CropHold::Centre,
                        r.view_turn(),
                    )),
                    Keep::Centre,
                );
                assert!(crop_is_inside(&wide), "rot {rotate90} flip {flip}");
                // None is the largest: the default crop.
                let default = Geometry {
                    crop: None,
                    ..g.clone()
                }
                .resolve(
                    [3200.0, 2200.0],
                    ScanOptics {
                        aspect: Some(1.5),
                        ..NONE
                    },
                );
                assert_eq!(
                    r.fit_view_crop(None, CropHold::Centre, r.view_turn()),
                    default.layout(None, None).crop
                );
            }
        }
    }

    #[test]
    fn a_region_is_that_part_of_the_final_view_at_every_turn_and_flip() {
        let (w, h) = (64usize, 48usize);
        let img = RgbImage::from_vec(
            w,
            h,
            (0..w * h)
                .map(|i| [(i % w) as f32, (i / w) as f32, 0.0])
                .collect(),
        );
        let excluded = Mask::from_vec(w, h, vec![false; w * h]);
        let view = Crop {
            x: 0.5,
            y: 0.25,
            w: 0.5,
            h: 0.5,
        };
        for rotate90 in 0..4 {
            for flip in [false, true] {
                let g = Geometry {
                    rotate90,
                    flip,
                    ..Default::default()
                };
                let (whole, _) = apply(&Stage3::cropped(&g, NONE), &img, &excluded, 1.0);
                let (part, _) = apply(
                    &Stage3 {
                        geometry: &g,
                        optics: NONE,
                        extent: Extent::Region(view),
                    },
                    &img,
                    &excluded,
                    1.0,
                );
                let (x0, y0) = (
                    (view.x * whole.width as f32) as usize,
                    (view.y * whole.height as f32) as usize,
                );
                assert_eq!(
                    (part.width, part.height),
                    (whole.width / 2, whole.height / 2),
                    "rot {rotate90} flip {flip}"
                );
                for y in 0..part.height {
                    for x in 0..part.width {
                        assert_eq!(
                            part.data[y * part.width + x],
                            whole.data[(y0 + y) * whole.width + x0 + x],
                            "rot {rotate90} flip {flip} at {x},{y}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn a_region_asked_for_in_whole_pixels_has_them() {
        let r = Geometry::default().resolve([6000.0, 4000.0], NONE);
        // A 512 px tile of a 3600 × 2400 output, as the UI writes it: five decimals.
        let tile = |v: f64| format!("{:.5}", v).parse::<f32>().unwrap();
        for (i, j) in [(0, 0), (3, 2), (6, 4)] {
            let view = Crop {
                x: tile(i as f64 * 512.0 / 6000.0),
                y: tile(j as f64 * 512.0 / 4000.0),
                w: tile(512.0 / 6000.0),
                h: tile(512.0 / 4000.0),
            };
            let m = r.inverse_map(1.0, Extent::Region(view));
            assert_eq!((m.out_w, m.out_h), (512, 512), "tile {i},{j}");
        }
    }

    #[test]
    fn turning_and_flipping_never_move_the_crop() {
        let base = Geometry {
            corners: Some(Geometry::placed_rect(0.0, 0.0, 300.0, 200.0)),
            crop: Some(Crop {
                x: 0.1,
                y: 0.2,
                w: 0.3,
                h: 0.3,
            }),
            ..Default::default()
        };
        let crop = base.resolve([300.0, 200.0], NONE).crop();
        for rotate90 in 0..4 {
            for flip in [false, true] {
                let g = Geometry {
                    rotate90,
                    flip,
                    ..base.clone()
                };
                assert_eq!(g.resolve([300.0, 200.0], NONE).crop(), crop);
            }
        }
    }

    #[test]
    fn detection_never_moves_placed_corners() {
        let detected = |x: f32, origin| {
            Some(Corners {
                points: [[x, 0.0], [10.0, 0.0], [10.0, 10.0], [x, 10.0]],
                origin,
            })
        };
        let mut g = Geometry::default();
        assert!(g.take_detected(detected(1.0, CornerOrigin::Unsure)));
        assert!(
            !g.take_detected(detected(1.0, CornerOrigin::Unsure)),
            "the same: no change"
        );
        assert!(
            g.take_detected(detected(2.0, CornerOrigin::Detected)),
            "detected corners follow the detection"
        );
        g.corners = Some(Geometry::placed_rect(3.0, 0.0, 10.0, 10.0));
        assert!(!g.take_detected(detected(2.0, CornerOrigin::Detected)));
        assert_eq!(g.corners.unwrap().origin, CornerOrigin::Placed);
    }

    #[test]
    fn serde_matches_spec_example() {
        let json = r#"{ "corners": { "points": [[112, 96], [5890, 101], [5886, 3930], [108, 3925]], "origin": "detected" },
                        "perspective": "auto", "straighten": -0.4, "crop": null, "rotate90": 0, "flip": false }"#;
        let g: Geometry = serde_json::from_str(json).unwrap();
        assert_eq!(g.straighten, -0.4);
        assert_eq!(g.corners.unwrap().origin, CornerOrigin::Detected);
        assert_eq!(g.quad().unwrap()[2], [5886.0, 3930.0]);
        // M2's crop orientation, gone since (FR-GEO-02): read, and left out.
        let crop: Geometry = serde_json::from_str(
            r#"{ "crop": { "x": 0.1, "y": 0.05, "w": 0.8, "h": 0.9 }, "orientation": "portrait" }"#,
        )
        .unwrap();
        assert_eq!(crop.crop.unwrap().w, 0.8);
        assert!(!serde_json::to_string(&crop)
            .unwrap()
            .contains("orientation"));
        assert_eq!(
            crop.perspective,
            Perspective::Auto,
            "fields left out take their defaults"
        );
    }
}
