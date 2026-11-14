//! A folder about to be imported, summed up from what the shell read of its
//! RAW files (FR-IMP-01, -02, -06): the files in frame order, the camera,
//! the capture window and a flat-field candidate; and the folders beside
//! it, to step through.

use std::collections::HashMap;
use std::path::PathBuf;

use halid_core::flatfield::FLAT_CANDIDATE_MAX_UNEVENNESS;
use halid_core::model::DateTime;

use crate::{CaptureWindow, CommandError, FolderListing, FolderSettings, Neighbour, RawGlance};

/// A folder to import, from each of its RAW files at a glance, the
/// settings it already has and its parent's folders. One without RAW files
/// can't be imported.
pub fn listing(path: PathBuf, mut files: Vec<RawGlance>, settings: Option<FolderSettings>, beside: Vec<Neighbour>) -> Result<FolderListing, CommandError> {
    if files.is_empty() {
        return Err(CommandError::EmptyFolder);
    }
    by_name(&mut files, |f| &f.name);
    // The camera most of the files name; on a tie, the one named first.
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for c in files.iter().filter_map(|f| f.camera.as_deref()) {
        *counts.entry(c).or_default() += 1;
    }
    let mut camera: Option<(&str, usize)> = None;
    for c in files.iter().filter_map(|f| f.camera.as_deref()) {
        if camera.is_none_or(|(_, most)| counts[c] > most) {
            camera = Some((c, counts[c]));
        }
    }
    let camera = camera.map(|(c, _)| c.to_owned());
    let times: Vec<DateTime> = files.iter().filter_map(|f| f.captured).collect();
    let captured = times.iter().min().zip(times.iter().max()).map(|(&first, &last)| CaptureWindow { first, last });
    // The most even file, if it is even enough: a frame of film, with its
    // picture, rebate and holder edges, is far from it.
    let flat_field = files
        .iter()
        .filter_map(|f| f.unevenness.filter(|&u| u < FLAT_CANDIDATE_MAX_UNEVENNESS).map(|u| (u, &f.name)))
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, name)| name.clone());
    turn_if_wrapped(&mut files, |f| f.captured);
    Ok(FolderListing { path, files: files.into_iter().map(|f| f.name).collect(), camera, captured, flat_field, settings, beside: neighbours(beside) })
}

/// The folders to step through from one to import: those that hold RAW
/// files, as rolls do, by name, whatever its case. A hidden one isn't a roll.
fn neighbours(mut folders: Vec<Neighbour>) -> Vec<Neighbour> {
    let name = |f: &Neighbour| f.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    folders.retain(|f| f.files > 0 && !name(f).starts_with('.'));
    folders.sort_by_cached_key(|f| name(f).to_lowercase());
    folders
}

/// Files in frame order (FR-IMP-01): by name, unless the camera's file
/// counter wrapped during the roll (`DSC_9999`, then `DSC_0001`). Then the
/// capture times give the name order turned round to start at a later
/// name, and they win. Names a user chose are never reordered otherwise.
pub fn in_frame_order<T>(files: &mut [T], name: impl Fn(&T) -> &str, captured: impl Fn(&T) -> Option<DateTime>) {
    by_name(files, name);
    turn_if_wrapped(files, captured);
}

/// By name, whatever its case.
fn by_name<T>(files: &mut [T], name: impl Fn(&T) -> &str) {
    files.sort_by_cached_key(|f| name(f).to_lowercase());
}

