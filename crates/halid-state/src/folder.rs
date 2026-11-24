//! A folder about to be imported, summed up from what the shell read of its
//! RAW files (FR-IMP-01, -02, -06, -10): the files in frame order, the
//! camera, the capture window, a flat-field candidate and whether the frames
//! were exposed differently; and the folders beside it, to step through.

use std::collections::HashMap;
use std::path::PathBuf;

use halid_core::flatfield::FLAT_CANDIDATE_MAX_UNEVENNESS;
use halid_core::model::{name_order, DateTime, Exposure};

use crate::{
    CaptureWindow, ExposureRange, FolderListing, FoundSettings, Neighbour, RawGlance, Span,
};

/// How far apart two captures' settings can be, in stops, and still be the
/// same: half a camera's smallest step, ⅓ stop. Every step counts, and EXIF's
/// rounding never does: it writes 1/320 s for 2^(-25/3) s, 1/323, and f/7.1
/// for 2^(17/6), 7.13, each about 0.01 stops off.
const SAME_EXPOSURE_STOPS: f32 = 1.0 / 6.0;

/// A folder to import, from each of its RAW files at a glance, the
/// settings it already has, as what importing it asks (FR-IMP-09), and its
/// parent's folders. One without RAW files was refused before it was read
/// ([`crate::Fact::FolderFound`]).
pub fn listing(
    path: PathBuf,
    mut files: Vec<RawGlance>,
    settings: Option<FoundSettings>,
    beside: Vec<Neighbour>,
) -> FolderListing {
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
    let captured = times
        .iter()
        .min()
        .zip(times.iter().max())
        .map(|(&first, &last)| CaptureWindow { first, last });
    // The most even file, if it is even enough: a frame of film, with its
    // picture, rebate and holder edges, is far from it.
    let flat_field = files
        .iter()
        .filter_map(|f| {
            f.unevenness
                .filter(|&u| u < FLAT_CANDIDATE_MAX_UNEVENNESS)
                .map(|u| (u, &f.name))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, name)| name.clone());
    let varied_exposure = varied_exposure(
        files
            .iter()
            .filter(|f| flat_field.as_ref() != Some(&f.name))
            .filter_map(|f| f.exposure.as_ref()),
    );
    turn_if_wrapped(&mut files, |f| f.captured);
    FolderListing {
        path,
        files: files.into_iter().map(|f| f.name).collect(),
        camera,
        scan_date: captured.map(|c| c.first.date()),
        captured,
        flat_field,
        varied_exposure,
        answers: settings
            .as_ref()
            .map(FoundSettings::answers)
            .unwrap_or_default(),
        set_aside_as: settings
            .as_ref()
            .and_then(FoundSettings::set_aside_as)
            .map(str::to_owned),
        settings,
        beside: neighbours(beside),
    }
}

/// How the frames were exposed, when the scanning camera exposed them
/// differently (FR-IMP-10), as it does when it chooses the exposure. The
/// flat-field is left out: it's shot at an exposure of its own on purpose.
/// Each of a frame's settings is compared with the roll's, the frames'
/// median, and they differ when more than one frame is off it. One alone is
/// a test shot, or a flat-field not taken for one: only it comes out
/// lighter or darker, and the roll's base, also the frames' median, holds.
fn varied_exposure<'a>(frames: impl Iterator<Item = &'a Exposure>) -> Option<ExposureRange> {
    let frames: Vec<&Exposure> = frames.collect();
    let stops: Vec<[Option<f32>; 3]> = frames.iter().map(|e| e.stops()).collect();
    let roll: [Option<f32>; 3] =
        std::array::from_fn(|i| median(stops.iter().filter_map(|s| s[i]).collect()));
    let off = |s: &[Option<f32>; 3]| {
        s.iter().zip(&roll).any(|(s, roll)| {
            s.zip(*roll)
                .is_some_and(|(s, roll)| (s - roll).abs() > SAME_EXPOSURE_STOPS)
        })
    };
    if stops.iter().filter(|s| off(s)).count() < 2 {
        return None;
    }
    Some(ExposureRange {
        time: span(frames.iter().map(|e| e.time))?,
        aperture: span(frames.iter().filter_map(|e| e.aperture)),
        iso: span(frames.iter().filter_map(|e| e.iso.map(|iso| iso as f32))),
    })
}

