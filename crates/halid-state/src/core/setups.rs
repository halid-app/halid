//! Scan setups (FR-LENS-02) and flat-field files (FR-LENS-03); each scan keeps its own copy.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use halid_core::model::{ScanId, ScanSetup};

use super::{not_found, Core, Result, Tx};
use crate::contract::*;
use crate::names::{self, tidy};

impl Core {
    pub(super) fn setup_views(&self) -> Vec<SetupView> {
        self.setups
            .iter()
            .map(|s| {
                let scans: Vec<_> = self
                    .rolls
                    .iter()
                    .flat_map(|r| &r.scans)
                    .filter(|e| {
                        e.summary.as_ref().and_then(|x| x.scan_setup_id.as_deref())
                            == Some(s.id.as_str())
                    })
                    .collect();
                let newest = scans
                    .iter()
                    .max_by_key(|e| e.summary.as_ref().and_then(|x| x.scan_date));
                SetupView {
                    setup: s.clone(),
                    scans: scans.len() as u32,
                    last_used: newest.and_then(|e| e.summary.as_ref()?.scan_date),
                    folder: newest.map(|e| e.path.clone()),
                }
            })
            .collect()
    }

    pub(super) fn flat_checks(&self) -> Vec<FlatCheck> {
        self.flats
            .iter()
            .map(|(flat, state)| FlatCheck {
                flat: flat.clone(),
                state: state.clone(),
            })
            .collect()
    }

    pub(super) fn flat_missing(&self, flat: &std::path::Path) -> bool {
        self.flats.get(flat) == Some(&FlatState::Missing)
    }

    /// A scan's analyses and renders wait until the shell says its flat-field file is there.
    pub(super) fn awaits_flat(&self, scan: &ScanId) -> bool {
        self.docs
            .get(scan)
            .and_then(|d| d.flat_field())
            .is_some_and(|f| !self.flats.contains_key(&f))
    }

    /// The shell looks at them again with the scans' folders, as they can move or go too.
    pub(crate) fn flats_in_use(&self) -> Vec<PathBuf> {
        self.flat_files().into_iter().collect()
    }

    fn flat_files(&self) -> BTreeSet<PathBuf> {
        let copies = self
            .rolls
            .iter()
            .flat_map(|r| &r.scans)
            .filter_map(|e| e.summary.as_ref()?.setup.as_ref());
        let loaded = self
            .docs
            .values()
            .filter_map(|d| d.file.scan.setup.as_ref());
        self.setups
            .iter()
            .chain(copies)
            .chain(loaded)
            .filter_map(|s| s.flat_field.as_ref().map(PathBuf::from))
            .collect()
    }

    /// In case they moved with the folder, or the share is mounted elsewhere here (FR-LENS-03).
    pub(super) fn find_flats(&self, tx: &mut Tx) {
        let flats: Vec<FlatGuess> = self
            .docs
            .iter()
            .filter_map(|(scan, d)| {
                let flat = d.flat_field()?;
                let folder = self.folder(scan)?;
                let places: Vec<PathBuf> =
                    flat_places(&flat.to_string_lossy(), &folder.to_string_lossy())
                        .into_iter()
                        .filter(|p| *p != flat)
                        .collect();
                (!places.is_empty()).then(|| FlatGuess {
                    scan: scan.clone(),
                    flat,
                    places,
                })
            })
            .collect();
        if !flats.is_empty() {
            tx.effects.push(Effect::FindFlats { flats });
        }
    }

    pub(super) fn check_new_flats(&mut self, tx: &mut Tx) {
        let new: Vec<PathBuf> = self
            .flat_files()
            .into_iter()
            .filter(|f| !self.flats.contains_key(f) && !self.checking.contains(f))
            .collect();
        if !new.is_empty() {
            self.checking.extend(new.iter().cloned());
            tx.effects.push(Effect::CheckFlats { flats: new });
        }
    }

    pub(super) fn flats_checked(&mut self, flats: Vec<FlatCheck>, tx: &mut Tx) {
        let mut news = false;
        let mut changed = BTreeSet::new();
        for FlatCheck { flat, state } in flats {
            self.checking.remove(&flat);
            // A file found there again keeps its checked exposure until it's checked again.
            if state == FlatState::Found
                && matches!(
                    self.flats.get(&flat),
                    Some(FlatState::Ok | FlatState::Warned { .. })
                )
            {
                continue;
            }
            let was = self.flat_missing(&flat);
            if self.flats.get(&flat) != Some(&state) {
                self.flats.insert(flat.clone(), state);
                news = true;
                if was != self.flat_missing(&flat) {
                    changed.insert(flat);
                }
            }
        }
        if news {
            tx.events.push(Event::Flats {
                flats: self.flat_checks(),
            });
        }
        let affected: Vec<ScanId> = self
            .docs
            .iter()
            .filter(|(_, d)| d.flat_field().is_some_and(|f| changed.contains(&f)))
            .map(|(id, _)| id.clone())
            .collect();
        for scan in affected {
            self.render_scan_again(&scan, tx);
        }
    }

