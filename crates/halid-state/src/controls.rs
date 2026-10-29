//! The settings registry (SPEC §9.3): every setting a control changes,
//! besides the Lab steps, declared once. A declaration gives the setting's
//! scope (the variant's, the frame's or the user's), its paste group, its
//! range or choices, and how it is read and written, with the rules that
//! go beyond its range. The UI builds Edit's sidebar, the roll page's
//! Conversion section and Preferences from the declarations, with their
//! labels in one table of its own (`ui/src/domain/controls.ts`).
//!
//! What a control does is one of three [`Op`]s: set it, nudge it a step
//! (or to the next choice), or reset it to its default.

use halid_core::model::{FilmType, FrameEdit, Preferences, VariantLook, DEFAULT_TEMPLATE};
use halid_core::Levels;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::contract::{CommandError, Direction};

#[cfg(feature = "ts")]
use ts_rs::TS;

/// A setting a control changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub enum Control {
    /// The variant's film type (FR-IMP-05). E-6 isn't converted, so it is
    /// no choice.
    Process,
    /// The channel a B&W frame is made from (FR-CONV-05). B&W only.
    BwSource,
    /// The film base, sampled or set by hand (FR-CONV-02, -03).
    BaseMode,
    /// Auto levels from the whole roll or from each frame (FR-LVL-01, -02).
    LevelsFrom,
    /// The share of pixels clipped at black and at white (FR-LVL-04).
    ClipLow,
    ClipHigh,
    /// The frame's levels: auto, or locked at those its last render used
    /// (FR-LVL-03).
    Levels,
    /// The black and white points by hand, a density offset per channel
    /// (FR-ADJ-03).
    BlackR,
    BlackG,
    BlackB,
    WhiteR,
    WhiteG,
    WhiteB,
    /// The three channels' points move together (always on B&W).
    FineTuneLinked,
    /// Rectify the frame from its corners (FR-LENS-04).
    Perspective,
    /// Fine rotation (FR-GEO-04).
    Straighten,
    /// Quarter turns and the flip (FR-GEO-03).
    Rotate,
    Flip,
    /// What a step is worth (FR-LAB-04).
    StepDensity,
    StepColor,
    StepContrast,
    StepSaturation,
    /// Shift's multiplier.
    CoarseMultiplier,
    /// The sign conventions (FR-LAB-05).
    InvertDensity,
    InvertColor,
    /// The key preset (FR-KEY-02).
    KeyPreset,
    /// GPU or CPU previews (FR-VIEW-05).
    PreviewRendering,
    /// What holding `\` shows (FR-VIEW-01).
    BeforeShows,
    /// The theme and the UI's scale (NFR-ACC-01).
    Theme,
    UiScale,
    /// Blank frames start skipped (FR-LAB-19).
    SkipBlanks,
    /// Update checks, off unless turned on (NFR-DIST-02).
    CheckUpdates,
    /// The export settings (§6.9): the file format (FR-EXP-01), a TIFF's
    /// compression and a JPEG's quality.
    ExportFormat,
    ExportCompression,
    ExportQuality,
    /// The colour space (FR-EXP-02).
    ExportSpace,
    /// Full size or a long edge (FR-EXP-06).
    ExportSize,
    ExportLongEdge,
    /// Whether the files carry the roll's details and the scanning camera's
    /// (FR-EXP-07).
    ExportMetadata,
    /// Beside the RAW files or a folder (FR-EXP-10).
    ExportDestination,
    ExportFolder,
    /// The file name template (FR-EXP-04).
    ExportTemplate,
    /// What happens to a file that's already there (FR-EXP-04).
    ExportIfExists,
}

impl Control {
    pub const ALL: [Control; 43] = [
        Control::Process,
        Control::BwSource,
        Control::BaseMode,
        Control::LevelsFrom,
        Control::ClipLow,
        Control::ClipHigh,
        Control::Levels,
        Control::BlackR,
        Control::BlackG,
        Control::BlackB,
        Control::WhiteR,
        Control::WhiteG,
        Control::WhiteB,
        Control::FineTuneLinked,
        Control::Perspective,
        Control::Straighten,
        Control::Rotate,
        Control::Flip,
        Control::StepDensity,
        Control::StepColor,
        Control::StepContrast,
        Control::StepSaturation,
        Control::CoarseMultiplier,
        Control::InvertDensity,
        Control::InvertColor,
        Control::KeyPreset,
        Control::PreviewRendering,
        Control::BeforeShows,
        Control::Theme,
        Control::UiScale,
        Control::SkipBlanks,
        Control::CheckUpdates,
        Control::ExportFormat,
        Control::ExportCompression,
        Control::ExportQuality,
        Control::ExportSpace,
        Control::ExportSize,
        Control::ExportLongEdge,
        Control::ExportMetadata,
        Control::ExportDestination,
        Control::ExportFolder,
        Control::ExportTemplate,
        Control::ExportIfExists,
    ];

    pub fn spec(self) -> ControlSpec {
        let d = declaration(self);
        let applies = d.applies.map(|(control, is)| Applies { control, is: is.iter().map(|c| c.to_string()).collect() });
        ControlSpec { control: self, scope: d.access.scope(), group: d.group, kind: d.kind.spec(), applies }
    }
}

/// Whose setting a control changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub enum Scope {
    /// The variant's: every frame shares it.
    Variant,
    /// The frame's own.
    Frame,
    /// The user's preferences.
    Preferences,
}

/// What pasting copies, in groups (FR-ROLL-02). The crop and the corners
/// are never pasted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub enum PasteGroup {
    /// The Lab steps.
    Lab,
    /// The levels and the fine-tune.
    Levels,
    /// Straighten, rotate and flip.
    Geometry,
}

impl PasteGroup {
    pub const ALL: [PasteGroup; 3] = [PasteGroup::Lab, PasteGroup::Levels, PasteGroup::Geometry];
}

/// A setting's value: a toggle, a number, or text: a choice (named as in
/// the contract) or a text setting's own. Its control's kind says which.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(untagged)]
pub enum ControlValue {
    Toggle(bool),
    Number(f32),
    Text(String),
}

/// How a range's numbers read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub enum Unit {
    Density,
    Percent,
    Degrees,
    /// A factor: ×1.05.
    Times,
    Pixels,
    /// A plain number, such as a JPEG's quality.
    Number,
}

/// A control's values.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum ControlKind {
    /// A number from `min` to `max`, nudged by `step` (or `coarse`).
    Range { min: f32, max: f32, step: f32, coarse: f32, default: f32, unit: Unit },
    /// One of `choices`, nudged to the next or the one before.
    Choice { choices: Vec<String>, default: String },
    /// On or off.
    Toggle { default: bool },
    /// Text, at most `max_length` characters.
    Text { default: String, max_length: u32 },
}

