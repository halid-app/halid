//! Golden-image regression harness (§12).
//!
//! Two kinds of cases:
//!
//! * **Synthetic** ([`check_synthetic`]): generated negatives with a known
//!   expected positive ([`crate::synthroll`]). Compared per pixel over patch
//!   interiors. Needs no fixtures, so it always runs.
//! * **Real negatives** ([`check_manifest`]): RAW rolls stored in Git LFS
//!   under `tests/golden/fixtures/`, converted at fixed settings and compared
//!   pixel by pixel against reviewed 16-bit TIFF references under
//!   `tests/golden/reference/`. `bless` writes those references after a
//!   human has approved the output.
//!
//! Both use CIEDE2000 with the §12 limits: mean ≤ 1.0 and max ≤ 3.0.

use std::path::{Path, PathBuf};

use anyhow::{anyhow, Context, Result};
use clap::ValueEnum;
use halid_core::color::{delta_e_2000, encoded_to_lab};
use halid_core::{LabConfig, OutputSpace};
use halid_io::read_tiff16;
use rayon::prelude::*;
use serde::Deserialize;

use crate::choices::{Levels, Space};
use crate::headless::{self, Convert};
use crate::steps;
use crate::synthroll::{self, SynthSpec};

pub const MEAN_LIMIT: f64 = 1.0;
pub const MAX_LIMIT: f64 = 3.0;

/// ΔE2000 statistics of one comparison.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DeltaE {
    pub mean: f64,
    pub max: f64,
    pub pixels: usize,
}

impl DeltaE {
    pub fn passes(&self, mean_limit: f64, max_limit: f64) -> bool {
        self.pixels > 0 && self.mean <= mean_limit && self.max <= max_limit
    }
}

/// Compare two interleaved 16-bit RGB images in `space`, optionally only
/// where `select(x, y)` is true.
pub fn compare_u16(
    a: &[u16],
    b: &[u16],
    width: usize,
    space: OutputSpace,
    select: Option<&(dyn Fn(usize, usize) -> bool + Sync)>,
) -> DeltaE {
    assert_eq!(a.len(), b.len());
    let lab = |px: &[u16]| {
        encoded_to_lab(
            space,
            [
                px[0] as f32 / 65535.0,
                px[1] as f32 / 65535.0,
                px[2] as f32 / 65535.0,
            ],
        )
    };
    let (sum, max, n) = a
        .par_chunks_exact(3)
        .zip(b.par_chunks_exact(3))
        .enumerate()
        .filter(|(i, _)| select.is_none_or(|s| s(i % width, i / width)))
        .map(|(_, (p, q))| {
            let d = delta_e_2000(lab(p), lab(q));
            (d, d, 1usize)
        })
        .reduce(
            || (0.0, 0.0, 0),
            |x, y| (x.0 + y.0, x.1.max(y.1), x.2 + y.2),
        );
    DeltaE {
        mean: if n > 0 { sum / n as f64 } else { 0.0 },
        max,
        pixels: n,
    }
}

#[derive(Clone, Debug)]
pub struct CaseResult {
    pub case: String,
    pub frame: String,
    pub delta_e: Option<DeltaE>,
    pub passed: bool,
    pub note: Option<String>,
}

impl CaseResult {
    /// A frame that couldn't be compared, and why.
    fn failed(case: &str, frame: impl Into<String>, note: impl Into<String>) -> Self {
        CaseResult {
            case: case.to_owned(),
            frame: frame.into(),
            delta_e: None,
            passed: false,
            note: Some(note.into()),
        }
    }

    /// A frame compared: it passes within the mean's and the max's limits.
    fn compared(case: &str, frame: impl Into<String>, de: DeltaE, (mean, max): (f64, f64)) -> Self {
        CaseResult {
            case: case.to_owned(),
            frame: frame.into(),
            passed: de.passes(mean, max),
            delta_e: Some(de),
            note: None,
        }
    }
}

