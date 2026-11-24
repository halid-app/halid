//! The scan-setup library (FR-LENS-02) and the flat-field files (FR-LENS-03).
//!
//! A setup in the library is a template: each scan keeps its own copy of
//! the setup it was made with, so editing or deleting a setup never changes
//! a scan. "Change setup…" copies another one into a scan and renders it
//! again. A scan whose setup was edited since asks, when it's opened,
//! whether to take the edit or keep its copy. The setups are kept with the
//! last used first.
//!
//! The shell checks every flat-field file a setup or a scan uses, once
//! ([`Effect::CheckFlats`]): whether it's there, then how it's exposed. A
//! scan's analyses and renders wait for the first, so none starts with a
//! file that's gone; a scan whose flat-field file is missing renders without
//! it until "Locate…" points its copy to where the file is now.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use halid_core::model::{saved_file_name, ScanId, ScanSetup};

use super::{not_found, Core, Result, Tx};
use crate::contract::*;
use crate::names::{self, tidy};

impl Core {
    /// The library's setups, in order, with how each has been used.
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

    /// The flat-field files checked so far, in path order.
    pub(super) fn flat_checks(&self) -> Vec<FlatCheck> {
        self.flats
            .iter()
            .map(|(flat, state)| FlatCheck {
                flat: flat.clone(),
                state: state.clone(),
            })
            .collect()
    }

    /// Whether a flat-field file is missing, as far as the shell has said.
    pub(super) fn flat_missing(&self, flat: &std::path::Path) -> bool {
        self.flats.get(flat) == Some(&FlatState::Missing)
    }

    /// Whether the shell has yet to say if a scan's flat-field file is
    /// there: its analyses and renders wait until it has.
    pub(super) fn awaits_flat(&self, scan: &ScanId) -> bool {
        self.docs
            .get(scan)
            .and_then(|d| d.flat_field())
            .is_some_and(|f| !self.flats.contains_key(&f))
    }

    /// Every flat-field file in use: the shell looks at them again when it
    /// looks for the scans' folders (FR-LIB-11, FR-LENS-03), as they can
    /// move or go too.
    pub(crate) fn flats_in_use(&self) -> Vec<PathBuf> {
        self.flat_files().into_iter().collect()
    }

    /// Every flat-field file a setup or a scan's copy uses.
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

    /// Have the shell look for the loaded scans' flat-field files beside
    /// their RAW files, by the same name, in case they moved with the
    /// folder (FR-LENS-03).
    pub(super) fn find_flats(&self, tx: &mut Tx) {
        let flats: Vec<FlatBeside> = self
            .docs
            .iter()
            .filter_map(|(scan, d)| {
                let flat = d.flat_field()?;
                let beside = self
                    .folder(scan)?
                    .join(saved_file_name(&flat.to_string_lossy()));
                (beside != flat).then(|| FlatBeside {
                    scan: scan.clone(),
                    flat,
                    beside,
                })
            })
            .collect();
        if !flats.is_empty() {
            tx.effects.push(Effect::FindFlats { flats });
        }
    }

    /// Ask the shell about the flat-field files it hasn't checked yet.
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

