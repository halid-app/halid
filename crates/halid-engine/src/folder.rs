//! A folder about to be imported (FR-IMP-01, -02, -06): its RAW files in
//! frame order, the camera, the capture window, a flat-field candidate and
//! the files' embedded thumbnails, and the check of a flat-field frame
//! against it (FR-LENS-03).

use std::collections::HashMap;
use std::path::Path;

use halid_core::flatfield::{unevenness, validate_flat, FLAT_CANDIDATE_MAX_UNEVENNESS};
use halid_core::model::DateTime;
use halid_core::{FlatWarning, RgbImage};
use halid_io::folder;
use halid_raw::{DecodeOptions, Preview};
use halid_state::{CaptureWindow, CommandError, FileProblem, FolderListing};

use crate::analysis;
use crate::budget::{decode_bytes, on_threads, DECODES};
use crate::previews::JPEG_QUALITY;

/// What one file adds to the listing.
struct Seen {
    name: String,
    camera: Option<String>,
    captured: Option<DateTime>,
    /// How far it is from an even, featureless frame; `None` when unknown.
    unevenness: Option<f32>,
    /// Its embedded thumbnail as a JPEG; `None` when it has none.
    thumbnail: Option<Vec<u8>>,
}

/// A folder summed up for import.
pub struct Listed {
    pub listing: FolderListing,
    /// The files' embedded thumbnails as JPEGs, by name: what the import's
    /// folder step shows of them (FR-IMP-01). A file without one isn't here.
    pub thumbnails: HashMap<String, Vec<u8>>,
}

/// List a folder to import.
pub fn scan(path: &Path) -> Result<Listed, CommandError> {
    let files = folder::list_raw_files(path, None).map_err(|_| CommandError::EmptyFolder)?;
    if files.is_empty() {
        return Err(CommandError::EmptyFolder);
    }
    let seen: Vec<Seen> = on_threads(&files, |p| look_at(p));
    let captured: Vec<Option<DateTime>> = seen.iter().map(|s| s.captured).collect();
    let order = frame_order(&captured);
    // The camera most of the files name; on a tie, the one named first.
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for c in seen.iter().filter_map(|s| s.camera.as_deref()) {
        *counts.entry(c).or_default() += 1;
    }
    let mut camera: Option<(&str, usize)> = None;
    for c in seen.iter().filter_map(|s| s.camera.as_deref()) {
        if camera.is_none_or(|(_, most)| counts[c] > most) {
            camera = Some((c, counts[c]));
        }
    }
    let camera = camera.map(|(c, _)| c.to_owned());
    let times: Vec<DateTime> = captured.iter().flatten().copied().collect();
    let captured = times.iter().min().zip(times.iter().max()).map(|(&first, &last)| CaptureWindow { first, last });
    let flat_field = seen
        .iter()
        .filter_map(|s| s.unevenness.filter(|&u| u < FLAT_CANDIDATE_MAX_UNEVENNESS).map(|u| (u, &s.name)))
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, name)| name.clone());
    let listing = FolderListing { path: path.to_owned(), files: order.into_iter().map(|i| seen[i].name.clone()).collect(), camera, captured, flat_field, settings: None };
    let thumbnails = seen.into_iter().filter_map(|s| Some((s.name, s.thumbnail?))).collect();
    Ok(Listed { listing, thumbnails })
}

/// The frames of an import from a summary of the same folder, in its
/// order: `None` if the folder's RAW files have changed since, and it
/// needs summing up again.
pub fn frames_of(listing: FolderListing) -> Option<Vec<String>> {
    let now = folder::list_raw_files(&listing.path, None).ok()?;
    let names: std::collections::HashSet<String> = now.iter().filter_map(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).collect();
    let same = names.len() == listing.files.len() && listing.files.iter().all(|f| names.contains(f));
    same.then_some(listing.files)
}

/// The camera a RAW file's metadata names.
pub fn camera(raw: &Path) -> Option<String> {
    halid_raw::glance(raw).ok()?.camera
}