    /// Renders whether or not the analysis finds a new base or levels: a mirror doesn't.
    pub(super) fn render_scan_again(&mut self, scan: &ScanId, tx: &mut Tx) {
        let variants: Vec<_> = self
            .docs
            .get(scan)
            .map(|d| d.variants.iter().map(|v| v.meta.id.clone()).collect())
            .unwrap_or_default();
        for v in &variants {
            tx.analyse(scan, v);
            self.render_all(scan, v, tx);
        }
        self.refresh_summary(scan, tx);
    }

    fn setup_index(&self, id: &str) -> Result<usize> {
        self.setups
            .iter()
            .position(|s| s.id == id)
            .ok_or_else(|| not_found(Thing::Setup, id))
    }

    pub(super) fn setups_changed(&mut self, tx: &mut Tx) {
        tx.dirty.insert(DocRef::Setups);
    }

    /// A new setup goes last, as it hasn't been used.
    pub(super) fn create_setup(&mut self, name: &str, tx: &mut Tx) -> Result<Reply> {
        let base = names::given(name)?;
        let name = names::numbered(&base, |n| self.setups.iter().any(|s| s.name == n));
        let setup = ScanSetup::new(&name, None, &mut *self.ids);
        self.setups.push(setup.clone());
        self.setups_changed(tx);
        Ok(Reply::Setup { setup })
    }

    pub(super) fn update_setup(
        &mut self,
        id: &str,
        patch: SetupPatch,
        tx: &mut Tx,
    ) -> Result<Reply> {
        let i = self.setup_index(id)?;
        let mut s = self.setups[i].clone();
        if let Some(name) = patch.name {
            let name = names::given(&name)?;
            if self.setups.iter().any(|o| o.id != id && o.name == name) {
                return Err(CommandError::NameTaken { name });
            }
            s.name = name;
        }
        if let Some(lens) = patch.lens {
            s.lens = Some(tidy(&lens)).filter(|l| !l.is_empty());
        }
        if let Some(m) = patch.magnification {
            s.magnification = (m > 0.0).then_some(m);
        }
        if let Some(k1) = patch.k1 {
            s.k1 = k1;
        }
        if let Some(mirrored) = patch.mirrored {
            s.mirrored = mirrored;
        }
        if !rig_changes(&self.setups[i], &s).is_empty() {
            s.edits += 1;
        }
        if s != self.setups[i] {
            self.setups[i] = s;
            self.setups_changed(tx);
        }
        Ok(Reply::Done)
    }

    /// Checked by the UI first (FR-LENS-03).
    pub(super) fn set_setup_flat(
        &mut self,
        id: &str,
        flat: Option<PathBuf>,
        tx: &mut Tx,
    ) -> Result<Reply> {
        let i = self.setup_index(id)?;
        let flat = flat.map(|f| f.display().to_string());
        if self.setups[i].flat_field != flat {
            self.setups[i].flat_field = flat;
            self.setups[i].edits += 1;
            self.setups_changed(tx);
        }
        Ok(Reply::Done)
    }

    pub(super) fn delete_setup(&mut self, id: &str, tx: &mut Tx) -> Result<Reply> {
        let i = self.setup_index(id)?;
        self.setups.remove(i);
        self.setups_changed(tx);
        Ok(Reply::Done)
    }

    /// A frame flipped by hand keeps its look; without `apply`, the reply says what would change.
    pub(super) fn set_scan_setup(
        &mut self,
        scan: &ScanId,
        id: &str,
        apply: bool,
        tx: &mut Tx,
    ) -> Result<Reply> {
        let i = self.setup_index(id)?;
        let copy = self.docs(scan)?.file.scan.setup.clone().unwrap_or_default();
        let changes = rig_changes(&copy, &self.setups[i]);
        if !apply {
            return Ok(Reply::SetupChanges { changes });
        }
        let setup = self.setups.remove(i);
        self.setups.insert(0, setup.clone());
        self.setups_changed(tx);
        let docs = self.docs.get_mut(scan).expect("checked above");
        if docs.file.scan.setup.as_ref() == Some(&setup)
            && docs.file.scan.scan_setup_id.as_deref() == Some(id)
        {
            return Ok(Reply::SetupChanges { changes });
        }
        if docs.file.scan.setup.as_ref().is_some_and(|s| s.mirrored) != setup.mirrored {
            self.turn_frames(scan, |e| e.geometry.flip, super::edit::flip, tx);
        }
        let docs = self.docs.get_mut(scan).expect("checked above");
        docs.file.scan.scan_setup_id = Some(setup.id.clone());
        docs.file.scan.setup = Some(setup);
        tx.dirty.insert(DocRef::Scan { scan: scan.clone() });
        self.render_scan_again(scan, tx);
        Ok(Reply::SetupChanges { changes })
    }