    /// The shell checked flat-field files: the UI hears of what's new. A
    /// loaded scan whose file went missing, or came back, renders again; a
    /// scan waiting to hear of its file renders now (see [`Core::finish`]).
    pub(super) fn flats_checked(&mut self, flats: Vec<FlatCheck>, tx: &mut Tx) {
        let mut news = false;
        let mut changed = BTreeSet::new();
        for FlatCheck { flat, state } in flats {
            self.checking.remove(&flat);
            // Found there again, a file keeps the exposure it was checked
            // with until it's checked again.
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

    /// Every variant of a scan analysed and rendered again, and its summary
    /// refreshed: the scan is new to the library, or what every frame is
    /// made from changed (its files, its setup, its format), and with it
    /// every frame's look or layout, whether or not the analysis finds a new
    /// base or levels (a mirror doesn't).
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

    /// The setups changed: saved, and the UI told.
    pub(super) fn setups_changed(&mut self, tx: &mut Tx) {
        tx.dirty.insert(DocRef::Setups);
    }

    /// A new setup, last (it hasn't been used), its name made unique.
    pub(super) fn create_setup(&mut self, name: &str, tx: &mut Tx) -> Result<Reply> {
        let base = names::given(name)?;
        let name = names::numbered(&base, |n| self.setups.iter().any(|s| s.name == n));
        let setup = ScanSetup::new(&name, None, &mut *self.ids);
        self.setups.push(setup.clone());
        self.setups_changed(tx);
        Ok(Reply::Setup { setup })
    }

    /// A setup's fields. Its scans keep their copies.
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

    /// A setup's flat-field, checked by the UI first (FR-LENS-03).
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

    /// A setup gone from the library; its scans keep their copies.
    pub(super) fn delete_setup(&mut self, id: &str, tx: &mut Tx) -> Result<Reply> {
        let i = self.setup_index(id)?;
        self.setups.remove(i);
        self.setups_changed(tx);
        Ok(Reply::Done)
    }

    /// "Change setup…": a copy of the setup into the scan, which renders
    /// again with its flat-field, k1 and mirror. A frame flipped by hand
    /// looks as it did when the mirror changes: it was put right by hand.
    /// The setup becomes the last used. Without `apply`, nothing changes:
    /// the reply says how it would render the scan differently.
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
            self.turn_frames(scan, |e| e.geometry.flip, tx);
        }
        let docs = self.docs.get_mut(scan).expect("checked above");
        docs.file.scan.scan_setup_id = Some(setup.id.clone());
        docs.file.scan.setup = Some(setup);
        tx.dirty.insert(DocRef::Scan { scan: scan.clone() });
        self.render_scan_again(scan, tx);
        Ok(Reply::SetupChanges { changes })
    }

    /// The scan's setup as the library has it, when it was edited since the
    /// scan took it or kept its own over it, and renders differently: what
    /// an opened scan asks about (FR-LENS-02). An offline scan can't render
    /// with it, so it isn't asked.
    pub(super) fn newer_setup(&self, scan: &ScanId) -> Option<NewerSetup> {
        let file = &self.docs.get(scan)?.file.scan;
        let setup = self
            .setups
            .iter()
            .find(|s| Some(&s.id) == file.scan_setup_id.as_ref())?;
        let copy = file.setup.clone().unwrap_or_default();
        let changes = rig_changes(&copy, setup);
        (setup.edits > copy.edits && !changes.is_empty() && !self.offline.contains(scan)).then(
            || NewerSetup {
                setup: setup.id.clone(),
                name: setup.name.clone(),
                changes,
            },
        )
    }

    /// The scan keeps its copy of its setup over the setup as edited since:
    /// it isn't asked again until the next edit.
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

    /// "Locate…": the scan's copy of its setup points to where its flat-field
    /// file is now, and the scan renders with it again; so does everything
    /// else that used that file where it was (other scans' copies, the
    /// library's setups), and the library keeps where it is for the scans
    /// read later.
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

    /// The file a setup names `was` is at `now` on this computer, and so is
    /// the file anything was located to `was` from.
    fn flat_located(&mut self, was: String, now: String, tx: &mut Tx) {
        for to in self.located_flats.values_mut().filter(|to| **to == was) {
            to.clone_from(&now);
        }
        // Back where it was named.
        self.located_flats.remove(&now);
        self.located_flats.insert(was, now);
        tx.dirty.insert(DocRef::Library);
    }

    /// What a new setup is called when the import names none (FR-IMP-06):
    /// after the camera the listed folder's files name, "Nikon Z 6II
    /// setup", or else "Scan setup".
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

    /// The setup an import asks for (FR-IMP-06): the setup of that name, its
    /// flat-field replaced by a new one the import brings (the newest of the
    /// rig it stands for), and its mirror by the side the import says the
    /// film faced (FR-GEO-03); or a new setup. Either way it becomes the last
    /// used, first in the list. The scan's copy has the import's flat, or
    /// none. A draft with no name, no flat and no mirror is no setup; with
    /// no name, one of them makes one named [`Core::new_setup_name`].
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
        // The side is the rig's, unlike the flat: a change of it is an edit
        // that the scans made before ask about (FR-LENS-02).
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

/// How `setup` renders differently from `copy`: its flat-field, k1 and
/// mirror. Its name, lens and magnification render nothing.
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
