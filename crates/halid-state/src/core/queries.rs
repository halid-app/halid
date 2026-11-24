//! Plain lookups of the core's state, which change nothing.

use std::path::PathBuf;

use halid_core::model::ScanId;

use super::Core;

impl Core {
    /// Every scan in the library, with its folder.
    pub(crate) fn scans(&self) -> Vec<(ScanId, PathBuf)> {
        self.rolls
            .iter()
            .flat_map(|r| r.scans.iter().map(|s| (s.id.clone(), s.path.clone())))
            .collect()
    }

    /// Where a scan's folder was last seen.
    pub(crate) fn folder(&self, scan: &ScanId) -> Option<PathBuf> {
        self.scan_entry(scan).map(|(_, e)| e.path.clone())
    }

    /// The RAW file of a loaded scan's first frame.
    pub(crate) fn first_file(&self, scan: &ScanId) -> Option<&str> {
        Some(self.docs.get(scan)?.file.scan.frames.first()?.file.as_str())
    }
}