/// The middle value, or the upper of the middle two; none of none.
fn median(mut values: Vec<f32>) -> Option<f32> {
    values.sort_by(f32::total_cmp);
    values.get(values.len() / 2).copied()
}

/// The least and the most of `values`; none of none.
fn span(values: impl Iterator<Item = f32>) -> Option<Span> {
    values.fold(None, |s: Option<Span>, v| {
        Some(s.map_or(Span { least: v, most: v }, |s| Span {
            least: s.least.min(v),
            most: s.most.max(v),
        }))
    })
}

/// The folders to step through from one to import: those that hold RAW
/// files, as rolls do, by name, whatever its case. A hidden one isn't a roll.
fn neighbours(mut folders: Vec<Neighbour>) -> Vec<Neighbour> {
    let name = |f: &Neighbour| {
        f.path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    };
    folders.retain(|f| f.files > 0 && !name(f).starts_with('.'));
    folders.sort_by_cached_key(|f| name_order(&name(f)));
    folders
}

/// Files in frame order (FR-IMP-01): by name, unless the camera's file
/// counter wrapped during the roll (`DSC_9999`, then `DSC_0001`). Then the
/// capture times give the name order turned round to start at a later
/// name, and they win. Names a user chose are never reordered otherwise.
pub fn in_frame_order<T>(
    files: &mut [T],
    name: impl Fn(&T) -> &str,
    captured: impl Fn(&T) -> Option<DateTime>,
) {
    by_name(files, name);
    turn_if_wrapped(files, captured);
}

/// By name, whatever its case.
fn by_name<T>(files: &mut [T], name: impl Fn(&T) -> &str) {
    files.sort_by_cached_key(|f| name_order(name(f)));
}

