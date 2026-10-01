//! A variant: one set of corrections on a scan, like a virtual copy
//! (FR-VER-02, §9.6). It holds the film type, base, levels and strip
//! position, and every frame's settings.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::ids::{FrameId, VariantId};
use super::scan::{FrameRemap, Scan};
use super::settings::ConversionSettings;
use super::{FilmType, FrameState};
use crate::color;
use crate::density::BwSource;
use crate::geometry::Geometry;
use crate::lab::{LabConfig, LabCorrection};
use crate::levels::{ClipFractions, Levels};
use crate::print::PrintCurve;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct VariantMeta {
    pub id: VariantId,
    pub name: String,
    /// Set from the stock's process at import, changeable per variant
    /// (FR-IMP-05).
    #[serde(default)]
    pub film_type: FilmType,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum BaseMode {
    /// Sampled automatically (FR-CONV-02).
    #[default]
    Auto,
    /// Set with the eyedropper or by hand (FR-CONV-03).
    Manual,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct BaseSettings {
    pub mode: BaseMode,
    /// The scan's base in linear camera RGB (relative to full scale, after
    /// flat-field). `None` until sampled.
    pub rgb: Option<[f32; 3]>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum LevelsMode {
    /// FR-LVL-01, the default.
    #[default]
    Roll,
    /// FR-LVL-02: per-frame auto levels for every frame.
    Frame,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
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

/// Where the operator was, restored on reopen (FR-DATA-04).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct StripState {
    /// The active frame's number (file order, from 1).
    pub active_frame: u32,
}

impl Default for StripState {
    fn default() -> Self {
        Self { active_frame: 1 }
    }
}

/// One frame's settings in a variant (§9.6 `frames`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase", default)]
pub struct FrameEdit {
    pub state: FrameState,
    pub lab: LabCorrection,
    /// `None`: follows the roll levels. `Some`: locked per-frame levels
    /// (FR-LVL-03).
    ///
    /// SPEC: FR-LVL-02 lets per-frame auto levels be chosen "per roll or per
    /// frame", but §9.6 only has `null` or stored `lo`/`hi`. Per-roll frame
    /// mode is `levels.mode = "frame"`; choosing unlocked per-frame auto
    /// levels for a single frame has no representation yet, so only the
    /// roll-wide switch and locked per-frame levels are supported.
    pub levels: Option<Levels>,
    pub geometry: Geometry,
    pub adjust: Adjust,
}

impl FrameEdit {
    pub fn is_skipped(&self) -> bool {
        self.state == FrameState::Skipped
    }

    /// The state of a frame that is neither accepted nor skipped: *Auto* at
    /// step 0, *Corrected* otherwise (§5.2: step 0 always means "as
    /// auto-corrected").
    pub fn open_state(lab: &LabCorrection) -> FrameState {
        if lab.is_zero() {
            FrameState::Auto
        } else {
            FrameState::Corrected
        }
    }

    /// Replace the Lab steps, as a batch edit does (`fc-cli --steps`): a
    /// changed frame is no longer accepted (FR-LAB-07) and takes its open
    /// state; a skipped frame stays skipped.
    pub fn set_lab(&mut self, lab: LabCorrection) {
        if lab == self.lab {
            return;
        }
        self.lab = lab;
        if self.state != FrameState::Skipped {
            self.state = Self::open_state(&lab);
        }
    }
}

/// How many frames are in each state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct StateCounts {
    pub auto: u32,
    pub corrected: u32,
    pub accepted: u32,
    pub skipped: u32,
}

impl StateCounts {
    pub fn of(states: impl IntoIterator<Item = FrameState>) -> Self {
        let mut c = Self::default();
        for s in states {
            match s {
                FrameState::Auto => c.auto += 1,
                FrameState::Corrected => c.corrected += 1,
                FrameState::Accepted => c.accepted += 1,
                FrameState::Skipped => c.skipped += 1,
            }
        }
        c
    }

    pub fn total(&self) -> u32 {
        self.auto + self.corrected + self.accepted + self.skipped
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Variant {
    #[serde(rename = "variant")]
    pub meta: VariantMeta,
    #[serde(default)]
    pub base: BaseSettings,
    #[serde(default)]
    pub levels: LevelsSettings,
    #[serde(default)]
    pub strip: StripState,
    /// Every frame of the scan, by ID.
    #[serde(default)]
    pub frames: BTreeMap<FrameId, FrameEdit>,
}

impl Variant {
    /// A variant of `scan` with every frame at auto.
    pub fn new(meta: VariantMeta, scan: &Scan) -> Self {
        let frames = scan.frame_ids().map(|id| (id.clone(), FrameEdit::default())).collect();
        Self { meta, base: BaseSettings::default(), levels: LevelsSettings::default(), strip: StripState::default(), frames }
    }

    pub fn frame(&self, id: &FrameId) -> Option<&FrameEdit> {
        self.frames.get(id)
    }

    pub fn frame_mut(&mut self, id: &FrameId) -> Option<&mut FrameEdit> {
        self.frames.get_mut(id)
    }

    /// Make the frames match the scan's: frames it lacks start at auto, and
    /// frames the scan no longer has are dropped. Returns whether anything
    /// changed.
    pub fn conform(&mut self, scan: &Scan) -> bool {
        let before = self.frames.len();
        self.frames.retain(|id, _| scan.frame_ids().any(|f| f == id));
        let mut changed = self.frames.len() != before;
        for id in scan.frame_ids() {
            if !self.frames.contains_key(id) {
                self.frames.insert(id.clone(), FrameEdit::default());
                changed = true;
            }
        }
        changed
    }

    /// Follow [`Scan::reindex`]: each frame takes the settings its file had
    /// under its old ID, or starts at auto. The active frame follows its file.
    pub fn remap(&mut self, remap: &FrameRemap) {
        let mut old = std::mem::take(&mut self.frames);
        let active = FrameId::for_index(self.strip.active_frame);
        let mut new_active = None;
        for (i, (new, was)) in remap.iter().enumerate() {
            let edit = was.as_ref().and_then(|w| old.remove(w)).unwrap_or_default();
            if was.as_ref() == Some(&active) {
                new_active = Some(i as u32 + 1);
            }
            self.frames.insert(new.clone(), edit);
        }
        self.strip.active_frame = new_active.unwrap_or(1).min(remap.len().max(1) as u32);
    }

    /// Each scan frame's skip flag, in frame order: skipped frames are left
    /// out of export and of roll-wide statistics (FR-LAB-08).
    pub fn skipped(&self, scan: &Scan) -> Vec<bool> {
        scan.frame_ids().map(|id| self.frame(id).is_some_and(FrameEdit::is_skipped)).collect()
    }

    pub fn counts(&self) -> StateCounts {
        StateCounts::of(self.frames.values().map(|f| f.state))
    }

    /// What the variant's own settings bring to every frame's render.
    pub fn look(&self) -> VariantLook {
        VariantLook { film_type: self.meta.film_type, base: self.base, levels: self.levels }
    }

    /// Levels a frame renders with; see [`VariantLook::levels_for`].
    pub fn levels_for(&self, frame: &FrameEdit, auto_frame_levels: Option<Levels>) -> Option<Levels> {
        self.look().levels_for(frame, auto_frame_levels)
    }

    /// Resolve everything needed to render one frame.
    pub fn conversion_settings(&self, frame: &FrameId, auto_frame_levels: Option<Levels>, lab_config: LabConfig) -> Option<ConversionSettings> {
        self.look().conversion_settings(self.frame(frame)?, auto_frame_levels, lab_config)
    }
}

/// A variant's settings that apply to every frame: its film type, base and
/// levels. With a frame's own settings, they are everything its render
/// depends on (besides the source files and the preferences).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct VariantLook {
    pub film_type: FilmType,
    pub base: BaseSettings,
    pub levels: LevelsSettings,
}

impl VariantLook {
    /// Levels a frame renders with: its own locked levels, else per-frame
    /// auto levels when the variant is in frame mode, else the roll levels.
    pub fn levels_for(&self, frame: &FrameEdit, auto_frame_levels: Option<Levels>) -> Option<Levels> {
        frame.levels.or(match self.levels.mode {
            LevelsMode::Frame => auto_frame_levels.or(self.levels.roll),
            LevelsMode::Roll => self.levels.roll,
        })
    }

    /// Resolve everything needed to render one frame. `None` until the
    /// variant has a base and levels (its analysis has run).
    pub fn conversion_settings(&self, edit: &FrameEdit, auto_frame_levels: Option<Levels>, lab_config: LabConfig) -> Option<ConversionSettings> {
        Some(ConversionSettings {
            film: self.film_type,
            base: self.base.rgb?,
            levels: self.levels_for(edit, auto_frame_levels)?,
            lab: edit.lab,
            lab_config,
            print: edit.adjust.look.print_curve(),
            geometry: edit.geometry.clone(),
            adjust: edit.adjust,
            bw_source: BwSource::default(),
        })
    }

    /// A frame's rendered look, as a digest: it changes whenever the
    /// frame's render would, so cached renders can be named by it (§9.4).
    /// `flat` is the scan's flat-field file, if it has one.
    pub fn digest(&self, edit: &FrameEdit, lab_config: &LabConfig, flat: Option<&std::path::Path>) -> String {
        crate::digest::digest(&(self, edit, lab_config, flat))
    }
}

/// Detail-view adjustments (§9.6 `adjust`, FR-ADJ-01/02/04).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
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
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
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

#[cfg(test)]
mod tests {
    use super::*;

    fn scan(n: u32) -> Scan {
        Scan::new("s-1".into(), &(1..=n).map(|i| format!("DSC_{i:04}.NEF")).collect::<Vec<_>>())
    }

    fn variant(scan: &Scan) -> Variant {
        Variant::new(VariantMeta { id: VariantId::first(), name: "default".into(), film_type: FilmType::C41 }, scan)
    }

    #[test]
    fn editing_an_accepted_frame_makes_it_corrected() {
        let mut f = FrameEdit::default();
        f.set_lab(LabCorrection { d: 1, ..Default::default() });
        assert_eq!(f.state, FrameState::Corrected);
        f.set_lab(LabCorrection::default());
        assert_eq!(f.state, FrameState::Auto);
        f.state = FrameState::Accepted;
        f.set_lab(LabCorrection { c: -1, ..Default::default() });
        assert_eq!(f.state, FrameState::Corrected);
        // Back at step 0, an edited accepted frame is Auto: its steps say so.
        f.state = FrameState::Accepted;
        f.set_lab(LabCorrection::default());
        assert_eq!(f.state, FrameState::Auto);
        f.state = FrameState::Skipped;
        f.set_lab(LabCorrection::default());
        assert_eq!(f.state, FrameState::Skipped);
    }

    #[test]
    fn levels_resolution_order() {
        let s = scan(2);
        let mut v = variant(&s);
        let roll_lv = Levels { lo: [0.1; 3], hi: [1.0; 3] };
        let auto_lv = Levels { lo: [0.2; 3], hi: [1.1; 3] };
        let locked = Levels { lo: [0.3; 3], hi: [1.2; 3] };
        v.levels.roll = Some(roll_lv);
        let f1 = FrameId::for_index(1);
        assert_eq!(v.levels_for(v.frame(&f1).unwrap(), Some(auto_lv)), Some(roll_lv));
        v.levels.mode = LevelsMode::Frame;
        assert_eq!(v.levels_for(v.frame(&f1).unwrap(), Some(auto_lv)), Some(auto_lv));
        v.frame_mut(&f1).unwrap().levels = Some(locked);
        assert_eq!(v.levels_for(v.frame(&f1).unwrap(), Some(auto_lv)), Some(locked));
    }

    #[test]
    fn conform_adds_and_drops_frames() {
        let mut v = variant(&scan(3));
        v.frame_mut(&FrameId::for_index(2)).unwrap().state = FrameState::Accepted;
        assert!(!v.conform(&scan(3)));
        assert!(v.conform(&scan(2)));
        assert_eq!(v.frames.len(), 2);
        assert!(v.conform(&scan(4)));
        assert_eq!(v.frames.len(), 4);
        assert_eq!(v.frame(&FrameId::for_index(2)).unwrap().state, FrameState::Accepted, "kept");
        assert_eq!(v.frame(&FrameId::for_index(4)).unwrap().state, FrameState::Auto, "new at auto");
    }

    #[test]
    fn remap_follows_files_and_the_active_frame() {
        let mut s = Scan::new("s-1".into(), &["a.nef".into(), "b.nef".into(), "c.nef".into()]);
        let mut v = variant(&s);
        v.frame_mut(&FrameId::for_index(3)).unwrap().lab.d = 5;
        v.strip.active_frame = 3;
        let remap = s.reindex(&["a0.nef".into(), "a.nef".into(), "c.nef".into()]);
        v.remap(&remap);
        assert_eq!(v.frames.len(), 3);
        assert_eq!(v.frame(&FrameId::for_index(3)).unwrap().lab.d, 5, "c.nef keeps its steps");
        assert_eq!(v.frame(&FrameId::for_index(1)).unwrap(), &FrameEdit::default(), "a0.nef is new");
        assert_eq!(v.strip.active_frame, 3, "still on c.nef");
        // The active frame's file is gone: back to the first frame.
        let remap = s.reindex(&["a0.nef".into()]);
        v.remap(&remap);
        assert_eq!(v.strip.active_frame, 1);
    }

    #[test]
    fn skipped_flags_and_counts() {
        let s = scan(4);
        let mut v = variant(&s);
        v.frame_mut(&FrameId::for_index(2)).unwrap().state = FrameState::Skipped;
        v.frame_mut(&FrameId::for_index(3)).unwrap().state = FrameState::Accepted;
        assert_eq!(v.skipped(&s), [false, true, false, false]);
        assert_eq!(v.counts(), StateCounts { auto: 2, corrected: 0, accepted: 1, skipped: 1 });
        assert_eq!(v.counts().total(), 4);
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