/// When a control applies: while another of its scope has one of these
/// values. Shown only then; its value is kept meanwhile.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct Applies {
    pub control: Control,
    pub is: Vec<String>,
}

/// A control as the UI builds it (the catalog carries them all).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct ControlSpec {
    pub control: Control,
    pub scope: Scope,
    pub group: Option<PasteGroup>,
    pub kind: ControlKind,
    /// None: it always applies.
    pub applies: Option<Applies>,
}

/// What a control does.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Op {
    /// Set it: a number is clamped to its range, a choice must be one.
    Set { value: ControlValue },
    /// A step up or down (`coarse`: the coarse step), or the next choice or
    /// the one before; a toggle flips.
    Nudge { direction: Direction, coarse: bool },
    /// Back to its default.
    Reset,
}

/// What a frame's rules need besides the frame.
#[derive(Clone, Copy, Debug)]
pub struct Context {
    pub film: FilmType,
    /// The levels the frame's last render used, which locking takes.
    pub rendered_levels: Option<Levels>,
    /// Its scan's captures are mirrored ([`halid_core::geometry::ScanOptics::mirrored`]): its
    /// straighten and quarter turns read and change as the output shows
    /// them (FR-GEO-03, -04).
    pub mirrored: bool,
}

// ---- the declarations -------------------------------------------------------

type Get<T> = fn(&T) -> ControlValue;
/// A frame's settings read as its scan shows them.
type FrameGet = fn(&FrameEdit, &Context) -> ControlValue;
type Put<T> = fn(&mut T, &ControlValue, &Context) -> Result<(), Refused>;

/// Why a setting refused a value: not one it takes, or a rule.
#[derive(Debug)]
enum Refused {
    Value,
    Rule(CommandError),
}

impl From<CommandError> for Refused {
    fn from(e: CommandError) -> Self {
        Refused::Rule(e)
    }
}

impl Refused {
    fn into_error(self, control: Control) -> CommandError {
        match self {
            Refused::Value => CommandError::BadValue { control },
            Refused::Rule(e) => e,
        }
    }
}

/// How a control reads and writes its setting.
#[derive(Clone, Copy)]
enum Access {
    Variant(Get<VariantLook>, Put<VariantLook>),
    Frame(FrameGet, Put<FrameEdit>),
    Preferences(Get<Preferences>, Put<Preferences>),
}

impl Access {
    fn scope(self) -> Scope {
        match self {
            Access::Variant(..) => Scope::Variant,
            Access::Frame(..) => Scope::Frame,
            Access::Preferences(..) => Scope::Preferences,
        }
    }
}

#[derive(Clone, Copy)]
enum Kind {
    Range { min: f32, max: f32, step: f32, coarse: f32, default: f32, unit: Unit },
    Choice { choices: &'static [&'static str], default: &'static str },
    Toggle { default: bool },
    Text { default: &'static str, max_length: u32 },
}

impl Kind {
    fn spec(self) -> ControlKind {
        match self {
            Kind::Range { min, max, step, coarse, default, unit } => ControlKind::Range { min, max, step, coarse, default, unit },
            Kind::Choice { choices, default } => ControlKind::Choice { choices: choices.iter().map(|c| c.to_string()).collect(), default: default.into() },
            Kind::Toggle { default } => ControlKind::Toggle { default },
            Kind::Text { default, max_length } => ControlKind::Text { default: default.into(), max_length },
        }
    }

    fn default(self) -> ControlValue {
        match self {
            Kind::Range { default, .. } => ControlValue::Number(default),
            Kind::Choice { default, .. } | Kind::Text { default, .. } => ControlValue::Text(default.into()),
            Kind::Toggle { default } => ControlValue::Toggle(default),
        }
    }
}

struct Declaration {
    group: Option<PasteGroup>,
    kind: Kind,
    access: Access,
    /// When it applies: while this control has one of these values.
    applies: Option<(Control, &'static [&'static str])>,
}

const fn range(min: f32, max: f32, step: f32, coarse: f32, default: f32, unit: Unit) -> Kind {
    Kind::Range { min, max, step, coarse, default, unit }
}

/// A fine-tune point's range: a density offset.
const POINT: Kind = range(-0.5, 0.5, 0.01, 0.1, 0.0, Unit::Density);
/// A clip point's range.
const CLIP: Kind = range(0.0, 5.0, 0.05, 0.5, 0.1, Unit::Percent);

/// A JPEG's quality.
const QUALITY: Kind = range(1.0, 100.0, 1.0, 10.0, 92.0, Unit::Number);
/// A long edge, in pixels.
const LONG_EDGE: Kind = range(500.0, 20000.0, 100.0, 1000.0, 3000.0, Unit::Pixels);

