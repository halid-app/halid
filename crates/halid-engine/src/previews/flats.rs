//! The flat-field pictures the import's setup step shows (FR-IMP-06).

use std::path::{Path, PathBuf};

use halid_core::render::{negative_preview, quantize_u8};
use halid_core::{LinearFrame, RgbImage};

use halid_state::{Fact, FlatReport};

use super::render::RgbFrame;
use super::{Previews, Working};
use crate::analysis::FrameMeta;

impl Previews {
    /// As a JPEG; it replaces the file's last, and the last few files checked are kept.
    pub fn keep_flat(&self, flat: PathBuf, picture: Vec<u8>) {
        self.shared
            .flat_pictures
            .lock()
            .unwrap()
            .insert(flat, picture);
    }

    /// Off the engine's thread; the picture is kept before the core hears, so the step has it.
    pub fn check_import_flat(&self, flat: PathBuf, folder: PathBuf, rev: u64) {
        let s = self.shared.clone();
        let mut queue = s.queue.lock().unwrap();
        queue.working += 1;
        queue.settle(&s.activity);
        drop(queue);
        std::thread::spawn(move || {
            let _working = Working(&s);
            let check = match crate::folder::check_flat(&flat, Some(&folder)) {
                Ok(r) => {
                    if let Some(picture) = r.picture {
                        s.flat_pictures.lock().unwrap().insert(flat, picture);
                    }
                    FlatReport::Checked {
                        warnings: r.warnings,
                        peak: r.peak,
                        camera: r.camera,
                    }
                }
                Err(error) => FlatReport::Refused { error },
            };
            (s.report)(Fact::ImportFlatChecked { rev, check });
        });
    }

    /// A flat-field file's picture, if it's one of those checked last.
    pub fn flat(&self, flat: &Path) -> Option<Vec<u8>> {
        self.shared
            .flat_pictures
            .lock()
            .unwrap()
            .get(&flat.to_owned())
    }
}

/// Sharp at the setup step's size on a 2× screen.
const FLAT_PICTURE_LONG_EDGE: usize = 512;

/// From the decode its check reads ([`crate::analysis::read_flat`]), as a JPEG.
pub(crate) fn flat_picture(decoded: &LinearFrame, meta: &FrameMeta) -> Option<Vec<u8>> {
    let rgb = flat_positive(decoded, meta);
    RgbFrame {
        width: rgb.width,
        height: rgb.height,
        data: quantize_u8(&rgb, 0),
    }
    .jpeg()
    .ok()
}

/// Balanced on its brightest light, nothing inverted (§9.4 `flat`); encoded sRGB in [0, 1].
fn flat_positive(decoded: &LinearFrame, meta: &FrameMeta) -> RgbImage {
    let small = decoded.downsample(FLAT_PICTURE_LONG_EDGE);
    negative_preview(&small.image, &small.clipped, &meta.cam_to_2020)
}

#[cfg(test)]
mod tests {
    use halid_io::dng::{Cfa, Synthetic};

    use super::*;

    #[test]
    fn a_flat_fields_picture_is_the_light_it_recorded_as_a_positive() {
        // The bare light, warm and falling off to the corners, as a camera records it.
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("flat.dng");
        let light = halid_core::synth::SyntheticFilm::flat(192, 128, [0.6, 0.5, 0.35], 0.3);
        halid_io::dng::write_linear(
            &path,
            &light,
            &Synthetic {
                cfa: Cfa::Bayer,
                make: "Halid",
                model: "synthetic",
                captured: None,
                exposure: None,
            },
        )
        .unwrap();
        let (flat, decoded) = crate::analysis::read_flat(&path).unwrap();
        let picture = flat_positive(&decoded, &flat.meta);
        assert_eq!(
            (picture.width, picture.height),
            (decoded.image.width, decoded.image.height),
            "small enough to keep whole"
        );
        // Balanced on its brightest light: the middle is white, whatever the light's colour.
        let middle = *picture.get(picture.width / 2, picture.height / 2);
        assert!(middle.iter().all(|&c| c > 0.95), "{middle:?}");
        // Nothing inverted: the corners the light falls off to are darker, and still light.
        let corner = *picture.get(0, 0);
        assert!(
            corner.iter().all(|&c| (0.5..middle[1] - 0.05).contains(&c)),
            "{corner:?} against {middle:?}"
        );
        let jpeg = flat_picture(&decoded, &flat.meta).unwrap();
        assert_eq!(&jpeg[..2], [0xFF, 0xD8], "a JPEG");
        // A flat decoded bigger than the setup step shows is made small.
        let big = LinearFrame::new(
            RgbImage::from_vec(2592, 1944, vec![[0.5; 3]; 2592 * 1944]),
            None,
            0.5,
        );
        let small = flat_positive(&big, &flat.meta);
        assert_eq!((small.width, small.height), (432, 324));
    }
}
