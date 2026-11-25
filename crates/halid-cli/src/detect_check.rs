//! Frame detection checked on real rolls (FR-GEO-01, FR-CONV-02): the
//! analysis's own detection path run on each roll a golden manifest lists
//! (`[[detect]]`), against corners a person has checked.
//!
//! The truth is frozen in a file per roll, as the golden images are: frames
//! whose crop a person has seen to be right are blessed as found, and the
//! corners of the others are placed by hand in the app, on a copy of the
//! roll, and read from its saved state. A later detection can't move its
//! own labels. Each frame is then
//!
//! - **right** when every corner lies within the tolerance of the truth's,
//!   as a share of the frame's short side, and **wrong** otherwise;
//! - **sure** when detection is (no CHECK CROP), and **unsure** otherwise.
//!
//! A frame sure and wrong is the failure: the operator is told nothing.
//! An unsure frame costs the operator a look, right or not.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use anyhow::{bail, Context, Result};
use halid_core::detect::{self, Detection, Observation};
use halid_core::geometry::CornerOrigin;
use halid_core::model::Format;
use halid_core::LinearFrame;
use halid_engine::analysis;
use halid_io::ScanStore;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

/// The corner error a right frame stays within, as a share of its short
/// side: about 0.1 mm on 35 mm film. Detection keeps its corners 0.3%
/// inside the frame's edges, so corners placed on the edges still match.
pub const TOLERANCE: f32 = 0.005;

/// A frame's corners on its capture: TL, TR, BR, BL in full-resolution
/// pixels, as the app keeps them (§9.6).
type Quad = [[f32; 2]; 4];

/// A `[[detect]]` roll in a golden manifest. Its paths are relative to the
/// manifest, and the roll is only read.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DetectCase {
    pub name: String,
    /// The scan folder.
    pub roll: PathBuf,
    /// Its flat-field RAW. Default: its saved setup's, if it has saved state.
    pub flat: Option<PathBuf>,
    /// Its format (FR-LIB-04), as a scan file names it (`35mm`, `6x6`…).
    /// Default: its saved state's.
    pub format: Option<Format>,
    /// The truth file, which `bless-detect` writes.
    pub truth: PathBuf,
}

/// A roll to find frames on.
#[derive(Clone, Debug)]
pub struct Roll {
    pub name: String,
    pub dir: PathBuf,
    pub flat: Option<PathBuf>,
    pub format: Format,
}

/// A `[[detect]]` roll with its paths resolved: the roll, and where its
/// truth is.
pub struct Case {
    pub roll: Roll,
    pub truth: PathBuf,
}

/// The `[[detect]]` rolls of the golden manifest at `path`, or the one
/// named `only`.
pub fn cases(path: &Path, only: Option<&str>) -> Result<Vec<Case>> {
    let base = path.parent().unwrap_or(Path::new("."));
    let manifest = crate::golden::load_manifest(path)?;
    let cases: Vec<Case> = manifest
        .detect
        .iter()
        .filter(|c| only.is_none_or(|n| c.name == n))
        .map(|c| c.resolve(base))
        .collect::<Result<_>>()?;
    match only {
        Some(name) if cases.is_empty() => bail!("no [[detect]] roll {name} in {}", path.display()),
        _ => Ok(cases),
    }
}

impl DetectCase {
    /// Its paths taken from `base` (the manifest's folder), and what it
    /// leaves out from the scan folder's saved state.
    fn resolve(&self, base: &Path) -> Result<Case> {
        let dir = base.join(&self.roll);
        let saved = if self.flat.is_none() || self.format.is_none() {
            ScanStore::new(&dir, None).peek_scan()?
        } else {
            None
        };
        let format = match (self.format, &saved) {
            (Some(f), _) => f,
            (None, Some(s)) => s.roll.format,
            (None, None) => bail!(
                "{}: no format given, and {} has no saved state to take it from",
                self.name,
                dir.display()
            ),
        };
        let flat = match &self.flat {
            Some(f) => Some(base.join(f)),
            None => saved.as_ref().and_then(|s| {
                s.scan
                    .setup
                    .as_ref()?
                    .flat_field
                    .as_ref()
                    .map(PathBuf::from)
            }),
        };
        Ok(Case {
            roll: Roll {
                name: self.name.clone(),
                dir,
                flat,
                format,
            },
            truth: base.join(&self.truth),
        })
    }
}