impl std::fmt::Display for CaseResult {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let status = if self.passed { "PASS" } else { "FAIL" };
        match &self.delta_e {
            Some(d) => write!(
                f,
                "{status} {:<11} {:<24} ΔE2000 mean {:.3} max {:.3} ({} px)",
                self.case, self.frame, d.mean, d.max, d.pixels
            )?,
            None => write!(f, "{status} {:<11} {:<24}", self.case, self.frame)?,
        }
        if let Some(n) = &self.note {
            write!(f, "  {n}")?;
        }
        Ok(())
    }
}

/// Steps applied in the synthetic check (frame id → steps): the exit
/// criterion's `f012:d=2,m=-1` plus a K step and a colour step elsewhere.
pub const SYNTHETIC_STEPS: &str = "f002:c=3,y=-2;f003:k=4,d=-3;f012:d=2,m=-1";

/// Generate synthetic rolls in `work`, convert them through the app's
/// engine, and compare every frame against its analytic expectation: every
/// case, or the one named `only`. Every case is compared: one that can't
/// be is a failed result with what went wrong, and the others go on.
pub fn check_synthetic(
    work: &Path,
    width: usize,
    height: usize,
    space: OutputSpace,
    only: Option<&str>,
) -> Result<Vec<CaseResult>> {
    let mut results = Vec::new();
    for (name, spec) in synthroll::fixture_specs(width, height, 12)
        .into_iter()
        .filter(|(name, _)| only.is_none_or(|n| n == *name))
    {
        match check_case(work, name, &spec, space) {
            Ok(r) => results.extend(r),
            Err(e) => results.push(CaseResult::failed(name, "", format!("{e:#}"))),
        }
    }
    Ok(results)
}

/// One synthetic case: its roll converted, each frame compared.
fn check_case(
    work: &Path,
    name: &str,
    spec: &SynthSpec,
    space: OutputSpace,
) -> Result<Vec<CaseResult>> {
    let mut results = Vec::new();
    {
        let dir = work.join(name);
        let roll = synthroll::write_roll(&dir, spec)?;
        // A chart fills its whole capture and is no film format's frame: its
        // scan says "other", so no format's aspect crops it (FR-GEO-02).
        let names: Vec<String> = roll
            .files
            .iter()
            .filter_map(|f| f.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .collect();
        let mut meta = halid_core::model::RollMeta::new("r-synthgolden".into(), name);
        meta.format = halid_core::model::Format::Other(spec.frames as u32);
        let scan = halid_core::model::Scan::new("s-synthgolden".into(), &names);
        halid_io::ScanStore::new(&roll.roll_dir, None)
            .save_scan(&halid_core::model::ScanFile::new(scan, meta))?;
        let step_specs: Vec<_> = steps::parse(SYNTHETIC_STEPS)
            .map_err(anyhow::Error::msg)?
            .into_iter()
            .filter(|s| {
                s.frame
                    .trim_start_matches('f')
                    .parse::<usize>()
                    .is_ok_and(|n| n <= spec.frames)
            })
            .collect();
        let mut c = Convert::new(&roll.roll_dir, dir.join("out"));
        c.film = Some(spec.film);
        c.flat = Some(roll.flat.clone());
        c.steps = step_specs;
        c.space = space;
        let converted = headless::convert(&c)?;
        let film = converted.variant.meta.film_type;
        for (i, (fr, out)) in converted.frames.iter().enumerate() {
            let out = out.as_ref().context("synthetic frame was not exported")?;
            let label = format!("{} {}", fr.id, fr.steps.readout(film));
            let tiff = read_tiff16(out)?;
            let chart = &roll.charts[i];
            let (width, height) = (tiff.layout.width as usize, tiff.layout.height as usize);
            if (width, height) != (chart.width, chart.height) {
                let note = format!(
                    "output is {width}x{height}, expected {}x{}",
                    chart.width, chart.height
                );
                results.push(CaseResult::failed(name, label, note));
                continue;
            }
            let img = tiff.rgb();
            let lab = fr.edit.lab;
            let mut expected = vec![0u16; img.len()];
            let interiors = chart.interiors(chart.width / 150 + 4);
            let mut inside = vec![false; chart.width * chart.height];
            for p in &interiors {
                let e =
                    synthroll::expected_encoded(p.n, spec.film, &lab, &LabConfig::default(), space);
                let q = e.map(halid_core::render::quantize_u16);
                for y in p.y0..p.y1 {
                    for x in p.x0..p.x1 {
                        let j = y * chart.width + x;
                        inside[j] = true;
                        expected[j * 3..j * 3 + 3].copy_from_slice(&q);
                    }
                }
            }
            let w = chart.width;
            let de = compare_u16(&img, &expected, w, space, Some(&|x, y| inside[y * w + x]));
            results.push(CaseResult::compared(
                name,
                label,
                de,
                (MEAN_LIMIT, MAX_LIMIT),
            ));
        }
    }
    Ok(results)
}

// --- Real negatives -------------------------------------------------------

/// `tests/golden/manifest.toml`.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    #[serde(default)]
    pub defaults: Defaults,
    #[serde(default, rename = "case")]
    pub cases: Vec<Case>,
    /// Rolls frame detection is checked on (`golden detect`).
    #[serde(default, rename = "detect")]
    pub detect: Vec<crate::detect_check::DetectCase>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Defaults {
    pub mean_de_max: f64,
    pub max_de_max: f64,
}

impl Default for Defaults {
    fn default() -> Self {
        Self {
            mean_de_max: MEAN_LIMIT,
            max_de_max: MAX_LIMIT,
        }
    }
}

/// One golden case: a roll folder converted at fixed settings.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Case {
    pub name: String,
    /// Roll folder, relative to the manifest.
    pub roll: PathBuf,
    /// Flat-field RAW, relative to the manifest.
    pub flat: Option<PathBuf>,
    pub film: String,
    #[serde(default)]
    pub steps: Vec<String>,
    #[serde(default)]
    pub levels: Option<String>,
    #[serde(default)]
    pub space: Option<String>,
    /// Folder of reviewed 16-bit TIFF references, relative to the manifest.
    pub reference: PathBuf,
    pub mean_de_max: Option<f64>,
    pub max_de_max: Option<f64>,
}