/// Files in name order, turned round to start where the capture times say
/// when the counter wrapped. Without every capture time, as they are.
fn turn_if_wrapped<T>(files: &mut [T], captured: impl Fn(&T) -> Option<DateTime>) {
    let Some(times) = files
        .iter()
        .map(captured)
        .collect::<Option<Vec<DateTime>>>()
    else {
        return;
    };
    let n = times.len();
    let mut by_time: Vec<usize> = (0..n).collect();
    by_time.sort_by_key(|&i| (times[i], i));
    let start = by_time.first().copied().unwrap_or(0);
    if start > 0
        && by_time
            .iter()
            .enumerate()
            .all(|(k, &i)| i == (start + k) % n)
    {
        files.rotate_left(start);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(minutes: u8) -> Option<DateTime> {
        DateTime::new("2026-09-22".parse().unwrap(), 14, minutes, 0)
    }

    fn glance(
        name: &str,
        camera: Option<&str>,
        captured: Option<DateTime>,
        unevenness: Option<f32>,
    ) -> RawGlance {
        RawGlance {
            name: name.into(),
            camera: camera.map(Into::into),
            captured,
            exposure: None,
            unevenness,
        }
    }

    /// A frame scanned at 1/`per` s and f/`f`, at ISO 200; the flat-field
    /// if `flat`.
    fn exposed(name: &str, per: f32, f: f32, flat: bool) -> RawGlance {
        let exposure = Exposure {
            time: 1.0 / per,
            aperture: Some(f),
            iso: Some(200),
        };
        RawGlance {
            exposure: Some(exposure),
            ..glance(name, None, None, Some(if flat { 0.01 } else { 0.2 }))
        }
    }

    fn varied(files: Vec<RawGlance>) -> Option<ExposureRange> {
        listing("/scans/roll".into(), files, None, vec![]).varied_exposure
    }

    /// Files named in order, shot at these minutes.
    fn order(files: &[(&str, Option<DateTime>)]) -> Vec<String> {
        let mut files = files.to_vec();
        in_frame_order(&mut files, |f| f.0, |f| f.1);
        files.into_iter().map(|f| f.0.to_owned()).collect()
    }

    #[test]
    fn frames_are_in_name_order_unless_the_counter_wrapped() {
        assert_eq!(
            order(&[("c", at(3)), ("a", at(1)), ("b", at(2))]),
            ["a", "b", "c"]
        );
        // DSC_0001, DSC_0002, DSC_9998, DSC_9999, shot 9998 first.
        assert_eq!(
            order(&[
                ("DSC_0001", at(3)),
                ("DSC_0002", at(4)),
                ("DSC_9998", at(1)),
                ("DSC_9999", at(2))
            ]),
            ["DSC_9998", "DSC_9999", "DSC_0001", "DSC_0002"]
        );
        // Renamed to an order of the user's: kept.
        assert_eq!(
            order(&[("a", at(2)), ("b", at(1)), ("c", at(3))]),
            ["a", "b", "c"]
        );
        // Without every capture time: by name.
        assert_eq!(
            order(&[("a", at(3)), ("b", None), ("c", at(1))]),
            ["a", "b", "c"]
        );
        // Whatever the case of the names.
        assert_eq!(
            order(&[("dsc_0002", None), ("DSC_0001", None), ("DSC_0010", None)]),
            ["DSC_0001", "dsc_0002", "DSC_0010"]
        );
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
        let l = listing("/scans/roll".into(), files, None, vec![]);
        assert_eq!(
            l.files,
            [
                "DSC_0001.NEF",
                "DSC_0002.NEF",
                "DSC_0003.NEF",
                "DSC_0004.NEF"
            ]
        );
        assert_eq!(
            l.camera.as_deref(),
            Some("Nikon Z 6II"),
            "the camera most of them name"
        );
        assert_eq!(
            l.captured,
            Some(CaptureWindow {
                first: at(1).unwrap(),
                last: at(3).unwrap()
            })
        );
        assert_eq!(
            l.flat_field.as_deref(),
            Some("DSC_0001.NEF"),
            "the most even, of those even enough"
        );
    }

    #[test]
    fn a_tie_of_cameras_is_the_one_named_first_and_nothing_uneven_is_a_flat() {
        let files = vec![
            glance("b.NEF", Some("Z 6II"), None, Some(0.5)),
            glance("a.NEF", Some("D850"), None, Some(0.04)),
        ];
        let l = listing("/scans/roll".into(), files, None, vec![]);
        assert_eq!(l.camera.as_deref(), Some("D850"));
        assert_eq!(l.captured, None);
        assert_eq!(l.flat_field, None);
    }

    #[test]
    fn a_wrapped_counter_orders_the_listing_by_capture_time() {
        let files = vec![
            glance("DSC_0001.NEF", None, at(3), None),
            glance("DSC_9998.NEF", None, at(1), None),
            glance("DSC_9999.NEF", None, at(2), None),
        ];
        let l = listing("/scans/roll".into(), files, None, vec![]);
        assert_eq!(l.files, ["DSC_9998.NEF", "DSC_9999.NEF", "DSC_0001.NEF"]);
    }

    #[test]
    fn frames_exposed_differently_are_told_the_flat_field_left_out() {
        // The Fomapan roll of #292, scanned in aperture priority: its flat
        // at 1/800 s and f/9, its frames from 1/500 to 1/200 s at f/5 to 7.1.
        let mut roll = vec![exposed("_1122422.RW2", 800.0, 9.0, true)];
        roll.extend(
            [
                (400.0, 7.1),
                (320.0, 5.6),
                (500.0, 7.1),
                (400.0, 6.3),
                (250.0, 5.0),
                (200.0, 5.0),
            ]
            .iter()
            .enumerate()
            .map(|(i, &(per, f))| exposed(&format!("_11224{:02}.RW2", 23 + i), per, f, false)),
        );
        let range = varied(roll).expect("exposed differently");
        assert!(
            (range.time.least - 1.0 / 500.0).abs() < 1e-6
                && (range.time.most - 1.0 / 200.0).abs() < 1e-6,
            "{range:?}"
        );
        assert_eq!(
            range.aperture,
            Some(Span {
                least: 5.0,
                most: 7.1
            }),
            "the flat-field's f/9 left out"
        );
        assert_eq!(
            range.iso,
            Some(Span {
                least: 200.0,
                most: 200.0
            })
        );

        // The Portra 400 roll, at a fixed exposure: its flat at 1/640 s.
        let mut fixed = vec![exposed("_1122980.RW2", 640.0, 5.6, true)];
        fixed.extend(
            (1..=6).map(|i| exposed(&format!("_11229{:02}.RW2", 80 + i), 320.0, 5.6, false)),
        );
        assert_eq!(varied(fixed.clone()), None);
        // EXIF's rounding: 1/320 s written as 10/3200, f/5.6 as 2^(5/2).
        fixed[3].exposure = Some(Exposure {
            time: 10.0 / 3200.0,
            aperture: Some(2f32.powf(2.5)),
            iso: Some(200),
        });
        assert_eq!(varied(fixed.clone()), None);
        // A third of a stop is a step. One frame alone at another exposure
        // is a test shot; two, and the roll was exposed differently.
        fixed[2].exposure = Some(Exposure {
            time: 1.0 / 400.0,
            ..fixed[2].exposure.unwrap()
        });
        assert_eq!(varied(fixed.clone()), None);
        fixed[4].exposure = Some(Exposure {
            aperture: Some(6.3),
            ..fixed[4].exposure.unwrap()
        });
        assert_eq!(
            varied(fixed.clone()).map(|r| r.aperture),
            Some(Some(Span {
                least: 5.6,
                most: 6.3
            }))
        );
    }

    #[test]
    fn exposures_are_compared_by_the_settings_the_files_record() {
        let frame = |name: &str, time: f32, aperture: Option<f32>, iso: Option<u32>| RawGlance {
            exposure: Some(Exposure {
                time,
                aperture,
                iso,
            }),
            ..glance(name, None, None, None)
        };
        // A manual lens: no f-number, the camera choosing the time.
        let manual_lens = vec![
            frame("a", 1.0 / 250.0, None, Some(100)),
            frame("b", 1.0 / 125.0, None, Some(100)),
            frame("c", 1.0 / 60.0, None, Some(100)),
        ];
        assert_eq!(
            varied(manual_lens).map(|r| (r.aperture, r.iso)),
            Some((
                None,
                Some(Span {
                    least: 100.0,
                    most: 100.0
                })
            ))
        );
        // Auto ISO: the time and aperture fixed.
        let auto_iso = vec![
            frame("a", 0.01, Some(8.0), Some(100)),
            frame("b", 0.01, Some(8.0), Some(400)),
            frame("c", 0.01, Some(8.0), Some(200)),
        ];
        assert_eq!(
            varied(auto_iso).and_then(|r| r.iso),
            Some(Span {
                least: 100.0,
                most: 400.0
            })
        );
        // A frame without an ISO speed is compared on the rest.
        let some_iso = vec![
            frame("a", 0.01, Some(8.0), Some(100)),
            frame("b", 0.01, Some(8.0), None),
            frame("c", 0.01, Some(8.0), Some(100)),
        ];
        assert_eq!(varied(some_iso), None);
        // Files without an exposure say nothing.
        assert_eq!(
            varied(vec![
                glance("a", None, None, None),
                glance("b", None, None, None)
            ]),
            None
        );
    }

    #[test]
    fn the_folders_beside_are_those_with_raw_files_by_name() {
        let near = |name: &str, files: u32| Neighbour {
            path: PathBuf::from("/scans").join(name),
            files,
        };
        let beside = vec![
            near("roll", 4),
            near("Exports", 0),
            near("2026-10 portra", 24),
            near(".Trash", 3),
            near("2026-09 ektar", 36),
            near("archive", 1),
        ];
        let l = listing(
            "/scans/roll".into(),
            vec![glance("a.NEF", None, None, None)],
            None,
            beside,
        );
        assert_eq!(
            l.beside,
            [
                near("2026-09 ektar", 36),
                near("2026-10 portra", 24),
                near("archive", 1),
                near("roll", 4)
            ]
        );
    }
}