impl Roll {
    /// Its RAW files' names, the flat-field's left out.
    pub fn files(&self) -> Result<Vec<String>> {
        let files = halid_io::folder::list_raw_files(&self.dir, self.flat.as_deref())
            .with_context(|| format!("listing {}", self.dir.display()))?;
        Ok(files
            .iter()
            .filter_map(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .collect())
    }
}

/// Corners a person has checked, by RAW file name; `None` for a frame that
/// fills its capture.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Truth {
    pub frames: BTreeMap<String, Option<Quad>>,
}

impl Truth {
    /// The truth file at `path`; empty when there's none yet.
    pub fn load(path: &Path) -> Result<Self> {
        match std::fs::read(path) {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .with_context(|| format!("parsing {}", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e).with_context(|| format!("reading {}", path.display())),
        }
    }

    /// Written a frame to a line, so a change to it reads as one.
    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let frames: Vec<String> = self
            .frames
            .iter()
            .map(|(f, q)| {
                Ok(format!(
                    "    {}: {}",
                    serde_json::to_string(f)?,
                    serde_json::to_string(q)?
                ))
            })
            .collect::<Result<_>>()?;
        let text = format!("{{\n  \"frames\": {{\n{}\n  }}\n}}\n", frames.join(",\n"));
        std::fs::write(path, text).with_context(|| format!("writing {}", path.display()))
    }
}

/// A frame as detection found it on its capture.
pub struct Found {
    pub file: String,
    /// The capture's size, full-resolution pixels.
    pub size: [f32; 2],
    pub detection: Detection,
    /// How many detail pixels of the holder or of light reach into its
    /// crop over one of its sides: none, for a crop detection made.
    pub off_film: usize,
}

impl Found {
    /// Detection is sure of it: it won't say CHECK CROP.
    pub fn sure(&self) -> bool {
        self.detection
            .corners
            .is_none_or(|c| c.origin == CornerOrigin::Detected)
    }

    /// Its corners as found, or its capture's when it fills it.
    fn corners(&self) -> Quad {
        self.detection.corners.map_or(
            [
                [0.0, 0.0],
                [self.size[0], 0.0],
                [self.size[0], self.size[1]],
                [0.0, self.size[1]],
            ],
            |c| c.points,
        )
    }
}

/// A roll's frames as the analysis sees them: decoded at proxy resolution,
/// flat-fielded, and made into their detail proxies.
struct Details {
    files: Vec<PathBuf>,
    flat: Option<analysis::Flat>,
}

impl Details {
    fn of(roll: &Roll) -> Result<Self> {
        Ok(Self {
            files: roll.files()?.iter().map(|f| roll.dir.join(f)).collect(),
            flat: roll.flat.as_deref().map(analysis::load_flat).transpose()?,
        })
    }

    fn get(&self, i: usize) -> Result<LinearFrame> {
        let path = &self.files[i];
        Ok(analysis::detail(
            &analysis::decode(path, self.flat.as_ref())
                .with_context(|| format!("decoding {}", path.display()))?
                .0,
        ))
    }
}

