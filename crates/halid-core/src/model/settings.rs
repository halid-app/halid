use super::FilmType;
use crate::color::{Mat3, OutputSpace};
use crate::density::BwSource;
use crate::geometry::{Geometry, ScanOptics};
use crate::lab::{LabConfig, LabCorrection};
use crate::levels::Levels;
use crate::lut::{self, Lut, LutParams};
use crate::print::PrintCurve;
use crate::render::OutputTransform;

#[derive(Clone, Debug, PartialEq)]
pub struct ConversionSettings {
    pub film: FilmType,
    pub base: [f32; 3],
    pub levels: Levels,
    pub lab: LabCorrection,
    pub lab_config: LabConfig,
    pub print: PrintCurve,
    pub geometry: Geometry,
    pub optics: ScanOptics,
    pub bw_source: BwSource,
}

impl ConversionSettings {
    pub fn lut(&self) -> Lut {
        lut::bake(&LutParams {
            levels: &self.levels,
            lab: &self.lab,
            lab_config: &self.lab_config,
            print: &self.print,
            film: self.film,
        })
    }

    pub fn output_transform(&self, cam_to_2020: &Mat3, space: OutputSpace) -> OutputTransform {
        OutputTransform::for_film(
            self.film,
            cam_to_2020,
            self.lab.saturation_factor(&self.lab_config),
            space,
        )
    }
}