    /// What an opened scan asks about (FR-LENS-02); not an offline one, which can't render it.
    pub(super) fn newer_setup(&self, scan: &ScanId) -> Option<NewerSetup> {
        let file = &self.docs.get(scan)?.file.scan;
        let setup = self
            .setups
            .iter()
            .find(|s| Some(&s.id) == file.scan_setup_id.as_ref())?;
        let copy = file.setup.clone().unwrap_or_default();
        let changes = rig_changes(&copy, setup);
        (setup.edits > copy.edits && !changes.is_empty() && !self.offline.contains_key(scan)).then(
            || NewerSetup {
                setup: setup.id.clone(),
                name: setup.name.clone(),
                changes,
            },
        )
    }

    /// It isn't asked again until the next edit.
    pub(super) fn keep_scan_setup(&mut self, scan: &ScanId, tx: &mut Tx) -> Result<Reply> {
        let file = &self.docs(scan)?.file.scan;
        let id = file
            .scan_setup_id
            .clone()
            .ok_or_else(|| not_found(Thing::Setup, format!("{scan}'s setup")))?;
        let edits = self.setups[self.setup_index(&id)?].edits;
        let copy = self
            .docs
            .get_mut(scan)
            .expect("checked above")
            .file
            .scan
            .setup
            .get_or_insert_with(ScanSetup::default);
        if copy.edits < edits {
            copy.edits = edits;
            tx.dirty.insert(DocRef::Scan { scan: scan.clone() });
            self.refresh_summary(scan, tx);
        }
        Ok(Reply::Done)
    }

    /// Everything that used the file where it was follows, and scans read later find it too.
    pub(super) fn relink_flat(
        &mut self,
        scan: &ScanId,
        flat: PathBuf,
        tx: &mut Tx,
    ) -> Result<Reply> {
        let docs = self
            .docs
            .get_mut(scan)
            .ok_or_else(|| CommandError::NotLoaded { scan: scan.clone() })?;
        let Some(setup) = docs.file.scan.setup.as_mut() else {
            return Err(not_found(Thing::Setup, format!("{scan}'s setup")));
        };
        let now = flat.display().to_string();
        if setup.flat_field.as_deref() == Some(now.as_str()) {
            return Ok(Reply::Done);
        }
        let was = setup.flat_field.replace(now.clone());
        tx.dirty.insert(DocRef::Scan { scan: scan.clone() });
        self.render_scan_again(scan, tx);
        if let Some(was) = was {
            self.flats_moved(|f| (f == Path::new(&was)).then(|| flat.clone()), tx);
            self.flat_located(was, now, tx);
        }
        Ok(Reply::Done)
    }

    /// The file named `was` is at `now` on this computer, and so is anything located to `was`.
    fn flat_located(&mut self, was: String, now: String, tx: &mut Tx) {
        for to in self.located_flats.values_mut().filter(|to| **to == was) {
            to.clone_from(&now);
        }
        // Back where it was named.
        self.located_flats.remove(&now);
        self.located_flats.insert(was, now);
        tx.dirty.insert(DocRef::Library);
    }

    /// After the listed folder's camera, "Nikon Z 6II setup", or else "Scan setup" (FR-IMP-06).
    pub(super) fn new_setup_name(&self) -> String {
        match self
            .folder
            .listing
            .as_ref()
            .and_then(|l| l.camera.as_deref())
        {
            Some(camera) => tidy(&format!("{camera} setup")),
            None => "Scan setup".to_owned(),
        }
    }

    /// The named setup, with the import's flat and film side, or a new one (FR-IMP-06).
    pub(super) fn use_setup(&mut self, draft: SetupDraft, tx: &mut Tx) -> Option<ScanSetup> {
        let flat = draft.flat.map(|p| p.display().to_string());
        let name = match tidy(&draft.name) {
            n if !n.is_empty() => n,
            _ if flat.is_some() || draft.mirrored == Some(true) => self.new_setup_name(),
            _ => return None,
        };
        let found = self.setups.iter().position(|s| s.name == name);
        let mut setup = match found {
            Some(i) => self.setups.remove(i),
            None => ScanSetup::new(&name, flat.clone(), &mut *self.ids),
        };
        let was = setup.clone();
        if flat.is_some() {
            setup.flat_field = flat.clone();
        }
        // The side is the rig's, unlike the flat: earlier scans ask about a change (FR-LENS-02).
        if let Some(mirrored) = draft.mirrored.filter(|&m| m != setup.mirrored) {
            setup.mirrored = mirrored;
            setup.edits += u32::from(found.is_some());
        }
        self.setups.insert(0, setup.clone());
        if found != Some(0) || setup != was {
            self.setups_changed(tx);
        }
        Some(ScanSetup {
            flat_field: flat,
            ..setup
        })
    }
}