/// Every control, declared.
fn declaration(control: Control) -> Declaration {
    use Control as C;
    let applies = match control {
        C::BwSource => Some((C::Process, &["bw"][..])),
        C::ExportCompression => Some((C::ExportFormat, &["tiff16"][..])),
        C::ExportQuality => Some((C::ExportFormat, &["jpeg"][..])),
        C::ExportLongEdge => Some((C::ExportSize, &["longEdge"][..])),
        C::ExportFolder => Some((C::ExportDestination, &["folder"][..])),
        _ => None,
    };
    let (group, kind, access) = match control {
        C::Process => (None, Kind::Choice { choices: &["c41", "bw"], default: "c41" }, Access::Variant(|l| named(l.film_type), |l, v, _| assign(&mut l.film_type, v))),
        C::BwSource => (
            None,
            Kind::Choice { choices: &["luminance", "r", "g", "b"], default: "luminance" },
            Access::Variant(
                |l| named(l.bw_source),
                |l, v, _| match l.film_type {
                    FilmType::Bw => assign(&mut l.bw_source, v),
                    FilmType::C41 => Err(CommandError::InactiveControl { control: C::BwSource }.into()),
                },
            ),
        ),
        C::BaseMode => (
            None,
            Kind::Choice { choices: &["auto", "manual"], default: "auto" },
            Access::Variant(
                |l| named(l.base.mode),
                |l, v, _| {
                    assign(&mut l.base.mode, v)?;
                    // Auto is sampled from every frame again.
                    if l.base.mode == halid_core::model::BaseMode::Auto {
                        l.base.frame = None;
                    }
                    Ok(())
                },
            ),
        ),
        C::LevelsFrom => (None, Kind::Choice { choices: &["roll", "frame"], default: "roll" }, Access::Variant(|l| named(l.levels.mode), |l, v, _| assign(&mut l.levels.mode, v))),
        C::ClipLow => (
            None,
            CLIP,
            Access::Variant(|l| ControlValue::Number(l.levels.clip_low * 100.0), |l, v, _| store(&mut l.levels.clip_low, number(v)? / 100.0)),
        ),
        C::ClipHigh => (
            None,
            CLIP,
            Access::Variant(|l| ControlValue::Number(l.levels.clip_high * 100.0), |l, v, _| store(&mut l.levels.clip_high, number(v)? / 100.0)),
        ),
        C::Levels => (
            Some(PasteGroup::Levels),
            Kind::Choice { choices: &["auto", "locked"], default: "auto" },
            Access::Frame(
                |e, _| ControlValue::Text(if e.levels.is_some() { "locked" } else { "auto" }.into()),
                |e, v, ctx| {
                    e.levels = match choice(v)? {
                        "auto" => None,
                        _ => Some(ctx.rendered_levels.ok_or(Refused::Rule(CommandError::NotRendered))?),
                    };
                    Ok(())
                },
            ),
        ),
        C::BlackR => (Some(PasteGroup::Levels), POINT, Access::Frame(|e, _| ControlValue::Number(e.fine_tune.black[0]), |e, v, ctx| set_point(e, false, 0, v, ctx))),
        C::BlackG => (Some(PasteGroup::Levels), POINT, Access::Frame(|e, _| ControlValue::Number(e.fine_tune.black[1]), |e, v, ctx| set_point(e, false, 1, v, ctx))),
        C::BlackB => (Some(PasteGroup::Levels), POINT, Access::Frame(|e, _| ControlValue::Number(e.fine_tune.black[2]), |e, v, ctx| set_point(e, false, 2, v, ctx))),
        C::WhiteR => (Some(PasteGroup::Levels), POINT, Access::Frame(|e, _| ControlValue::Number(e.fine_tune.white[0]), |e, v, ctx| set_point(e, true, 0, v, ctx))),
        C::WhiteG => (Some(PasteGroup::Levels), POINT, Access::Frame(|e, _| ControlValue::Number(e.fine_tune.white[1]), |e, v, ctx| set_point(e, true, 1, v, ctx))),
        C::WhiteB => (Some(PasteGroup::Levels), POINT, Access::Frame(|e, _| ControlValue::Number(e.fine_tune.white[2]), |e, v, ctx| set_point(e, true, 2, v, ctx))),
        C::FineTuneLinked => (
            Some(PasteGroup::Levels),
            Kind::Toggle { default: true },
            Access::Frame(
                |e, _| ControlValue::Toggle(e.fine_tune.linked),
                |e, v, _| {
                    let linked = toggle(v)?;
                    // Linking puts each end's channels on their mean.
                    if linked && !e.fine_tune.linked {
                        for points in [&mut e.fine_tune.black, &mut e.fine_tune.white] {
                            let mean = (points.iter().sum::<f32>() / 3.0 * 100.0).round() / 100.0;
                            *points = [mean; 3];
                        }
                    }
                    store(&mut e.fine_tune.linked, linked)
                },
            ),
        ),
        C::Perspective => (None, Kind::Choice { choices: &["auto", "off"], default: "auto" }, Access::Frame(|e, _| named(e.geometry.perspective), |e, v, _| assign(&mut e.geometry.perspective, v))),
        C::Straighten => (
            Some(PasteGroup::Geometry),
            range(-10.0, 10.0, 0.1, 1.0, 0.0, Unit::Degrees),
            Access::Frame(
                |e, ctx| ControlValue::Number(e.geometry.shown_straighten(ctx.mirrored)),
                |e, v, ctx| {
                    e.geometry.set_shown_straighten(number(v)?, ctx.mirrored);
                    Ok(())
                },
            ),
        ),
        C::Rotate => (
            Some(PasteGroup::Geometry),
            Kind::Choice { choices: &["0", "90", "180", "270"], default: "0" },
            Access::Frame(
                |e, ctx| ControlValue::Text((e.geometry.shown_turns(ctx.mirrored) * 90).to_string()),
                |e, v, ctx| {
                    let degrees: i32 = choice(v)?.parse().map_err(|_| Refused::Value)?;
                    e.geometry.set_shown_turns(degrees / 90, ctx.mirrored);
                    Ok(())
                },
            ),
        ),
        C::Flip => (Some(PasteGroup::Geometry), Kind::Toggle { default: false }, Access::Frame(|e, _| ControlValue::Toggle(e.geometry.flip), |e, v, _| store(&mut e.geometry.flip, toggle(v)?))),
        C::StepDensity => (
            None,
            range(0.01, 0.2, 0.005, 0.025, 0.05, Unit::Density),
            Access::Preferences(|p| ControlValue::Number(p.lab.step_density), |p, v, _| store(&mut p.lab.step_density, number(v)?)),
        ),
        C::StepColor => (
            None,
            range(0.005, 0.1, 0.005, 0.025, 0.02, Unit::Density),
            Access::Preferences(|p| ControlValue::Number(p.lab.step_color), |p, v, _| store(&mut p.lab.step_color, number(v)?)),
        ),
        C::StepContrast => (
            None,
            range(1.01, 1.2, 0.01, 0.05, 1.05, Unit::Times),
            Access::Preferences(|p| ControlValue::Number(p.lab.step_contrast), |p, v, _| store(&mut p.lab.step_contrast, number(v)?)),
        ),
        C::StepSaturation => (
            None,
            range(0.5, 10.0, 0.5, 2.5, 2.5, Unit::Percent),
            Access::Preferences(|p| ControlValue::Number(p.lab.step_saturation * 100.0), |p, v, _| store(&mut p.lab.step_saturation, number(v)? / 100.0)),
        ),
        C::CoarseMultiplier => (
            None,
            Kind::Choice { choices: &["2", "4", "8", "10"], default: "4" },
            Access::Preferences(
                |p| ControlValue::Text(p.steps.coarse_multiplier.to_string()),
                |p, v, _| store(&mut p.steps.coarse_multiplier, choice(v)?.parse().map_err(|_| Refused::Value)?),
            ),
        ),
        C::InvertDensity => (
            None,
            Kind::Toggle { default: false },
            Access::Preferences(|p| ControlValue::Toggle(p.steps.invert_density), |p, v, _| store(&mut p.steps.invert_density, toggle(v)?)),
        ),
        C::InvertColor => (
            None,
            Kind::Toggle { default: false },
            Access::Preferences(|p| ControlValue::Toggle(p.steps.invert_color), |p, v, _| store(&mut p.steps.invert_color, toggle(v)?)),
        ),
        C::KeyPreset => (None, Kind::Choice { choices: &["letters", "numpad"], default: "letters" }, Access::Preferences(|p| named(p.keys), |p, v, _| assign(&mut p.keys, v))),
        C::PreviewRendering => (
            None,
            Kind::Choice { choices: &["auto", "gpu", "cpu"], default: "auto" },
            Access::Preferences(|p| named(p.preview), |p, v, _| assign(&mut p.preview, v)),
        ),
        C::BeforeShows => (
            None,
            Kind::Choice { choices: &["auto", "uncorrected"], default: "auto" },
            Access::Preferences(|p| named(p.before), |p, v, _| assign(&mut p.before, v)),
        ),
        C::Theme => (
            None,
            Kind::Choice { choices: &["auto", "standard", "highContrast"], default: "auto" },
            Access::Preferences(|p| named(p.theme), |p, v, _| assign(&mut p.theme, v)),
        ),
        C::UiScale => (
            None,
            Kind::Choice { choices: &["100", "125", "150", "175", "200"], default: "100" },
            Access::Preferences(
                |p| ControlValue::Text(p.ui_scale.0.to_string()),
                |p, v, _| store(&mut p.ui_scale.0, choice(v)?.parse().map_err(|_| Refused::Value)?),
            ),
        ),
        C::SkipBlanks => (
            None,
            Kind::Toggle { default: true },
            Access::Preferences(|p| ControlValue::Toggle(p.skip_blanks), |p, v, _| store(&mut p.skip_blanks, toggle(v)?)),
        ),
        C::CheckUpdates => (
            None,
            Kind::Toggle { default: false },
            Access::Preferences(|p| ControlValue::Toggle(p.check_updates), |p, v, _| store(&mut p.check_updates, toggle(v)?)),
        ),
        C::ExportFormat => (
            None,
            Kind::Choice { choices: &["tiff16", "jpeg"], default: "tiff16" },
            Access::Preferences(|p| named(p.export.format), |p, v, _| assign(&mut p.export.format, v)),
        ),
        C::ExportCompression => (
            None,
            Kind::Choice { choices: &["deflate", "none"], default: "deflate" },
            Access::Preferences(|p| named(p.export.compression), |p, v, _| assign(&mut p.export.compression, v)),
        ),
        C::ExportQuality => (
            None,
            QUALITY,
            Access::Preferences(|p| ControlValue::Number(p.export.quality as f32), |p, v, _| store(&mut p.export.quality, number(v)?.round() as u8)),
        ),
        C::ExportSpace => (
            None,
            Kind::Choice { choices: &["srgb", "adobergb", "prophoto"], default: "adobergb" },
            Access::Preferences(|p| named(p.export.space), |p, v, _| assign(&mut p.export.space, v)),
        ),
        C::ExportSize => (
            None,
            Kind::Choice { choices: &["full", "longEdge"], default: "full" },
            Access::Preferences(|p| named(p.export.size), |p, v, _| assign(&mut p.export.size, v)),
        ),
        C::ExportLongEdge => (
            None,
            LONG_EDGE,
            Access::Preferences(|p| ControlValue::Number(p.export.long_edge as f32), |p, v, _| store(&mut p.export.long_edge, number(v)?.round() as u32)),
        ),
        C::ExportMetadata => (
            None,
            Kind::Toggle { default: true },
            Access::Preferences(|p| ControlValue::Toggle(p.export.metadata), |p, v, _| store(&mut p.export.metadata, toggle(v)?)),
        ),
        C::ExportDestination => (
            None,
            Kind::Choice { choices: &["beside", "folder"], default: "beside" },
            Access::Preferences(|p| named(p.export.destination), |p, v, _| assign(&mut p.export.destination, v)),
        ),
        C::ExportFolder => (
            None,
            Kind::Text { default: "", max_length: 4096 },
            Access::Preferences(
                |p| ControlValue::Text(p.export.folder.clone().unwrap_or_default()),
                |p, v, _| store(&mut p.export.folder, Some(text(v)?.to_owned()).filter(|f| !f.is_empty())),
            ),
        ),
        C::ExportTemplate => (
            None,
            Kind::Text { default: DEFAULT_TEMPLATE, max_length: 200 },
            Access::Preferences(|p| ControlValue::Text(p.export.template.clone()), |p, v, _| store(&mut p.export.template, text(v)?.to_owned())),
        ),
        C::ExportIfExists => (
            None,
            Kind::Choice { choices: &["keepBoth", "skip", "replace"], default: "keepBoth" },
            Access::Preferences(|p| named(p.export.if_exists), |p, v, _| assign(&mut p.export.if_exists, v)),
        ),
    };
    Declaration { group, kind, access, applies }
}

