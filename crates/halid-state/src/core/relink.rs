//! Offline scans and "Locate…" (FR-LIB-11).
//!
//! A scan whose folder is missing is offline: its frames can't be edited,
//! its roll's metadata can. When its folder comes back, the files the core
//! has loaded are newer than the folder's and are written back; roll
//! metadata edited meanwhile wins over the folder's copy (§9.6).
//!
//! "Locate…" points an offline scan at another folder, and the core
//! decides from what that folder holds:
//! - this scan's saved state: relinked;
//! - this scan's RAW files without saved state: relinked if the core has the
//!   scan's files loaded, which it writes there; refused otherwise, as its
//!   corrections would be lost;
//! - another scan, or other RAW files: refused, saying which.
//!
//! The other offline scans that were where it was are then looked for where
//! it is now (a drive renamed, a parent folder moved), and those found are
//! relinked too. A flat-field file kept inside a relinked folder moved with
//! it: every setup that points into the old folder points into the new one.

use std::path::{Path, PathBuf};

use halid_core::model::{RawFile, ScanFrame, ScanId};

use super::{not_found, Core, Result, ScanDocs, Tx};
use crate::contract::*;

/// Where a folder moved: the parts of its old and new paths before what
/// they end with in common (`/Volumes/A/2026/x` to `/Volumes/B/2026/x`:
/// `/Volumes/A` to `/Volumes/B`). A folder that was renamed too moved with
/// its parent.
pub(super) fn moved(old: &Path, new: &Path) -> (PathBuf, PathBuf) {
    let (a, b): (Vec<_>, Vec<_>) = (old.components().collect(), new.components().collect());
    let common = a.iter().rev().zip(b.iter().rev()).take_while(|(x, y)| x == y).count();
    let keep = |c: &[std::path::Component], n: usize| c[..c.len() - n.max(1).min(c.len())].iter().collect::<PathBuf>();
    if common == 0 {
        return (keep(&a, 1), keep(&b, 1));
    }
    (keep(&a, common), keep(&b, common))
}

impl Core {
    /// Where the other offline scans would be if they moved with `scan` to
    /// `path`: those whose last path starts where `scan`'s did, at the same
    /// place under the new one. The shell reads those folders for
    /// [`Fact::Relink`].
    pub fn relink_candidates(&self, scan: &ScanId, path: &Path) -> Vec<(ScanId, PathBuf)> {
        let Some(old) = self.folder(scan) else { return Vec::new() };
        let (from, to) = moved(&old, path);
        self.scans()
            .into_iter()
            .filter(|(s, _)| s != scan && self.offline.contains(s))
            .filter_map(|(s, p)| Some((s, to.join(p.strip_prefix(&from).ok()?))))
            .collect()
    }

