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

use halid_core::geometry::ScanOptics;
use halid_core::model::{FilmType, FrameEdit, Preferences, VariantLook, DEFAULT_TEMPLATE};
use halid_core::Levels;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::contract::{contract_name, CommandError, Direction};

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
    /// Corners placed by hand teach their run of the roll (FR-GEO-11).
    TeachFromPlaced,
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
    pub const ALL: [Control; 44] = [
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
        Control::TeachFromPlaced,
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
        let applies = d.applies.map(|(control, is)| Applies {
            control,
            is: is.iter().map(|c| c.to_string()).collect(),
        });
        ControlSpec {
            control: self,
            scope: d.access.scope(),
            group: d.access.group(),
            kind: d.kind.spec(),
            applies,
        }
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

impl ControlValue {
    /// A contract enum's value as a choice: its name in the contract.
    pub fn named(value: impl Serialize) -> ControlValue {
        ControlValue::Text(contract_name(value))
    }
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
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ControlKind {
    /// A number from `min` to `max`, nudged by `step` (or `coarse`).
    Range {
        min: f32,
        max: f32,
        step: f32,
        coarse: f32,
        default: f32,
        unit: Unit,
    },
    /// One of `choices`, nudged to the next or the one before.
    Choice {
        choices: Vec<String>,
        default: String,
    },
    Toggle {
        default: bool,
    },
    /// Text, at most `max_length` characters.
    Text {
        default: String,
        max_length: u32,
    },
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
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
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
    /// Its scan's optics: with its captures mirrored, its straighten and
    /// quarter turns read and change as the output shows them (FR-GEO-03,
    /// -04).
    pub optics: ScanOptics,
}

// ---- the declarations -------------------------------------------------------

/// How a control reads its setting: a frame's as its scan shows it.
type Get<S> = fn(&S, &<S as Scoped>::Rules) -> ControlValue;
type Put<S> = fn(&mut S, &ControlValue, &<S as Scoped>::Rules) -> Result<(), Refused>;

/// Why a setting refused a value: not one it takes, or a rule.
#[derive(Debug)]
pub(crate) enum Refused {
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

/// How a control reads and writes its setting; a frame's is pasted with
/// its group, if it has one.
#[derive(Clone, Copy)]
pub(crate) enum Access {
    Variant(Get<VariantLook>, Put<VariantLook>),
    Frame(Get<FrameEdit>, Put<FrameEdit>, Option<PasteGroup>),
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

    fn group(self) -> Option<PasteGroup> {
        match self {
            Access::Frame(_, _, group) => group,
            Access::Variant(..) | Access::Preferences(..) => None,
        }
    }
}

#[derive(Clone, Copy)]
enum Kind {
    Range {
        min: f32,
        max: f32,
        step: f32,
        coarse: f32,
        default: f32,
        unit: Unit,
    },
    Choice {
        choices: &'static [&'static str],
        default: &'static str,
    },
    Toggle {
        default: bool,
    },
    Text {
        default: &'static str,
        max_length: u32,
    },
}

impl Kind {
    fn spec(self) -> ControlKind {
        match self {
            Kind::Range {
                min,
                max,
                step,
                coarse,
                default,
                unit,
            } => ControlKind::Range {
                min,
                max,
                step,
                coarse,
                default,
                unit,
            },
            Kind::Choice { choices, default } => ControlKind::Choice {
                choices: choices.iter().map(|c| c.to_string()).collect(),
                default: default.into(),
            },
            Kind::Toggle { default } => ControlKind::Toggle { default },
            Kind::Text {
                default,
                max_length,
            } => ControlKind::Text {
                default: default.into(),
                max_length,
            },
        }
    }

    fn default(self) -> ControlValue {
        match self {
            Kind::Range { default, .. } => ControlValue::Number(default),
            Kind::Choice { default, .. } | Kind::Text { default, .. } => {
                ControlValue::Text(default.into())
            }
            Kind::Toggle { default } => ControlValue::Toggle(default),
        }
    }
}

struct Declaration {
    kind: Kind,
    access: Access,
    /// When it applies: while this control has one of these values.
    applies: Option<(Control, &'static [&'static str])>,
}

impl Declaration {
    fn when(self, control: Control, is: &'static [&'static str]) -> Self {
        Declaration {
            applies: Some((control, is)),
            ..self
        }
    }
}

/// A frame's setting, pasted with its group (FR-ROLL-02), if it has one.
fn frame(
    group: Option<PasteGroup>,
    kind: Kind,
    (get, put): (Get<FrameEdit>, Put<FrameEdit>),
) -> Declaration {
    Declaration {
        kind,
        access: Access::Frame(get, put, group),
        applies: None,
    }
}

fn variant(kind: Kind, (get, put): (Get<VariantLook>, Put<VariantLook>)) -> Declaration {
    Declaration {
        kind,
        access: Access::Variant(get, put),
        applies: None,
    }
}

fn pref(kind: Kind, (get, put): (Get<Preferences>, Put<Preferences>)) -> Declaration {
    Declaration {
        kind,
        access: Access::Preferences(get, put),
        applies: None,
    }
}

/// How a setting that is one field, kept as it is, reads and writes: a
/// contract enum (by its name), a toggle or a number.
macro_rules! field {
    (named $($f:ident).+) => {
        (|s, _| ControlValue::named(s.$($f).+), |s, v, _| assign(&mut s.$($f).+, v))
    };
    (toggle $($f:ident).+) => {
        (|s, _| ControlValue::Toggle(s.$($f).+), |s, v, _| store(&mut s.$($f).+, toggle(v)?))
    };
    (number $($f:ident).+) => {
        (|s, _| ControlValue::Number(s.$($f).+), |s, v, _| store(&mut s.$($f).+, number(v)?))
    };
}

