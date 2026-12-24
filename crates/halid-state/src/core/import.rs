//! Importing a folder (FR-IMP-01…06, -09), and taking a scan's files as the shell read them.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use halid_core::model::{
    Date, FilmType, Format, FrameId, Pick, RawFile, Recipe, RollEntry, RollId, RollMeta, Scan,
    ScanEntry, ScanFile, ScanId, ScanSetup, ScanSummary, Variant, VariantId, VariantMeta,
};

use super::{
    not_found, Aside, Core, FlatAsked, FolderRead, Importing, Result, ScanDocs, Stage, Tx,
};
use crate::contract::*;
use crate::names;

impl Core {
    pub(super) fn import(&mut self, mut f: FolderImport, tx: &mut Tx) -> Result<Reply> {
        if f.files.is_empty() {
            return Err(CommandError::EmptyFolder);
        }
        // Start over: set aside only once the import is known to go ahead without them.
        if let Some(found) = f.aside.take() {
            let name = self.importing_over(&found, &f)?;
            tx.effects.push(Effect::SetAside {
                folder: f.path.clone(),
                name: name.to_owned(),
            });
            self.aside = Some(Aside::Import(Box::new(f)));
            return Ok(Reply::Pending);
        }
        match std::mem::replace(&mut f.state, FolderState::Fresh) {
            FolderState::Saved { scan } if f.settings == Some(SettingsChoice::Keep) => {
                let files = import_frames(&f);
                let (roll, scan) = self.adopt(f.path, *scan, &files, tx)?;
                return Ok(Reply::Imported { roll, scan });
            }
            // Never kept nor set aside without the person's answer (FR-IMP-09).
            FolderState::Saved { .. } => return Err(CommandError::SettingsFound),
            // Nothing is written over what can't be read (NFR-REL-02).
            FolderState::Unreadable { problem } => {
                return Err(CommandError::UnreadableState { problem })
            }
            FolderState::Fresh => {}
        }
        let NewImport {
            frames,
            existing,
            recipe: copy,
        } = self.new_import(&f)?;
        let FolderImport {
            path,
            target,
            setup,
            recipe,
            scan_date,
            upside_down,
            ..
        } = f;
        let scan_id = ScanId::generate(self.ids.as_mut());
        let setup = setup.and_then(|d| self.use_setup(d, tx));
        let mut scan = new_scan(scan_id.clone(), &frames, scan_date, setup);
        scan.upside_down = upside_down;
        let entry = ScanEntry {
            id: scan_id.clone(),
            path,
            summary: None,
        };
        let meta = match (target, existing) {
            (ImportTarget::NewRoll { mut meta }, _) => {
                meta.id = RollId::generate(self.ids.as_mut());
                meta.shot = halid_core::model::ShotDates::new(meta.shot.start, meta.shot.end);
                // A typed name is kept as the roll page sets it; the same-day order is the roll's either way.
                let (name, seq) = names::suggest(meta.stock.as_ref(), &meta.shot, &self.rolls);
                meta.name = match meta.name.trim() {
                    "" => name,
                    typed => typed.to_owned(),
                };
                meta.seq = meta.seq.or(seq);
                if let Some(stock) = &meta.stock {
                    self.remember_stock(&stock.clone(), tx);
                }
                self.rolls.insert(
                    0,
                    RollEntry {
                        meta: meta.clone(),
                        scans: vec![entry],
                        pick: Some(Pick {
                            scan: scan_id.clone(),
                            variant: VariantId::first(),
                        }),
                    },
                );
                meta
            }
            (ImportTarget::ExistingRoll { .. }, Some(i)) => {
                self.rolls[i].scans.push(entry);
                self.rolls[i].meta.clone()
            }
            (ImportTarget::ExistingRoll { .. }, None) => unreachable!("checked by new_import"),
        };
        self.recipe_used(meta.stock.as_ref(), recipe.as_deref(), tx);
        let roll = meta.id.clone();
        self.begin(scan, meta, copy, tx);
        Ok(Reply::Imported {
            roll,
            scan: scan_id,
        })
    }