/// Each frame of `roll` found on its capture as the app's analysis finds
/// it: observed on its detail proxy, then placed in the roll's setup.
pub fn find(roll: &Roll) -> Result<Vec<Found>> {
    let details = Details::of(roll)?;
    let observed: Vec<(String, [f32; 2], Option<Observation>)> = (0..details.files.len())
        .into_par_iter()
        .map(|i| {
            let d = details.get(i)?;
            Ok((
                details.files[i]
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                [
                    d.image.width as f32 / d.scale,
                    d.image.height as f32 / d.scale,
                ],
                detect::observe(&d),
            ))
        })
        .collect::<Result<_>>()?;
    // The app reads a frame's detail proxy again from its cache; this
    // decodes it again rather than keep the whole roll's in memory.
    let observations: Vec<Option<Observation>> =
        observed.iter().map(|(_, _, o)| o.clone()).collect();
    let off_film = Mutex::new(vec![0; observations.len()]);
    let detections = analysis::place_roll(&observations, roll.format.aspect(), None, |i, setup| {
        let o = observations[i].as_ref()?;
        let d = details.get(i).ok()?;
        let detection = detect::place(&d, o, setup);
        if let Some([reaching, _]) = detection
            .corners
            .and_then(|c| detect::off_film(&d, c.points))
        {
            off_film.lock().expect("no panic holds it")[i] = reaching;
        }
        Some(detection)
    });
    let off_film = off_film.into_inner().expect("no panic held it");
    Ok(observed
        .into_iter()
        .zip(detections)
        .zip(off_film)
        .map(|(((file, size, _), detection), off_film)| Found {
            file,
            size,
            detection: detection.unwrap_or_default(),
            off_film,
        })
        .collect())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Verdict {
    Right,
    Wrong,
    /// No truth for the frame yet.
    Unchecked,
}

/// One frame, scored.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FrameResult {
    pub file: String,
    pub sure: bool,
    /// The corners found; `None` when the frame fills its capture.
    pub corners: Option<Quad>,
    /// The worst corner's distance from the truth's, as a share of the
    /// frame's short side.
    pub error: Option<f32>,
    pub verdict: Verdict,
    /// The frame's film base sample, and its log density.
    pub base: Option<[f32; 3]>,
    pub base_density: Option<f32>,
    /// See [`Found::off_film`].
    pub off_film: usize,
}

/// A roll, scored.
#[derive(Clone, Debug, Serialize)]
pub struct RollResult {
    pub name: String,
    pub frames: Vec<FrameResult>,
}

impl RollResult {
    /// Frames detection was sure of and got wrong: the failures.
    pub fn sure_and_wrong(&self) -> usize {
        self.frames
            .iter()
            .filter(|f| f.sure && f.verdict == Verdict::Wrong)
            .count()
    }
}

/// Each frame found scored against the truth.
pub fn score(name: &str, found: &[Found], truth: &Truth, tolerance: f32) -> RollResult {
    let frames = found
        .iter()
        .map(|f| {
            let corners = f.detection.corners.map(|c| c.points);
            let error = truth
                .frames
                .get(&f.file)
                .map(|&t| corner_error(corners, t, f.size));
            let verdict = match error {
                None => Verdict::Unchecked,
                Some(e) if e <= tolerance => Verdict::Right,
                Some(_) => Verdict::Wrong,
            };
            let base = f.detection.base;
            FrameResult {
                file: f.file.clone(),
                sure: f.sure(),
                corners,
                error,
                verdict,
                base,
                base_density: base.map(|b| {
                    halid_core::density::transmittance_to_density((b[0] + b[1] + b[2]) / 3.0)
                }),
                off_film: f.off_film,
            }
        })
        .collect();
    RollResult {
        name: name.to_owned(),
        frames,
    }
}

/// The worst distance between two frames' corners, as a share of the
/// truth's short side. A frame with no corners fills its capture of `size`.
fn corner_error(found: Option<Quad>, truth: Option<Quad>, size: [f32; 2]) -> f32 {
    let whole = [
        [0.0, 0.0],
        [size[0], 0.0],
        [size[0], size[1]],
        [0.0, size[1]],
    ];
    let (a, b) = (found.unwrap_or(whole), truth.unwrap_or(whole));
    let len = |p: [f32; 2], q: [f32; 2]| ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2)).sqrt();
    let short =
        ((len(b[0], b[1]) + len(b[3], b[2])) / 2.0).min((len(b[0], b[3]) + len(b[1], b[2])) / 2.0);
    a.iter()
        .zip(&b)
        .map(|(&p, &q)| len(p, q))
        .fold(0.0, f32::max)
        / short.max(1.0)
}

/// How many frames got each verdict.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Verdicts {
    pub right: usize,
    pub wrong: usize,
    pub unchecked: usize,
}

impl Verdicts {
    fn count(&mut self, verdict: Verdict) {
        match verdict {
            Verdict::Right => self.right += 1,
            Verdict::Wrong => self.wrong += 1,
            Verdict::Unchecked => self.unchecked += 1,
        }
    }
}

/// What a set of scored frames adds up to.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Summary {
    pub frames: usize,
    pub checked: usize,
    /// The verdicts on the frames detection was sure of, and on those it
    /// wasn't.
    pub sure: Verdicts,
    pub unsure: Verdicts,
    /// The corner error at the median and at worst, of the checked frames.
    pub error: Option<[f32; 2]>,
}