const fn range(min: f32, max: f32, step: f32, coarse: f32, default: f32, unit: Unit) -> Kind {
    Kind::Range {
        min,
        max,
        step,
        coarse,
        default,
        unit,
    }
}

/// A fine-tune point's range: a density offset.
const POINT: Kind = range(-0.5, 0.5, 0.01, 0.1, 0.0, Unit::Density);
const CLIP: Kind = range(0.0, 5.0, 0.05, 0.5, 0.1, Unit::Percent);

/// A JPEG's quality.
const QUALITY: Kind = range(1.0, 100.0, 1.0, 10.0, 92.0, Unit::Number);
/// A long edge, in pixels.
const LONG_EDGE: Kind = range(500.0, 20000.0, 100.0, 1000.0, 3000.0, Unit::Pixels);

/// Every control, declared.
fn declaration(control: Control) -> Declaration {
    use Control as C;
    match control {
        C::Process => variant(
            Kind::Choice {
                choices: &["c41", "bw"],
                default: "c41",
            },
            field!(named film_type),
        ),
        C::BwSource => variant(
            Kind::Choice {
                choices: &["luminance", "r", "g", "b"],
                default: "luminance",
            },
            (
                |l, _| ControlValue::named(l.bw_source),
                |l, v, _| match l.film_type {
                    FilmType::Bw => assign(&mut l.bw_source, v),
                    FilmType::C41 => Err(CommandError::InactiveControl {
                        control: C::BwSource,
                    }
                    .into()),
                },
            ),
        )
        .when(C::Process, &["bw"]),
        C::BaseMode => variant(
            Kind::Choice {
                choices: &["auto", "manual"],
                default: "auto",
            },
            (
                |l, _| ControlValue::named(l.base.mode),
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
        C::LevelsFrom => variant(
            Kind::Choice {
                choices: &["roll", "frame"],
                default: "roll",
            },
            field!(named levels.mode),
        ),
        C::ClipLow => variant(
            CLIP,
            (
                |l, _| ControlValue::Number(l.levels.clip_low * 100.0),
                |l, v, _| store(&mut l.levels.clip_low, number(v)? / 100.0),
            ),
        ),
        C::ClipHigh => variant(
            CLIP,
            (
                |l, _| ControlValue::Number(l.levels.clip_high * 100.0),
                |l, v, _| store(&mut l.levels.clip_high, number(v)? / 100.0),
            ),
        ),
        C::Levels => frame(
            Some(PasteGroup::Levels),
            Kind::Choice {
                choices: &["auto", "locked"],
                default: "auto",
            },
            (
                |e, _| {
                    ControlValue::Text(if e.levels.is_some() { "locked" } else { "auto" }.into())
                },
                |e, v, ctx| {
                    e.levels = match choice(v)? {
                        "auto" => None,
                        _ => Some(
                            ctx.rendered_levels
                                .ok_or(Refused::Rule(CommandError::NotRendered))?,
                        ),
                    };
                    Ok(())
                },
            ),
        ),
        C::BlackR => frame(
            Some(PasteGroup::Levels),
            POINT,
            (
                |e, _| ControlValue::Number(e.fine_tune.black[0]),
                |e, v, ctx| set_point(e, false, 0, v, ctx),
            ),
        ),
        C::BlackG => frame(
            Some(PasteGroup::Levels),
            POINT,
            (
                |e, _| ControlValue::Number(e.fine_tune.black[1]),
                |e, v, ctx| set_point(e, false, 1, v, ctx),
            ),
        ),
        C::BlackB => frame(
            Some(PasteGroup::Levels),
            POINT,
            (
                |e, _| ControlValue::Number(e.fine_tune.black[2]),
                |e, v, ctx| set_point(e, false, 2, v, ctx),
            ),
        ),
        C::WhiteR => frame(
            Some(PasteGroup::Levels),
            POINT,
            (
                |e, _| ControlValue::Number(e.fine_tune.white[0]),
                |e, v, ctx| set_point(e, true, 0, v, ctx),
            ),
        ),
        C::WhiteG => frame(
            Some(PasteGroup::Levels),
            POINT,
            (
                |e, _| ControlValue::Number(e.fine_tune.white[1]),
                |e, v, ctx| set_point(e, true, 1, v, ctx),
            ),
        ),
        C::WhiteB => frame(
            Some(PasteGroup::Levels),
            POINT,
            (
                |e, _| ControlValue::Number(e.fine_tune.white[2]),
                |e, v, ctx| set_point(e, true, 2, v, ctx),
            ),
        ),
        C::FineTuneLinked => frame(
            Some(PasteGroup::Levels),
            Kind::Toggle { default: true },
            (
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
        C::Perspective => frame(
            None,
            Kind::Choice {
                choices: &["auto", "off"],
                default: "auto",
            },
            field!(named geometry.perspective),
        ),
        C::Straighten => frame(
            Some(PasteGroup::Geometry),
            range(-10.0, 10.0, 0.1, 1.0, 0.0, Unit::Degrees),
            (
                |e, ctx| ControlValue::Number(e.geometry.shown_straighten(ctx.optics.mirrored)),
                |e, v, ctx| {
                    e.geometry
                        .set_shown_straighten(number(v)?, ctx.optics.mirrored);
                    Ok(())
                },
            ),
        ),
        C::Rotate => frame(
            Some(PasteGroup::Geometry),
            Kind::Choice {
                choices: &["0", "90", "180", "270"],
                default: "0",
            },
            (
                |e, ctx| {
                    ControlValue::Text(
                        (e.geometry.shown_turns(ctx.optics.mirrored) * 90).to_string(),
                    )
                },
                |e, v, ctx| {
                    let degrees: i32 = choice(v)?.parse().map_err(|_| Refused::Value)?;
                    e.geometry
                        .set_shown_turns(degrees / 90, ctx.optics.mirrored);
                    Ok(())
                },
            ),
        ),
        C::Flip => frame(
            Some(PasteGroup::Geometry),
            Kind::Toggle { default: false },
            field!(toggle geometry.flip),
        ),
        C::StepDensity => pref(
            range(0.01, 0.2, 0.005, 0.025, 0.05, Unit::Density),
            field!(number lab.step_density),
        ),
        C::StepColor => pref(
            range(0.005, 0.1, 0.005, 0.025, 0.02, Unit::Density),
            field!(number lab.step_color),
        ),
        C::StepContrast => pref(
            range(1.01, 1.2, 0.01, 0.05, 1.05, Unit::Times),
            field!(number lab.step_contrast),
        ),
        C::StepSaturation => pref(
            range(0.5, 10.0, 0.5, 2.5, 2.5, Unit::Percent),
            (
                |p, _| ControlValue::Number(p.lab.step_saturation * 100.0),
                |p, v, _| store(&mut p.lab.step_saturation, number(v)? / 100.0),
            ),
        ),
        C::CoarseMultiplier => pref(
            Kind::Choice {
                choices: &["2", "4", "8", "10"],
                default: "4",
            },
            (
                |p, _| ControlValue::Text(p.steps.coarse_multiplier.to_string()),
                |p, v, _| {
                    store(
                        &mut p.steps.coarse_multiplier,
                        choice(v)?.parse().map_err(|_| Refused::Value)?,
                    )
                },
            ),
        ),
        C::InvertDensity => pref(
            Kind::Toggle { default: false },
            field!(toggle steps.invert_density),
        ),
        C::InvertColor => pref(
            Kind::Toggle { default: false },
            field!(toggle steps.invert_color),
        ),
        C::KeyPreset => pref(
            Kind::Choice {
                choices: &["letters", "numpad"],
                default: "letters",
            },
            field!(named keys),
        ),
        C::PreviewRendering => pref(
            Kind::Choice {
                choices: &["auto", "gpu", "cpu"],
                default: "auto",
            },
            field!(named preview),
        ),
        C::BeforeShows => pref(
            Kind::Choice {
                choices: &["auto", "uncorrected"],
                default: "auto",
            },
            field!(named before),
        ),
        C::Theme => pref(
            Kind::Choice {
                choices: &["auto", "standard", "highContrast"],
                default: "auto",
            },
            field!(named theme),
        ),
        C::UiScale => pref(
            Kind::Choice {
                choices: &["100", "125", "150", "175", "200"],
                default: "100",
            },
            (
                |p, _| ControlValue::Text(p.ui_scale.0.to_string()),
                |p, v, _| {
                    store(
                        &mut p.ui_scale.0,
                        choice(v)?.parse().map_err(|_| Refused::Value)?,
                    )
                },
            ),
        ),
        C::SkipBlanks => pref(Kind::Toggle { default: true }, field!(toggle skip_blanks)),
        C::TeachFromPlaced => pref(
            Kind::Toggle { default: false },
            field!(toggle teach_from_placed),
        ),
        C::CheckUpdates => pref(
            Kind::Toggle { default: false },
            field!(toggle check_updates),
        ),
        C::ExportFormat => pref(
            Kind::Choice {
                choices: &["tiff16", "jpeg"],
                default: "tiff16",
            },
            field!(named export.format),
        ),
        C::ExportCompression => pref(
            Kind::Choice {
                choices: &["deflate", "none"],
                default: "deflate",
            },
            field!(named export.compression),
        )
        .when(C::ExportFormat, &["tiff16"]),
        C::ExportQuality => pref(
            QUALITY,
            (
                |p, _| ControlValue::Number(p.export.quality as f32),
                |p, v, _| store(&mut p.export.quality, number(v)?.round() as u8),
            ),
        )
        .when(C::ExportFormat, &["jpeg"]),
        C::ExportSpace => pref(
            Kind::Choice {
                choices: &["srgb", "adobergb", "prophoto"],
                default: "adobergb",
            },
            field!(named export.space),
        ),
        C::ExportSize => pref(
            Kind::Choice {
                choices: &["full", "longEdge"],
                default: "full",
            },
            field!(named export.size),
        ),
        C::ExportLongEdge => pref(
            LONG_EDGE,
            (
                |p, _| ControlValue::Number(p.export.long_edge as f32),
                |p, v, _| store(&mut p.export.long_edge, number(v)?.round() as u32),
            ),
        )
        .when(C::ExportSize, &["longEdge"]),
        C::ExportMetadata => pref(
            Kind::Toggle { default: true },
            field!(toggle export.metadata),
        ),
        C::ExportDestination => pref(
            Kind::Choice {
                choices: &["beside", "folder"],
                default: "beside",
            },
            field!(named export.destination),
        ),
        C::ExportFolder => pref(
            Kind::Text {
                default: "",
                max_length: 4096,
            },
            (
                |p, _| ControlValue::Text(p.export.folder.clone().unwrap_or_default()),
                |p, v, _| {
                    store(
                        &mut p.export.folder,
                        Some(text(v)?.to_owned()).filter(|f| !f.is_empty()),
                    )
                },
            ),
        )
        .when(C::ExportDestination, &["folder"]),
        C::ExportTemplate => pref(
            Kind::Text {
                default: DEFAULT_TEMPLATE,
                max_length: 200,
            },
            (
                |p, _| ControlValue::Text(p.export.template.clone()),
                |p, v, _| store(&mut p.export.template, text(v)?.to_owned()),
            ),
        ),
        C::ExportIfExists => pref(
            Kind::Choice {
                choices: &["keepBoth", "skip", "replace"],
                default: "keepBoth",
            },
            field!(named export.if_exists),
        ),
    }
}

/// A fine-tune point set: with the channels linked (always on B&W), the
/// others move by as much, each within its range.
fn set_point(
    e: &mut FrameEdit,
    white: bool,
    channel: usize,
    v: &ControlValue,
    ctx: &Context,
) -> Result<(), Refused> {
    let linked = e.fine_tune.linked || ctx.film == FilmType::Bw;
    let points = if white {
        &mut e.fine_tune.white
    } else {
        &mut e.fine_tune.black
    };
    let delta = number(v)? - points[channel];
    let Kind::Range { min, max, .. } = POINT else {
        unreachable!()
    };
    for (c, p) in points.iter_mut().enumerate() {
        if linked || c == channel {
            *p = (*p + delta).clamp(min, max);
        }
    }
    Ok(())
}

// ---- values -----------------------------------------------------------------

/// A choice as the contract enum it names.
fn parse<T: DeserializeOwned>(v: &ControlValue) -> Result<T, Refused> {
    serde_json::from_value(serde_json::Value::String(choice(v)?.to_owned()))
        .map_err(|_| Refused::Value)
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
        ControlValue::Toggle(_) | ControlValue::Number(_) => Err(Refused::Value),
    }
}

fn number(v: &ControlValue) -> Result<f32, Refused> {
    match v {
        ControlValue::Number(n) => Ok(*n),
        ControlValue::Toggle(_) | ControlValue::Text(_) => Err(Refused::Value),
    }
}

fn toggle(v: &ControlValue) -> Result<bool, Refused> {
    match v {
        ControlValue::Toggle(t) => Ok(*t),
        ControlValue::Number(_) | ControlValue::Text(_) => Err(Refused::Value),
    }
}

/// The value `op` gives a control at `current`: within its range, one of
/// its choices, or refused.
fn value_after(
    control: Control,
    kind: Kind,
    current: &ControlValue,
    op: &Op,
) -> Result<ControlValue, CommandError> {
    let bad = || CommandError::BadValue { control };
    Ok(match (kind, op) {
        (_, Op::Reset) => kind.default(),
        (
            Kind::Range { min, max, .. },
            Op::Set {
                value: ControlValue::Number(x),
            },
        ) if x.is_finite() => ControlValue::Number(x.clamp(min, max)),
        (
            Kind::Range {
                min,
                max,
                step,
                coarse,
                ..
            },
            Op::Nudge {
                direction,
                coarse: c,
            },
        ) => {
            let x = number(current).map_err(|e| e.into_error(control))?;
            let by = if *c { coarse } else { step } * sign(*direction);
            // On the step's grid, so a nudge up and down comes back exactly.
            ControlValue::Number((((x + by) / step).round() * step).clamp(min, max))
        }
        (
            Kind::Choice { choices, .. },
            Op::Set {
                value: ControlValue::Text(c),
            },
        ) if choices.contains(&c.as_str()) => ControlValue::Text(c.clone()),
        (Kind::Choice { choices, .. }, Op::Nudge { direction, .. }) => {
            let at = choices
                .iter()
                .position(|c| Some(*c) == choice(current).ok())
                .unwrap_or(0) as i32;
            let n = choices.len() as i32;
            ControlValue::Text(
                choices[(at + sign(*direction) as i32).rem_euclid(n) as usize].into(),
            )
        }
        (
            Kind::Toggle { .. },
            Op::Set {
                value: ControlValue::Toggle(t),
            },
        ) => ControlValue::Toggle(*t),
        (
            Kind::Text { max_length, .. },
            Op::Set {
                value: ControlValue::Text(t),
            },
        ) if t.chars().count() <= max_length as usize => ControlValue::Text(t.clone()),
        (Kind::Toggle { .. }, Op::Nudge { .. }) => {
            ControlValue::Toggle(!toggle(current).map_err(|e| e.into_error(control))?)
        }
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

/// One scope's settings: a frame's, a variant's or the preferences.
pub(crate) trait Scoped: Clone + PartialEq {
    /// What their rules need besides the settings.
    type Rules;

    /// How a control reads and writes them; `None` for another scope's.
    fn access(access: Access) -> Option<(Get<Self>, Put<Self>)>;

    /// The settings changed to `next`: as they are, unless the scope has
    /// a rule for a change.
    fn settle(_before: &Self, next: Self) -> Self {
        next
    }
}

impl Scoped for FrameEdit {
    type Rules = Context;

    fn access(access: Access) -> Option<(Get<Self>, Put<Self>)> {
        match access {
            Access::Frame(get, put, _) => Some((get, put)),
            Access::Variant(..) | Access::Preferences(..) => None,
        }
    }

    /// A change to a frame's own settings opens an accepted frame again
    /// (FR-LAB-07).
    fn settle(before: &Self, next: Self) -> Self {
        next.settle(before)
    }
}

impl Scoped for VariantLook {
    type Rules = ();

    fn access(access: Access) -> Option<(Get<Self>, Put<Self>)> {
        match access {
            Access::Variant(get, put) => Some((get, put)),
            Access::Frame(..) | Access::Preferences(..) => None,
        }
    }
}

impl Scoped for Preferences {
    type Rules = ();

    fn access(access: Access) -> Option<(Get<Self>, Put<Self>)> {
        match access {
            Access::Preferences(get, put) => Some((get, put)),
            Access::Variant(..) | Access::Frame(..) => None,
        }
    }
}

pub(crate) fn values<S: Scoped>(settings: &S, rules: &S::Rules) -> Values {
    Control::ALL
        .into_iter()
        .filter_map(|c| Some((c, value(c, settings, rules)?)))
        .collect()
}

/// A setting, as the UI shows it; `None` for another scope's control.
pub(crate) fn value<S: Scoped>(
    control: Control,
    settings: &S,
    rules: &S::Rules,
) -> Option<ControlValue> {
    let (get, _) = S::access(declaration(control).access)?;
    Some(get(settings, rules))
}

fn wrong_scope(control: Control) -> CommandError {
    CommandError::WrongScope {
        control,
        scope: control.spec().scope,
    }
}

/// One scope's settings after `op` on one of them.
pub(crate) fn apply<S: Scoped>(
    control: Control,
    op: &Op,
    settings: &S,
    rules: &S::Rules,
) -> Result<S, CommandError> {
    let d = declaration(control);
    let (get, put) = S::access(d.access).ok_or_else(|| wrong_scope(control))?;
    let value = value_after(control, d.kind, &get(settings, rules), op)?;
    let mut next = settings.clone();
    put(&mut next, &value, rules).map_err(|e| e.into_error(control))?;
    Ok(S::settle(settings, next))
}

/// Preferences as the declarations allow them: each number within its
/// range, each choice one of its own (FR-DATA-06's `set_preferences`).
pub fn clamp_preferences(prefs: Preferences) -> Preferences {
    Control::ALL.into_iter().fold(prefs, |p, control| {
        match (value(control, &p, &()), declaration(control).kind) {
            (Some(value @ ControlValue::Number(_)), _) => {
                apply(control, &Op::Set { value }, &p, &()).unwrap_or(p)
            }
            // A choice that isn't one (a file edited by hand): its default.
            (Some(ControlValue::Text(t)), Kind::Choice { choices, .. })
                if !choices.contains(&t.as_str()) =>
            {
                apply(control, &Op::Reset, &p, &()).unwrap_or(p)
            }
            _ => p,
        }
    })
}

/// `to` with `from`'s settings in `groups` (FR-ROLL-02), copied as they
/// are (a pasted point isn't moved by its linking). The crop and the
/// corners are in no group: never pasted.
pub fn paste(from: &FrameEdit, to: &FrameEdit, groups: &[PasteGroup]) -> FrameEdit {
    to.edited(|next| {
        for group in groups {
            match group {
                PasteGroup::Lab => next.lab = from.lab,
                PasteGroup::Levels => (next.levels, next.fine_tune) = (from.levels, from.fine_tune),
                PasteGroup::Geometry => {
                    let g = &from.geometry;
                    (
                        next.geometry.straighten,
                        next.geometry.rotate90,
                        next.geometry.flip,
                    ) = (g.straighten, g.rotate90, g.flip);
                }
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use halid_core::density::BwSource;
    use halid_core::geometry::Geometry;
    use halid_core::model::FrameState;

    use super::*;

    fn ctx() -> Context {
        Context {
            film: FilmType::C41,
            rendered_levels: Some(Levels {
                lo: [0.1; 3],
                hi: [1.2; 3],
            }),
            optics: ScanOptics::default(),
        }
    }

    fn nudge(up: bool) -> Op {
        Op::Nudge {
            direction: if up {
                Direction::Increase
            } else {
                Direction::Decrease
            },
            coarse: false,
        }
    }

    #[test]
    fn every_choice_reads_back_as_set() {
        for control in Control::ALL {
            let ControlKind::Choice { choices, .. } = control.spec().kind else {
                continue;
            };
            for c in choices {
                let set = Op::Set {
                    value: ControlValue::Text(c.clone()),
                };
                let read = match control.spec().scope {
                    Scope::Frame => value(
                        control,
                        &apply(control, &set, &FrameEdit::default(), &ctx()).unwrap(),
                        &ctx(),
                    ),
                    Scope::Variant => {
                        let look = VariantLook {
                            film_type: FilmType::Bw,
                            ..VariantLook::default()
                        };
                        value(control, &apply(control, &set, &look, &()).unwrap(), &())
                    }
                    Scope::Preferences => value(
                        control,
                        &apply(control, &set, &Preferences::default(), &()).unwrap(),
                        &(),
                    ),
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
                ControlKind::Choice { default, .. } | ControlKind::Text { default, .. } => {
                    ControlValue::Text(default)
                }
                ControlKind::Toggle { default } => ControlValue::Toggle(default),
            };
            let read = value(control, &FrameEdit::default(), &ctx())
                .or_else(|| value(control, &look, &()))
                .or_else(|| value(control, &Preferences::default(), &()));
            match (read.unwrap(), default) {
                (ControlValue::Number(a), ControlValue::Number(b)) => {
                    assert!((a - b).abs() < 1e-5, "{control:?}: {a} vs {b}")
                }
                (a, b) => assert_eq!(a, b, "{control:?}"),
            }
        }
    }

    #[test]
    fn numbers_are_clamped_and_nudged_on_their_grid() {
        let edit = FrameEdit::default();
        let set = |x: f32| {
            apply(
                Control::Straighten,
                &Op::Set {
                    value: ControlValue::Number(x),
                },
                &edit,
                &ctx(),
            )
            .unwrap()
        };
        assert_eq!(set(25.0).geometry.straighten, 10.0);
        assert!(apply(
            Control::Straighten,
            &Op::Set {
                value: ControlValue::Number(f32::NAN)
            },
            &edit,
            &ctx()
        )
        .is_err());
        let mut e = edit.clone();
        for _ in 0..7 {
            e = apply(Control::Straighten, &nudge(true), &e, &ctx()).unwrap();
        }
        assert!(
            (e.geometry.straighten - 0.7).abs() < 1e-6,
            "{}",
            e.geometry.straighten
        );
        let coarse = apply(
            Control::Straighten,
            &Op::Nudge {
                direction: Direction::Decrease,
                coarse: true,
            },
            &e,
            &ctx(),
        )
        .unwrap();
        assert!((coarse.geometry.straighten + 0.3).abs() < 1e-6);
    }

    #[test]
    fn the_clip_points_stay_between_0_and_5_percent() {
        // FR-LVL-04: 0.1% at each end by default, from 0 to 5%, for every frame.
        let look = VariantLook::default();
        assert_eq!(
            value(Control::ClipLow, &look, &()),
            Some(ControlValue::Number(0.1))
        );
        let set = |control, x: f32| {
            apply(
                control,
                &Op::Set {
                    value: ControlValue::Number(x),
                },
                &look,
                &(),
            )
            .unwrap()
        };
        assert!(
            (set(Control::ClipLow, 9.0).levels.clip_low - 0.05).abs() < 1e-6,
            "5% at most"
        );
        assert_eq!(
            set(Control::ClipHigh, -1.0).levels.clip_high,
            0.0,
            "0 at least"
        );
    }

    #[test]
    fn a_nudge_up_then_down_returns_the_frame() {
        let mut rng = halid_core::synth::SplitMix64(7);
        for control in Control::ALL
            .into_iter()
            .filter(|c| c.spec().scope == Scope::Frame && *c != Control::Levels)
        {
            for _ in 0..20 {
                let mut e = FrameEdit::default();
                // Somewhere inside the range, on its grid.
                if let ControlKind::Range { min, max, step, .. } = control.spec().kind {
                    let x = ((min + (max - min) * 0.1 + rng.next_f32() * (max - min) * 0.8) / step)
                        .round()
                        * step;
                    e = apply(
                        control,
                        &Op::Set {
                            value: ControlValue::Number(x),
                        },
                        &e,
                        &ctx(),
                    )
                    .unwrap();
                }
                let up = apply(control, &nudge(true), &e, &ctx()).unwrap();
                let back = apply(control, &nudge(false), &up, &ctx()).unwrap();
                assert_eq!(
                    value(control, &back, &ctx()),
                    value(control, &e, &ctx()),
                    "{control:?}"
                );
            }
        }
    }

    #[test]
    fn choices_cycle_and_unknown_ones_are_refused() {
        let e = FrameEdit::default();
        let r = apply(Control::Rotate, &nudge(false), &e, &ctx()).unwrap();
        assert_eq!(r.geometry.rotate90, 3, "0 → 270");
        let bad = Op::Set {
            value: ControlValue::Text("45".into()),
        };
        assert_eq!(
            apply(Control::Rotate, &bad, &e, &ctx()),
            Err(CommandError::BadValue {
                control: Control::Rotate
            })
        );
        let e6 = Op::Set {
            value: ControlValue::Text("e6".into()),
        };
        assert!(
            apply(Control::Process, &e6, &VariantLook::default(), &()).is_err(),
            "E-6 isn't converted"
        );
    }

    #[test]
    fn rotate_and_straighten_turn_clockwise_as_shown_on_a_flipped_frame() {
        for (flip, mirrored) in [(true, false), (false, true), (true, true)] {
            let shown = Context {
                optics: ScanOptics {
                    mirrored,
                    ..ScanOptics::default()
                },
                ..ctx()
            };
            let e = FrameEdit {
                geometry: Geometry {
                    flip,
                    ..Default::default()
                },
                ..Default::default()
            };
            let flipped = flip != mirrored;
            // `]`: a quarter turn clockwise as shown, kept before the flip.
            let r = apply(Control::Rotate, &nudge(true), &e, &shown).unwrap();
            assert_eq!(
                value(Control::Rotate, &r, &shown),
                Some(ControlValue::Text("90".into())),
                "flip {flip}, mirrored {mirrored}"
            );
            assert_eq!(r.geometry.rotate90, if flipped { 3 } else { 1 });
            // `.`: clockwise as shown.
            let s = apply(Control::Straighten, &nudge(true), &e, &shown).unwrap();
            assert_eq!(
                value(Control::Straighten, &s, &shown),
                Some(ControlValue::Number(0.1)),
                "flip {flip}, mirrored {mirrored}"
            );
            assert_eq!(s.geometry.straighten, if flipped { -0.1 } else { 0.1 });
            // The flip mirrors them as shown, and keeps them before it.
            let unflipped = apply(Control::Flip, &nudge(true), &r, &shown).unwrap();
            assert_eq!(
                (
                    unflipped.geometry.rotate90,
                    value(Control::Rotate, &unflipped, &shown)
                ),
                (r.geometry.rotate90, Some(ControlValue::Text("270".into())))
            );
        }
    }

    #[test]
    fn a_frames_change_opens_it_again() {
        let accepted = FrameEdit {
            state: FrameState::Accepted,
            ..Default::default()
        };
        let flipped = apply(Control::Flip, &nudge(true), &accepted, &ctx()).unwrap();
        assert_eq!(
            flipped.state,
            FrameState::Corrected,
            "a flip is a correction"
        );
        let back = apply(Control::Flip, &nudge(true), &flipped, &ctx()).unwrap();
        assert_eq!(
            back.state,
            FrameState::Auto,
            "every setting at its default again"
        );
        let skipped = FrameEdit {
            state: FrameState::Skipped,
            ..Default::default()
        };
        assert_eq!(
            apply(Control::Flip, &nudge(true), &skipped, &ctx())
                .unwrap()
                .state,
            FrameState::Corrected,
            "a skipped one too (§5.3)"
        );
    }

    #[test]
    fn levels_lock_at_the_last_render_and_need_one() {
        let lock = Op::Set {
            value: ControlValue::Text("locked".into()),
        };
        let e = apply(Control::Levels, &lock, &FrameEdit::default(), &ctx()).unwrap();
        assert_eq!(e.levels, ctx().rendered_levels);
        let unrendered = Context {
            rendered_levels: None,
            ..ctx()
        };
        assert_eq!(
            apply(Control::Levels, &lock, &FrameEdit::default(), &unrendered),
            Err(CommandError::NotRendered)
        );
    }

    #[test]
    fn linked_points_move_together_and_bw_is_always_linked() {
        let e = FrameEdit::default();
        let set = |e: &FrameEdit, film| {
            apply(
                Control::BlackG,
                &Op::Set {
                    value: ControlValue::Number(0.05),
                },
                e,
                &Context { film, ..ctx() },
            )
            .unwrap()
        };
        assert_eq!(set(&e, FilmType::C41).fine_tune.black, [0.05; 3]);
        let unlinked = FrameEdit {
            fine_tune: halid_core::model::FineTune {
                linked: false,
                ..Default::default()
            },
            ..e
        };
        assert_eq!(
            set(&unlinked, FilmType::C41).fine_tune.black,
            [0.0, 0.05, 0.0]
        );
        assert_eq!(set(&unlinked, FilmType::Bw).fine_tune.black, [0.05; 3]);
    }

    #[test]
    fn linking_puts_the_channels_on_their_mean() {
        let separate = FrameEdit {
            fine_tune: halid_core::model::FineTune {
                black: [0.1, 0.0, -0.04],
                white: [0.0, 0.3, 0.0],
                linked: false,
            },
            ..Default::default()
        };
        let linked = apply(
            Control::FineTuneLinked,
            &Op::Set {
                value: ControlValue::Toggle(true),
            },
            &separate,
            &ctx(),
        )
        .unwrap();
        assert_eq!(
            (linked.fine_tune.black, linked.fine_tune.white),
            ([0.02; 3], [0.1; 3])
        );
    }

    #[test]
    fn base_auto_forgets_the_sampled_frame() {
        let manual = VariantLook {
            base: halid_core::model::BaseSettings {
                mode: halid_core::model::BaseMode::Manual,
                rgb: Some([0.5; 3]),
                frame: Some(7),
                ..Default::default()
            },
            ..Default::default()
        };
        let auto = apply(Control::BaseMode, &Op::Reset, &manual, &()).unwrap();
        assert_eq!(
            (auto.base.mode, auto.base.frame),
            (halid_core::model::BaseMode::Auto, None)
        );
    }

    #[test]
    fn the_bw_source_is_for_bw() {
        let set = Op::Set {
            value: ControlValue::Text("r".into()),
        };
        assert_eq!(
            apply(Control::BwSource, &set, &VariantLook::default(), &()),
            Err(CommandError::InactiveControl {
                control: Control::BwSource
            })
        );
        let bw = VariantLook {
            film_type: FilmType::Bw,
            ..VariantLook::default()
        };
        assert_eq!(
            apply(Control::BwSource, &set, &bw, &()).unwrap().bw_source,
            BwSource::R
        );
    }

    #[test]
    fn scopes_are_kept_apart() {
        let flip = Op::Set {
            value: ControlValue::Toggle(true),
        };
        assert_eq!(
            apply(Control::Flip, &flip, &VariantLook::default(), &()),
            Err(CommandError::WrongScope {
                control: Control::Flip,
                scope: Scope::Frame
            })
        );
        assert!(apply(
            Control::KeyPreset,
            &Op::Reset,
            &FrameEdit::default(),
            &ctx()
        )
        .is_err());
    }

    /// Every `applies` names a choice of its own scope, by values it has.
    #[test]
    fn a_control_applies_while_another_of_its_scope_has_a_value_it_has() {
        for control in Control::ALL {
            let spec = control.spec();
            let Some(applies) = spec.applies else {
                continue;
            };
            let other = applies.control.spec();
            assert_eq!(other.scope, spec.scope, "{control:?}");
            let ControlKind::Choice { choices, .. } = other.kind else {
                panic!("{control:?} applies by a choice")
            };
            assert!(
                !applies.is.is_empty() && applies.is.iter().all(|v| choices.contains(v)),
                "{control:?}: {:?}",
                applies.is
            );
        }
        let compression = Control::ExportCompression.spec().applies.unwrap();
        assert_eq!(
            (compression.control, compression.is),
            (Control::ExportFormat, vec!["tiff16".to_string()])
        );
    }

    #[test]
    fn the_export_settings_are_declared_with_their_ranges() {
        // FR-EXP-01, -02, -06, -10 and their defaults (§6.9).
        let p = Preferences::default();
        let read = |c| value(c, &p, &()).unwrap();
        assert_eq!(
            read(Control::ExportFormat),
            ControlValue::Text("tiff16".into())
        );
        assert_eq!(
            read(Control::ExportSpace),
            ControlValue::Text("adobergb".into())
        );
        assert_eq!(read(Control::ExportQuality), ControlValue::Number(92.0));
        assert_eq!(
            read(Control::ExportTemplate),
            ControlValue::Text("{original}".into())
        );
        assert_eq!(
            read(Control::ExportFolder),
            ControlValue::Text(String::new())
        );
        let set = |c, v: f32| {
            apply(
                c,
                &Op::Set {
                    value: ControlValue::Number(v),
                },
                &p,
                &(),
            )
            .unwrap()
        };
        assert_eq!(set(Control::ExportQuality, 0.0).export.quality, 1);
        assert_eq!(set(Control::ExportQuality, 250.0).export.quality, 100);
        assert_eq!(set(Control::ExportLongEdge, 120.0).export.long_edge, 500);
        let typed = set(Control::ExportLongEdge, 3449.0);
        assert_eq!(typed.export.long_edge, 3449, "a typed value is kept");
        let nudged = apply(Control::ExportLongEdge, &nudge(true), &typed, &()).unwrap();
        assert_eq!(nudged.export.long_edge, 3500, "↑ goes onto the 100 px grid");
        let up = apply(
            Control::ExportLongEdge,
            &Op::Nudge {
                direction: Direction::Increase,
                coarse: true,
            },
            &p,
            &(),
        )
        .unwrap();
        assert_eq!(up.export.long_edge, 4000, "⇧ moves 1000 px");
        // A setting that doesn't apply keeps its value: a JPEG's quality
        // while the format is TIFF.
        assert_eq!(p.export.format, halid_core::model::ExportFormat::Tiff16);
        assert_eq!(set(Control::ExportQuality, 80.0).export.quality, 80);
    }

    #[test]
    fn text_settings_keep_what_is_typed_within_their_length() {
        let p = Preferences::default();
        let set = |c, t: &str| {
            apply(
                c,
                &Op::Set {
                    value: ControlValue::Text(t.into()),
                },
                &p,
                &(),
            )
        };
        // The template keeps even a broken one: its errors are reported where it's used.
        assert_eq!(
            set(Control::ExportTemplate, "{rol}_{frame:02")
                .unwrap()
                .export
                .template,
            "{rol}_{frame:02"
        );
        assert_eq!(
            set(Control::ExportTemplate, &"x".repeat(201)),
            Err(CommandError::BadValue {
                control: Control::ExportTemplate
            })
        );
        assert_eq!(
            set(Control::ExportFolder, "/Volumes/Prints")
                .unwrap()
                .export
                .folder
                .as_deref(),
            Some("/Volumes/Prints")
        );
        assert_eq!(
            set(Control::ExportFolder, "").unwrap().export.folder,
            None,
            "empty is none chosen"
        );
        assert!(
            apply(Control::ExportTemplate, &nudge(true), &p, &()).is_err(),
            "text has no steps"
        );
        let typed = set(Control::ExportTemplate, "{roll}").unwrap();
        assert_eq!(
            apply(Control::ExportTemplate, &Op::Reset, &typed, &())
                .unwrap()
                .export
                .template,
            "{original}"
        );
        assert_eq!(set(Control::ExportTemplate, "a").err(), None);
        assert!(apply(
            Control::ExportTemplate,
            &Op::Set {
                value: ControlValue::Number(1.0)
            },
            &p,
            &()
        )
        .is_err());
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
        assert_eq!(
            (c.ui_scale.0, c.steps.coarse_multiplier),
            (100, 4),
            "a choice that isn't one is its default"
        );
        assert_eq!(
            clamp_preferences(Preferences::default()),
            Preferences::default()
        );
    }

    #[test]
    fn a_paste_copies_its_groups_and_never_the_crop_or_corners() {
        let mut rng = halid_core::synth::SplitMix64(11);
        for _ in 0..200 {
            let mut random = || {
                let mut e = FrameEdit::default();
                e.lab.d = (rng.next_f32() * 10.0) as i32 - 5;
                e.levels = (rng.next_f32() > 0.5).then_some(Levels {
                    lo: [rng.next_f32(); 3],
                    hi: [1.5; 3],
                });
                e.fine_tune.white = [rng.next_f32() * 0.1; 3];
                e.geometry.straighten = rng.next_f32() * 4.0;
                e.geometry.rotate90 = (rng.next_f32() * 4.0) as i32;
                e.geometry.flip = rng.next_f32() > 0.5;
                e.geometry.crop = Some(halid_core::geometry::Crop {
                    x: rng.next_f32() * 0.1,
                    y: 0.0,
                    w: 0.8,
                    h: 0.8,
                });
                e.geometry.corners = Some(halid_core::Geometry::placed_rect(
                    rng.next_f32() * 50.0,
                    0.0,
                    900.0,
                    600.0,
                ));
                e
            };
            let (from, to) = (random(), random());
            let groups: Vec<PasteGroup> = PasteGroup::ALL
                .into_iter()
                .filter(|_| rng.next_f32() > 0.5)
                .collect();
            let p = paste(&from, &to, &groups);
            // What each group copies is what the registry puts in it.
            for control in Control::ALL
                .into_iter()
                .filter(|c| c.spec().scope == Scope::Frame)
            {
                let pasted = control.spec().group.is_some_and(|g| groups.contains(&g));
                let expected = if pasted { &from } else { &to };
                assert_eq!(
                    value(control, &p, &ctx()),
                    value(control, expected, &ctx()),
                    "{control:?}"
                );
            }
            assert_eq!(
                (p.geometry.crop, p.geometry.corners),
                (to.geometry.crop, to.geometry.corners)
            );
            assert_eq!(
                p.lab == from.lab,
                groups.contains(&PasteGroup::Lab) || to.lab == from.lab
            );
            if groups.contains(&PasteGroup::Levels) {
                assert_eq!((p.levels, p.fine_tune), (from.levels, from.fine_tune));
            }
            if groups.contains(&PasteGroup::Geometry) {
                assert_eq!(
                    (
                        p.geometry.straighten,
                        p.geometry.rotate90 % 4,
                        p.geometry.flip
                    ),
                    (
                        from.geometry.straighten,
                        from.geometry.rotate90 % 4,
                        from.geometry.flip
                    )
                );
            }
        }
    }
}