    /// Checked before anything changes, so before start over sets the folder's settings aside.
    fn new_import(&self, f: &FolderImport) -> Result<NewImport> {
        let frames = import_frames(f);
        if frames.is_empty() {
            return Err(CommandError::EmptyFolder);
        }
        let existing = match &f.target {
            ImportTarget::ExistingRoll { roll } => Some(self.roll_index(roll)?),
            ImportTarget::NewRoll { .. } => None,
        };
        Ok(NewImport {
            frames,
            existing,
            recipe: self.recipe(f.recipe.as_deref())?,
        })
    }

    /// The first variant, `default`, has `recipe` under every frame's steps (FR-ADJ-06).
    fn begin(&mut self, scan: Scan, meta: RollMeta, recipe: Option<Recipe>, tx: &mut Tx) {
        let id = scan.id.clone();
        let film = meta
            .stock
            .as_ref()
            .map(|s| s.process.film_type())
            .unwrap_or(FilmType::C41);
        let mut variant = Variant::new(
            VariantMeta {
                id: VariantId::first(),
                name: "default".into(),
                film_type: film,
                bw_source: Default::default(),
            },
            &scan,
        );
        variant.recipe = recipe;
        let roll = meta.id.clone();
        self.docs.insert(
            id.clone(),
            ScanDocs::new(ScanFile::new(scan, meta), vec![variant]),
        );
        tx.dirty.insert(DocRef::Scan { scan: id.clone() });
        tx.dirty.insert(DocRef::Variant {
            scan: id.clone(),
            variant: VariantId::first(),
        });
        tx.analyse(&id, &VariantId::first());
        tx.roll(&roll);
        self.refresh_summary(&id, tx);
        self.track_import(&id, tx);
    }

    /// Only a scan whose saved state is damaged with no good copy can start over.
    pub(crate) fn starting_over(&self, scan: &ScanId, files: &[RawFile]) -> Result<PathBuf> {
        let (_, entry) = self
            .scan_entry(scan)
            .ok_or_else(|| not_found(Thing::Scan, scan))?;
        self.ensure_online(scan)?;
        if !matches!(
            self.unreadable.get(scan),
            Some(StateProblem::Damaged { .. })
        ) {
            return Err(CommandError::NotDamaged { scan: scan.clone() });
        }
        if frames_of(
            &entry.path,
            files,
            flat_of(self.kept_setup(entry.summary.as_ref()).as_ref()),
        )
        .is_empty()
        {
            return Err(CommandError::EmptyFolder);
        }
        Ok(entry.path.clone())
    }

    pub(super) fn folder_found(
        &mut self,
        path: PathBuf,
        files: Vec<String>,
        settings: Option<FolderSettings>,
        beside: Vec<Neighbour>,
        tx: &mut Tx,
    ) -> Result<Reply> {
        if files.is_empty() {
            return Err(CommandError::EmptyFolder);
        }
        self.next_rev += 1;
        let rev = self.next_rev;
        let view = FolderReading {
            path: path.clone(),
            files: files.len() as u32,
            read: 0,
        };
        tx.events.push(Event::FolderReading {
            reading: Some(view.clone()),
        });
        tx.effects.push(Effect::ReadFolder { path, rev, files });
        self.folder.reading = Some(FolderRead {
            rev,
            view,
            settings,
            beside,
        });
        Ok(Reply::Done)
    }

    /// A count that went back is dropped: the shell's threads report in any order.
    pub(super) fn folder_progress(&mut self, rev: u64, read: u32, tx: &mut Tx) {
        let Some(r) = self
            .folder
            .reading
            .as_mut()
            .filter(|r| r.rev == rev && read > r.view.read)
        else {
            return;
        };
        r.view.read = read.min(r.view.files);
        tx.events.push(Event::FolderReading {
            reading: Some(r.view.clone()),
        });
    }