pub fn load_manifest(path: &Path) -> Result<Manifest> {
    let text =
        std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    toml::from_str(&text).with_context(|| format!("parsing {}", path.display()))
}

/// A Git LFS pointer instead of the real file (fixtures not pulled).
pub fn is_lfs_pointer(path: &Path) -> bool {
    use std::io::Read;
    let mut head = [0u8; 64];
    let Ok(mut f) = std::fs::File::open(path) else {
        return false;
    };
    let n = f.read(&mut head).unwrap_or(0);
    head[..n].starts_with(b"version https://git-lfs.github.com/spec/")
}

/// A case's conversion: a copy of its roll in `work`, written to `out`. The
/// engine saves a scan's state in its folder, and the fixture is only read.
fn case_options(case: &Case, base: &Path, work: &Path, out: &Path) -> Result<Convert> {
    let flat = case.flat.as_ref().map(|f| base.join(f));
    let roll = base.join(&case.roll);
    let copy = work.join(roll.file_name().context("the case's roll")?);
    std::fs::create_dir_all(&copy)?;
    for f in halid_io::folder::list_raw_files(&roll, flat.as_deref())? {
        std::fs::copy(&f, copy.join(f.file_name().context("a RAW file")?))
            .with_context(|| format!("copying {}", f.display()))?;
    }
    let mut c = Convert::new(copy, out);
    c.film = Some(case.film.parse().map_err(anyhow::Error::msg)?);
    c.flat = flat;
    for s in &case.steps {
        c.steps.extend(steps::parse(s).map_err(anyhow::Error::msg)?);
    }
    // Spelt as the CLI spells them, the space in upper or lower case.
    let levels = case.levels.as_deref().unwrap_or("roll");
    c.levels = Some(
        Levels::from_str(levels, false)
            .map_err(|_| anyhow!("{}: unknown levels mode '{levels}'", case.name))?
            .into(),
    );
    let space = case.space.as_deref().unwrap_or("srgb");
    c.space = Space::from_str(space, true)
        .map_err(|_| anyhow!("unknown space '{}'", space.to_ascii_lowercase()))?
        .into();
    Ok(c)
}