impl Summary {
    pub fn of<'a>(frames: impl IntoIterator<Item = &'a FrameResult>) -> Self {
        let mut s = Summary::default();
        let mut errors = Vec::new();
        for f in frames {
            s.frames += 1;
            if f.sure {
                s.sure.count(f.verdict);
            } else {
                s.unsure.count(f.verdict);
            }
            errors.extend(f.error);
        }
        s.checked = errors.len();
        errors.sort_by(f32::total_cmp);
        s.error = errors
            .last()
            .map(|&worst| [errors[(errors.len() - 1) / 2], worst]);
        s
    }
}

impl std::fmt::Display for Summary {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let line = |f: &mut std::fmt::Formatter<'_>,
                    what: &str,
                    Verdicts {
                        right,
                        wrong,
                        unchecked,
                    }: Verdicts| {
            write!(
                f,
                "\n  {what:<7}{:>4}: {right} right, {wrong} wrong",
                right + wrong + unchecked
            )?;
            if unchecked > 0 {
                write!(f, ", {unchecked} unchecked")?;
            }
            Ok(())
        };
        write!(f, "{} frames, {} checked", self.frames, self.checked)?;
        line(f, "sure", self.sure)?;
        line(f, "unsure", self.unsure)?;
        if let Some([median, worst]) = self.error {
            write!(
                f,
                "\n  corners off by {:.2}% of the short side at the median, {:.2}% at worst",
                median * 100.0,
                worst * 100.0
            )?;
        }
        Ok(())
    }
}

/// A roll's report: its summary, the spread of its frames' base samples,
/// and each frame that isn't sure and right, numbered in file order as on
/// its sheet.
pub fn report(r: &RollResult) -> String {
    let mut out = format!("{}: {}", r.name, Summary::of(&r.frames));
    let mut d: Vec<f32> = r.frames.iter().filter_map(|f| f.base_density).collect();
    if d.len() > 1 {
        let mean = d.iter().sum::<f32>() / d.len() as f32;
        let sd = (d.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / d.len() as f32).sqrt();
        d.sort_by(f32::total_cmp);
        out += &format!(
            "\n  base density {mean:.3}, sd {sd:.3}, {:.3} to {:.3}",
            d[0],
            d[d.len() - 1]
        );
    }
    let off_film = r.frames.iter().filter(|f| f.off_film > 0).count();
    if off_film > 0 {
        out += &format!("\n  holder or light inside {off_film} crops");
    }
    for (i, f) in r
        .frames
        .iter()
        .enumerate()
        .filter(|(_, f)| !(f.sure && f.verdict == Verdict::Right))
    {
        let verdict = match f.verdict {
            Verdict::Right => "right",
            Verdict::Wrong => "wrong",
            Verdict::Unchecked => "unchecked",
        };
        let error = f
            .error
            .map(|e| format!("  {:.2}%", e * 100.0))
            .unwrap_or_default();
        out += &format!(
            "\n  {:>4}  {}  {}  {verdict}{error}",
            i + 1,
            f.file,
            if f.sure { "sure  " } else { "unsure" }
        );
    }
    out
}

// ---- the sheets ------------------------------------------------------------------

const COLUMNS: usize = 6;
const TRUTH: [u8; 3] = [60, 140, 255];
const SURE: [u8; 3] = [40, 220, 40];
const UNSURE: [u8; 3] = [255, 40, 40];
const BACKGROUND: u8 = 32;
/// Long edge of a capture on the overview.
const THUMB: usize = 480;
/// Detail pixels either side of a corner in its close-up, and how many
/// sheet pixels each one takes.
const CLOSE: usize = 40;
const ENLARGE: usize = 3;

