//! A scan: one scanning session of a roll, one folder of RAW files, one
//! frame per file (FR-VER-01, §9.6).

use serde::{Deserialize, Serialize};

use super::date::Date;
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
}

impl ScanFrame {
    pub fn new(index: u32, file: impl Into<String>) -> Self {
        Self { id: FrameId::for_index(index), file: file.into(), index }
    }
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
    /// a setup (FR-LENS-02, schema v3): its flat-field, lens, k1 and mirror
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
        Self { id, scan_date: None, scan_setup_id: None, setup: None, frames: numbered(files) }
    }

    /// What stage 3 takes from the scan for a roll of `format`: its copy of
    /// its setup's k1 and mirror, and the format's aspect.
    pub fn optics(&self, format: Format) -> ScanOptics {
        let setup = self.setup.as_ref();
        ScanOptics { k1: setup.map_or(0.0, |s| s.k1), mirrored: setup.is_some_and(|s| s.mirrored), aspect: format.aspect() }
    }

    /// Find a frame by ID (`f012`), number (`12`) or file name.
    pub fn find_frame(&self, key: &str) -> Option<usize> {
        let key = key.trim();
        if let Some(i) = self.frames.iter().position(|f| f.id.as_str().eq_ignore_ascii_case(key) || f.file == key) {
            return Some(i);
        }
        let n: u32 = key.trim_start_matches(['f', 'F']).parse().ok()?;
        self.frames.iter().position(|f| f.index == n)
    }

    pub fn frame_ids(&self) -> impl Iterator<Item = &FrameId> {
        self.frames.iter().map(|f| &f.id)
    }

    /// Whether the frame list matches these files, in this order.
    pub fn has_files(&self, files: &[String]) -> bool {
        self.frames.len() == files.len() && self.frames.iter().zip(files).all(|(f, name)| &f.file == name)
    }

    /// Renumber the frames for the files now in the folder, in frame order.
    /// A file that was already in the scan keeps its place in the mapping,
    /// so its variants' edits can follow it ([`super::Variant::remap`]).
    pub fn reindex(&mut self, files: &[String]) -> FrameRemap {
        let old = std::mem::replace(&mut self.frames, numbered(files));
        self.frames.iter().map(|f| (f.id.clone(), old.iter().find(|o| o.file == f.file).map(|o| o.id.clone()))).collect()
    }
}

fn numbered(files: &[String]) -> Vec<ScanFrame> {
    files.iter().enumerate().map(|(i, f)| ScanFrame::new(i as u32 + 1, f.clone())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(names: &[&str]) -> Vec<String> {
        names.iter().map(|s| s.to_string()).collect()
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
        let ids = |v: &[(&str, Option<&str>)]| v.iter().map(|(n, o)| (FrameId::from(*n), o.map(FrameId::from))).collect::<Vec<_>>();
        assert_eq!(remap, ids(&[("f001", None), ("f002", Some("f001")), ("f003", Some("f003"))]));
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