    /// Whether a scan is offline.
    pub fn is_offline(&self, scan: &ScanId) -> bool {
        self.offline.contains(scan)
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

    /// Whether the core has a scan's files loaded.
    pub fn is_loaded(&self, scan: &ScanId) -> bool {
        self.docs.contains_key(scan)
    }

    /// A loaded scan's frames, with what each one's RAW file is: none for
    /// one that isn't loaded.
    pub fn frames_of(&self, scan: &ScanId) -> &[ScanFrame] {
        self.docs.get(scan).map_or(&[], |d| &d.file.scan.frames)
    }

    /// Where a loaded scan's state is kept when its folder can't take it
    /// (FR-DATA-02).
    pub fn kept_at(&self, scan: &ScanId) -> Option<&Path> {
        self.docs.get(scan).and_then(|d| d.kept_at.as_deref())
    }

    pub(super) fn relink(&mut self, scan: &ScanId, chosen: FoundFolder, others: Vec<FoundScan>, tx: &mut Tx) -> Result<Reply> {
        self.scan_entry(scan).ok_or_else(|| not_found(Thing::Scan, scan))?;
        let wrote_state = self.relink_to(scan, chosen, tx)?;
        let mut found = Vec::new();
        for other in others {
            // Only a folder with its own saved state: no guesses about RAW files.
            let theirs = matches!(&other.folder.state, FolderState::Saved { scan } if scan.file.scan.id == other.scan);
            if &other.scan != scan && self.offline.contains(&other.scan) && theirs && self.relink_to(&other.scan, other.folder, tx).is_ok() {
                found.push(other.scan);
            }
        }
        Ok(Reply::Relinked { scan: scan.clone(), others: found, wrote_state })
    }

    /// Point `scan` at `folder` if it holds this scan. Returns whether the
    /// scan's state was written there.
    fn relink_to(&mut self, scan: &ScanId, folder: FoundFolder, tx: &mut Tx) -> Result<bool> {
        let loaded = self.docs.contains_key(scan);
        let from = self.folder(scan);
        let to = folder.path.clone();
        let wrote = self.relink_state(scan, folder, loaded, tx)?;
        if let Some(from) = from {
            self.flats_follow(&from, &to, tx);
        }
        Ok(wrote)
    }

    fn relink_state(&mut self, scan: &ScanId, folder: FoundFolder, loaded: bool, tx: &mut Tx) -> Result<bool> {
        match folder.state {
            FolderState::Saved { scan: e } if &e.file.scan.id == scan => {
                self.set_folder(scan, folder.path, tx);
                if loaded {
                    self.scan_available(scan, tx);
                } else {
                    self.load(scan, e.file, e.variants, tx);
                }
                self.take_files(scan, &folder.files, tx);
                Ok(false)
            }
            FolderState::Saved { scan: e } => Err(CommandError::NotThisScan { expected: Box::new(self.brief(scan)), found: Box::new(brief_of(&e.file)) }),
            // Whose it is can't be told, and nothing is written over it (NFR-REL-02).
            FolderState::Unreadable { problem } => Err(CommandError::UnreadableState { problem }),
            FolderState::Fresh => {
                let Some(docs) = self.docs.get(scan) else { return Err(CommandError::NoSavedState { scan: scan.clone() }) };
                // Its RAW files, by name or, renamed, by what they are (FR-DATA-07).
                if !docs.file.scan.clone().reconcile(&folder.files).missing.is_empty() {
                    let found = ScanBrief { roll: None, scan: None, files: folder.files.len() as u32, scanned: None };
                    return Err(CommandError::NotThisScan { expected: Box::new(self.brief(scan)), found: Box::new(found) });
                }
                self.set_folder(scan, folder.path, tx);
                self.scan_available(scan, tx);
                self.take_files(scan, &folder.files, tx);
                Ok(true)
            }
        }
    }

    /// An offline scan's folder is there again, its files loaded: they're
    /// written back, with roll metadata edited meanwhile. Its frames are
    /// analysed again: those that couldn't be read while it was gone (an
    /// import still running, say) are read now, and the rest come from the
    /// engine's cache.
    pub(super) fn scan_available(&mut self, scan: &ScanId, tx: &mut Tx) {
        let was_offline = self.offline.remove(scan);
        if was_offline {
            tx.events.push(Event::ScanStatus { scan: scan.clone(), offline: false });
            tx.view = true;
        }
        let Some(docs) = self.docs.get(scan) else { return };
        tx.dirty.insert(DocRef::Scan { scan: scan.clone() });
        for v in &docs.variants {
            tx.dirty.insert(DocRef::Variant { scan: scan.clone(), variant: v.meta.id.clone() });
            if was_offline {
                tx.analyse(scan, &v.meta.id);
            }
        }
        self.sync_roll_copy(scan, tx);
        self.refresh_summary(scan, tx);
    }

    /// A folder moved from `from` to `to`, and the flat-field files in it
    /// with it: the scans' copies of their setups, the library's copies of
    /// those and the library's setups follow, and the scans render with
    /// them again.
    fn flats_follow(&mut self, from: &Path, to: &Path, tx: &mut Tx) {
        self.flats_moved(|f| f.strip_prefix(from).ok().map(|rest| to.join(rest)), tx);
    }

    /// Flat-field files moved, as `moved` says where each is now: every
    /// setup that uses one points to its new place (the scans' copies, the
    /// library's copies of those and the library's setups), and the scans
    /// render with them again.
    pub(super) fn flats_moved(&mut self, moved: impl Fn(&Path) -> Option<PathBuf>, tx: &mut Tx) {
        let follow = |flat: &mut Option<String>| {
            let Some(now) = flat.as_deref().and_then(|f| moved(Path::new(f))) else { return false };
            *flat = Some(now.display().to_string());
            true
        };
        let mut again = Vec::new();
        for (scan, docs) in &mut self.docs {
            if docs.file.scan.setup.as_mut().is_some_and(|s| follow(&mut s.flat_field)) {
                tx.dirty.insert(DocRef::Scan { scan: scan.clone() });
                again.push(scan.clone());
            }
        }
        for roll in &mut self.rolls {
            let mut moved = false;
            for copy in roll.scans.iter_mut().filter_map(|e| e.summary.as_mut()?.setup.as_mut()) {
                moved |= follow(&mut copy.flat_field);
            }
            if moved {
                tx.dirty.insert(DocRef::Library);
                tx.roll(&roll.meta.id);
            }
        }
        let mut moved = false;
        for setup in &mut self.setups {
            moved |= follow(&mut setup.flat_field);
        }
        if moved {
            tx.dirty.insert(DocRef::Setups);
            tx.setups = true;
        }
        for scan in again {
            self.render_scan_again(&scan, tx);
        }
    }

    fn set_folder(&mut self, scan: &ScanId, path: PathBuf, tx: &mut Tx) {
        let Some(roll) = self.rolls.iter_mut().find(|r| r.scans.iter().any(|s| &s.id == scan)) else { return };
        let entry = roll.scans.iter_mut().find(|s| &s.id == scan).expect("found above");
        if entry.path != path {
            entry.path = path;
            let id = roll.meta.id.clone();
            tx.roll(&id);
            tx.dirty.insert(DocRef::Library);
        }
    }

    /// The scan the library expects, as "Locate…" tells it apart.
    fn brief(&self, scan: &ScanId) -> ScanBrief {
        let entry = self.scan_entry(scan);
        let summary = entry.and_then(|(_, e)| e.summary.as_ref());
        let files = match self.docs.get(scan) {
            Some(d) => d.file.scan.frames.len(),
            None => summary.map_or(0, |s| s.frames.len()),
        };
        ScanBrief {
            roll: entry.map(|(r, _)| r.meta.name.clone()),
            scan: Some(scan.clone()),
            files: files as u32,
            scanned: self.docs.get(scan).and_then(|d| d.file.scan.scan_date).or(summary.and_then(|s| s.scan_date)),
        }
    }

    /// A scan's folder, looked for again (FR-LIB-11): one gone puts its
    /// scan offline; one back brings it online, its files written back when
    /// the core has them (they're newer than the folder's), or read again.
    /// The RAW files in a loaded scan's folder are matched again (FR-DATA-07):
    /// one renamed outside the app since is found, one gone shows as missing.
    pub(super) fn folder_checked(&mut self, scan: &ScanId, there: bool, files: Option<&[RawFile]>, tx: &mut Tx) {
        let Some(folder) = self.folder(scan) else { return };
        match (there, self.offline.contains(scan), self.docs.contains_key(scan)) {
            (true, true, true) => self.scan_available(scan, tx),
            (true, true, false) => tx.effects.push(Effect::ReadScan { scan: scan.clone(), folder }),
            (false, false, _) => self.gone_offline(scan, tx),
            _ => {}
        }
        if let (true, Some(files)) = (there, files) {
            self.take_files(scan, files, tx);
        }
    }

    /// A scan whose folder is gone: offline, its frames out of reach until
    /// it is back.
    pub(super) fn gone_offline(&mut self, scan: &ScanId, tx: &mut Tx) {
        if self.offline.insert(scan.clone()) {
            tx.events.push(Event::ScanStatus { scan: scan.clone(), offline: true });
            tx.view = true;
        }
    }

    /// A scan's folder is there, but its saved state can't be read
    /// (NFR-REL-02): not offline, and not opened either.
    pub(super) fn scan_unreadable(&mut self, scan: ScanId, problem: StateProblem, tx: &mut Tx) -> Result<Reply> {
        self.scan_entry(&scan).ok_or_else(|| not_found(Thing::Scan, &scan))?;
        if self.offline.remove(&scan) {
            tx.events.push(Event::ScanStatus { scan: scan.clone(), offline: false });
            tx.view = true;
        }
        if self.unreadable.get(&scan) != Some(&problem) {
            tx.events.push(Event::ScanUnreadable { scan: scan.clone(), problem: Some(problem.clone()) });
        }
        self.unreadable.insert(scan, problem);
        Ok(Reply::Done)
    }

    /// A scan's saved state reads again, or the scan is gone: the UI is told
    /// when it couldn't be read before.
    pub(super) fn readable(&mut self, scan: &ScanId, tx: &mut Tx) {
        if self.unreadable.remove(scan).is_some() {
            tx.events.push(Event::ScanUnreadable { scan: scan.clone(), problem: None });
        }
    }
}

/// The scan a folder's saved state describes.
fn brief_of(file: &halid_core::model::ScanFile) -> ScanBrief {
    ScanBrief { roll: Some(file.roll.name.clone()), scan: Some(file.scan.id.clone()), files: file.scan.frames.len() as u32, scanned: file.scan.scan_date }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `moved` from `a` to `b`, compared as paths (Windows writes them with `\`).
    fn moves(a: &str, b: &str, from: &str, to: &str) {
        assert_eq!(moved(Path::new(a), Path::new(b)), (PathBuf::from(from), PathBuf::from(to)), "{a} → {b}");
    }

    #[test]
    fn a_folder_moves_with_what_it_ends_with() {
        moves("/Volumes/A/2026/x", "/Volumes/B/2026/x", "/Volumes/A", "/Volumes/B");
        moves("/scans/2026/x", "/archive/scans/2026/x", "/", "/archive");
        // Renamed too: it moved with its parent.
        moves("/a/b/x", "/c/d/y", "/a/b", "/c/d");
        // The same place: everything is where it was.
        moves("/a/b/x", "/a/b/x", "", "");
    }
}
