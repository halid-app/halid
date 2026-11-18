//! A scan: one scanning session of a roll, one folder of RAW files, one
//! frame per file (FR-VER-01, §9.6).

use serde::{Deserialize, Serialize};

use super::date::{Date, DateTime};
use super::format::Format;
use super::ids::{FrameId, ScanId};
use super::setup::ScanSetup;
use crate::geometry::ScanOptics;

/// A frame of a scan: one RAW file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ScanFrame {
    pub id: FrameId,
    /// The RAW file's name inside the scan folder.
    pub file: String,
    /// Frame number in file order, from 1.
    pub index: u32,
    /// What the file was when it was last seen: how it is found again
    /// after it's renamed (FR-DATA-07). Scans saved before M4 have none
    /// until they are next read.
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

/// What tells a RAW file apart from the others, whatever it's called: its
/// size and its EXIF capture time (FR-DATA-07).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct RawIdentity {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub size: u64,
    pub captured: Option<DateTime>,
}

/// A RAW file in a scan's folder, as the shell found it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct RawFile {
    pub name: String,
    pub identity: RawIdentity,
}

/// What [`Scan::reconcile`] found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reconciled {
    /// Frames whose file was renamed, found by its identity: the frame,
    /// and its file's old name.
    pub renamed: Vec<(FrameId, String)>,
    /// Frames whose file is gone: kept, settings and all.
    pub missing: Vec<FrameId>,
    /// Whether a frame's file name or identity changed: the scan is saved.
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
    /// A copy of that setup as it was when the scan was made or last given
    /// a setup (FR-LENS-02): its flat-field, lens, k1 and mirror
    /// are the ones the scan renders with. Editing the library's setup never changes
    /// it, and the folder still describes itself in another library
    /// (FR-LIB-12).
    #[serde(default)]
    pub setup: Option<ScanSetup>,
    /// In file order.
    pub frames: Vec<ScanFrame>,
}

/// For each frame after [`Scan::reindex`], the ID the same file had before,
/// if it was in the scan already.
pub type FrameRemap = Vec<(FrameId, Option<FrameId>)>;

impl Scan {
    /// A scan of `files`, already in frame order (FR-IMP-01).
    pub fn new(id: ScanId, files: &[String]) -> Self {
        Self {
            id,
            scan_date: None,
            scan_setup_id: None,
            setup: None,
            frames: numbered(files),
        }
    }

    /// What stage 3 takes from the scan for a roll of `format`: its copy of
    /// its setup's k1 and mirror, and the format's aspect.
    pub fn optics(&self, format: Format) -> ScanOptics {
        let setup = self.setup.as_ref();
        ScanOptics {
            k1: setup.map_or(0.0, |s| s.k1),
            mirrored: setup.is_some_and(|s| s.mirrored),
            aspect: format.aspect(),
        }
    }

    /// Find a frame by ID (`f012`), number (`12`) or file name.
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

    /// Whether the frame list matches these files, in this order.
    pub fn has_files(&self, files: &[String]) -> bool {
        self.frames.len() == files.len()
            && self
                .frames
                .iter()
                .zip(files)
                .all(|(f, name)| &f.file == name)
    }

    /// Match the frames to the RAW files now in the folder (FR-DATA-07).
    ///
    /// * A frame whose file is there by name keeps it, and records what it
    ///   is now.
    /// * One whose file is gone takes the folder's file that no frame names
    ///   and has its identity, size and capture time alike, when exactly one
    ///   does and no other frame could take it: the file was renamed.
    /// * Any other is missing: it keeps its place and settings, and shows as
    ///   missing.
    ///
    /// Files no frame takes aren't made frames.
    pub fn reconcile(&mut self, files: &[RawFile]) -> Reconciled {
        let mut out = Reconciled::default();
        let named: std::collections::HashSet<&str> =
            self.frames.iter().map(|f| f.file.as_str()).collect();
        let unnamed: Vec<&RawFile> = files
            .iter()
            .filter(|f| !named.contains(f.name.as_str()))
            .collect();
        let lost: Vec<RawIdentity> = self
            .frames
            .iter()
            .filter(|f| !files.iter().any(|r| r.name == f.file))
            .filter_map(|f| f.identity)
            .collect();
        for frame in &mut self.frames {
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

    /// Renumber the frames for the files now in the folder, in frame order.
    /// A file that was already in the scan keeps its place in the mapping,
    /// so its variants' edits can follow it ([`super::Variant::remap`]).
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