/// A roll's two sheets, as JPEGs, each frame decoded again for them:
///
/// - the overview, each capture whole;
/// - the close-ups, each frame's four corners at three times its detail
///   proxy's size, where a crop can be checked to the pixel.
///
/// Both show the negative, in file order, six frames to a row, numbered as
/// the report numbers them, with the truth's corners in blue and what was
/// found in green when sure, red when not.
pub fn sheets(roll: &Roll, found: &[Found], truth: &Truth) -> Result<[Vec<u8>; 2]> {
    let details = Details::of(roll)?;
    let tiles: Vec<(Canvas, Canvas)> = found
        .par_iter()
        .enumerate()
        .map(|(i, f)| {
            let d = details.get(i)?;
            let thumb = d.downsample(THUMB);
            let hi = stretch(&thumb.image);
            let whole = [
                [0.0, 0.0],
                [f.size[0], 0.0],
                [f.size[0], f.size[1]],
                [0.0, f.size[1]],
            ];
            let quads: Vec<(Quad, [u8; 3])> = truth
                .frames
                .get(&f.file)
                .map(|&t| (t.unwrap_or(whole), TRUTH))
                .into_iter()
                .chain([(f.corners(), if f.sure() { SURE } else { UNSURE })])
                .collect();
            let mut overview = Canvas::negative(
                &thumb.image,
                hi,
                [0, 0],
                [thumb.image.width, thumb.image.height],
                1,
            );
            for (q, colour) in &quads {
                overview.quad(q.map(|p| p.map(|v| v * thumb.scale)), *colour);
            }
            overview.label(i + 1);
            // TL, TR above BL, BR, as they lie.
            let close: Vec<Canvas> = [0, 1, 3, 2]
                .map(|k| {
                    let at = f.corners()[k].map(|v| (v * d.scale) as isize - CLOSE as isize);
                    let mut c = Canvas::negative(&d.image, hi, at, [2 * CLOSE; 2], ENLARGE);
                    for (q, colour) in &quads {
                        c.quad(
                            q.map(|p| {
                                [0, 1].map(|j| (p[j] * d.scale - at[j] as f32) * ENLARGE as f32)
                            }),
                            *colour,
                        );
                    }
                    c
                })
                .into();
            let mut corners = Canvas::grid(&close, 2, 2);
            corners.label(i + 1);
            Ok((overview, corners))
        })
        .collect::<Result<_>>()?;
    let (overviews, close_ups): (Vec<Canvas>, Vec<Canvas>) = tiles.into_iter().unzip();
    Ok([
        Canvas::grid(&overviews, COLUMNS, 4).jpeg()?,
        Canvas::grid(&close_ups, COLUMNS, 8).jpeg()?,
    ])
}

/// Each channel's 99.5th percentile: what the negative is stretched to.
fn stretch(img: &halid_core::RgbImage) -> [f32; 3] {
    std::array::from_fn(|c| {
        let mut v: Vec<f32> = img.data.iter().map(|p| p[c]).collect();
        let k = ((v.len() as f32 * 0.995) as usize).min(v.len().saturating_sub(1));
        v.select_nth_unstable_by(k, f32::total_cmp).1.max(1e-6)
    })
}

/// An 8-bit RGB picture a sheet is drawn on.
struct Canvas {
    w: usize,
    h: usize,
    px: Vec<u8>,
}

impl Canvas {
    fn new(w: usize, h: usize) -> Self {
        Self {
            w,
            h,
            px: vec![BACKGROUND; w * h * 3],
        }
    }

    /// The part of `img` from `at`, `size` pixels, each `enlarge` times
    /// over, as the negative stretched to `hi`; past its edges, the
    /// background.
    fn negative(
        img: &halid_core::RgbImage,
        hi: [f32; 3],
        at: [isize; 2],
        size: [usize; 2],
        enlarge: usize,
    ) -> Self {
        let mut c = Self::new(size[0] * enlarge, size[1] * enlarge);
        for y in 0..c.h {
            for x in 0..c.w {
                let (sx, sy) = (
                    at[0] + (x / enlarge) as isize,
                    at[1] + (y / enlarge) as isize,
                );
                if sx < 0 || sy < 0 || sx as usize >= img.width || sy as usize >= img.height {
                    continue;
                }
                let p = img.data[sy as usize * img.width + sx as usize];
                let i = (y * c.w + x) * 3;
                for k in 0..3 {
                    c.px[i + k] = ((p[k] / hi[k]).clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0) as u8;
                }
            }
        }
        c
    }

