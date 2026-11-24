//! A variant: one set of corrections on a scan, like a virtual copy
//! (FR-VER-02, §9.6). It holds the film type, base, levels and strip
//! position, and every frame's settings.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::ids::{FrameId, VariantId};
use super::scan::{FrameRemap, Scan};
use super::settings::ConversionSettings;
use super::{FilmType, FrameState, Recipe};
use crate::blank::Blank;
use crate::density::BwSource;
use crate::geometry::{Geometry, ScanOptics};
use crate::lab::{LabConfig, LabCorrection};
use crate::levels::{ClipFractions, Levels, MIN_LEVEL_RANGE};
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
    /// The channel a B&W frame is made from (FR-CONV-05).
    #[serde(default)]
    pub bw_source: BwSource,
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

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct BaseSettings {
    pub mode: BaseMode,
    /// The scan's base in linear camera RGB (relative to full scale, after
    /// flat-field), at the roll's scan exposure. `None` until sampled.
    pub rgb: Option<[f32; 3]>,
    /// The frame a manual base was sampled from with the eyedropper, by its
    /// number (FR-CONV-03).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame: Option<u32>,
    /// Each frame's scan exposure, in stops from the roll's, where the
    /// scanning camera chose it (FR-CONV-02): what its analysis read of its
    /// EXIF. A frame not in it was scanned at the roll's exposure.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<BTreeMap<FrameId, f32>>", optional))]
    pub exposure: BTreeMap<FrameId, f32>,
}

impl BaseSettings {
    /// A frame's film base (§8 stage 4): the roll's at the frame's own scan
    /// exposure (FR-CONV-02). A manual base is the frame's it was sampled
    /// from (FR-CONV-03), and every frame's follows from it the same way.
    /// `None` until sampled.
    pub fn of(&self, frame: &FrameId) -> Option<[f32; 3]> {
        let stops = |f: &FrameId| self.exposure.get(f).copied().unwrap_or(0.0);
        let sampled_at = self.frame.map_or(0.0, |n| stops(&FrameId::for_index(n)));
        Some(crate::base::at_stops(self.rgb?, stops(frame) - sampled_at))
    }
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
        Self {
            mode: LevelsMode::Roll,
            clip_low: clip.clip_low,
            clip_high: clip.clip_high,
            roll: None,
        }
    }
}

impl LevelsSettings {
    pub fn clip(&self) -> ClipFractions {
        ClipFractions {
            clip_low: self.clip_low,
            clip_high: self.clip_high,
        }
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

/// Who decided whether a frame is skipped (FR-LAB-19).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum SkipBy {
    /// Nobody yet: the analysis may skip it, if it finds it blank.
    #[default]
    Nobody,
    /// The analysis, which found it blank.
    App(Blank),
    /// The operator: the analysis never changes its skip again.
    Operator,
}

/// One frame's settings in a variant (§9.6 `frames`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase", default)]
pub struct FrameEdit {
    pub state: FrameState,
    pub lab: LabCorrection,
    /// The frame's levels (FR-LVL-03): `None` is Auto, from the whole roll
    /// or from this frame as the variant's levels mode says (FR-LVL-02);
    /// `Some` is Locked at these.
    pub levels: Option<Levels>,
    /// Black and white points set by hand, on top of the levels (FR-ADJ-03).
    pub fine_tune: FineTune,
    pub geometry: Geometry,
    pub skip_by: SkipBy,
}

/// The black and white points set by hand (FR-ADJ-03, Edit's Levels tab):
/// density offsets per channel (R, G, B) added to the frame's Lo and Hi.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase", default)]
pub struct FineTune {
    pub black: [f32; 3],
    pub white: [f32; 3],
    /// The three channels move together.
    pub linked: bool,
}

impl Default for FineTune {
    fn default() -> Self {
        Self {
            black: [0.0; 3],
            white: [0.0; 3],
            linked: true,
        }
    }
}

impl FineTune {
    /// No offsets: the fine-tune is off.
    pub fn is_zero(&self) -> bool {
        self.black == [0.0; 3] && self.white == [0.0; 3]
    }