/// A fine-tune point set: with the channels linked (always on B&W), the
/// others move by as much, each within its range.
fn set_point(e: &mut FrameEdit, white: bool, channel: usize, v: &ControlValue, ctx: &Context) -> Result<(), Refused> {
    let linked = e.fine_tune.linked || ctx.film == FilmType::Bw;
    let points = if white { &mut e.fine_tune.white } else { &mut e.fine_tune.black };
    let delta = number(v)? - points[channel];
    let Kind::Range { min, max, .. } = POINT else { unreachable!() };
    for (c, p) in points.iter_mut().enumerate() {
        if linked || c == channel {
            *p = (*p + delta).clamp(min, max);
        }
    }
    Ok(())
}

// ---- values -----------------------------------------------------------------

/// A contract enum's value as its choice: its name in the contract.
fn named<T: Serialize>(value: T) -> ControlValue {
    ControlValue::Text(serde_json::to_value(value).ok().and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_default())
}

/// A choice as the contract enum it names.
fn parse<T: DeserializeOwned>(v: &ControlValue) -> Result<T, Refused> {
    serde_json::from_value(serde_json::Value::String(choice(v)?.to_owned())).map_err(|_| Refused::Value)
}

fn assign<T: DeserializeOwned>(slot: &mut T, v: &ControlValue) -> Result<(), Refused> {
    store(slot, parse(v)?)
}

fn store<T>(slot: &mut T, value: T) -> Result<(), Refused> {
    *slot = value;
    Ok(())
}

fn choice(v: &ControlValue) -> Result<&str, Refused> {
    text(v)
}

fn text(v: &ControlValue) -> Result<&str, Refused> {
    match v {
        ControlValue::Text(t) => Ok(t),
        _ => Err(Refused::Value),
    }
}

fn number(v: &ControlValue) -> Result<f32, Refused> {
    match v {
        ControlValue::Number(n) => Ok(*n),
        _ => Err(Refused::Value),
    }
}

fn toggle(v: &ControlValue) -> Result<bool, Refused> {
    match v {
        ControlValue::Toggle(t) => Ok(*t),
        _ => Err(Refused::Value),
    }
}