    /// A frame's edges through `quad`, in its own pixels. A line along the
    /// canvas's edge, as a whole capture's are, stays on it.
    fn quad(&mut self, quad: Quad, colour: [u8; 3]) {
        for k in 0..4 {
            let (a, b) = (quad[k], quad[(k + 1) % 4]);
            let steps = ((b[0] - a[0]).abs().max((b[1] - a[1]).abs()) * 2.0) as usize + 1;
            for s in 0..=steps {
                let t = s as f32 / steps as f32;
                let (x, y) = (
                    (a[0] + (b[0] - a[0]) * t).round() as i64,
                    (a[1] + (b[1] - a[1]) * t).round() as i64,
                );
                for (dx, dy) in [(0, 0), (1, 0), (0, 1)] {
                    let (x, y) = (x + dx, y + dy);
                    if x < -1 || y < -1 || x > self.w as i64 || y > self.h as i64 {
                        continue;
                    }
                    let (x, y) = (
                        x.clamp(0, self.w as i64 - 1) as usize,
                        y.clamp(0, self.h as i64 - 1) as usize,
                    );
                    let i = (y * self.w + x) * 3;
                    self.px[i..i + 3].copy_from_slice(&colour);
                }
            }
        }
    }

    /// `number` in white on black in the top left corner.
    fn label(&mut self, number: usize) {
        const CELL: usize = 3;
        let digits: Vec<u16> = number
            .to_string()
            .bytes()
            .map(|b| DIGITS[(b - b'0') as usize])
            .collect();
        let (w, h) = ((digits.len() * 4 + 1) * CELL, 7 * CELL);
        for y in 0..h.min(self.h) {
            for x in 0..w.min(self.w) {
                let (cx, cy) = (x / CELL, y / CELL);
                let on = cx % 4 != 0
                    && (1..6).contains(&cy)
                    && digits
                        .get(cx / 4)
                        .is_some_and(|d| (d >> (14 - ((cy - 1) * 3 + cx % 4 - 1))) & 1 == 1);
                let i = (y * self.w + x) * 3;
                self.px[i..i + 3].fill(if on { 255 } else { 0 });
            }
        }
    }

    /// `tiles` in rows of `columns`, `gap` pixels apart.
    fn grid(tiles: &[Canvas], columns: usize, gap: usize) -> Self {
        let (tw, th) = tiles
            .iter()
            .fold((1, 1), |(w, h), t| (w.max(t.w), h.max(t.h)));
        let rows = tiles.len().div_ceil(columns).max(1);
        let mut c = Self::new(columns * (tw + gap) - gap, rows * (th + gap) - gap);
        for (n, t) in tiles.iter().enumerate() {
            let (ox, oy) = ((n % columns) * (tw + gap), (n / columns) * (th + gap));
            for y in 0..t.h {
                let at = ((oy + y) * c.w + ox) * 3;
                c.px[at..at + t.w * 3].copy_from_slice(&t.px[y * t.w * 3..(y + 1) * t.w * 3]);
            }
        }
        c
    }

    fn jpeg(&self) -> Result<Vec<u8>> {
        Ok(halid_io::encode_jpeg(
            halid_io::Layout::rgb(self.w as u32, self.h as u32),
            &self.px,
            85,
            &halid_io::Embedded::default(),
        )?)
    }
}

/// The digits 0–9, 3 × 5 cells each, a row of three bits at a time from
/// the top.
const DIGITS: [u16; 10] = [
    0x7B6F, 0x2C97, 0x73E7, 0x73CF, 0x5BC9, 0x79CF, 0x79EF, 0x7249, 0x7BEF, 0x7BCF,
];

// ---- blessing --------------------------------------------------------------------

/// Frames to bless as found: by name, or `all` of them, less `except`.
pub fn bless_found(
    found: &[Found],
    truth: &mut Truth,
    frames: &[String],
    except: &[String],
) -> Result<Vec<String>> {
    let all = frames.iter().any(|f| f == "all");
    for name in frames.iter().chain(except).filter(|f| *f != "all") {
        if !found.iter().any(|f| &f.file == name) {
            bail!("no frame {name} in the roll");
        }
    }
    let blessed: Vec<String> = found
        .iter()
        .filter(|f| (all || frames.contains(&f.file)) && !except.contains(&f.file))
        .map(|f| f.file.clone())
        .collect();
    for f in found.iter().filter(|f| blessed.contains(&f.file)) {
        truth
            .frames
            .insert(f.file.clone(), f.detection.corners.map(|c| c.points));
    }
    Ok(blessed)
}