    pub(super) fn folder_read(&mut self, rev: u64, files: Vec<RawGlance>, tx: &mut Tx) {
        let Some(FolderRead {
            view,
            settings,
            beside,
            ..
        }) = self.folder.reading.take_if(|r| r.rev == rev)
        else {
            return;
        };
        let listing = crate::folder::listing(
            view.path,
            files,
            settings.map(|s| self.found_settings(s)),
            beside,
        );
        tx.effects.push(Effect::ShowFolder { rev });
        self.folder.listing = Some(listing.clone());
        tx.events.push(Event::FolderListed {
            listing: Some(listing),
        });
        tx.events.push(Event::FolderReading { reading: None });
        // Another folder: the flat-field it suggests, until another is chosen.
        self.import.flat = FlatChoice::Suggested;
        self.import.flat_file = None;
        tx.import = true;
    }

    pub(super) fn close_folder(&mut self, tx: &mut Tx) {
        self.import = ImportSetup::default();
        tx.import = true;
        if self.folder.reading.take().is_some() {
            tx.events.push(Event::FolderReading { reading: None });
            tx.effects.push(Effect::StopReadingFolder);
        }
        if self.folder.listing.take().is_some() {
            tx.events.push(Event::FolderListed { listing: None });
        }
    }

    /// A setup chosen brings its film side; a new setup's name, as typed, leaves the side alone.
    pub(super) fn change_import(&mut self, patch: ImportPatch, tx: &mut Tx) {
        let ImportPatch {
            setup,
            flat,
            flat_file,
            mirrored,
        } = patch;
        if let Some(setup) = setup {
            if self.setups.iter().any(|s| s.name == setup.trim()) {
                self.import.mirrored = None;
            }
            self.import.setup = Some(setup);
        }
        if let Some(flat) = flat {
            self.import.flat = flat;
        }
        if let Some(file) = flat_file {
            self.import.flat_file = Some(file);
            self.import.flat = FlatChoice::File;
        }
        if mirrored.is_some() {
            self.import.mirrored = mirrored;
        }
        tx.import = true;
    }