/// The value `op` gives a control at `current`: within its range, one of
/// its choices, or refused.
fn value_after(control: Control, kind: Kind, current: &ControlValue, op: &Op) -> Result<ControlValue, CommandError> {
    let bad = || CommandError::BadValue { control };
    Ok(match (kind, op) {
        (_, Op::Reset) => kind.default(),
        (Kind::Range { min, max, .. }, Op::Set { value: ControlValue::Number(x) }) if x.is_finite() => ControlValue::Number(x.clamp(min, max)),
        (Kind::Range { min, max, step, coarse, .. }, Op::Nudge { direction, coarse: c }) => {
            let x = number(current).map_err(|e| e.into_error(control))?;
            let by = if *c { coarse } else { step } * sign(*direction);
            // On the step's grid, so a nudge up and down comes back exactly.
            ControlValue::Number((((x + by) / step).round() * step).clamp(min, max))
        }
        (Kind::Choice { choices, .. }, Op::Set { value: ControlValue::Text(c) }) if choices.contains(&c.as_str()) => ControlValue::Text(c.clone()),
        (Kind::Choice { choices, .. }, Op::Nudge { direction, .. }) => {
            let at = choices.iter().position(|c| Some(*c) == choice(current).ok()).unwrap_or(0) as i32;
            let n = choices.len() as i32;
            ControlValue::Text(choices[(at + sign(*direction) as i32).rem_euclid(n) as usize].into())
        }
        (Kind::Toggle { .. }, Op::Set { value: ControlValue::Toggle(t) }) => ControlValue::Toggle(*t),
        (Kind::Text { max_length, .. }, Op::Set { value: ControlValue::Text(t) }) if t.chars().count() <= max_length as usize => ControlValue::Text(t.clone()),
        (Kind::Toggle { .. }, Op::Nudge { .. }) => ControlValue::Toggle(!toggle(current).map_err(|e| e.into_error(control))?),
        _ => return Err(bad()),
    })
}

fn sign(direction: Direction) -> f32 {
    match direction {
        Direction::Increase => 1.0,
        Direction::Decrease => -1.0,
    }
}

// ---- reading and changing settings ----------------------------------------

/// Every control's value in a scope, as the UI shows them.
pub type Values = std::collections::BTreeMap<Control, ControlValue>;

/// A frame's settings, by control, as its scan shows them.
pub fn frame_values(edit: &FrameEdit, ctx: &Context) -> Values {
    Control::ALL.into_iter().filter_map(|c| Some((c, frame_value(c, edit, ctx)?))).collect()
}

/// A variant's own settings, by control.
pub fn variant_values(look: &VariantLook) -> Values {
    Control::ALL.into_iter().filter_map(|c| Some((c, variant_value(c, look)?))).collect()
}

/// The preferences, by control.
pub fn preference_values(prefs: &Preferences) -> Values {
    Control::ALL.into_iter().filter_map(|c| Some((c, preference_value(c, prefs)?))).collect()
}

/// A frame's setting, as its scan shows it.
pub fn frame_value(control: Control, edit: &FrameEdit, ctx: &Context) -> Option<ControlValue> {
    match declaration(control).access {
        Access::Frame(get, _) => Some(get(edit, ctx)),
        _ => None,
    }
}

/// A variant's setting.
pub fn variant_value(control: Control, look: &VariantLook) -> Option<ControlValue> {
    match declaration(control).access {
        Access::Variant(get, _) => Some(get(look)),
        _ => None,
    }
}

/// A preference.
pub fn preference_value(control: Control, prefs: &Preferences) -> Option<ControlValue> {
    match declaration(control).access {
        Access::Preferences(get, _) => Some(get(prefs)),
        _ => None,
    }
}

fn wrong_scope(control: Control) -> CommandError {
    CommandError::WrongScope { control, scope: control.spec().scope }
}

/// A frame after `op` on one of its settings. A change to a frame's own
/// settings opens an accepted frame again (FR-LAB-07).
pub fn apply_frame(control: Control, op: &Op, edit: &FrameEdit, ctx: &Context) -> Result<FrameEdit, CommandError> {
    let d = declaration(control);
    let Access::Frame(get, put) = d.access else { return Err(wrong_scope(control)) };
    let value = value_after(control, d.kind, &get(edit, ctx), op)?;
    let mut next = edit.clone();
    put(&mut next, &value, ctx).map_err(|e| e.into_error(control))?;
    Ok(if next == *edit { next } else { next.reopen() })
}

/// A variant's settings after `op` on one of them.
pub fn apply_variant(control: Control, op: &Op, look: &VariantLook) -> Result<VariantLook, CommandError> {
    let d = declaration(control);
    let Access::Variant(get, put) = d.access else { return Err(wrong_scope(control)) };
    let value = value_after(control, d.kind, &get(look), op)?;
    let mut next = look.clone();
    put(&mut next, &value, &Context { film: look.film_type, rendered_levels: None, mirrored: false }).map_err(|e| e.into_error(control))?;
    Ok(next)
}

/// The preferences after `op` on one of them.
pub fn apply_preferences(control: Control, op: &Op, prefs: &Preferences) -> Result<Preferences, CommandError> {
    let d = declaration(control);
    let Access::Preferences(get, put) = d.access else { return Err(wrong_scope(control)) };
    let value = value_after(control, d.kind, &get(prefs), op)?;
    let mut next = prefs.clone();
    put(&mut next, &value, &Context { film: FilmType::C41, rendered_levels: None, mirrored: false }).map_err(|e| e.into_error(control))?;
    Ok(next)
}

/// Preferences as the declarations allow them: each number within its
/// range, each choice one of its own (FR-DATA-06's `set_preferences`).
pub fn clamp_preferences(prefs: Preferences) -> Preferences {
    Control::ALL.into_iter().fold(prefs, |p, control| match (preference_value(control, &p), declaration(control).kind) {
        (Some(value @ ControlValue::Number(_)), _) => apply_preferences(control, &Op::Set { value }, &p).unwrap_or(p),
        // A choice that isn't one (a file edited by hand): its default.
        (Some(ControlValue::Text(t)), Kind::Choice { choices, .. }) if !choices.contains(&t.as_str()) => apply_preferences(control, &Op::Reset, &p).unwrap_or(p),
        _ => p,
    })
}

/// `Ctrl+⌫`: every correction off, the geometry kept: the Lab steps, the
/// levels back to auto, and the fine-tune gone.
pub fn reset_corrections(edit: &FrameEdit) -> FrameEdit {
    let next = FrameEdit { lab: Default::default(), levels: None, fine_tune: Default::default(), ..edit.clone() };
    if next == *edit {
        next
    } else {
        next.reopen()
    }
}

/// `to` with `from`'s settings in `groups` (FR-ROLL-02), copied as they
/// are (a pasted point isn't moved by its linking). The crop and the
/// corners are in no group: never pasted.
pub fn paste(from: &FrameEdit, to: &FrameEdit, groups: &[PasteGroup]) -> FrameEdit {
    let mut next = to.clone();
    for group in groups {
        match group {
            PasteGroup::Lab => next.lab = from.lab,
            PasteGroup::Levels => (next.levels, next.fine_tune) = (from.levels, from.fine_tune),
            PasteGroup::Geometry => {
                let g = &from.geometry;
                (next.geometry.straighten, next.geometry.rotate90, next.geometry.flip) = (g.straighten, g.rotate90, g.flip);
            }
        }
    }
    if next == *to {
        next
    } else {
        next.reopen()
    }
}