/// The corners placed by hand in a scan folder's saved state (a copy of
/// `roll`, its crops put right in the app), read without writing anything:
/// by file, from every variant.
pub fn placed(roll: &Roll, scan_dir: &Path) -> Result<BTreeMap<String, Quad>> {
    let store = ScanStore::new(scan_dir, None);
    let Some(scan) = store.peek_scan()? else {
        bail!("{} has no saved state", scan_dir.display())
    };
    let mut placed: BTreeMap<String, Quad> = BTreeMap::new();
    for id in store.variant_ids()? {
        let Some(variant) = store.peek_variant(&id)? else {
            continue;
        };
        for frame in &scan.scan.frames {
            let Some(c) = variant
                .frames
                .get(&frame.id)
                .and_then(|e| e.geometry.corners)
                .filter(|c| c.origin == CornerOrigin::Placed)
            else {
                continue;
            };
            if placed
                .insert(frame.file.clone(), c.points)
                .is_some_and(|p| p != c.points)
            {
                bail!(
                    "{}'s corners are placed differently in two variants",
                    frame.file
                );
            }
        }
    }
    let files = roll.files()?;
    if let Some(stray) = placed.keys().find(|f| !files.contains(f)) {
        bail!(
            "{stray} is in {} but not in the roll {}",
            scan_dir.display(),
            roll.dir.display()
        );
    }
    Ok(placed)
}