/// Beside the RAWs, then under each folder above them that the saved path names too, nearest first.
fn flat_places(flat: &str, folder: &str) -> Vec<PathBuf> {
    // Split by hand: `Path` takes another computer's path for one name.
    let mut dirs: Vec<&str> = flat.split(['/', '\\']).filter(|p| !p.is_empty()).collect();
    let Some(name) = dirs.pop() else {
        return Vec::new();
    };
    let folder = folder.trim_end_matches(['/', '\\']);
    let sep = folder
        .rfind(['/', '\\'])
        .map_or(std::path::MAIN_SEPARATOR, |i| {
            char::from(folder.as_bytes()[i])
        });
    let mut places = vec![format!("{folder}{sep}{name}")];
    let mut above = folder;
    while let Some((up, dir)) = above.rsplit_once(['/', '\\']) {
        if let Some(i) = dirs.iter().rposition(|d| *d == dir) {
            let mut place = above.to_owned();
            for part in dirs[i + 1..].iter().chain([&name]) {
                place.push(sep);
                place.push_str(part);
            }
            if !places.contains(&place) {
                places.push(place);
            }
        }
        above = up;
    }
    places.into_iter().map(PathBuf::from).collect()
}

/// Its name, lens and magnification render nothing, so they aren't changes.
fn rig_changes(copy: &ScanSetup, setup: &ScanSetup) -> Vec<SetupChange> {
    let mut changes = Vec::new();
    if setup.mirrored != copy.mirrored {
        changes.push(SetupChange::Mirrored {
            now: setup.mirrored,
        });
    }
    if setup.flat_field != copy.flat_field {
        changes.push(SetupChange::FlatField {
            now: setup.flat_field.clone(),
        });
    }
    if setup.k1 != copy.k1 {
        changes.push(SetupChange::Distortion);
    }
    changes
}

#[cfg(test)]
mod tests {
    use super::flat_places;
    use std::path::PathBuf;

    fn places(flat: &str, folder: &str) -> Vec<PathBuf> {
        flat_places(flat, folder)
    }

    #[test]
    fn a_windows_flat_in_a_sibling_folder_is_guessed_from_a_mac_folder() {
        assert_eq!(
            places(
                r"Z:\Photos\2026\2026-12-03\negatives\1\_1000001.RW2",
                "/Volumes/Archive/Photos/2026/2026-12-03/negatives/2"
            ),
            [
                "/Volumes/Archive/Photos/2026/2026-12-03/negatives/2/_1000001.RW2",
                "/Volumes/Archive/Photos/2026/2026-12-03/negatives/1/_1000001.RW2",
            ]
            .map(PathBuf::from)
        );
    }

    #[test]
    fn a_mac_flat_in_a_sibling_folder_is_guessed_from_a_windows_folder() {
        assert_eq!(
            places(
                "/Volumes/Archive/Photos/2026/2026-12-03/negatives/1/_1000001.RW2",
                r"Z:\Photos\2026\2026-12-03\negatives\2"
            ),
            [
                r"Z:\Photos\2026\2026-12-03\negatives\2\_1000001.RW2",
                r"Z:\Photos\2026\2026-12-03\negatives\1\_1000001.RW2",
            ]
            .map(PathBuf::from)
        );
    }

    #[test]
    fn a_flat_in_a_parent_folder_or_under_one_is_guessed_nearest_first() {
        assert_eq!(
            places(
                r"Z:\Photos\2026\flat.RW2",
                "/mnt/nas/Photos/2026/negatives/2"
            ),
            [
                "/mnt/nas/Photos/2026/negatives/2/flat.RW2",
                "/mnt/nas/Photos/2026/flat.RW2",
            ]
            .map(PathBuf::from)
        );
        assert_eq!(
            places(r"Z:\Photos\flats\flat.RW2", "/mnt/nas/Photos/2026/2"),
            [
                "/mnt/nas/Photos/2026/2/flat.RW2",
                "/mnt/nas/Photos/flats/flat.RW2"
            ]
            .map(PathBuf::from)
        );
    }

    #[test]
    fn a_flat_on_a_share_with_no_folder_names_in_common_is_looked_for_only_beside_the_raws() {
        assert_eq!(
            places(
                r"Y:\Flats\Nikon\flat.NEF",
                "/Volumes/Archive/Photos/negatives/2"
            ),
            [PathBuf::from(
                "/Volumes/Archive/Photos/negatives/2/flat.NEF"
            )]
        );
        assert_eq!(places("", "/scans/a"), Vec::<PathBuf>::new());
    }
}