/// Pick neutral (FR-LAB-18): whole C, M and Y steps that make a region
/// sampled at `n` (its mean `N` per channel with no Lab steps) neutral,
/// keeping its density. A C/M/Y step moves its channel's `N` by `s_col / g`
/// (§8, stage 7), the same in every channel, so the region's channels meet
/// at the mean of their `N`s. The frame's own steps sit on `under`, the
/// variant's recipe (FR-ADJ-06), so they make up what it leaves.
pub fn neutral(lab: halid_core::LabCorrection, under: halid_core::LabCorrection, n: [f32; 3], cfg: &halid_core::LabConfig) -> halid_core::LabCorrection {
    let gain = halid_core::print::PrintCurve::default().mid_grey_gain() as f32;
    let target = n.iter().sum::<f32>() / 3.0;
    let k = |c: usize, under: i32| ((n[c] - target) * gain / cfg.step_color).round() as i32 - under;
    halid_core::LabCorrection { c: k(0, under.c), m: k(1, under.m), y: k(2, under.y), ..lab }
}

#[cfg(test)]
mod tests {
    use halid_core::density::BwSource;
    use halid_core::geometry::Geometry;
    use halid_core::model::FrameState;

    use super::*;

    fn ctx() -> Context {
        Context { film: FilmType::C41, rendered_levels: Some(Levels { lo: [0.1; 3], hi: [1.2; 3] }), mirrored: false }
    }

    fn nudge(up: bool) -> Op {
        Op::Nudge { direction: if up { Direction::Increase } else { Direction::Decrease }, coarse: false }
    }

    #[test]
    fn every_choice_reads_back_as_set() {
        for control in Control::ALL {
            let ControlKind::Choice { choices, .. } = control.spec().kind else { continue };
            for c in choices {
                let set = Op::Set { value: ControlValue::Text(c.clone()) };
                let read = match control.spec().scope {
                    Scope::Frame => frame_value(control, &apply_frame(control, &set, &FrameEdit::default(), &ctx()).unwrap(), &ctx()),
                    Scope::Variant => {
                        let look = VariantLook { film_type: FilmType::Bw, ..VariantLook::default() };
                        variant_value(control, &apply_variant(control, &set, &look).unwrap())
                    }
                    Scope::Preferences => preference_value(control, &apply_preferences(control, &set, &Preferences::default()).unwrap()),
                };
                assert_eq!(read, Some(ControlValue::Text(c.clone())), "{control:?}");
            }
        }
    }

    #[test]
    fn defaults_are_what_a_new_frame_variant_and_preferences_have() {
        let look = VariantLook::default();
        for control in Control::ALL {
            let spec = control.spec();
            let default = match spec.kind {
                ControlKind::Range { default, .. } => ControlValue::Number(default),
                ControlKind::Choice { default, .. } | ControlKind::Text { default, .. } => ControlValue::Text(default),
                ControlKind::Toggle { default } => ControlValue::Toggle(default),
            };
            let read = frame_value(control, &FrameEdit::default(), &ctx()).or_else(|| variant_value(control, &look)).or_else(|| preference_value(control, &Preferences::default()));
            match (read.unwrap(), default) {
                (ControlValue::Number(a), ControlValue::Number(b)) => assert!((a - b).abs() < 1e-5, "{control:?}: {a} vs {b}"),
                (a, b) => assert_eq!(a, b, "{control:?}"),
            }
        }
    }

    #[test]
    fn numbers_are_clamped_and_nudged_on_their_grid() {
        let edit = FrameEdit::default();
        let set = |x: f32| apply_frame(Control::Straighten, &Op::Set { value: ControlValue::Number(x) }, &edit, &ctx()).unwrap();
        assert_eq!(set(25.0).geometry.straighten, 10.0);
        assert!(apply_frame(Control::Straighten, &Op::Set { value: ControlValue::Number(f32::NAN) }, &edit, &ctx()).is_err());
        let mut e = edit.clone();
        for _ in 0..7 {
            e = apply_frame(Control::Straighten, &nudge(true), &e, &ctx()).unwrap();
        }
        assert!((e.geometry.straighten - 0.7).abs() < 1e-6, "{}", e.geometry.straighten);
        let coarse = apply_frame(Control::Straighten, &Op::Nudge { direction: Direction::Decrease, coarse: true }, &e, &ctx()).unwrap();
        assert!((coarse.geometry.straighten + 0.3).abs() < 1e-6);
    }

    #[test]
    fn the_clip_points_stay_between_0_and_5_percent() {
        // FR-LVL-04: 0.1% at each end by default, from 0 to 5%, for every frame.
        let look = VariantLook::default();
        assert_eq!(variant_value(Control::ClipLow, &look), Some(ControlValue::Number(0.1)));
        let set = |control, x: f32| apply_variant(control, &Op::Set { value: ControlValue::Number(x) }, &look).unwrap();
        assert!((set(Control::ClipLow, 9.0).levels.clip_low - 0.05).abs() < 1e-6, "5% at most");
        assert_eq!(set(Control::ClipHigh, -1.0).levels.clip_high, 0.0, "0 at least");
    }

    #[test]
    fn a_nudge_up_then_down_returns_the_frame() {
        let mut rng = halid_core::synth::SplitMix64(7);
        for control in Control::ALL.into_iter().filter(|c| c.spec().scope == Scope::Frame && *c != Control::Levels) {
            for _ in 0..20 {
                let mut e = FrameEdit::default();
                // Somewhere inside the range, on its grid.
                if let ControlKind::Range { min, max, step, .. } = control.spec().kind {
                    let x = ((min + (max - min) * 0.1 + rng.next_f32() * (max - min) * 0.8) / step).round() * step;
                    e = apply_frame(control, &Op::Set { value: ControlValue::Number(x) }, &e, &ctx()).unwrap();
                }
                let up = apply_frame(control, &nudge(true), &e, &ctx()).unwrap();
                let back = apply_frame(control, &nudge(false), &up, &ctx()).unwrap();
                assert_eq!(frame_value(control, &back, &ctx()), frame_value(control, &e, &ctx()), "{control:?}");
            }
        }
    }

    #[test]
    fn choices_cycle_and_unknown_ones_are_refused() {
        let e = FrameEdit::default();
        let r = apply_frame(Control::Rotate, &nudge(false), &e, &ctx()).unwrap();
        assert_eq!(r.geometry.rotate90, 3, "0 → 270");
        let bad = Op::Set { value: ControlValue::Text("45".into()) };
        assert_eq!(apply_frame(Control::Rotate, &bad, &e, &ctx()), Err(CommandError::BadValue { control: Control::Rotate }));
        let e6 = Op::Set { value: ControlValue::Text("e6".into()) };
        assert!(apply_variant(Control::Process, &e6, &VariantLook::default()).is_err(), "E-6 isn't converted");
    }