/// Files in name order, turned round to start where the capture times say
/// when the counter wrapped. Without every capture time, as they are.
fn turn_if_wrapped<T>(files: &mut [T], captured: impl Fn(&T) -> Option<DateTime>) {
    let Some(times) = files.iter().map(captured).collect::<Option<Vec<DateTime>>>() else { return };
    let n = times.len();
    let mut by_time: Vec<usize> = (0..n).collect();
    by_time.sort_by_key(|&i| (times[i], i));
    let start = by_time.first().copied().unwrap_or(0);
    if start > 0 && by_time.iter().enumerate().all(|(k, &i)| i == (start + k) % n) {
        files.rotate_left(start);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(minutes: u8) -> Option<DateTime> {
        DateTime::new("2026-09-22".parse().unwrap(), 14, minutes, 0)
    }

    fn glance(name: &str, camera: Option<&str>, captured: Option<DateTime>, unevenness: Option<f32>) -> RawGlance {
        RawGlance { name: name.into(), camera: camera.map(Into::into), captured, unevenness }
    }

    /// Files named in order, shot at these minutes.
    fn order(files: &[(&str, Option<DateTime>)]) -> Vec<String> {
        let mut files = files.to_vec();
        in_frame_order(&mut files, |f| f.0, |f| f.1);
        files.into_iter().map(|f| f.0.to_owned()).collect()
    }

    #[test]
    fn frames_are_in_name_order_unless_the_counter_wrapped() {
        assert_eq!(order(&[("c", at(3)), ("a", at(1)), ("b", at(2))]), ["a", "b", "c"]);
        // DSC_0001, DSC_0002, DSC_9998, DSC_9999, shot 9998 first.
        assert_eq!(order(&[("DSC_0001", at(3)), ("DSC_0002", at(4)), ("DSC_9998", at(1)), ("DSC_9999", at(2))]), ["DSC_9998", "DSC_9999", "DSC_0001", "DSC_0002"]);
        // Renamed to an order of the user's: kept.
        assert_eq!(order(&[("a", at(2)), ("b", at(1)), ("c", at(3))]), ["a", "b", "c"]);
        // Without every capture time: by name.
        assert_eq!(order(&[("a", at(3)), ("b", None), ("c", at(1))]), ["a", "b", "c"]);
        // Whatever the case of the names.
        assert_eq!(order(&[("dsc_0002", None), ("DSC_0001", None), ("DSC_0010", None)]), ["DSC_0001", "dsc_0002", "DSC_0010"]);
        assert_eq!(order(&[]), Vec::<String>::new());
    }

    #[test]
    fn a_folder_is_summed_up_its_flat_field_found() {
        let files = vec![
            glance("DSC_0003.NEF", Some("Nikon Z 6II"), at(3), Some(0.2)),
            glance("DSC_0001.NEF", Some("Nikon Z 6II"), at(1), Some(0.01)),
            glance("DSC_0002.NEF", Some("Nikon D850"), at(2), Some(0.02)),
            glance("DSC_0004.NEF", None, None, None),
        ];
        let l = listing("/scans/roll".into(), files, None, vec![]).unwrap();
        assert_eq!(l.files, ["DSC_0001.NEF", "DSC_0002.NEF", "DSC_0003.NEF", "DSC_0004.NEF"]);
        assert_eq!(l.camera.as_deref(), Some("Nikon Z 6II"), "the camera most of them name");
        assert_eq!(l.captured, Some(CaptureWindow { first: at(1).unwrap(), last: at(3).unwrap() }));
        assert_eq!(l.flat_field.as_deref(), Some("DSC_0001.NEF"), "the most even, of those even enough");
    }

    #[test]
    fn a_tie_of_cameras_is_the_one_named_first_and_nothing_uneven_is_a_flat() {
        let files = vec![glance("b.NEF", Some("Z 6II"), None, Some(0.5)), glance("a.NEF", Some("D850"), None, Some(0.04))];
        let l = listing("/scans/roll".into(), files, None, vec![]).unwrap();
        assert_eq!(l.camera.as_deref(), Some("D850"));
        assert_eq!(l.captured, None);
        assert_eq!(l.flat_field, None);
    }

    #[test]
    fn a_wrapped_counter_orders_the_listing_by_capture_time() {
        let files = vec![glance("DSC_0001.NEF", None, at(3), None), glance("DSC_9998.NEF", None, at(1), None), glance("DSC_9999.NEF", None, at(2), None)];
        let l = listing("/scans/roll".into(), files, None, vec![]).unwrap();
        assert_eq!(l.files, ["DSC_9998.NEF", "DSC_9999.NEF", "DSC_0001.NEF"]);
    }

    #[test]
    fn the_folders_beside_are_those_with_raw_files_by_name() {
        let near = |name: &str, files: u32| Neighbour { path: PathBuf::from("/scans").join(name), files };
        let beside = vec![near("roll", 4), near("Exports", 0), near("2026-10 portra", 24), near(".Trash", 3), near("2026-09 ektar", 36), near("archive", 1)];
        let l = listing("/scans/roll".into(), vec![glance("a.NEF", None, None, None)], None, beside).unwrap();
        assert_eq!(l.beside, [near("2026-09 ektar", 36), near("2026-10 portra", 24), near("archive", 1), near("roll", 4)]);
    }

    #[test]
    fn a_folder_without_raw_files_is_refused() {
        assert_eq!(listing("/scans/empty".into(), vec![], None, vec![]), Err(CommandError::EmptyFolder));
    }
}