    /// Levels with the points moved: `Lo` by the black offsets and `Hi` by
    /// the white, per channel (FR-ADJ-03), `Hi` held above `Lo` as measured
    /// levels are ([`MIN_LEVEL_RANGE`]). Each point keeps to its own range,
    /// and the levels under them move with every analysis, so this is the
    /// one place the two can be kept apart.
    pub fn apply(&self, levels: Levels) -> Levels {
        let lo: [f32; 3] = std::array::from_fn(|c| levels.lo[c] + self.black[c]);
        Levels {
            lo,
            hi: std::array::from_fn(|c| {
                (levels.hi[c] + self.white[c]).max(lo[c] + MIN_LEVEL_RANGE)
            }),
        }
    }
}

impl FrameEdit {
    pub fn is_skipped(&self) -> bool {
        self.state == FrameState::Skipped
    }

    /// Whether the frame's own settings, besides its steps, are at their
    /// defaults: auto levels, no fine-tune, and the geometry it was found
    /// with (detected corners and the default crop are defaults).
    pub fn settings_are_default(&self) -> bool {
        self.levels.is_none() && self.fine_tune.is_zero() && self.geometry.is_default()
    }

    /// The state of a frame that is neither accepted nor skipped: *Auto*
    /// when its steps are 0 and its settings at their defaults, *Corrected*
    /// otherwise (§5.2: step 0 always means "as auto-corrected").
    pub fn open_state(&self) -> FrameState {
        if self.lab.is_zero() && self.settings_are_default() {
            FrameState::Auto
        } else {
            FrameState::Corrected
        }
    }

    /// Settings changed by hand: an accepted or skipped frame opens again
    /// (FR-LAB-07, §5.3), in the state they put it in.
    pub fn reopen(mut self) -> Self {
        self.state = self.open_state();
        self
    }

    /// Settings made by hand from `before`: opened again if they changed
    /// anything ([`Self::reopen`]), as they are if not.
    pub fn settle(self, before: &FrameEdit) -> Self {
        if self == *before {
            self
        } else {
            self.reopen()
        }
    }

    /// The frame with `change` made to it by hand ([`Self::settle`]).
    pub fn edited(&self, change: impl FnOnce(&mut FrameEdit)) -> FrameEdit {
        let mut next = self.clone();
        change(&mut next);
        next.settle(self)
    }