    #[test]
    fn rotate_and_straighten_turn_clockwise_as_shown_on_a_flipped_frame() {
        for (flip, mirrored) in [(true, false), (false, true), (true, true)] {
            let shown = Context { mirrored, ..ctx() };
            let e = FrameEdit { geometry: Geometry { flip, ..Default::default() }, ..Default::default() };
            let flipped = flip != mirrored;
            // `]`: a quarter turn clockwise as shown, kept before the flip.
            let r = apply_frame(Control::Rotate, &nudge(true), &e, &shown).unwrap();
            assert_eq!(frame_value(Control::Rotate, &r, &shown), Some(ControlValue::Text("90".into())), "flip {flip}, mirrored {mirrored}");
            assert_eq!(r.geometry.rotate90, if flipped { 3 } else { 1 });
            // `.`: clockwise as shown.
            let s = apply_frame(Control::Straighten, &nudge(true), &e, &shown).unwrap();
            assert_eq!(frame_value(Control::Straighten, &s, &shown), Some(ControlValue::Number(0.1)), "flip {flip}, mirrored {mirrored}");
            assert_eq!(s.geometry.straighten, if flipped { -0.1 } else { 0.1 });
            // The flip mirrors them as shown, and keeps them before it.
            let unflipped = apply_frame(Control::Flip, &nudge(true), &r, &shown).unwrap();
            assert_eq!((unflipped.geometry.rotate90, frame_value(Control::Rotate, &unflipped, &shown)), (r.geometry.rotate90, Some(ControlValue::Text("270".into()))));
        }
    }

    #[test]
    fn a_frames_change_opens_it_again() {
        let accepted = FrameEdit { state: FrameState::Accepted, ..Default::default() };
        let flipped = apply_frame(Control::Flip, &nudge(true), &accepted, &ctx()).unwrap();
        assert_eq!(flipped.state, FrameState::Corrected, "a flip is a correction");
        let back = apply_frame(Control::Flip, &nudge(true), &flipped, &ctx()).unwrap();
        assert_eq!(back.state, FrameState::Auto, "every setting at its default again");
        let skipped = FrameEdit { state: FrameState::Skipped, ..Default::default() };
        assert_eq!(apply_frame(Control::Flip, &nudge(true), &skipped, &ctx()).unwrap().state, FrameState::Corrected, "a skipped one too (§5.3)");
    }

    #[test]
    fn levels_lock_at_the_last_render_and_need_one() {
        let lock = Op::Set { value: ControlValue::Text("locked".into()) };
        let e = apply_frame(Control::Levels, &lock, &FrameEdit::default(), &ctx()).unwrap();
        assert_eq!(e.levels, ctx().rendered_levels);
        let unrendered = Context { rendered_levels: None, ..ctx() };
        assert_eq!(apply_frame(Control::Levels, &lock, &FrameEdit::default(), &unrendered), Err(CommandError::NotRendered));
    }

    #[test]
    fn linked_points_move_together_and_bw_is_always_linked() {
        let e = FrameEdit::default();
        let set = |e: &FrameEdit, film| apply_frame(Control::BlackG, &Op::Set { value: ControlValue::Number(0.05) }, e, &Context { film, ..ctx() }).unwrap();
        assert_eq!(set(&e, FilmType::C41).fine_tune.black, [0.05; 3]);
        let unlinked = FrameEdit { fine_tune: halid_core::model::FineTune { linked: false, ..Default::default() }, ..e };
        assert_eq!(set(&unlinked, FilmType::C41).fine_tune.black, [0.0, 0.05, 0.0]);
        assert_eq!(set(&unlinked, FilmType::Bw).fine_tune.black, [0.05; 3]);
    }

    #[test]
    fn linking_puts_the_channels_on_their_mean() {
        let separate = FrameEdit { fine_tune: halid_core::model::FineTune { black: [0.1, 0.0, -0.04], white: [0.0, 0.3, 0.0], linked: false }, ..Default::default() };
        let linked = apply_frame(Control::FineTuneLinked, &Op::Set { value: ControlValue::Toggle(true) }, &separate, &ctx()).unwrap();
        assert_eq!((linked.fine_tune.black, linked.fine_tune.white), ([0.02; 3], [0.1; 3]));
    }

    #[test]
    fn base_auto_forgets_the_sampled_frame() {
        let manual = VariantLook { base: halid_core::model::BaseSettings { mode: halid_core::model::BaseMode::Manual, rgb: Some([0.5; 3]), frame: Some(7) }, ..Default::default() };
        let auto = apply_variant(Control::BaseMode, &Op::Reset, &manual).unwrap();
        assert_eq!((auto.base.mode, auto.base.frame), (halid_core::model::BaseMode::Auto, None));
    }

    #[test]
    fn the_bw_source_is_for_bw() {
        let set = Op::Set { value: ControlValue::Text("r".into()) };
        assert_eq!(apply_variant(Control::BwSource, &set, &VariantLook::default()), Err(CommandError::InactiveControl { control: Control::BwSource }));
        let bw = VariantLook { film_type: FilmType::Bw, ..VariantLook::default() };
        assert_eq!(apply_variant(Control::BwSource, &set, &bw).unwrap().bw_source, BwSource::R);
    }

    #[test]
    fn scopes_are_kept_apart() {
        let flip = Op::Set { value: ControlValue::Toggle(true) };
        assert_eq!(apply_variant(Control::Flip, &flip, &VariantLook::default()), Err(CommandError::WrongScope { control: Control::Flip, scope: Scope::Frame }));
        assert!(apply_frame(Control::KeyPreset, &Op::Reset, &FrameEdit::default(), &ctx()).is_err());
    }

    /// Every `applies` names a choice of its own scope, by values it has.
    #[test]
    fn a_control_applies_while_another_of_its_scope_has_a_value_it_has() {
        for control in Control::ALL {
            let spec = control.spec();
            let Some(applies) = spec.applies else { continue };
            let other = applies.control.spec();
            assert_eq!(other.scope, spec.scope, "{control:?}");
            let ControlKind::Choice { choices, .. } = other.kind else { panic!("{control:?} applies by a choice") };
            assert!(!applies.is.is_empty() && applies.is.iter().all(|v| choices.contains(v)), "{control:?}: {:?}", applies.is);
        }
        let compression = Control::ExportCompression.spec().applies.unwrap();
        assert_eq!((compression.control, compression.is), (Control::ExportFormat, vec!["tiff16".to_string()]));
    }

