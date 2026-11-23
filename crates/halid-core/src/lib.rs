//! `halid-core`: the Halid conversion pipeline (SPEC §8) and data
//! model (§9.6).
//!
//! Pure computation: no file I/O and no UI. RAW decoding (stage 1) lives in
//! `halid-raw`; writers, ICC profiles and the persistence of the §9.6 files in
//! `halid-io`.
//!
//! | Stage | Module |
//! |---|---|
//! | 2 flat-field | [`flatfield`] |
//! | 3 geometry | [`geometry`] |
//! | frame detection | [`detect`], [`edges`] |
//! | film base | [`base`] |
//! | 4–5 base normalisation, density | [`density`] |
//! | 6 Lab steps | [`lab`] |
//! | 7 levels | [`levels`], [`neutral`] |
//! | 8 print curve | [`print`](mod@print) |
//! | 6–8 baked | [`lut`] |
//! | 9–10 colour, output transform | [`render`], [`color`] |
//! | 6–10 on the GPU: what it's sent, how it's judged | [`gpu`] |
//! | orchestration | [`pipeline`] |

pub mod base;
pub mod blank;
pub mod color;
pub mod density;
pub mod detect;
pub mod digest;
pub mod edges;
pub mod flatfield;
pub mod geometry;
pub mod gpu;
pub mod image;
pub mod lab;
pub mod levels;
pub mod lut;
pub mod model;
pub mod neutral;
pub mod pipeline;
pub mod print;
pub mod render;
pub mod synth;

pub use color::OutputSpace;
pub use density::{BwSource, DensityImage};
pub use flatfield::{FlatField, FlatFieldParams, FlatWarning, SourceInfo};
pub use geometry::Geometry;
pub use image::{Channels, GrayImage, Image, Mask, PixelRect, RgbImage};
pub use lab::{LabConfig, LabControl, LabCorrection, StepConvention};
pub use levels::{ClipFractions, FrameStats, Levels};
pub use lut::Lut;
pub use model::{ConversionSettings, FilmType, FrameEdit, FrameState, ScanSetup};
pub use pipeline::{LinearFrame, PrepareParams, PreparedFrame};
pub use print::PrintCurve;
pub use render::{ColorParams, OutputTransform};
