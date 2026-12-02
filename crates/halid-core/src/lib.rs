//! The Halid conversion pipeline (§8) and data model (§9.6): pure computation, no I/O.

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