    #[test]
    fn the_export_settings_are_declared_with_their_ranges() {
        // FR-EXP-01, -02, -06, -10 and their defaults (§6.9).
        let p = Preferences::default();
        let read = |c| preference_value(c, &p).unwrap();
        assert_eq!(read(Control::ExportFormat), ControlValue::Text("tiff16".into()));
        assert_eq!(read(Control::ExportSpace), ControlValue::Text("adobergb".into()));
        assert_eq!(read(Control::ExportQuality), ControlValue::Number(92.0));
        assert_eq!(read(Control::ExportTemplate), ControlValue::Text("{original}".into()));
        assert_eq!(read(Control::ExportFolder), ControlValue::Text(String::new()));
        let set = |c, v: f32| apply_preferences(c, &Op::Set { value: ControlValue::Number(v) }, &p).unwrap();
        assert_eq!(set(Control::ExportQuality, 0.0).export.quality, 1);
        assert_eq!(set(Control::ExportQuality, 250.0).export.quality, 100);
        assert_eq!(set(Control::ExportLongEdge, 120.0).export.long_edge, 500);
        let typed = set(Control::ExportLongEdge, 3449.0);
        assert_eq!(typed.export.long_edge, 3449, "a typed value is kept");
        let nudged = apply_preferences(Control::ExportLongEdge, &nudge(true), &typed).unwrap();
        assert_eq!(nudged.export.long_edge, 3500, "↑ goes onto the 100 px grid");
        let up = apply_preferences(Control::ExportLongEdge, &Op::Nudge { direction: Direction::Increase, coarse: true }, &p).unwrap();
        assert_eq!(up.export.long_edge, 4000, "⇧ moves 1000 px");
        // A setting that doesn't apply keeps its value: a JPEG's quality
        // while the format is TIFF.
        assert_eq!(p.export.format, halid_core::model::ExportFormat::Tiff16);
        assert_eq!(set(Control::ExportQuality, 80.0).export.quality, 80);
    }

    #[test]
    fn text_settings_keep_what_is_typed_within_their_length() {
        let p = Preferences::default();
        let set = |c, t: &str| apply_preferences(c, &Op::Set { value: ControlValue::Text(t.into()) }, &p);
        // The template keeps even a broken one: its errors are reported where it's used.
        assert_eq!(set(Control::ExportTemplate, "{rol}_{frame:02").unwrap().export.template, "{rol}_{frame:02");
        assert_eq!(set(Control::ExportTemplate, &"x".repeat(201)), Err(CommandError::BadValue { control: Control::ExportTemplate }));
        assert_eq!(set(Control::ExportFolder, "/Volumes/Prints").unwrap().export.folder.as_deref(), Some("/Volumes/Prints"));
        assert_eq!(set(Control::ExportFolder, "").unwrap().export.folder, None, "empty is none chosen");
        assert!(apply_preferences(Control::ExportTemplate, &nudge(true), &p).is_err(), "text has no steps");
        let typed = set(Control::ExportTemplate, "{roll}").unwrap();
        assert_eq!(apply_preferences(Control::ExportTemplate, &Op::Reset, &typed).unwrap().export.template, "{original}");
        assert_eq!(set(Control::ExportTemplate, "a").err(), None);
        assert!(apply_preferences(Control::ExportTemplate, &Op::Set { value: ControlValue::Number(1.0) }, &p).is_err());
    }

    #[test]
    fn preferences_are_clamped_to_their_declarations() {
        let mut p = Preferences::default();
        p.lab.step_density = 5.0;
        p.lab.step_saturation = 0.0;
        p.ui_scale.0 = 130;
        p.steps.coarse_multiplier = 3;
        let c = clamp_preferences(p);
        assert_eq!((c.lab.step_density, c.lab.step_saturation), (0.2, 0.005));
        assert_eq!((c.ui_scale.0, c.steps.coarse_multiplier), (100, 4), "a choice that isn't one is its default");
        assert_eq!(clamp_preferences(Preferences::default()), Preferences::default());
    }

    #[test]
    fn corrections_reset_but_the_geometry_stays() {
        let mut e = FrameEdit { levels: Some(Levels { lo: [0.0; 3], hi: [1.0; 3] }), ..Default::default() };
        e.lab.d = 3;
        e.fine_tune.black = [0.1; 3];
        e.geometry.straighten = 1.5;
        let r = reset_corrections(&e);
        assert_eq!((r.lab, r.levels, r.fine_tune), (Default::default(), None, Default::default()));
        assert_eq!(r.geometry, e.geometry);
        assert_eq!(r.state, FrameState::Corrected, "it is still straightened");
    }

    #[test]
    fn a_paste_copies_its_groups_and_never_the_crop_or_corners() {
        let mut rng = halid_core::synth::SplitMix64(11);
        for _ in 0..200 {
            let mut random = || {
                let mut e = FrameEdit::default();
                e.lab.d = (rng.next_f32() * 10.0) as i32 - 5;
                e.levels = (rng.next_f32() > 0.5).then_some(Levels { lo: [rng.next_f32(); 3], hi: [1.5; 3] });
                e.fine_tune.white = [rng.next_f32() * 0.1; 3];
                e.geometry.straighten = rng.next_f32() * 4.0;
                e.geometry.rotate90 = (rng.next_f32() * 4.0) as i32;
                e.geometry.flip = rng.next_f32() > 0.5;
                e.geometry.crop = Some(halid_core::geometry::Crop { x: rng.next_f32() * 0.1, y: 0.0, w: 0.8, h: 0.8 });
                e.geometry.corners = Some(halid_core::Geometry::placed_rect(rng.next_f32() * 50.0, 0.0, 900.0, 600.0));
                e
            };
            let (from, to) = (random(), random());
            let groups: Vec<PasteGroup> = PasteGroup::ALL.into_iter().filter(|_| rng.next_f32() > 0.5).collect();
            let p = paste(&from, &to, &groups);
            // What each group copies is what the registry puts in it.
            for control in Control::ALL.into_iter().filter(|c| c.spec().scope == Scope::Frame) {
                let pasted = control.spec().group.is_some_and(|g| groups.contains(&g));
                let expected = if pasted { &from } else { &to };
                assert_eq!(frame_value(control, &p, &ctx()), frame_value(control, expected, &ctx()), "{control:?}");
            }
            assert_eq!((p.geometry.crop, p.geometry.corners), (to.geometry.crop, to.geometry.corners));
            assert_eq!(p.lab == from.lab, groups.contains(&PasteGroup::Lab) || to.lab == from.lab);
            if groups.contains(&PasteGroup::Levels) {
                assert_eq!((p.levels, p.fine_tune), (from.levels, from.fine_tune));
            }
            if groups.contains(&PasteGroup::Geometry) {
                assert_eq!((p.geometry.straighten, p.geometry.rotate90 % 4, p.geometry.flip), (from.geometry.straighten, from.geometry.rotate90 % 4, from.geometry.flip));
            }
        }
    }

}
