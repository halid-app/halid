//! Data model (§9.6): `Roll`, `Frame`, `ConversionSettings`,
//! `LabCorrection` (in [`crate::lab`]) and `ScanSetup`, with the on-disk
//! `roll.json` envelope. Persistence itself (atomic writes, migrations)
//! lives in `fc-io`; this crate does no I/O.

use serde::{Deserialize, Serialize};

use crate::color::{self, Mat3, OutputSpace};
use crate::density::BwSource;
use crate::geometry::Geometry;
use crate::lab::{LabConfig, LabCorrection};
use crate::levels::{ClipFractions, Levels};
use crate::lut::{self, Lut, LutParams};
use crate::print::PrintCurve;
use crate::render::{ColorParams, OutputTransform};

/// Current `roll.json` schema version (FR-DATA-02).
pub const SCHEMA_VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FilmType {
    #[default]
    C41,
    Bw,
}

impl std::str::FromStr for FilmType {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_ascii_lowercase().as_str() {
            "c41" | "c-41" => Ok(FilmType::C41),
            "bw" | "b&w" => Ok(FilmType::Bw),
            other => Err(format!("unknown film type '{other}' (expected c41 or bw)")),
        }
    }
}

/// The on-disk envelope: `{ "schemaVersion": 1, "roll": {...}, ... }`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RollFile {
    pub schema_version: u32,
    #[serde(flatten)]
    pub roll: Roll,
}

impl RollFile {
    pub fn new(roll: Roll) -> Self {
        Self { schema_version: SCHEMA_VERSION, roll }
    }
}

