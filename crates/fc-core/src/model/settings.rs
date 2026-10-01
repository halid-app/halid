//! The fully resolved settings one frame renders with.

use super::variant::Adjust;
use super::FilmType;
use crate::color::{Mat3, OutputSpace};
use crate::density::BwSource;
use crate::geometry::Geometry;
use crate::lab::{LabConfig, LabCorrection};
use crate::levels::Levels;
use crate::lut::{self, Lut, LutParams};
use crate::print::PrintCurve;
use crate::render::{ColorParams, OutputTransform};

/// Everything the pipeline needs for one frame, from its variant and the
/// user's Lab preferences ([`super::Variant::conversion_settings`]).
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