    pub(super) fn import_view(&self) -> ImportView {
        let chosen = self.import.clone();
        let name = chosen
            .setup
            .clone()
            .or_else(|| self.setups.first().map(|s| s.name.clone()))
            .unwrap_or_default();
        let setup = self.setups.iter().find(|s| s.name == name.trim());
        let listing = self.folder.listing.as_ref();
        let suggested = listing
            .and_then(|l| {
                Some(SuggestedFlat {
                    path: l.path.join(l.flat_field.as_ref()?),
                    from: FlatFrom::Folder,
                })
            })
            .or_else(|| {
                Some(SuggestedFlat {
                    path: setup?.flat_field.as_ref()?.into(),
                    from: FlatFrom::Setup,
                })
            });
        let flat = match chosen.flat {
            FlatChoice::Suggested => suggested.as_ref().map(|s| s.path.clone()),
            FlatChoice::File => chosen.flat_file.clone(),
            FlatChoice::None => None,
        };
        let frames = listing
            .map(|l| {
                l.files
                    .iter()
                    .filter(|f| is_frame(&l.path, f, flat.as_deref()))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        let check = listing.zip(flat.as_ref()).and_then(|(l, flat)| {
            self.flat_check
                .as_ref()
                .filter(|a| &a.flat == flat && a.folder == l.path)?
                .check
                .clone()
        });
        let mirrored = chosen
            .mirrored
            .unwrap_or_else(|| setup.is_some_and(|s| s.mirrored));
        // A format the segments can't show isn't one to start from.
        let last = self
            .rolls
            .first()
            .filter(|r| Format::NAMED.contains(&r.meta.format));
        ImportView {
            copy: setup.map(|s| ScanSetup {
                flat_field: flat.as_ref().map(|f| f.display().to_string()),
                mirrored,
                ..s.clone()
            }),
            mirrored,
            chosen,
            setup: name,
            new_name: self.new_setup_name(),
            suggested,
            flat,
            frames,
            check,
            format: last.map(|r| r.meta.format).unwrap_or_default(),
            format_from: last.map(|r| r.meta.id.clone()),
        }
    }

    pub(super) fn check_import_flat(&mut self, tx: &mut Tx) {
        let (Some(flat), Some(l)) = (self.import_view().flat, self.folder.listing.as_ref()) else {
            return;
        };
        if self
            .flat_check
            .as_ref()
            .is_some_and(|a| a.flat == flat && a.folder == l.path)
        {
            return;
        }
        self.next_rev += 1;
        let asked = FlatAsked {
            flat,
            folder: l.path.clone(),
            rev: self.next_rev,
            check: None,
        };
        tx.effects.push(Effect::CheckImportFlat {
            flat: asked.flat.clone(),
            folder: asked.folder.clone(),
            rev: asked.rev,
        });
        self.flat_check = Some(asked);
    }

    pub(super) fn import_flat_checked(&mut self, rev: u64, check: FlatReport, tx: &mut Tx) {
        if let Some(asked) = self.flat_check.as_mut().filter(|a| a.rev == rev) {
            asked.check = Some(check);
            tx.import = true;
        }
    }

    pub(super) fn folder_events(&self) -> [Event; 2] {
        [
            Event::FolderReading {
                reading: self.folder.reading.as_ref().map(|r| r.view.clone()),
            },
            Event::FolderListed {
                listing: self.folder.listing.clone(),
            },
        ]
    }

    /// What an import asks of a folder's settings (FR-IMP-09); some aren't the app's (NFR-REL-02).
    pub(crate) fn found_settings(&self, settings: FolderSettings) -> FoundSettings {
        match settings {
            FolderSettings::Saved { scan, saved } => {
                match scan.scan.as_ref().and_then(|id| self.scan_entry(id)) {
                    Some((roll, entry)) => FoundSettings::InLibrary {
                        roll: roll.meta.id.clone(),
                        scan: entry.id.clone(),
                    },
                    None => FoundSettings::Saved { scan, saved },
                }
            }
            FolderSettings::Unreadable {
                problem: problem @ StateProblem::Damaged { .. },
            } => FoundSettings::Damaged { problem },
            FolderSettings::Unreadable { problem } => FoundSettings::Blocked { problem },
        }
    }

    /// Asked before anything moves, so a refused import leaves the settings where they were.
    pub(crate) fn importing_over(
        &self,
        settings: &FolderSettings,
        import: &FolderImport,
    ) -> Result<&'static str> {
        if import.files.is_empty() {
            return Err(CommandError::EmptyFolder);
        }
        let found = self.found_settings(settings.clone());
        let Some(name) = found.set_aside_as() else {
            // Why not, for settings that can't be set aside.
            return Err(match found {
                FoundSettings::InLibrary { scan, .. } => CommandError::AlreadyInLibrary { scan },
                FoundSettings::Blocked { problem } | FoundSettings::Damaged { problem } => {
                    CommandError::UnreadableState { problem }
                }
                FoundSettings::Saved { .. } => CommandError::SettingsFound,
            });
        };
        self.new_import(import)?;
        Ok(name)
    }

    pub(super) fn start_over(
        &mut self,
        scan: ScanId,
        files: Vec<RawFile>,
        tx: &mut Tx,
    ) -> Result<Reply> {
        let folder = self.starting_over(&scan, &files)?;
        tx.effects.push(Effect::SetAside {
            folder,
            name: ASIDE_DAMAGED.to_owned(),
        });
        self.aside = Some(Aside::StartOver { scan, files });
        Ok(Reply::Pending)
    }

    pub(super) fn set_aside(
        &mut self,
        folder: PathBuf,
        problem: Option<FileProblem>,
        tx: &mut Tx,
    ) -> Result<Reply> {
        let Some(aside) = self.aside.take() else {
            return Ok(Reply::Done);
        };
        if let Some(problem) = problem {
            return Err(CommandError::NotWritten {
                file: folder,
                problem,
            });
        }
        match aside {
            Aside::Import(f) => self.import(*f, tx),
            Aside::StartOver { scan, files } => self.started_over(scan, files, tx),
        }
    }

    /// The same scan of the same roll, from its RAW files, as an import of it would make it.
    pub(super) fn started_over(
        &mut self,
        scan: ScanId,
        files: Vec<RawFile>,
        tx: &mut Tx,
    ) -> Result<Reply> {
        let folder = self.starting_over(&scan, &files)?;
        let (roll, entry) = self.scan_entry(&scan).expect("checked above");
        let (meta, summary) = (roll.meta.clone(), entry.summary.clone());
        let setup = self.kept_setup(summary.as_ref());
        let files = frames_of(&folder, &files, flat_of(setup.as_ref()));
        let new = new_scan(
            scan.clone(),
            &files,
            summary.and_then(|s| s.scan_date),
            setup,
        );
        let recipe = meta
            .stock
            .as_ref()
            .and_then(|s| self.recipe_by_stock.get(&s.id))
            .and_then(|name| self.recipe(Some(name)).ok().flatten());
        self.readable(&scan, tx);
        self.begin(new, meta, recipe, tx);
        self.pick_one_there(&scan, tx);
        Ok(Reply::Done)
    }

    pub(crate) fn bringing_back(
        &self,
        scan: &ScanId,
        settings: &FolderSettings,
        files: &[String],
    ) -> Result<PathBuf> {
        let (_, entry) = self
            .scan_entry(scan)
            .ok_or_else(|| not_found(Thing::Scan, scan))?;
        self.ensure_online(scan)?;
        match settings {
            FolderSettings::Saved { scan: brief, .. } => match brief.scan.as_ref() {
                Some(other) if other != scan && self.scan_entry(other).is_some() => {
                    Err(CommandError::AlreadyInLibrary {
                        scan: other.clone(),
                    })
                }
                _ if files.is_empty() => Err(CommandError::EmptyFolder),
                _ => Ok(entry.path.clone()),
            },
            FolderSettings::Unreadable { problem } => Err(CommandError::UnreadableState {
                problem: problem.clone(),
            }),
        }
    }

    /// As an import that keeps a folder's settings; a roll left with no scans goes.
    pub(super) fn brought_back(
        &mut self,
        scan: ScanId,
        path: PathBuf,
        files: &[RawFile],
        state: ExistingScan,
        set_aside: Option<String>,
        tx: &mut Tx,
    ) -> Result<Reply> {
        // Everything that can refuse, before anything changes.
        let back = &state.file.scan.id;
        if back != &scan && self.scan_entry(back).is_some() {
            return Err(CommandError::AlreadyInLibrary { scan: back.clone() });
        }
        self.roll_of(&scan)?;
        self.remove(RemoveTarget::Scan { scan }, true, tx)?;
        let (roll, scan) = self.adopt(path, state, files, tx)?;
        Ok(Reply::BroughtBack {
            roll,
            scan,
            set_aside,
        })
    }

    /// `None` once the folder can take the scan's state again (FR-DATA-02).
    pub(super) fn kept_in(&mut self, scan: ScanId, at: Option<PathBuf>, tx: &mut Tx) {
        if let Some(docs) = self.docs.get_mut(&scan).filter(|d| d.kept_at != at) {
            docs.kept_at = at.clone();
            tx.events.push(Event::ScanKeptAt { scan, at });
        }
    }

    /// A summary from before the copy takes the library's setup of its ID.
    fn kept_setup(&self, summary: Option<&ScanSummary>) -> Option<ScanSetup> {
        let summary = summary?;
        summary.setup.clone().or_else(|| {
            summary
                .scan_setup_id
                .as_ref()
                .and_then(|id| self.setups.iter().find(|s| &s.id == id))
                .cloned()
        })
    }

    /// The import's target doesn't apply: the folder knows its roll (FR-LIB-12).
    fn adopt(
        &mut self,
        path: PathBuf,
        existing: ExistingScan,
        files: &[RawFile],
        tx: &mut Tx,
    ) -> Result<(RollId, ScanId)> {
        let (roll, scan) = self.take_in(path, existing, files, tx)?;
        // The progress counts the frames analysing reads.
        self.track_import(&scan, tx);
        Ok((roll, scan))
    }

    /// Into its own roll, which comes back if the library doesn't have it.
    pub(super) fn take_in(
        &mut self,
        path: PathBuf,
        existing: ExistingScan,
        files: &[RawFile],
        tx: &mut Tx,
    ) -> Result<(RollId, ScanId)> {
        let ExistingScan {
            file,
            variants,
            stamps,
        } = existing;
        let scan = file.scan.id.clone();
        if self.scan_entry(&scan).is_some() {
            return Err(CommandError::AlreadyInLibrary { scan });
        }
        let roll = file.roll.id.clone();
        let entry = ScanEntry {
            id: scan.clone(),
            path,
            summary: None,
        };
        match self.rolls.iter().position(|r| r.meta.id == roll) {
            Some(i) => self.rolls[i].scans.push(entry),
            None => {
                if let Some(stock) = file.roll.stock.clone() {
                    self.remember_stock(&stock, tx);
                }
                self.rolls.insert(
                    0,
                    RollEntry {
                        meta: file.roll.clone(),
                        scans: vec![entry],
                        pick: None,
                    },
                );
            }
        }
        self.load(&scan, file, variants, stamps, tx);
        self.take_files(&scan, files, tx);
        let i = self.roll_index(&roll).expect("added above");
        if self.rolls[i].pick.is_none() {
            let first = self.docs[&scan].variants[0].meta.id.clone();
            self.rolls[i].pick = Some(Pick {
                scan: scan.clone(),
                variant: first,
            });
        }
        // Previews are made at import too (§9.4): the library shows its thumbnails.
        self.render_scan_again(&scan, tx);
        tx.roll(&roll);
        Ok((roll, scan))
    }

    pub(super) fn load(
        &mut self,
        scan: &ScanId,
        mut file: ScanFile,
        variants: Vec<Variant>,
        stamps: Stamps,
        tx: &mut Tx,
    ) {
        // Before schema v3 a scan kept no copy of its setup: it takes the library's as it is now.
        if file.scan.setup.is_none() {
            if let Some(setup) = file
                .scan
                .scan_setup_id
                .as_ref()
                .and_then(|id| self.setups.iter().find(|s| &s.id == id))
            {
                file.scan.setup = Some(setup.clone());
                tx.dirty.insert(DocRef::Scan { scan: scan.clone() });
            }
        }
        // Its flat-field file, located elsewhere on this computer since it was saved.
        if let Some(setup) = file.scan.setup.as_mut() {
            if let Some(now) = setup
                .flat_field
                .as_ref()
                .and_then(|f| self.located_flats.get(f))
            {
                setup.flat_field = Some(now.clone());
                tx.dirty.insert(DocRef::Scan { scan: scan.clone() });
            }
        }
        let mut variants = order_variants(
            variants,
            self.scan_entry(scan).and_then(|(_, e)| e.summary.as_ref()),
        );
        if variants.is_empty() {
            let film = file
                .roll
                .stock
                .as_ref()
                .map(|s| s.process.film_type())
                .unwrap_or_default();
            variants.push(Variant::new(
                VariantMeta {
                    id: VariantId::first(),
                    name: "default".into(),
                    film_type: film,
                    bw_source: Default::default(),
                },
                &file.scan,
            ));
            tx.dirty.insert(DocRef::Variant {
                scan: scan.clone(),
                variant: VariantId::first(),
            });
        }
        for v in &mut variants {
            if v.conform(&file.scan) {
                tx.dirty.insert(DocRef::Variant {
                    scan: scan.clone(),
                    variant: v.meta.id.clone(),
                });
            }
        }
        self.docs.insert(
            scan.clone(),
            ScanDocs {
                stamps,
                ..ScanDocs::new(file, variants)
            },
        );
        self.readable(scan, tx);
        self.set_online(scan, tx);
        self.sync_roll_copy(scan, tx);
        self.pick_one_there(scan, tx);
        self.refresh_summary(scan, tx);
    }

    /// A pick of a variant the folder no longer holds moves to the scan's first (FR-VER-03).
    fn pick_one_there(&mut self, scan: &ScanId, tx: &mut Tx) {
        let Some(docs) = self.docs.get(scan) else {
            return;
        };
        let Some(roll) = self
            .rolls
            .iter_mut()
            .find(|r| r.pick.as_ref().is_some_and(|p| &p.scan == scan))
        else {
            return;
        };
        let Some(pick) = roll
            .pick
            .as_mut()
            .filter(|p| docs.variant(&p.variant).is_none())
        else {
            return;
        };
        pick.variant = docs.variants[0].meta.id.clone();
        let id = roll.meta.id.clone();
        tx.roll(&id);
    }

    /// A renamed file is found again (FR-DATA-07); a gone one leaves its frame, shown missing.
    pub(super) fn take_files(&mut self, scan: &ScanId, files: &[RawFile], tx: &mut Tx) {
        let Some(docs) = self.docs.get_mut(scan) else {
            return;
        };
        let found = docs.file.scan.reconcile(files);
        let missing: BTreeSet<FrameId> = found.missing.into_iter().collect();
        let gone_or_back = missing != docs.missing;
        docs.missing = missing;
        if found.changed {
            tx.dirty.insert(DocRef::Scan { scan: scan.clone() });
        }
        if found.renamed.is_empty() && !gone_or_back {
            return;
        }
        self.render_scan_again(scan, tx);
    }

    fn track_import(&mut self, scan: &ScanId, tx: &mut Tx) {
        let frames: BTreeSet<FrameId> = self
            .docs
            .get(scan)
            .map(|d| d.file.scan.frame_ids().cloned().collect())
            .unwrap_or_default();
        self.importing.insert(
            scan.clone(),
            Importing {
                frames,
                ..Default::default()
            },
        );
        self.import_progress(scan, tx);
    }

    pub(super) fn import_progress(&mut self, scan: &ScanId, tx: &mut Tx) {
        let Some(imp) = self.importing.get(scan) else {
            return;
        };
        let (event, done) = imp.progress(scan);
        tx.events.push(event);
        if done {
            self.importing.remove(scan);
        }
    }

    pub(super) fn frame_read(
        &mut self,
        scan: &ScanId,
        frame: FrameId,
        problem: Option<FileProblem>,
        tx: &mut Tx,
    ) {
        let Some(docs) = self.docs.get_mut(scan) else {
            return;
        };
        let was = match problem {
            Some(p) => docs.unread.insert(frame.clone(), p),
            None => docs.unread.remove(&frame),
        };
        if was != problem {
            self.frame_changed(scan, &frame, tx);
        }
        if !self
            .importing
            .get_mut(scan)
            .is_some_and(|imp| imp.reached(Stage::Read, &frame))
        {
            return;
        }
        if problem.is_some() {
            self.import_failed(scan, &frame);
        }
        self.import_progress(scan, tx);
    }

    /// An unreadable frame counts in every stage (FR-IMP-04); whether that's news.
    pub(super) fn import_failed(&mut self, scan: &ScanId, frame: &FrameId) -> bool {
        let file = self
            .docs
            .get(scan)
            .and_then(|d| d.file.scan.frame(frame))
            .map(|f| f.file.clone());
        let Some(imp) = self
            .importing
            .get_mut(scan)
            .filter(|imp| imp.frames.contains(frame))
        else {
            return false;
        };
        let news = imp.unreadable.insert(frame.clone());
        if news {
            imp.failed.push(file.unwrap_or_else(|| frame.to_string()));
        }
        news
    }
}

impl Importing {
    /// One of its frames reached `stage`: whether that's news.
    pub(super) fn reached(&mut self, stage: Stage, frame: &FrameId) -> bool {
        let at = match stage {
            Stage::Read => &mut self.read,
            Stage::Detected => &mut self.detected,
            Stage::Rendered => &mut self.rendered,
        };
        self.frames.contains(frame) && at.insert(frame.clone())
    }