/// A roll: one folder of RAW files, one frame per file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Roll {
    #[serde(rename = "roll")]
    pub info: RollInfo,
    #[serde(default)]
    pub base: BaseSettings,
    #[serde(default)]
    pub levels: LevelsSettings,
    #[serde(default)]
    pub grid: GridState,
    #[serde(default)]
    pub frames: Vec<Frame>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RollInfo {
    pub name: String,
    #[serde(default)]
    pub film_type: FilmType,
    #[serde(default)]
    pub stock: Option<String>,
    #[serde(default)]
    pub scan_setup_id: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BaseMode {
    /// Sampled automatically (FR-CONV-02).
    #[default]
    Auto,
    /// Set with the eyedropper or by hand (FR-CONV-03).
    Manual,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BaseSettings {
    pub mode: BaseMode,
    /// Roll base in linear camera RGB (relative to full scale, after
    /// flat-field). `None` until sampled.
    pub rgb: Option<[f32; 3]>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LevelsMode {
    /// FR-LVL-01, the default.
    #[default]
    Roll,
    /// FR-LVL-02: per-frame auto levels for the whole roll.
    Frame,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LevelsSettings {
    pub mode: LevelsMode,
    pub clip_low: f32,
    pub clip_high: f32,
    /// Last computed roll-wide levels.
    pub roll: Option<Levels>,
}

impl Default for LevelsSettings {
    fn default() -> Self {
        let clip = ClipFractions::default();
        Self { mode: LevelsMode::Roll, clip_low: clip.clip_low, clip_high: clip.clip_high, roll: None }
    }
}

impl LevelsSettings {
    pub fn clip(&self) -> ClipFractions {
        ClipFractions { clip_low: self.clip_low, clip_high: self.clip_high }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GridState {
    pub page_size: u32,
    pub active_frame: u32,
}

impl Default for GridState {
    fn default() -> Self {
        Self { page_size: 6, active_frame: 1 }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FrameState {
    #[default]
    Auto,
    Corrected,
    Accepted,
    Skipped,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Frame {
    pub id: String,
    pub file: String,
    /// Frame number in file order, starting at 1.
    pub index: u32,
    #[serde(default)]
    pub state: FrameState,
    #[serde(default)]
    pub lab: LabCorrection,
    /// `None`: follows the roll levels. `Some`: locked per-frame levels
    /// (FR-LVL-03).
    ///
    /// SPEC: FR-LVL-02 lets per-frame auto levels be chosen "per roll or per
    /// frame", but §9.6 only has `null` or stored `lo`/`hi`. Per-roll frame
    /// mode is `levels.mode = "frame"`; choosing unlocked per-frame auto
    /// levels for a single frame has no representation yet, so M0 supports
    /// only the roll-wide switch and locked per-frame levels.
    #[serde(default)]
    pub levels: Option<Levels>,
    #[serde(default)]
    pub geometry: Geometry,
    #[serde(default)]
    pub adjust: Adjust,
}

/// SPEC: §9.6 shows `"id": "f012"` for index 12 of `DSC_0012.NEF`. We derive
/// ids as `f` + the 1-based file-order index, zero-padded to 3 digits (more
/// digits for rolls over 999 frames).
pub fn frame_id(index: u32) -> String {
    format!("f{index:03}")
}

impl Frame {
    pub fn new(index: u32, file: impl Into<String>) -> Self {
        Self {
            id: frame_id(index),
            file: file.into(),
            index,
            state: FrameState::Auto,
            lab: LabCorrection::default(),
            levels: None,
            geometry: Geometry::default(),
            adjust: Adjust::default(),
        }
    }

    pub fn is_skipped(&self) -> bool {
        self.state == FrameState::Skipped
    }

    /// Replace the Lab steps and update the state: any change makes an
    /// *Auto* or *Accepted* frame *Corrected* (FR-LAB-07); returning to
    /// step 0 from *Corrected* makes it *Auto* again. Skipped frames stay
    /// skipped.
    pub fn set_lab(&mut self, lab: LabCorrection) {
        if lab == self.lab {
            return;
        }
        self.lab = lab;
        self.state = match self.state {
            FrameState::Skipped => FrameState::Skipped,
            _ if lab.is_zero() && self.state != FrameState::Accepted => FrameState::Auto,
            _ => FrameState::Corrected,
        };
    }
}

/// Detail-view adjustments (§9.6 `adjust`, FR-ADJ-01/02/04).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Adjust {
    /// EV, applied to the positive (FR-ADJ-01).
    pub exposure: f32,
    /// SPEC: units for temp/tint/saturation are not specified. M0 treats them
    /// as relative sliders in −100..100 (see [`Adjust::wb_gains`] and
    /// [`Adjust::saturation_factor`]); the mapping is provisional until the
    /// detail view (M2) defines them.
    pub temp: f32,
    pub tint: f32,
    pub saturation: f32,
    pub look: Look,
}

impl Adjust {
    /// Provisional temp/tint → working-space gains. ±100 temp moves red and
    /// blue by ∓0.25 EV in opposite directions (warmer = more red); ±100
    /// tint moves green by ∓0.25 EV (positive = magenta). Gains are
    /// normalised to keep Rec.2020 luminance.
    pub fn wb_gains(&self) -> [f32; 3] {
        let a = self.temp / 100.0 * 0.25;
        let g = self.tint / 100.0 * 0.25;
        let gains = [2f32.powf(a), 2f32.powf(-g), 2f32.powf(-a)];
        let luma = color::rec2020_luma();
        let y: f32 = gains.iter().zip(luma).map(|(g, l)| g * l).sum();
        gains.map(|v| v / y)
    }

    /// −100 → 0 (greyscale), 0 → 1, +100 → 2.
    pub fn saturation_factor(&self) -> f32 {
        (1.0 + self.saturation / 100.0).max(0.0)
    }
}

/// Look profiles (FR-ADJ-05, P1). M0 ships only Neutral, which is the
/// default print curve; Soft/Punchy need real negatives to define.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Look {
    #[default]
    Neutral,
}

impl Look {
    pub fn print_curve(self) -> PrintCurve {
        match self {
            Look::Neutral => PrintCurve::default(),
        }
    }
}

/// A reusable scanning setup (FR-LENS-02). Stored in the app config
/// directory; rolls reference it by `id`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanSetup {
    pub id: String,
    pub name: String,
    /// Path to the flat-field RAW.
    pub flat_field: Option<String>,
    pub lens: Option<String>,
    pub magnification: Option<f32>,
}

impl Roll {
    /// A new roll over `files` (already sorted, FR-IMP-01).
    pub fn new(name: impl Into<String>, film_type: FilmType, files: &[String]) -> Self {
        Self {
            info: RollInfo { name: name.into(), film_type, stock: None, scan_setup_id: None },
            base: BaseSettings::default(),
            levels: LevelsSettings::default(),
            grid: GridState::default(),
            frames: files.iter().enumerate().map(|(i, f)| Frame::new(i as u32 + 1, f.clone())).collect(),
        }
    }

    /// Find a frame by id (`f012`), index (`12`) or file name.
    pub fn find_frame(&self, key: &str) -> Option<usize> {
        let key = key.trim();
        if let Some(i) = self.frames.iter().position(|f| f.id.eq_ignore_ascii_case(key) || f.file == key) {
            return Some(i);
        }
        let digits = key.trim_start_matches(['f', 'F']);
        let n: u32 = digits.parse().ok()?;
        self.frames.iter().position(|f| f.index == n)
    }

    /// Levels a frame renders with: its own locked levels, else per-frame
    /// auto levels when the roll is in frame mode, else the roll levels.
    pub fn levels_for(&self, frame: &Frame, auto_frame_levels: Option<Levels>) -> Option<Levels> {
        frame.levels.or(match self.levels.mode {
            LevelsMode::Frame => auto_frame_levels.or(self.levels.roll),
            LevelsMode::Roll => self.levels.roll,
        })
    }

    /// Resolve everything needed to render one frame.
    pub fn conversion_settings(
        &self,
        frame_idx: usize,
        auto_frame_levels: Option<Levels>,
        lab_config: LabConfig,
    ) -> Option<ConversionSettings> {
        let frame = self.frames.get(frame_idx)?;
        Some(ConversionSettings {
            film: self.info.film_type,
            base: self.base.rgb?,
            levels: self.levels_for(frame, auto_frame_levels)?,
            lab: frame.lab,
            lab_config,
            print: frame.adjust.look.print_curve(),
            geometry: frame.geometry.clone(),
            adjust: frame.adjust,
            bw_source: BwSource::default(),
        })
    }
}

/// The fully resolved per-frame settings the pipeline runs with.
#[derive(Clone, Debug, PartialEq)]
pub struct ConversionSettings {
    pub film: FilmType,
    pub base: [f32; 3],
    pub levels: Levels,
    pub lab: LabCorrection,
    pub lab_config: LabConfig,
    pub print: PrintCurve,
    pub geometry: Geometry,
    pub adjust: Adjust,
    pub bw_source: BwSource,
}

impl ConversionSettings {
    /// Bake stages 6–8.
    pub fn lut(&self) -> Lut {
        lut::bake(&LutParams {
            levels: &self.levels,
            lab: &self.lab,
            lab_config: &self.lab_config,
            print: &self.print,
            film: self.film,
        })
    }

    /// Resolve stages 9–10.
    pub fn output_transform(&self, cam_to_2020: &Mat3, space: OutputSpace) -> OutputTransform {
        match self.film {
            FilmType::Bw => OutputTransform::mono(self.adjust.exposure, space),
            FilmType::C41 => OutputTransform::color(
                &ColorParams {
                    cam_to_2020: *cam_to_2020,
                    wb_gains: self.adjust.wb_gains(),
                    exposure_ev: self.adjust.exposure,
                    saturation: self.adjust.saturation_factor(),
                },
                space,
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPEC_EXAMPLE: &str = r#"{
      "schemaVersion": 1,
      "roll": {
        "name": "2026-09 Portra 400",
        "filmType": "c41",
        "stock": "Kodak Portra 400",
        "scanSetupId": "macro100-1to1-panel"
      },
      "base": { "mode": "auto", "rgb": [0.842, 0.463, 0.271] },
      "levels": {
        "mode": "roll",
        "clipLow": 0.001,
        "clipHigh": 0.001,
        "roll": { "lo": [0.02, 0.03, 0.05], "hi": [1.21, 1.38, 1.52] }
      },
      "grid": { "pageSize": 6, "activeFrame": 14 },
      "frames": [
        {
          "id": "f012",
          "file": "DSC_0012.NEF",
          "index": 12,
          "state": "accepted",
          "lab": { "d": 2, "c": 0, "m": -1, "y": 1, "k": 0 },
          "levels": null,
          "geometry": {
            "rotate90": 0,
            "flip": false,
            "fineRotate": -0.4,
            "k1": 0.0,
            "quad": [[112, 96], [5890, 101], [5886, 3930], [108, 3925]]
          },
          "adjust": { "exposure": 0.0, "temp": 0, "tint": 0, "saturation": 0, "look": "neutral" }
        }
      ]
    }"#;

    #[test]
    fn parses_spec_example_and_round_trips() {
        let file: RollFile = serde_json::from_str(SPEC_EXAMPLE).unwrap();
        assert_eq!(file.schema_version, 1);
        let roll = &file.roll;
        assert_eq!(roll.info.film_type, FilmType::C41);
        assert_eq!(roll.info.stock.as_deref(), Some("Kodak Portra 400"));
        assert_eq!(roll.base.rgb, Some([0.842, 0.463, 0.271]));
        assert_eq!(roll.levels.roll.unwrap().hi[2], 1.52);
        assert_eq!(roll.grid.active_frame, 14);
        let f = &roll.frames[0];
        assert_eq!(f.state, FrameState::Accepted);
        assert_eq!(f.lab, LabCorrection { d: 2, c: 0, m: -1, y: 1, k: 0 });
        assert_eq!(f.levels, None);
        assert_eq!(f.adjust.look, Look::Neutral);

        let json = serde_json::to_string_pretty(&file).unwrap();
        let back: RollFile = serde_json::from_str(&json).unwrap();
        assert_eq!(back, file);
        // Key names on disk match the spec.
        for key in ["schemaVersion", "filmType", "scanSetupId", "clipLow", "pageSize", "activeFrame", "fineRotate", "\"levels\": null"] {
            assert!(json.contains(key), "missing {key} in\n{json}");
        }
    }

    #[test]
    fn frame_lookup() {
        let files: Vec<String> = (1..=36).map(|i| format!("DSC_{:04}.NEF", i)).collect();
        let roll = Roll::new("test", FilmType::C41, &files);
        assert_eq!(roll.frames[11].id, "f012");
        assert_eq!(roll.find_frame("f012"), Some(11));
        assert_eq!(roll.find_frame("12"), Some(11));
        assert_eq!(roll.find_frame("DSC_0012.NEF"), Some(11));
        assert_eq!(roll.find_frame("f099"), None);
    }

    #[test]
    fn editing_an_accepted_frame_makes_it_corrected() {
        let mut f = Frame::new(1, "a.nef");
        f.set_lab(LabCorrection { d: 1, ..Default::default() });
        assert_eq!(f.state, FrameState::Corrected);
        f.set_lab(LabCorrection::default());
        assert_eq!(f.state, FrameState::Auto);
        f.state = FrameState::Accepted;
        f.set_lab(LabCorrection { c: -1, ..Default::default() });
        assert_eq!(f.state, FrameState::Corrected);
        f.state = FrameState::Skipped;
        f.set_lab(LabCorrection::default());
        assert_eq!(f.state, FrameState::Skipped);
    }

    #[test]
    fn levels_resolution_order() {
        let mut roll = Roll::new("t", FilmType::C41, &["a".into(), "b".into()]);
        let roll_lv = Levels { lo: [0.1; 3], hi: [1.0; 3] };
        let auto_lv = Levels { lo: [0.2; 3], hi: [1.1; 3] };
        let locked = Levels { lo: [0.3; 3], hi: [1.2; 3] };
        roll.levels.roll = Some(roll_lv);
        assert_eq!(roll.levels_for(&roll.frames[0], Some(auto_lv)), Some(roll_lv));
        roll.levels.mode = LevelsMode::Frame;
        assert_eq!(roll.levels_for(&roll.frames[0], Some(auto_lv)), Some(auto_lv));
        roll.frames[0].levels = Some(locked);
        assert_eq!(roll.levels_for(&roll.frames[0], Some(auto_lv)), Some(locked));
    }

    #[test]
    fn wb_gains_neutral_by_default_and_preserve_luminance() {
        assert_eq!(Adjust::default().wb_gains().map(|g| (g * 1e4).round() / 1e4), [1.0, 1.0, 1.0]);
        let warm = Adjust { temp: 50.0, ..Default::default() }.wb_gains();
        assert!(warm[0] > 1.0 && warm[2] < 1.0);
        let y: f32 = warm.iter().zip(color::rec2020_luma()).map(|(a, b)| a * b).sum();
        assert!((y - 1.0).abs() < 1e-5);
    }
}
