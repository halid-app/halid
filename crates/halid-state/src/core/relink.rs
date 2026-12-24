//! Offline scans and "Locate…" (FR-LIB-11): what a folder holds decides whether it relinks.

use std::path::{Path, PathBuf};

use halid_core::model::ScanId;

use super::{not_found, Core, FolderLook, Result, Tx};
use crate::contract::*;

/// The parts before a common end: `/Volumes/A/x`, `/Volumes/B/x` give `/Volumes/A`, `/Volumes/B`.
pub(super) fn moved(old: &Path, new: &Path) -> (PathBuf, PathBuf) {
    let (a, b): (Vec<_>, Vec<_>) = (old.components().collect(), new.components().collect());
    let common = a
        .iter()
        .rev()
        .zip(b.iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    let keep = |c: &[std::path::Component], n: usize| {
        c[..c.len() - n.max(1).min(c.len())]
            .iter()
            .collect::<PathBuf>()
    };
    if common == 0 {
        return (keep(&a, 1), keep(&b, 1));
    }
    (keep(&a, common), keep(&b, common))
}

impl Core {
    /// Other offline scans that moved with `scan`, if they did: a drive renamed, a parent moved.
    pub(crate) fn relink_candidates(&self, scan: &ScanId, path: &Path) -> Vec<(ScanId, PathBuf)> {
        let Some(old) = self.folder(scan) else {
            return Vec::new();
        };
        let (from, to) = moved(&old, path);
        self.scans()
            .into_iter()
            .filter(|(s, _)| s != scan && self.offline.contains_key(s))
            .filter_map(|(s, p)| Some((s, to.join(p.strip_prefix(&from).ok()?))))
            .collect()
    }

    pub(super) fn relink(
        &mut self,
        scan: &ScanId,
        chosen: FoundFolder,
        others: Vec<FoundScan>,
        tx: &mut Tx,
    ) -> Result<Reply> {
        self.scan_entry(scan)
            .ok_or_else(|| not_found(Thing::Scan, scan))?;
        let wrote_state = self.relink_to(scan, chosen, tx)?;
        let mut found = Vec::new();
        for other in others {
            // Only a folder with its own saved state: no guesses about RAW files.
            let theirs = matches!(&other.folder.state, FolderState::Saved { scan } if scan.file.scan.id == other.scan);
            if &other.scan != scan
                && self.offline.contains_key(&other.scan)
                && theirs
                && self.relink_to(&other.scan, other.folder, tx).is_ok()
            {
                found.push(other.scan);
            }
        }
        Ok(Reply::Relinked {
            scan: scan.clone(),
            others: found,
            wrote_state,
        })
    }

    /// Whether the scan's state was written there.
    pub(super) fn relink_to(
        &mut self,
        scan: &ScanId,
        folder: FoundFolder,
        tx: &mut Tx,
    ) -> Result<bool> {
        let loaded = self.docs.contains_key(scan);
        let from = self.folder(scan);
        let to = folder.path.clone();
        let wrote = self.relink_state(scan, folder, loaded, tx)?;
        if let Some(from) = from {
            self.flats_follow(&from, &to, tx);
        }
        Ok(wrote)
    }

    fn relink_state(
        &mut self,
        scan: &ScanId,
        folder: FoundFolder,
        loaded: bool,
        tx: &mut Tx,
    ) -> Result<bool> {
        let saved = match folder.state {
            FolderState::Saved { scan } => Some(*scan),
            FolderState::Fresh if loaded => None,
            FolderState::Fresh => return Err(CommandError::NoSavedState { scan: scan.clone() }),
            // Whose it is can't be told, and nothing is written over it (NFR-REL-02).
            FolderState::Unreadable { problem } => {
                return Err(CommandError::UnreadableState { problem })
            }
        };
        let holds = saved.as_ref().map(|e| &e.file.scan.id);
        if !self.is_its_folder(scan, holds, Some(&folder.files)) {
            let found = saved.as_ref().map_or(
                ScanBrief {
                    roll: None,
                    scan: None,
                    files: folder.files.len() as u32,
                    scanned: None,
                },
                |e| ScanBrief::of(&e.file),
            );
            return Err(CommandError::NotThisScan {
                expected: Box::new(self.brief(scan)),
                found: Box::new(found),
            });
        }
        self.set_folder(scan, folder.path, tx);
        let wrote = saved.is_none();
        match saved {
            Some(e) if !loaded => self.load(scan, e.file, e.variants, e.stamps, tx),
            _ => self.scan_available(scan, tx),
        }
        self.take_files(scan, &folder.files, tx);
        Ok(wrote)
    }

    /// Still this scan's folder (FR-LIB-11): the state it holds names it, or with none, its RAW files are the scan's.
    pub(super) fn is_its_folder(
        &self,
        scan: &ScanId,
        holds: Option<&ScanId>,
        files: Option<&[RawFile]>,
    ) -> bool {
        match (holds, files) {
            (Some(holder), _) => holder == scan,
            (None, Some(files)) => self
                .docs
                .get(scan)
                .is_some_and(|d| d.file.scan.found_in(files)),
            // Not listed: a scan not read yet, which reading decides.
            (None, None) => true,
        }
    }

    /// Files loaded meanwhile are newer than the folder's, so they're written back.
    pub(super) fn scan_available(&mut self, scan: &ScanId, tx: &mut Tx) {
        let was_offline = self.set_online(scan, tx);
        let Some(docs) = self.docs.get(scan) else {
            return;
        };
        tx.dirty.insert(DocRef::Scan { scan: scan.clone() });
        for v in &docs.variants {
            tx.dirty.insert(DocRef::Variant {
                scan: scan.clone(),
                variant: v.meta.id.clone(),
            });
            if was_offline {
                tx.analyse(scan, &v.meta.id);
            }
        }
        self.sync_roll_copy(scan, tx);
        self.refresh_summary(scan, tx);
    }

    fn flats_follow(&mut self, from: &Path, to: &Path, tx: &mut Tx) {
        self.flats_moved(|f| f.strip_prefix(from).ok().map(|rest| to.join(rest)), tx);
    }

    pub(super) fn flats_moved(&mut self, moved: impl Fn(&Path) -> Option<PathBuf>, tx: &mut Tx) {
        let follow = |flat: &mut Option<String>| {
            let Some(now) = flat.as_deref().and_then(|f| moved(Path::new(f))) else {
                return false;
            };
            *flat = Some(now.display().to_string());
            true
        };
        let mut again = Vec::new();
        for (scan, docs) in &mut self.docs {
            if docs
                .file
                .scan
                .setup
                .as_mut()
                .is_some_and(|s| follow(&mut s.flat_field))
            {
                tx.dirty.insert(DocRef::Scan { scan: scan.clone() });
                again.push(scan.clone());
            }
        }
        for roll in &mut self.rolls {
            let mut moved = false;
            for copy in roll
                .scans
                .iter_mut()
                .filter_map(|e| e.summary.as_mut()?.setup.as_mut())
            {
                moved |= follow(&mut copy.flat_field);
            }
            if moved {
                tx.roll(&roll.meta.id);
            }
        }
        let mut moved = false;
        for setup in &mut self.setups {
            moved |= follow(&mut setup.flat_field);
        }
        if moved {
            self.setups_changed(tx);
        }
        for scan in again {
            self.render_scan_again(&scan, tx);
        }
    }

    fn set_folder(&mut self, scan: &ScanId, path: PathBuf, tx: &mut Tx) {
        let Some((roll, entry)) = self.entry_mut(scan) else {
            return;
        };
        if entry.path != path {
            entry.path = path;
            tx.roll(&roll);
        }
    }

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
            scanned: self
                .docs
                .get(scan)
                .and_then(|d| d.file.scan.scan_date)
                .or(summary.and_then(|s| s.scan_date)),
        }
    }

    /// At start-up and on focus (FR-LIB-11); one look at a time ([`FolderLook`]).
    pub(super) fn check_folders(&mut self, tx: &mut Tx) {
        if self.folder_look != FolderLook::Idle {
            self.folder_look = FolderLook::Again;
            return;
        }
        self.folder_look = FolderLook::UnderWay;
        let folders = self
            .scans()
            .into_iter()
            .map(|(scan, folder)| FolderToCheck {
                frames: self.docs.get(&scan).map(|d| d.file.scan.frames.clone()),
                scan,
                folder,
            })
            .collect();
        tx.effects.push(Effect::CheckFolders { folders });
    }

    /// A folder that isn't this scan's any more is gone for it, and nothing is written there.
    pub(super) fn folder_checked(&mut self, check: FolderCheck, tx: &mut Tx) {
        let FolderCheck {
            scan,
            folder: looked,
            gone,
            holds,
            files,
        } = check;
        let Some(folder) = self.folder(&scan).filter(|f| *f == looked) else {
            return;
        };
        let there = gone.is_none() && self.is_its_folder(&scan, holds.as_ref(), files.as_deref());
        match (
            there,
            self.offline.contains_key(&scan),
            self.docs.contains_key(&scan),
        ) {
            (true, true, true) => self.scan_available(&scan, tx),
            (true, true, false) => tx.effects.push(Effect::ReadScan {
                unreadable: self.unreadable.get(&scan).cloned(),
                scan: scan.clone(),
                folder,
            }),
            // Again when offline already: where it went may have changed.
            (false, _, _) => self.set_offline(&scan, gone, tx),
            _ => {}
        }
        if let (true, Some(files)) = (there, files) {
            self.take_files(&scan, &files, tx);
        }
    }

    pub(super) fn save_again(&self, tx: &mut Tx) {
        let scans: Vec<ScanId> = self
            .scans()
            .into_iter()
            .map(|(scan, _)| scan)
            .filter(|scan| !self.offline.contains_key(scan))
            .collect();
        tx.effects.push(Effect::SaveAgain { scans });
    }

    /// Whether that's news; the UI is told when it is.
    /// Offline, with the topmost folder of its path that's gone while its folder isn't there; the view follows a new one.
    pub(super) fn set_offline(&mut self, scan: &ScanId, gone: Option<PathBuf>, tx: &mut Tx) {
        let was = self.offline.insert(scan.clone(), gone.clone());
        if was.is_none() {
            tx.events.push(Event::ScanStatus {
                scan: scan.clone(),
                offline: true,
            });
        }
        if was != Some(gone) {
            tx.view = true;
        }
    }

    /// Whether that's news; the UI is told when it is.
    pub(super) fn set_online(&mut self, scan: &ScanId, tx: &mut Tx) -> bool {
        let news = self.offline.remove(scan).is_some();
        if news {
            tx.events.push(Event::ScanStatus {
                scan: scan.clone(),
                offline: false,
            });
            tx.view = true;
        }
        news
    }

    /// Its folder is there but its state can't be read (NFR-REL-02): not offline, not opened.
    pub(super) fn scan_unreadable(
        &mut self,
        scan: ScanId,
        problem: StateProblem,
        tx: &mut Tx,
    ) -> Result<Reply> {
        self.scan_entry(&scan)
            .ok_or_else(|| not_found(Thing::Scan, &scan))?;
        self.set_online(&scan, tx);
        if self.unreadable.get(&scan) != Some(&problem) {
            tx.events.push(Event::ScanUnreadable {
                scan: scan.clone(),
                problem: Some(problem.clone()),
            });
        }
        self.unreadable.insert(scan, problem);
        Ok(Reply::Done)
    }

    pub(super) fn readable(&mut self, scan: &ScanId, tx: &mut Tx) {
        if self.unreadable.remove(scan).is_some() {
            tx.events.push(Event::ScanUnreadable {
                scan: scan.clone(),
                problem: None,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Compared as paths: Windows writes them with `\`.
    fn moves(a: &str, b: &str, from: &str, to: &str) {
        assert_eq!(
            moved(Path::new(a), Path::new(b)),
            (PathBuf::from(from), PathBuf::from(to)),
            "{a} → {b}"
        );
    }

    #[test]
    fn a_folder_moves_with_what_it_ends_with() {
        moves(
            "/Volumes/A/2026/x",
            "/Volumes/B/2026/x",
            "/Volumes/A",
            "/Volumes/B",
        );
        moves("/scans/2026/x", "/archive/scans/2026/x", "/", "/archive");
        // Renamed too: it moved with its parent.
        moves("/a/b/x", "/c/d/y", "/a/b", "/c/d");
        // The same place: everything is where it was.
        moves("/a/b/x", "/a/b/x", "", "");
    }
}