/// The synthetic capture rolls (`golden synth --capture`), written to
/// `work`, with their truth: the corners detection crops each frame to.
pub fn synthetic(
    work: &Path,
    width: usize,
    height: usize,
    frames: usize,
) -> Result<Vec<(Roll, Truth)>> {
    Ok(
        crate::synthroll::write_capture_set(work, width, height, frames)?
            .into_iter()
            .map(|(name, r)| {
                let truth = Truth {
                    frames: r
                        .frames
                        .iter()
                        .map(|t| (t.file.clone(), Some(t.crop)))
                        .collect(),
                };
                (
                    Roll {
                        name,
                        dir: r.roll_dir,
                        flat: None,
                        format: r.format,
                    },
                    truth,
                )
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use halid_core::geometry::Corners;

    const SIZE: [f32; 2] = [6000.0, 4000.0];
    const FRAME: Quad = [
        [500.0, 400.0],
        [5500.0, 400.0],
        [5500.0, 3600.0],
        [500.0, 3600.0],
    ];

    fn found(file: &str, points: Option<Quad>, origin: CornerOrigin) -> Found {
        let corners = points.map(|points| Corners { points, origin });
        Found {
            file: file.into(),
            size: SIZE,
            detection: Detection {
                corners,
                base: Some([0.5, 0.3, 0.2]),
                edges: Default::default(),
            },
            off_film: 0,
        }
    }

    fn moved(q: Quad, dx: f32) -> Quad {
        q.map(|p| [p[0] + dx, p[1]])
    }

    #[test]
    fn corners_are_off_by_their_worst_as_a_share_of_the_short_side() {
        assert_eq!(corner_error(Some(FRAME), Some(FRAME), SIZE), 0.0);
        assert!((corner_error(Some(moved(FRAME, 16.0)), Some(FRAME), SIZE) - 0.005).abs() < 1e-6);
        // No corners: the whole capture, 500 px out at worst on a 3200 px side.
        assert!(
            (corner_error(None, Some(FRAME), SIZE) - 400.0f32.hypot(500.0) / 3200.0).abs() < 1e-6
        );
        assert_eq!(corner_error(None, None, SIZE), 0.0);
    }

    #[test]
    fn frames_are_scored_sure_or_not_and_right_wrong_or_unchecked() {
        let frames = [
            found("a", Some(moved(FRAME, 8.0)), CornerOrigin::Detected),
            found("b", Some(moved(FRAME, 300.0)), CornerOrigin::Detected),
            found("c", Some(FRAME), CornerOrigin::Unsure),
            found("d", None, CornerOrigin::Detected),
            found("e", Some(FRAME), CornerOrigin::Detected),
        ];
        let truth = Truth {
            frames: [
                ("a", Some(FRAME)),
                ("b", Some(FRAME)),
                ("c", Some(FRAME)),
                ("d", None),
            ]
            .map(|(f, q)| (f.to_string(), q))
            .into(),
        };
        let r = score("roll", &frames, &truth, TOLERANCE);
        let got: Vec<(bool, Verdict)> = r.frames.iter().map(|f| (f.sure, f.verdict)).collect();
        assert_eq!(
            got,
            [
                (true, Verdict::Right),
                (true, Verdict::Wrong),
                (false, Verdict::Right),
                (true, Verdict::Right),
                (true, Verdict::Unchecked)
            ]
        );
        assert_eq!(r.sure_and_wrong(), 1);
        let s = Summary::of(&r.frames);
        let verdicts = |right, wrong, unchecked| Verdicts {
            right,
            wrong,
            unchecked,
        };
        assert_eq!(
            (s.frames, s.checked, s.sure, s.unsure),
            (5, 4, verdicts(2, 1, 1), verdicts(1, 0, 0))
        );
        assert!(
            report(&r).contains("   2  b  sure    wrong  9.38%"),
            "{}",
            report(&r)
        );
    }

    #[test]
    fn blessing_takes_the_frames_named_as_found() {
        let frames = [
            found("a", Some(FRAME), CornerOrigin::Unsure),
            found("b", None, CornerOrigin::Detected),
            found("c", Some(FRAME), CornerOrigin::Detected),
        ];
        let mut truth = Truth::default();
        assert_eq!(
            bless_found(&frames, &mut truth, &["all".into()], &["c".into()]).unwrap(),
            ["a", "b"]
        );
        assert_eq!(
            truth.frames,
            [("a".to_string(), Some(FRAME)), ("b".to_string(), None)].into()
        );
        assert!(
            bless_found(&frames, &mut truth, &["z".into()], &[]).is_err(),
            "no such frame"
        );
    }

    #[test]
    fn a_truth_file_round_trips_with_a_frame_that_fills_its_capture() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t/truth.json");
        assert_eq!(Truth::load(&path).unwrap(), Truth::default());
        let truth = Truth {
            frames: [
                ("a.RW2".to_string(), Some(FRAME)),
                ("b.RW2".to_string(), None),
            ]
            .into(),
        };
        truth.save(&path).unwrap();
        assert_eq!(Truth::load(&path).unwrap(), truth);
        assert!(std::fs::read_to_string(&path)
            .unwrap()
            .contains("\"b.RW2\": null"));
    }

    #[test]
    fn corners_placed_by_hand_are_read_from_a_scans_saved_state() {
        use halid_core::model::{
            FilmType, RollId, RollMeta, Scan, ScanFile, Variant, VariantId, VariantMeta,
        };
        let dir = tempfile::tempdir().unwrap();
        let files = ["A.RW2".to_string(), "B.RW2".to_string()];
        let scan = Scan::new("s-1".into(), &files);
        let mut v = Variant::new(
            VariantMeta {
                id: VariantId::first(),
                name: "default".into(),
                film_type: FilmType::C41,
                bw_source: Default::default(),
            },
            &scan,
        );
        v.frame_mut(&"f001".into()).unwrap().geometry.corners = Some(Corners {
            points: FRAME,
            origin: CornerOrigin::Detected,
        });
        v.frame_mut(&"f002".into()).unwrap().geometry.corners = Some(Corners {
            points: FRAME,
            origin: CornerOrigin::Placed,
        });
        let store = ScanStore::new(dir.path(), None);
        store
            .save_scan(&ScanFile::new(
                scan,
                RollMeta::new(RollId::from("r-1"), "roll"),
            ))
            .unwrap();
        store.save_variant(&"s-1".into(), &v).unwrap();
        // The roll: the same files, elsewhere.
        let other = tempfile::tempdir().unwrap();
        let roll = Roll {
            name: "roll".into(),
            dir: other.path().into(),
            flat: None,
            format: Format::Mm35,
        };
        assert!(
            placed(&roll, dir.path()).is_err(),
            "B.RW2 isn't in the roll"
        );
        for f in &files {
            std::fs::write(other.path().join(f), b"").unwrap();
        }
        assert_eq!(
            placed(&roll, dir.path()).unwrap(),
            [("B.RW2".to_string(), FRAME)].into()
        );
        assert!(
            placed(&roll, tempfile::tempdir().unwrap().path()).is_err(),
            "no saved state"
        );
    }
}