    /// Its progress, and whether reporting is over: every frame through every stage, in any order.
    fn progress(&self, scan: &ScanId) -> (Event, bool) {
        let count = |stage: &BTreeSet<FrameId>| {
            self.frames
                .iter()
                .filter(|f| stage.contains(*f) || self.unreadable.contains(*f))
                .count() as u32
        };
        let (total, read, detected, rendered) = (
            self.frames.len() as u32,
            count(&self.read),
            count(&self.detected),
            count(&self.rendered),
        );
        let event = Event::ImportProgress {
            scan: scan.clone(),
            total,
            read,
            detected,
            rendered,
            failed: self.failed.clone(),
            check: self.check.iter().cloned().collect(),
            done: read == total,
        };
        (event, [read, detected, rendered] == [total; 3])
    }
}

/// One frame per file in frame order, each with what it is, to find it again renamed (FR-DATA-07).
fn new_scan(
    id: ScanId,
    files: &[RawFile],
    scan_date: Option<Date>,
    setup: Option<ScanSetup>,
) -> Scan {
    let mut files = files.to_vec();
    crate::folder::in_frame_order(&mut files, |f| &f.name, |f| f.identity.captured);
    let names: Vec<String> = files.iter().map(|f| f.name.clone()).collect();
    let mut scan = Scan::new(id, &names);
    scan.reconcile(&files);
    scan.scan_date = scan_date;
    if let Some(setup) = setup {
        scan.scan_setup_id = Some(setup.id.clone());
        scan.setup = Some(setup);
    }
    scan
}

struct NewImport {
    frames: Vec<RawFile>,
    /// The roll it joins, by index; none for a new roll.
    existing: Option<usize>,
    recipe: Option<Recipe>,
}

fn frames_of(folder: &Path, files: &[RawFile], flat: Option<&Path>) -> Vec<RawFile> {
    files
        .iter()
        .filter(|f| is_frame(folder, &f.name, flat))
        .cloned()
        .collect()
}

/// Any but its setup's flat-field (FR-IMP-06).
fn is_frame(folder: &Path, name: &str, flat: Option<&Path>) -> bool {
    flat.is_none_or(|flat| folder.join(name) != flat)
}

fn import_frames(f: &FolderImport) -> Vec<RawFile> {
    frames_of(
        &f.path,
        &f.files,
        f.setup.as_ref().and_then(|s| s.flat.as_deref()),
    )
}

fn flat_of(setup: Option<&ScanSetup>) -> Option<&Path> {
    setup.and_then(|s| s.flat_field.as_deref()).map(Path::new)
}

/// The library's order when it knows them, then `default`, then the rest by ID.
fn order_variants(mut variants: Vec<Variant>, summary: Option<&ScanSummary>) -> Vec<Variant> {
    let known: BTreeMap<VariantId, usize> = summary
        .map(|s| {
            s.variants
                .iter()
                .enumerate()
                .map(|(i, v)| (v.id.clone(), i))
                .collect()
        })
        .unwrap_or_default();
    variants.sort_by_key(|v| {
        (
            known.get(&v.meta.id).copied().unwrap_or(usize::MAX),
            v.meta.id != VariantId::first(),
            v.meta.id.clone(),
        )
    });
    variants
}