/// A file's metadata, its embedded thumbnail, and from that or else its RAW
/// data at proxy size, whether it looks like a flat-field.
fn look_at(path: &Path) -> Seen {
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
    Seen { name, camera, captured, unevenness: image.as_ref().and_then(unevenness), thumbnail }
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

/// Frame order (FR-IMP-01), as indices into files sorted by name: by name,
/// unless the camera's file counter wrapped during the roll (`DSC_9999`,
/// then `DSC_0001`). Then the capture times give the name order turned
/// round to start at a later name, and they win. Names a user chose are
/// never reordered otherwise.
fn frame_order(captured: &[Option<DateTime>]) -> Vec<usize> {
    let n = captured.len();
    let by_name: Vec<usize> = (0..n).collect();
    let Some(times) = captured.iter().copied().collect::<Option<Vec<DateTime>>>() else { return by_name };
    let mut by_time = by_name.clone();
    by_time.sort_by_key(|&i| (times[i], i));
    let wrapped = by_time.first().is_some_and(|&start| start > 0 && by_time.iter().enumerate().all(|(k, &i)| i == (start + k) % n));
    if wrapped {
        by_time
    } else {
        by_name
    }
}

/// A flat-field frame as checked (FR-LENS-03): what is wrong with it, its
/// brightest channel's peak, the camera of the frames it was checked
/// against, and its picture as a JPEG, for the import's setup step.
pub struct FlatReport {
    pub warnings: Vec<FlatWarning>,
    pub peak: f32,
    pub camera: Option<String>,
    pub picture: Option<Vec<u8>>,
}

/// Check a flat-field frame (FR-LENS-03): its exposure, and with a folder,
/// the camera and size of the folder's first frame. Its picture is made
/// from the same decode.
pub fn check_flat(flat: &Path, path: Option<&Path>) -> Result<FlatReport, CommandError> {
    let unreadable = |file: &Path, problem: FileProblem, error: &dyn std::fmt::Display| {
        log::warn!("couldn't read {} to check it: {error}", file.display());
        CommandError::Unreadable { file: file.display().to_string(), problem }
    };
    let (f, decoded) = analysis::read_flat(flat).map_err(|e| unreadable(flat, e.problem(), &e))?;
    let peak = f.field.stats.peak.iter().copied().fold(0.0, f32::max);
    let picture = crate::previews::flat_picture(&decoded, &f.meta);
    let Some(path) = path else { return Ok(FlatReport { warnings: halid_core::flatfield::validate_exposure(&f.field), peak, camera: None, picture }) };
    let files = folder::list_raw_files(path, Some(flat)).map_err(|_| CommandError::EmptyFolder)?;
    let first = files.first().ok_or(CommandError::EmptyFolder)?;
    let frame = halid_raw::probe_file(first).map_err(|e| unreadable(first, FileProblem::NotRaw, &e))?;
    let scans = frame.source_info();
    let camera = format!("{} {}", scans.make, scans.model).trim().to_owned();
    Ok(FlatReport { warnings: validate_flat(&f.field, &f.meta.source_info(), &scans), peak, camera: Some(camera).filter(|c| !c.is_empty()), picture })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(minutes: u8) -> Option<DateTime> {
        DateTime::new("2026-09-22".parse().unwrap(), 14, minutes, 0)
    }

    #[test]
    fn frames_are_in_name_order_unless_the_counter_wrapped() {
        assert_eq!(frame_order(&[at(1), at(2), at(3)]), [0, 1, 2]);
        // DSC_0001, DSC_0002, DSC_9998, DSC_9999, shot 9998 first.
        assert_eq!(frame_order(&[at(3), at(4), at(1), at(2)]), [2, 3, 0, 1]);
        // Renamed to an order of the user's: kept.
        assert_eq!(frame_order(&[at(2), at(1), at(3)]), [0, 1, 2]);
        // Without every capture time: by name.
        assert_eq!(frame_order(&[at(3), None, at(1)]), [0, 1, 2]);
        assert_eq!(frame_order(&[]), Vec::<usize>::new());
    }
}