/// Run every case of a manifest, or the one named `only`. Cases whose
/// fixtures are missing or are un-pulled LFS pointers are reported as such
/// (not silently passed).
pub fn check_manifest(
    manifest_path: &Path,
    work: &Path,
    only: Option<&str>,
) -> Result<Vec<CaseResult>> {
    let manifest = load_manifest(manifest_path)?;
    let base = manifest_path.parent().unwrap_or(Path::new("."));
    let mut results = Vec::new();
    for case in manifest
        .cases
        .iter()
        .filter(|c| only.is_none_or(|n| n == c.name))
    {
        let roll_dir = base.join(&case.roll);
        let fail = |note: String| CaseResult::failed(&case.name, "-", note);
        if !roll_dir.is_dir() {
            results.push(fail(format!(
                "fixture folder {} is missing",
                roll_dir.display()
            )));
            continue;
        }
        let raws = halid_io::folder::list_raw_files(&roll_dir, None)?;
        if raws.iter().any(|p| is_lfs_pointer(p)) {
            results.push(fail(
                "fixtures are Git LFS pointers; run `git lfs install && git lfs pull`".into(),
            ));
            continue;
        }
        let work = work.join(&case.name);
        let c = case_options(case, base, &work, &work.join("out"))?;
        let converted = headless::convert(&c)?;
        let mean_max = case.mean_de_max.unwrap_or(manifest.defaults.mean_de_max);
        let max_max = case.max_de_max.unwrap_or(manifest.defaults.max_de_max);
        for (fr, output) in &converted.frames {
            let Some(output) = output else { continue };
            let id = fr.id.as_str();
            let reference = base.join(&case.reference).join(output.file_name().unwrap());
            let r = if !reference.exists() {
                CaseResult::failed(
                    &case.name,
                    id,
                    format!(
                        "no reference {}; review the output and run `halid golden bless`",
                        reference.display()
                    ),
                )
            } else if is_lfs_pointer(&reference) {
                CaseResult::failed(
                    &case.name,
                    id,
                    "reference is a Git LFS pointer; run `git lfs pull`",
                )
            } else {
                let got = read_tiff16(output)?;
                let want = read_tiff16(&reference)?;
                let (g, w) = (got.layout, want.layout);
                if (g.width, g.height) != (w.width, w.height) {
                    CaseResult::failed(
                        &case.name,
                        id,
                        format!(
                            "size {}x{} vs reference {}x{}",
                            g.width, g.height, w.width, w.height
                        ),
                    )
                } else {
                    let de = compare_u16(&got.rgb(), &want.rgb(), g.width as usize, c.space, None);
                    CaseResult::compared(&case.name, id, de, (mean_max, max_max))
                }
            };
            results.push(r);
        }
    }
    Ok(results)
}

