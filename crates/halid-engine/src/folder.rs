//! A folder about to be imported (FR-IMP-01, -02, -06): what the shell
//! reads of its RAW files, for the core to sum up, and their embedded
//! thumbnails; and the check of a flat-field frame against it
//! (FR-LENS-03).

use std::collections::HashMap;
use std::path::Path;

use halid_core::flatfield::{unevenness, validate_flat};
use halid_core::{FlatWarning, RgbImage};
use halid_io::folder;
use halid_raw::{DecodeOptions, Preview};
use halid_state::{CommandError, FileProblem, Neighbour, RawGlance};

use crate::analysis;
use crate::budget::{decode_bytes, on_threads, DECODES};
use crate::previews::JPEG_QUALITY;

/// What the shell read of a folder to import.
pub struct Read {
    /// Each RAW file at a glance, in name order: the core sums them up
    /// (`halid_state::folder`).
    pub files: Vec<RawGlance>,
    /// The files' embedded thumbnails as JPEGs, by name: what the import's
    /// folder step shows of them (FR-IMP-01). A file without one isn't here.
    pub thumbnails: HashMap<String, Vec<u8>>,
}

/// Read a folder to import: each RAW file's metadata and embedded
/// thumbnail. One that can't be listed is refused as having none.
pub fn read(path: &Path) -> Result<Read, CommandError> {
    let files = folder::list_raw_files(path, None).map_err(|_| CommandError::EmptyFolder)?;
    let (files, thumbnails): (Vec<RawGlance>, Vec<Option<Vec<u8>>>) = on_threads(&files, |p| look_at(p)).into_iter().unzip();
    let thumbnails = files.iter().zip(thumbnails).filter_map(|(f, t)| Some((f.name.clone(), t?))).collect();
    Ok(Read { files, thumbnails })
}

/// The folders beside one to import: its parent's, its own among them,
/// each with how many RAW files it holds (FR-IMP-01). None at a drive's
/// root, or when the parent can't be read.
pub fn beside(path: &Path) -> Vec<Neighbour> {
    let found = path.parent().and_then(|parent| folder::folders_in(parent).ok()).unwrap_or_default();
    found.into_iter().map(|(path, n)| Neighbour { path, files: n as u32 }).collect()
}

/// The names of a folder's RAW files, to import: one with none is refused.
pub fn raw_names(path: &Path) -> Result<Vec<String>, CommandError> {
    let files = folder::list_raw_files(path, None).map_err(|_| CommandError::EmptyFolder)?;
    let names: Vec<String> = files.iter().filter_map(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).collect();
    if names.is_empty() {
        return Err(CommandError::EmptyFolder);
    }
    Ok(names)
}

/// The camera a RAW file's metadata names.
pub fn camera(raw: &Path) -> Option<String> {
    halid_raw::glance(raw).ok()?.camera
}

/// A file's metadata, its embedded thumbnail as a JPEG, and from that or
/// else its RAW data at proxy size, how even it is.
fn look_at(path: &Path) -> (RawGlance, Option<Vec<u8>>) {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let glance = halid_raw::glance(path).ok();
    let embedded = glance.as_ref().and_then(|g| g.thumbnail.as_ref());
    // The camera's own image, the negative as it saw it: no thumbnail is
    // made from the RAW data, which would need converting to be shown.
    let thumbnail = embedded.and_then(|p| halid_io::encode_jpeg(halid_io::Layout::rgb(p.width as u32, p.height as u32), &p.rgb, JPEG_QUALITY, &halid_io::Embedded::NONE).ok());
    // No embedded preview: decoded, under the decodes' budget (budget.rs).
    let image = embedded.map(linear).or_else(|| {
        let _held = DECODES.take(decode_bytes(path));
        halid_raw::decode_file(path, &DecodeOptions::proxy()).ok().map(|d| d.frame.downsample(halid_raw::GLANCE_LONG_EDGE as usize).image)
    });
    let (camera, captured) = glance.map(|g| (g.camera, g.captured)).unwrap_or_default();
    (RawGlance { name, camera, captured, unevenness: image.as_ref().and_then(unevenness) }, thumbnail)
}

/// An embedded thumbnail, sRGB-decoded to linear light.
fn linear(p: &Preview) -> RgbImage {
    let lin = |v: u8| {
        let v = v as f32 / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    RgbImage::from_vec(p.width, p.height, p.rgb.as_chunks::<3>().0.iter().map(|&[r, g, b]| [lin(r), lin(g), lin(b)]).collect())
}

/// A flat-field frame as checked (FR-LENS-03): what is wrong with it, its
/// brightest channel's peak, and the camera of the frames it was checked
/// against.
pub struct FlatReport {
    pub warnings: Vec<FlatWarning>,
    pub peak: f32,
    pub camera: Option<String>,
}

/// Check a flat-field frame (FR-LENS-03): its exposure, and with a folder,
/// the camera and size of the folder's first frame.
pub fn check_flat(flat: &Path, path: Option<&Path>) -> Result<FlatReport, CommandError> {
    let unreadable = |file: &Path, problem: FileProblem, error: &dyn std::fmt::Display| {
        log::warn!("couldn't read {} to check it: {error}", file.display());
        CommandError::Unreadable { file: file.display().to_string(), problem }
    };
    let f = analysis::load_flat(flat).map_err(|e| unreadable(flat, e.problem(), &e))?;
    let peak = f.field.stats.peak.iter().copied().fold(0.0, f32::max);
    let Some(path) = path else { return Ok(FlatReport { warnings: halid_core::flatfield::validate_exposure(&f.field), peak, camera: None }) };
    let files = folder::list_raw_files(path, Some(flat)).map_err(|_| CommandError::EmptyFolder)?;
    let first = files.first().ok_or(CommandError::EmptyFolder)?;
    let frame = halid_raw::probe_file(first).map_err(|e| unreadable(first, analysis::raw_problem(&e), &e))?;
    let scans = frame.source_info();
    let camera = format!("{} {}", scans.make, scans.model).trim().to_owned();
    Ok(FlatReport { warnings: validate_flat(&f.field, &f.meta.source_info(), &scans), peak, camera: Some(camera).filter(|c| !c.is_empty()) })
}
