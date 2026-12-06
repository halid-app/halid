//! A scan: one folder of RAW files, one frame per file (FR-VER-01, §9.6).

use serde::{Deserialize, Serialize};

use super::date::{Date, DateTime};
use super::format::Format;
use super::ids::{FrameId, ScanId};
use super::setup::ScanSetup;
use crate::geometry::ScanOptics;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ScanFrame {
    pub id: FrameId,
    /// The RAW file's name, inside the scan folder.
    pub file: String,
    /// Frame number in file order, from 1.
    pub index: u32,
    /// How the file is found again after it's renamed (FR-DATA-07).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub identity: Option<RawIdentity>,
}

impl ScanFrame {
    pub fn new(index: u32, file: impl Into<String>) -> Self {
        Self {
            id: FrameId::for_index(index),
            file: file.into(),
            index,
            identity: None,
        }
    }
}

/// Tells a RAW file apart from the others, whatever it's called (FR-DATA-07).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct RawIdentity {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub size: u64,
    pub captured: Option<DateTime>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct RawFile {
    pub name: String,
    pub identity: RawIdentity,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reconciled {
    /// The frame, and its file's old name.
    pub renamed: Vec<(FrameId, String)>,
    pub missing: Vec<FrameId>,
    /// A frame's file name or identity changed, so the scan needs saving.
    pub changed: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Scan {
    pub id: ScanId,
    /// From the earliest capture time in the folder, editable (FR-LIB-05).
    #[serde(default)]
    pub scan_date: Option<Date>,
    /// The library's scan setup it was shot with (FR-IMP-06).
    #[serde(default)]
    pub scan_setup_id: Option<String>,
    /// What the scan renders with: editing the library's setup never changes it (FR-LENS-02).
    #[serde(default)]
    pub setup: Option<ScanSetup>,
    /// Loaded upside down: every frame turns a half turn (FR-GEO-12).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub upside_down: bool,
    /// In file order.
    pub frames: Vec<ScanFrame>,
}

/// Each frame after [`Scan::reindex`], and the ID the same file had before, if any.
pub type FrameRemap = Vec<(FrameId, Option<FrameId>)>;

impl Scan {
    /// `files` already in frame order (FR-IMP-01).
    pub fn new(id: ScanId, files: &[String]) -> Self {
        Self {
            id,
            scan_date: None,
            scan_setup_id: None,
            setup: None,
            upside_down: false,
            frames: numbered(files),
        }
    }

    pub fn optics(&self, format: Format) -> ScanOptics {
        let setup = self.setup.as_ref();
        ScanOptics {
            k1: setup.map_or(0.0, |s| s.k1),
            mirrored: setup.is_some_and(|s| s.mirrored),
            upside_down: self.upside_down,
            aspect: format.aspect(),
        }
    }

    pub fn find_frame(&self, key: &str) -> Option<usize> {
        let key = key.trim();
        if let Some(i) = self
            .frames
            .iter()
            .position(|f| f.id.as_str().eq_ignore_ascii_case(key) || f.file == key)
        {
            return Some(i);
        }
        let n: u32 = key.trim_start_matches(['f', 'F']).parse().ok()?;
        self.frames.iter().position(|f| f.index == n)
    }

    pub fn frame_ids(&self) -> impl Iterator<Item = &FrameId> {
        self.frames.iter().map(|f| &f.id)
    }

    pub fn frame(&self, id: &FrameId) -> Option<&ScanFrame> {
        self.frames.iter().find(|f| &f.id == id)
    }

    pub fn has_files(&self, files: &[String]) -> bool {
        self.frames.len() == files.len()
            && self
                .frames
                .iter()
                .zip(files)
                .all(|(f, name)| &f.file == name)
    }

    /// FR-DATA-07: a renamed file is taken only when exactly one fits and no other frame could.
    pub fn reconcile(&mut self, files: &[RawFile]) -> Reconciled {
        reconcile(&mut self.frames, files)
    }

    pub fn found_in(&self, files: &[RawFile]) -> bool {
        found_in(&self.frames, files)
    }

    /// A file already in the scan keeps its old ID in the mapping, so its edits follow it.
    pub fn reindex(&mut self, files: &[String]) -> FrameRemap {
        let old = std::mem::replace(&mut self.frames, numbered(files));
        self.frames
            .iter()
            .map(|f| {
                (
                    f.id.clone(),
                    old.iter().find(|o| o.file == f.file).map(|o| o.id.clone()),
                )
            })
            .collect()
    }
}

fn reconcile(frames: &mut [ScanFrame], files: &[RawFile]) -> Reconciled {
    let mut out = Reconciled::default();
    let named: std::collections::HashSet<&str> = frames.iter().map(|f| f.file.as_str()).collect();
    let unnamed: Vec<&RawFile> = files
        .iter()
        .filter(|f| !named.contains(f.name.as_str()))
        .collect();
    let lost: Vec<RawIdentity> = frames
        .iter()
        .filter(|f| !files.iter().any(|r| r.name == f.file))
        .filter_map(|f| f.identity)
        .collect();
    for frame in frames.iter_mut() {
        if let Some(file) = files.iter().find(|r| r.name == frame.file) {
            if frame.identity != Some(file.identity) {
                frame.identity = Some(file.identity);
                out.changed = true;
            }
            continue;
        }
        let Some(id) = frame.identity.filter(|id| id.captured.is_some()) else {
            out.missing.push(frame.id.clone());
            continue;
        };
        let candidates: Vec<&&RawFile> = unnamed.iter().filter(|r| r.identity == id).collect();
        let alike = lost.iter().filter(|other| **other == id).count();
        match candidates.as_slice() {
            [file] if alike == 1 => {
                out.renamed.push((
                    frame.id.clone(),
                    std::mem::replace(&mut frame.file, file.name.clone()),
                ));
                out.changed = true;
            }
            _ => out.missing.push(frame.id.clone()),
        }
    }
    out
}

/// Whether a folder's RAW files are these frames': every frame's found (FR-DATA-07), none by its name captured at another time.
pub fn found_in(frames: &[ScanFrame], files: &[RawFile]) -> bool {
    let captured = |id: Option<RawIdentity>| id.and_then(|id| id.captured);
    let another = files.iter().any(|r| {
        frames.iter().any(|f| {
            f.file == r.name
                && captured(f.identity)
                    .zip(r.identity.captured)
                    .is_some_and(|(was, is)| was != is)
        })
    });
    !another && reconcile(&mut frames.to_vec(), files).missing.is_empty()
}

fn numbered(files: &[String]) -> Vec<ScanFrame> {
    files
        .iter()
        .enumerate()
        .map(|(i, f)| ScanFrame::new(i as u32 + 1, f.clone()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(names: &[&str]) -> Vec<String> {
        names.iter().map(|s| s.to_string()).collect()
    }

    fn raw(name: &str, size: u64, second: u8) -> RawFile {
        let captured = format!("2026-09-20T10:00:{second:02}").parse().ok();
        RawFile {
            name: name.into(),
            identity: RawIdentity { size, captured },
        }
    }

    #[test]
    fn renamed_files_are_found_again_and_gone_ones_are_missing() {
        let mut scan = Scan::new("s-1".into(), &files(&["A.NEF", "B.NEF", "C.NEF", "D.NEF"]));
        let first = [
            raw("A.NEF", 10, 1),
            raw("B.NEF", 20, 2),
            raw("C.NEF", 30, 3),
            raw("D.NEF", 30, 3),
        ];
        let seen = scan.reconcile(&first);
        assert_eq!(
            (seen.changed, seen.renamed.len(), seen.missing.len()),
            (true, 0, 0),
            "identities recorded"
        );
        assert_eq!(
            scan.reconcile(&first),
            Reconciled::default(),
            "nothing changed"
        );
        // B renamed; A deleted; C and D alike, both renamed: which is which can't be told.
        let now = [
            raw("B-2.NEF", 20, 2),
            raw("x.NEF", 30, 3),
            raw("y.NEF", 30, 3),
            raw("new.NEF", 40, 4),
        ];
        let seen = scan.reconcile(&now);
        assert_eq!(seen.renamed, [(FrameId::for_index(2), "B.NEF".to_string())]);
        assert_eq!(
            seen.missing,
            [
                FrameId::for_index(1),
                FrameId::for_index(3),
                FrameId::for_index(4)
            ]
        );
        assert_eq!(scan.frames[1].file, "B-2.NEF");
        assert_eq!(scan.frames.len(), 4, "a new file isn't a frame");
        // A frame with no identity (saved before M4) can't be found by it.
        let mut old = Scan::new("s-2".into(), &files(&["A.NEF"]));
        assert_eq!(
            old.reconcile(&[raw("A2.NEF", 10, 1)]).missing,
            [FrameId::for_index(1)]
        );
    }

    #[test]
    fn a_folder_is_a_scans_when_every_frame_is_found_there() {
        let mut scan = Scan::new("s-1".into(), &files(&["A.NEF", "B.NEF"]));
        scan.reconcile(&[raw("A.NEF", 10, 1), raw("B.NEF", 20, 2)]);
        assert!(scan.found_in(&[raw("A.NEF", 10, 1), raw("B.NEF", 20, 2)]));
        assert!(
            scan.found_in(&[
                raw("A.NEF", 11, 1),
                raw("B2.NEF", 20, 2),
                raw("C.NEF", 5, 3)
            ]),
            "edited in place, renamed, one more"
        );
        assert!(!scan.found_in(&[raw("A.NEF", 10, 1)]), "one gone");
        assert!(
            !scan.found_in(&[raw("IMG_1.CR3", 15, 5), raw("IMG_2.CR3", 25, 6)]),
            "another roll's"
        );
        assert!(
            !scan.found_in(&[raw("A.NEF", 12, 7), raw("B.NEF", 22, 8)]),
            "the same names, captured at other times: another roll's"
        );
        // Saved before M4, no identity: by name.
        let old = Scan::new("s-2".into(), &files(&["A.NEF"]));
        assert!(old.found_in(&[raw("A.NEF", 12, 7)]));
        assert!(!old.found_in(&[raw("A2.NEF", 12, 7)]));
        assert!(Scan::new("s-3".into(), &[]).found_in(&[]));
    }

    #[test]
    fn frame_lookup() {
        let names: Vec<String> = (1..=36).map(|i| format!("DSC_{i:04}.NEF")).collect();
        let scan = Scan::new("s-1".into(), &names);
        assert_eq!(scan.frames[11].id.as_str(), "f012");
        assert_eq!(scan.find_frame("f012"), Some(11));
        assert_eq!(scan.find_frame("F012"), Some(11));
        assert_eq!(scan.find_frame("12"), Some(11));
        assert_eq!(scan.find_frame("DSC_0012.NEF"), Some(11));
        assert_eq!(scan.find_frame("f099"), None);
    }

    #[test]
    fn reindex_follows_files() {
        let mut scan = Scan::new("s-1".into(), &files(&["a.nef", "b.nef", "c.nef"]));
        assert!(scan.has_files(&files(&["a.nef", "b.nef", "c.nef"])));
        // b.nef was deleted and a0.nef added before a.nef.
        let remap = scan.reindex(&files(&["a0.nef", "a.nef", "c.nef"]));
        let ids = |v: &[(&str, Option<&str>)]| {
            v.iter()
                .map(|(n, o)| (FrameId::from(*n), o.map(FrameId::from)))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            remap,
            ids(&[
                ("f001", None),
                ("f002", Some("f001")),
                ("f003", Some("f003"))
            ])
        );
        assert_eq!(scan.frames[1].file, "a.nef");
        assert_eq!(scan.frames[1].index, 2);
    }

    #[test]
    fn stored_keys_match_the_spec() {
        let mut scan = Scan::new("s-a41b77".into(), &files(&["DSC_0012.NEF"]));
        scan.scan_date = Some("2026-09-02".parse().unwrap());
        scan.scan_setup_id = Some("macro100-1to1-panel".into());
        let json = serde_json::to_string(&scan).unwrap();
        assert_eq!(
            json,
            r#"{"id":"s-a41b77","scanDate":"2026-09-02","scanSetupId":"macro100-1to1-panel","setup":null,"frames":[{"id":"f001","file":"DSC_0012.NEF","index":1}]}"#
        );
    }
}
