//! What the shell reads of the core's state between inputs: plain
//! lookups, which change nothing.

use std::path::{Path, PathBuf};

use halid_core::model::{KeyOverride, ScanFrame, ScanId};

use super::{Core, ScanDocs};
use crate::contract::*;

impl Core {
    /// The number of the last batch: what a reply from the shell itself,
    /// which changes nothing, has caught up with.
    pub fn seq(&self) -> u64 {
        self.seq
    }

    /// Every scan in the library, with its folder: the shell checks them at
    /// start-up (FR-LIB-11).
    pub fn scans(&self) -> Vec<(ScanId, PathBuf)> {
        self.rolls.iter().flat_map(|r| r.scans.iter().map(|s| (s.id.clone(), s.path.clone()))).collect()
    }

    /// Where a scan's folder was last seen.
    pub fn folder(&self, scan: &ScanId) -> Option<PathBuf> {
        self.scan_entry(scan).map(|(_, e)| e.path.clone())
    }

    /// Whether a scan is offline.
    pub fn is_offline(&self, scan: &ScanId) -> bool {
        self.offline.contains(scan)
    }

    /// Why a scan's saved state couldn't be read when it was last read, if
    /// it couldn't (NFR-REL-02).
    pub fn unreadable(&self, scan: &ScanId) -> Option<&StateProblem> {
        self.unreadable.get(scan)
    }

    /// Whether the core has a scan's files loaded.
    pub fn is_loaded(&self, scan: &ScanId) -> bool {
        self.docs.contains_key(scan)
    }

    /// A loaded scan's frames, with what each one's RAW file is: none for
    /// one that isn't loaded.
    pub fn frames_of(&self, scan: &ScanId) -> &[ScanFrame] {
        self.docs.get(scan).map_or(&[], |d| &d.file.scan.frames)
    }

    /// The RAW file of a loaded scan's first frame.
    pub fn first_file(&self, scan: &ScanId) -> Option<&str> {
        Some(self.docs.get(scan)?.file.scan.frames.first()?.file.as_str())
    }

    /// Where a loaded scan's state is kept when its folder can't take it
    /// (FR-DATA-02).
    pub fn kept_at(&self, scan: &ScanId) -> Option<&Path> {
        self.docs.get(scan).and_then(|d| d.kept_at.as_deref())
    }

    /// The loaded scans' flat-field files, with their folders: one missing
    /// from where its setup says may be beside the scan's RAWs.
    pub fn scan_flats(&self) -> Vec<(ScanId, PathBuf, PathBuf)> {
        let flat = |d: &ScanDocs| d.file.scan.setup.as_ref()?.flat_field.as_ref().map(PathBuf::from);
        self.docs.iter().filter_map(|(id, d)| Some((id.clone(), flat(d)?, self.folder(id)?))).collect()
    }

    /// The scan open in Review and Edit.
    pub fn open_scan(&self) -> Option<&ScanId> {
        self.open.as_ref().map(|(scan, _)| scan)
    }

    /// The user's key map changes, for the shell to export.
    pub fn keymap(&self) -> &[KeyOverride] {
        &self.keymap
    }

    /// Whether an export is running or waiting: quitting asks first.
    pub fn exporting(&self) -> bool {
        self.exports.busy()
    }
}