/// Convert every case (or one) and store the outputs as the new
/// references. Only run this after reviewing the outputs.
pub fn bless(manifest_path: &Path, only: Option<&str>) -> Result<Vec<PathBuf>> {
    let manifest = load_manifest(manifest_path)?;
    let base = manifest_path.parent().unwrap_or(Path::new("."));
    let mut written = Vec::new();
    for case in manifest
        .cases
        .iter()
        .filter(|c| only.is_none_or(|n| n == c.name))
    {
        let reference = base.join(&case.reference);
        std::fs::create_dir_all(&reference)?;
        let work = tempfile::tempdir()?;
        let tmp = tempfile::tempdir_in(&reference)?;
        let c = case_options(case, base, work.path(), tmp.path())?;
        for (_, out) in headless::convert(&c)?.frames {
            if let Some(out) = out {
                let dst = reference.join(out.file_name().unwrap());
                std::fs::rename(&out, &dst)?;
                written.push(dst);
            }
        }
    }
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_images_have_zero_delta_e() {
        let a: Vec<u16> = (0..300).map(|i| (i * 211 % 65536) as u16).collect();
        let de = compare_u16(&a, &a, 10, OutputSpace::Srgb, None);
        assert_eq!(de.max, 0.0);
        assert_eq!(de.pixels, 100);
        let mut b = a.clone();
        b[0] = b[0].saturating_add(3000);
        let de = compare_u16(&a, &b, 10, OutputSpace::Srgb, None);
        assert!(de.max > 0.0 && de.mean < de.max);
        let only_first = compare_u16(
            &a,
            &b,
            10,
            OutputSpace::Srgb,
            Some(&|x, y| x == 0 && y == 0),
        );
        assert_eq!(only_first.pixels, 1);
    }

    #[test]
    fn lfs_pointer_detection() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("x.NEF");
        std::fs::write(
            &p,
            "version https://git-lfs.github.com/spec/v1\noid sha256:abc\nsize 123\n",
        )
        .unwrap();
        assert!(is_lfs_pointer(&p));
        std::fs::write(&p, [0x49, 0x49, 0x2a, 0x00]).unwrap();
        assert!(!is_lfs_pointer(&p));
    }

    #[test]
    fn limits_left_out_of_a_manifest_are_the_specs() {
        let limits = |toml: &str| {
            toml::from_str::<Manifest>(toml)
                .map(|m| (m.defaults.mean_de_max, m.defaults.max_de_max))
                .unwrap()
        };
        assert_eq!(limits(""), (MEAN_LIMIT, MAX_LIMIT));
        assert_eq!(limits("[defaults]\nmax_de_max = 2.0\n"), (MEAN_LIMIT, 2.0));
        assert!(toml::from_str::<Manifest>("[defaults]\nbogus = 1\n").is_err());
    }

    #[test]
    fn manifest_parses_and_reports_missing_fixtures() {
        let d = tempfile::tempdir().unwrap();
        let m = d.path().join("manifest.toml");
        std::fs::write(
            &m,
            r#"
            [defaults]
            mean_de_max = 1.0
            max_de_max = 3.0

            [[case]]
            name = "portra400"
            roll = "fixtures/portra400"
            flat = "fixtures/portra400/flat.NEF"
            film = "c41"
            steps = ["f003:d=1"]
            reference = "reference/portra400"
            "#,
        )
        .unwrap();
        let parsed = load_manifest(&m).unwrap();
        assert_eq!(parsed.cases.len(), 1);
        let r = check_manifest(&m, d.path(), None).unwrap();
        assert_eq!(r.len(), 1);
        assert!(!r[0].passed && r[0].note.as_deref().unwrap().contains("missing"));
    }

    /// A case blessed then checked, through the engine on a copy of its
    /// roll: the engine saves a scan's state in its folder, and a fixture is
    /// only read.
    #[test]
    fn a_manifest_case_passes_once_blessed_and_its_fixture_is_only_read() {
        let d = tempfile::tempdir().unwrap();
        let roll = synthroll::write_roll(&d.path().join("fixtures"), &SynthSpec::c41(2, 600, 396))
            .unwrap();
        let m = d.path().join("manifest.toml");
        std::fs::write(
            &m,
            r#"
            [[case]]
            name = "synth"
            roll = "fixtures/roll"
            flat = "fixtures/flat.dng"
            film = "c41"
            steps = ["f002:d=2"]
            reference = "reference/synth"
            "#,
        )
        .unwrap();
        assert_eq!(roll.roll_dir, d.path().join("fixtures/roll"));
        assert_eq!(bless(&m, None).unwrap().len(), 2);
        let r = check_manifest(&m, &d.path().join("work"), None).unwrap();
        assert!(r.len() == 2 && r.iter().all(|r| r.passed), "{r:#?}");
        assert!(!roll.roll_dir.join(".halid").exists());
    }
}