    /// Replace the Lab steps, as a batch edit does (`halid --steps`): a
    /// changed frame is no longer accepted (FR-LAB-07) and takes its open
    /// state; a skipped frame stays skipped.
    pub fn set_lab(&mut self, lab: LabCorrection) {
        if lab == self.lab {
            return;
        }
        self.lab = lab;
        if self.state != FrameState::Skipped {
            self.state = self.open_state();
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
    /// The variant's copy of the recipe it uses (FR-ADJ-06).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub recipe: Option<Recipe>,
}

impl Variant {
    /// A variant of `scan` with every frame at auto.
    pub fn new(meta: VariantMeta, scan: &Scan) -> Self {
        let frames = scan
            .frame_ids()
            .map(|id| (id.clone(), FrameEdit::default()))
            .collect();
        Self {
            meta,
            base: BaseSettings::default(),
            levels: LevelsSettings::default(),
            strip: StripState::default(),
            frames,
            recipe: None,
        }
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
        self.frames
            .retain(|id, _| scan.frame_ids().any(|f| f == id));
        self.base
            .exposure
            .retain(|id, _| scan.frame_ids().any(|f| f == id));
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
    /// under its old ID, or starts at auto, and its scan exposure, until the
    /// next analysis reads them all. The active frame follows its file.
    pub fn remap(&mut self, remap: &FrameRemap) {
        let mut old = std::mem::take(&mut self.frames);
        let mut exposure = std::mem::take(&mut self.base.exposure);
        let active = FrameId::for_index(self.strip.active_frame);
        let mut new_active = None;
        for (i, (new, was)) in remap.iter().enumerate() {
            if let Some(stops) = was.as_ref().and_then(|w| exposure.remove(w)) {
                self.base.exposure.insert(new.clone(), stops);
            }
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
        scan.frame_ids()
            .map(|id| self.frame(id).is_some_and(FrameEdit::is_skipped))
            .collect()
    }

    pub fn counts(&self) -> StateCounts {
        StateCounts::of(self.frames.values().map(|f| f.state))
    }

    /// What the variant's own settings bring to every frame's render.
    pub fn look(&self) -> VariantLook {
        VariantLook {
            film_type: self.meta.film_type,
            bw_source: self.meta.bw_source,
            base: self.base.clone(),
            levels: self.levels,
            recipe: self.recipe.clone(),
        }
    }

    /// Set the variant's own settings (what a variant-wide control
    /// changes, and its undo restores).
    pub fn set_look(&mut self, look: VariantLook) {
        self.meta.film_type = look.film_type;
        self.meta.bw_source = look.bw_source;
        self.base = look.base;
        self.levels = look.levels;
        self.recipe = look.recipe;
    }

    /// Levels a frame renders with; see [`VariantLook::levels_for`].
    pub fn levels_for(
        &self,
        frame: &FrameEdit,
        auto_frame_levels: Option<Levels>,
    ) -> Option<Levels> {
        self.look().levels_for(frame, auto_frame_levels)
    }

    /// Resolve everything needed to render one frame of a scan with these
    /// optics.
    pub fn conversion_settings(
        &self,
        frame: &FrameId,
        auto_frame_levels: Option<Levels>,
        lab_config: LabConfig,
        optics: ScanOptics,
    ) -> Option<ConversionSettings> {
        self.look().conversion_settings(
            frame,
            self.frame(frame)?,
            auto_frame_levels,
            lab_config,
            optics,
        )
    }
}

/// A variant's settings that apply to every frame: its film type, B&W
/// source, base and levels. With a frame's own settings, they are
/// everything its render depends on (besides the source files and the
/// preferences).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct VariantLook {
    pub film_type: FilmType,
    pub bw_source: BwSource,
    pub base: BaseSettings,
    pub levels: LevelsSettings,
    /// Under every frame's own steps (FR-ADJ-06).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub recipe: Option<Recipe>,
}

impl VariantLook {
    /// The levels a frame uses (FR-LVL-03): its own locked levels, else
    /// per-frame auto levels when the variant is in frame mode, else the
    /// roll levels. The fine-tune goes on top of them (see
    /// [`Self::conversion_settings`]); locking takes them as they are.
    pub fn levels_for(
        &self,
        frame: &FrameEdit,
        auto_frame_levels: Option<Levels>,
    ) -> Option<Levels> {
        frame.levels.or(match self.levels.mode {
            LevelsMode::Frame => auto_frame_levels.or(self.levels.roll),
            LevelsMode::Roll => self.levels.roll,
        })
    }

    /// Resolve everything needed to render one frame, `id` with `edit`.
    /// `None` until the variant has a base and levels (its analysis has
    /// run).
    pub fn conversion_settings(
        &self,
        id: &FrameId,
        edit: &FrameEdit,
        auto_frame_levels: Option<Levels>,
        lab_config: LabConfig,
        optics: ScanOptics,
    ) -> Option<ConversionSettings> {
        Some(ConversionSettings {
            film: self.film_type,
            base: self.base.of(id)?,
            levels: edit
                .fine_tune
                .apply(self.levels_for(edit, auto_frame_levels)?),
            // The recipe under the frame's own steps: step 0 includes it (FR-ADJ-06).
            lab: self
                .recipe
                .as_ref()
                .map_or(edit.lab, |r| edit.lab.over(r.steps, self.film_type)),
            lab_config,
            print: PrintCurve::default(),
            geometry: edit.geometry.clone(),
            optics,
            bw_source: self.bw_source,
        })
    }

    /// A frame's rendered look, as a digest: it changes whenever the
    /// frame's render would, the pipeline's own changes included, so cached
    /// renders can be named by it (§9.4). `flat` is the scan's flat-field
    /// file, if it has one, and `optics` its lens and format.
    pub fn digest(
        &self,
        edit: &FrameEdit,
        lab_config: &LabConfig,
        flat: Option<&std::path::Path>,
        optics: &ScanOptics,
    ) -> String {
        crate::digest::digest(&(
            crate::pipeline::VERSION,
            self,
            edit,
            lab_config,
            flat,
            optics,
        ))
    }

    /// Frame `id`'s stage 5 density, as a digest: it changes whenever the
    /// density would (the frame's geometry, its film base, the film type and
    /// B&W source, the flat-field and the optics), so GPU previews fetch it
    /// again only then (§9.4).
    pub fn density_digest(
        &self,
        id: &FrameId,
        edit: &FrameEdit,
        flat: Option<&std::path::Path>,
        optics: &ScanOptics,
    ) -> String {
        crate::digest::digest(&(
            &edit.geometry,
            self.base.of(id),
            self.film_type,
            self.bw_source,
            flat,
            optics,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scan(n: u32) -> Scan {
        Scan::new(
            "s-1".into(),
            &(1..=n)
                .map(|i| format!("DSC_{i:04}.NEF"))
                .collect::<Vec<_>>(),
        )
    }

    fn variant(scan: &Scan) -> Variant {
        Variant::new(
            VariantMeta {
                id: VariantId::first(),
                name: "default".into(),
                film_type: FilmType::C41,
                bw_source: BwSource::default(),
            },
            scan,
        )
    }

    /// FR-CONV-02, FR-CONV-03: each frame's base is the roll's at its own
    /// scan exposure; a manual base is the frame's it was sampled from.
    #[test]
    fn a_frames_base_is_the_rolls_at_its_scan_exposure() {
        let (f1, f2, f3) = (
            FrameId::for_index(1),
            FrameId::for_index(2),
            FrameId::for_index(3),
        );
        let rgb = [0.8413, 0.4627, 0.2719];
        let one = BaseSettings {
            rgb: Some(rgb),
            ..Default::default()
        };
        assert_eq!(
            [&f1, &f2].map(|f| one.of(f)),
            [Some(rgb); 2],
            "one exposure: the roll's, to the bit"
        );
        let auto = BaseSettings {
            exposure: [(f2.clone(), 1.0), (f3.clone(), -0.5)].into(),
            ..one.clone()
        };
        let close = |a: Option<[f32; 3]>, b: [f32; 3]| {
            a.is_some_and(|a| (0..3).all(|c| (a[c] - b[c]).abs() < 1e-6))
        };
        assert_eq!(auto.of(&f1), Some(rgb));
        assert!(close(auto.of(&f2), rgb.map(|c| c * 2.0)), "a stop brighter");
        assert!(close(auto.of(&f3), rgb.map(|c| c / 2f32.sqrt())));
        let manual = BaseSettings {
            mode: BaseMode::Manual,
            frame: Some(2),
            ..auto.clone()
        };
        assert_eq!(manual.of(&f2), Some(rgb), "as sampled");
        assert!(close(manual.of(&f1), rgb.map(|c| c / 2.0)));
        assert_eq!(BaseSettings::default().of(&f1), None, "not sampled yet");
        let saved = serde_json::to_value(&one).unwrap();
        assert!(saved.get("exposure").is_none(), "saved as it was: {saved}");
    }

    #[test]
    fn the_density_digest_follows_stage_5_alone() {
        let look = VariantLook {
            base: BaseSettings {
                rgb: Some([0.8, 0.4, 0.2]),
                ..Default::default()
            },
            ..Default::default()
        };
        let edit = FrameEdit::default();
        let key = |look: &VariantLook, edit: &FrameEdit| {
            look.density_digest(&FrameId::for_index(1), edit, None, &ScanOptics::default())
        };
        let k = key(&look, &edit);
        // The Lab steps, levels and fine-tune are the look's, not the density's.
        let stepped = FrameEdit {
            lab: LabCorrection {
                d: 3,
                ..Default::default()
            },
            fine_tune: FineTune {
                black: [0.1; 3],
                ..Default::default()
            },
            ..Default::default()
        };
        assert_eq!(key(&look, &stepped), k);
        let rotated = FrameEdit {
            geometry: Geometry {
                rotate90: 1,
                ..Default::default()
            },
            ..Default::default()
        };
        assert_ne!(key(&look, &rotated), k);
        let based = VariantLook {
            base: BaseSettings {
                rgb: Some([0.7, 0.4, 0.2]),
                ..look.base.clone()
            },
            ..look.clone()
        };
        assert_ne!(key(&based, &edit), k);
        let exposed = VariantLook {
            base: BaseSettings {
                exposure: [(FrameId::for_index(1), 0.5)].into(),
                ..look.base.clone()
            },
            ..look.clone()
        };
        assert_ne!(key(&exposed, &edit), k, "its base follows its exposure");
        assert_ne!(
            look.density_digest(
                &FrameId::for_index(1),
                &edit,
                Some(std::path::Path::new("flat.dng")),
                &ScanOptics::default()
            ),
            k
        );
        assert_ne!(
            look.density_digest(
                &FrameId::for_index(1),
                &edit,
                None,
                &ScanOptics {
                    mirrored: true,
                    ..Default::default()
                }
            ),
            k
        );
    }

    #[test]
    fn a_recipe_sits_under_the_frames_own_steps_and_names_the_render() {
        let recipe = Recipe {
            name: "LED + Portra".into(),
            steps: LabCorrection {
                d: 1,
                m: -2,
                k: 3,
                ..Default::default()
            },
        };
        let plain = VariantLook {
            base: BaseSettings {
                rgb: Some([0.8, 0.4, 0.2]),
                ..Default::default()
            },
            levels: LevelsSettings {
                roll: Some(Levels {
                    lo: [0.1; 3],
                    hi: [1.2; 3],
                }),
                ..Default::default()
            },
            ..Default::default()
        };
        let with = VariantLook {
            recipe: Some(recipe.clone()),
            ..plain.clone()
        };
        let edit = FrameEdit {
            lab: LabCorrection {
                d: 2,
                m: 39,
                ..Default::default()
            },
            ..Default::default()
        };
        let lab = |look: &VariantLook| {
            look.conversion_settings(
                &FrameId::for_index(1),
                &edit,
                None,
                LabConfig::default(),
                ScanOptics::default(),
            )
            .unwrap()
            .lab
        };
        assert_eq!(lab(&plain), edit.lab);
        assert_eq!(
            lab(&with),
            LabCorrection {
                d: 3,
                m: 37,
                k: 3,
                ..Default::default()
            },
            "added, each in its range"
        );
        let bw = VariantLook {
            film_type: FilmType::Bw,
            ..with.clone()
        };
        assert_eq!(
            lab(&bw),
            LabCorrection {
                d: 3,
                m: 39,
                k: 3,
                ..Default::default()
            },
            "on B&W, its D and K only"
        );
        let digest = |look: &VariantLook| {
            look.digest(&edit, &LabConfig::default(), None, &ScanOptics::default())
        };
        assert_ne!(
            digest(&with),
            digest(&plain),
            "a render with it is another render"
        );
    }

    #[test]
    fn a_scan_that_isnt_mirrored_keeps_the_digests_it_had() {
        // What optics serialised as before the mirror: cached renders are
        // named by digests of it.
        let optics = ScanOptics {
            k1: 0.004,
            aspect: Some(1.5),
            mirrored: false,
        };
        assert_eq!(
            serde_json::to_string(&optics).unwrap(),
            r#"{"k1":0.004,"aspect":1.5}"#
        );
        let mirrored: ScanOptics =
            serde_json::from_str(r#"{"k1":0.004,"aspect":1.5,"mirrored":true}"#).unwrap();
        assert_eq!(
            mirrored,
            ScanOptics {
                mirrored: true,
                ..optics
            }
        );
    }

    #[test]
    fn the_fine_tune_moves_lo_and_hi_by_exactly_its_offsets() {
        let roll = Levels {
            lo: [0.1, 0.2, 0.3],
            hi: [1.1, 1.2, 1.3],
        };
        let look = VariantLook {
            base: BaseSettings {
                rgb: Some([0.8, 0.4, 0.2]),
                ..Default::default()
            },
            levels: LevelsSettings {
                roll: Some(roll),
                ..Default::default()
            },
            ..Default::default()
        };
        let edit = FrameEdit {
            fine_tune: FineTune {
                black: [0.05, -0.02, 0.0],
                white: [-0.1, 0.0, 0.25],
                linked: false,
            },
            ..Default::default()
        };
        let s = look
            .conversion_settings(
                &FrameId::for_index(1),
                &edit,
                None,
                LabConfig::default(),
                ScanOptics::default(),
            )
            .unwrap();
        assert_eq!(
            s.levels,
            Levels {
                lo: [0.15, 0.18, 0.3],
                hi: [1.0, 1.2, 1.55]
            }
        );
        assert_eq!(
            look.levels_for(&edit, None),
            Some(roll),
            "the levels in use, which a lock takes, are without it"
        );
    }

    /// Black moved up and white down as far as they go never meet: the
    /// picture keeps a range, and never turns round (#504).
    #[test]
    fn the_fine_tune_keeps_hi_above_lo() {
        let levels = Levels {
            lo: [0.4; 3],
            hi: [0.9; 3],
        };
        let fine = FineTune {
            black: [0.5; 3],
            white: [-0.5; 3],
            linked: true,
        };
        let moved = fine.apply(levels);
        for c in 0..3 {
            assert!(moved.hi[c] - moved.lo[c] >= MIN_LEVEL_RANGE, "{moved:?}");
        }
    }

    #[test]
    fn editing_an_accepted_frame_makes_it_corrected() {
        let mut f = FrameEdit::default();
        f.set_lab(LabCorrection {
            d: 1,
            ..Default::default()
        });
        assert_eq!(f.state, FrameState::Corrected);
        f.set_lab(LabCorrection::default());
        assert_eq!(f.state, FrameState::Auto);
        f.state = FrameState::Accepted;
        f.set_lab(LabCorrection {
            c: -1,
            ..Default::default()
        });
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
        let roll_lv = Levels {
            lo: [0.1; 3],
            hi: [1.0; 3],
        };
        let auto_lv = Levels {
            lo: [0.2; 3],
            hi: [1.1; 3],
        };
        let locked = Levels {
            lo: [0.3; 3],
            hi: [1.2; 3],
        };
        v.levels.roll = Some(roll_lv);
        let f1 = FrameId::for_index(1);
        assert_eq!(
            v.levels_for(v.frame(&f1).unwrap(), Some(auto_lv)),
            Some(roll_lv)
        );
        v.levels.mode = LevelsMode::Frame;
        assert_eq!(
            v.levels_for(v.frame(&f1).unwrap(), Some(auto_lv)),
            Some(auto_lv)
        );
        v.frame_mut(&f1).unwrap().levels = Some(locked);
        assert_eq!(
            v.levels_for(v.frame(&f1).unwrap(), Some(auto_lv)),
            Some(locked)
        );
    }

    #[test]
    fn conform_adds_and_drops_frames() {
        let mut v = variant(&scan(3));
        v.frame_mut(&FrameId::for_index(2)).unwrap().state = FrameState::Accepted;
        assert!(!v.conform(&scan(3)));
        v.base.exposure = [(FrameId::for_index(3), 1.0)].into();
        assert!(v.conform(&scan(2)));
        assert_eq!(v.frames.len(), 2);
        assert!(v.base.exposure.is_empty(), "its scan exposure goes with it");
        assert!(v.conform(&scan(4)));
        assert_eq!(v.frames.len(), 4);
        assert_eq!(
            v.frame(&FrameId::for_index(2)).unwrap().state,
            FrameState::Accepted,
            "kept"
        );
        assert_eq!(
            v.frame(&FrameId::for_index(4)).unwrap().state,
            FrameState::Auto,
            "new at auto"
        );
    }

    #[test]
    fn remap_follows_files_and_the_active_frame() {
        let mut s = Scan::new(
            "s-1".into(),
            &["a.nef".into(), "b.nef".into(), "c.nef".into()],
        );
        let mut v = variant(&s);
        v.frame_mut(&FrameId::for_index(3)).unwrap().lab.d = 5;
        v.strip.active_frame = 3;
        v.base.exposure = [(FrameId::for_index(1), 0.5), (FrameId::for_index(2), -1.0)].into();
        let remap = s.reindex(&["a0.nef".into(), "a.nef".into(), "c.nef".into()]);
        v.remap(&remap);
        assert_eq!(v.frames.len(), 3);
        assert_eq!(
            v.base.exposure,
            [(FrameId::for_index(2), 0.5)].into(),
            "a.nef keeps its scan exposure; b.nef's is gone"
        );
        assert_eq!(
            v.frame(&FrameId::for_index(3)).unwrap().lab.d,
            5,
            "c.nef keeps its steps"
        );
        assert_eq!(
            v.frame(&FrameId::for_index(1)).unwrap(),
            &FrameEdit::default(),
            "a0.nef is new"
        );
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
        assert_eq!(
            v.counts(),
            StateCounts {
                auto: 2,
                corrected: 0,
                accepted: 1,
                skipped: 1
            }
        );
        assert_eq!(v.counts().total(), 4);
    }
}
