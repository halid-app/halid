//! Importing a folder (FR-IMP-01…06), and taking a scan's files as the
//! shell read them. The folder to import is read in the background first,
//! the latest chosen superseding the one before, and summed up. A folder
//! that carries its own state is adopted when the person keeps it
//! (FR-IMP-09): the scan keeps its ID, frames and variants (FR-LIB-12). A
//! scan whose state is damaged with no good copy can start over: made anew
//! like an import, keeping its ID and roll. An import's progress is counted
//! by stage, as its frames are read, found and rendered (FR-IMP-04).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use halid_core::model::{
    Date, FilmType, FrameId, Pick, RawFile, Recipe, RollEntry, RollId, RollMeta, Scan, ScanEntry,
    ScanFile, ScanId, ScanSetup, ScanSummary, Variant, VariantId, VariantMeta,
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
        // Start over: the folder's settings set aside first, once the import
        // is known to go ahead without them (#349); imported as new then.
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
            ..
        } = f;
        let scan_id = ScanId::generate(self.ids.as_mut());
        let setup = setup.and_then(|d| self.use_setup(d, tx));
        let scan = new_scan(scan_id.clone(), &frames, scan_date, setup);
        let entry = ScanEntry {
            id: scan_id.clone(),
            path,
            summary: None,
        };
        let meta = match (target, existing) {
            (ImportTarget::NewRoll { mut meta }, _) => {
                meta.id = RollId::generate(self.ids.as_mut());
                meta.shot = halid_core::model::ShotDates::new(meta.shot.start, meta.shot.end);
                if meta.name.trim().is_empty() {
                    let (name, seq) = names::suggest(meta.stock.as_ref(), &meta.shot, &self.rolls);
                    meta.name = name;
                    meta.seq = meta.seq.or(seq);
                }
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

    /// What a folder imported as new is made from, or why it can't be:
    /// its frames, the roll it joins and the recipe it starts with. It's
    /// checked before anything changes, and so before start over sets the
    /// folder's settings aside (#349).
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

    /// A new scan's files, the core's from now on: its first variant,
    /// `default`, with its roll's film type and `recipe` under every frame's
    /// steps from the start (FR-ADJ-06). It is saved, and analysed as an
    /// import's progress counts (FR-IMP-04).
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

    /// Whether `scan` can start over from `files`, its folder's RAW files
    /// now: its folder, or why not. Only a scan whose saved state is
    /// damaged with no good copy can; one saved by a newer version needs
    /// that version, and one that can't be read needs its permissions.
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

    /// A folder to import, found ([`Fact::FolderFound`]): its files are
    /// read next, and a folder being read is superseded. One without RAW
    /// files can't be imported.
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

    /// How far the folder being read has got. What a superseded read
    /// reports is dropped, and a count that went back (the shell's threads
    /// report in any order).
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

    /// The folder being read, read: summed up, it's the one the import
    /// shows. A superseded read's files are dropped.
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

    /// A new import lets the last one's folder go: one being read stops. Its
    /// scan setup starts from the last used setup's again.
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

    /// The import's scan setup as its setup step changes it (FR-IMP-06).
    /// Another of the library's setups brings its film side with it; a
    /// new setup's name, as it's typed, leaves the side chosen as it is.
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

    /// The import being set up, as its steps show it (FR-IMP-06): what
    /// follows from its scan setup as chosen, the setups and the folder.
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
        }
    }

    /// Have the import's flat-field checked against its folder, unless it
    /// has been (FR-LENS-03). Without a flat-field or a folder, nothing.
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

    /// The import's flat-field checked: kept, unless another was asked for since.
    pub(super) fn import_flat_checked(&mut self, rev: u64, check: FlatReport, tx: &mut Tx) {
        if let Some(asked) = self.flat_check.as_mut().filter(|a| a.rev == rev) {
            asked.check = Some(check);
            tx.import = true;
        }
    }

    /// The folder the import is choosing, as the UI is told of it.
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

    /// What a folder's settings are to an import, and so what it asks
    /// (FR-IMP-09): a library scan's are the one to work on, and damaged ones
    /// can only be set aside; ones saved by a newer version or that can't be
    /// read aren't the app's to import or move (NFR-REL-02).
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

    /// Whether an import may set aside the settings a folder has and import
    /// it as new ([`SettingsChoice::StartOver`]), and what they're set aside
    /// as; or why not: they must be the app's to move, and `import`, the
    /// folder as it will be without them, must go ahead. Asked before
    /// anything is moved, so a refused import leaves the settings where they
    /// were (#349).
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

    /// A damaged scan to start over, with its folder's RAW files: its state
    /// set aside first ([`Effect::SetAside`]), once the core knows it can
    /// start over ([`Self::starting_over`]), then made anew.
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

    /// A folder's state set aside, or not ([`Effect::SetAside`]): what
    /// waited for it goes on, or is refused, nothing moved.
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

    /// A damaged scan made anew, its saved state set aside: the same
    /// scan of the same roll, from its folder's RAW files, with the scan
    /// date and setup the library's summary of it keeps. Its frames start
    /// from auto, with the recipe last used with the roll's stock, as an
    /// import of it would.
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

    /// Whether `scan` can take back earlier settings set aside in its folder
    /// (FR-DATA-08), `settings` as the shell read them, `files` the RAW
    /// files in it: its folder, or why not. The scan must be online;
    /// settings that can't be read can't come back, nor another library
    /// scan's, nor into a folder without RAW files.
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

    /// Earlier settings brought back to `scan`'s folder: the scan they are
    /// takes its place in the library, with its frames and variants, in its
    /// own roll, as an import that keeps a folder's settings does. A roll
    /// the scan leaves with no scans goes.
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

    /// Where a loaded scan's state is kept when its folder can't take it
    /// (FR-DATA-02), or `None` once it's in the folder again: the UI hears
    /// when that changes.
    pub(super) fn kept_in(&mut self, scan: ScanId, at: Option<PathBuf>, tx: &mut Tx) {
        if let Some(docs) = self.docs.get_mut(&scan).filter(|d| d.kept_at != at) {
            docs.kept_at = at.clone();
            tx.events.push(Event::ScanKeptAt { scan, at });
        }
    }

    /// The setup a scan's summary keeps a copy of, or the library's of its
    /// ID for a summary from before the copy.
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

    /// Import a folder that carries its own state (FR-LIB-12): the scan
    /// keeps its ID, frames and variants, and joins its roll, which comes
    /// back with the folder's copy of its metadata if the library doesn't
    /// have it. The import's target doesn't apply: the folder knows its roll.
    fn adopt(
        &mut self,
        path: PathBuf,
        existing: ExistingScan,
        files: &[RawFile],
        tx: &mut Tx,
    ) -> Result<(RollId, ScanId)> {
        let ExistingScan { file, variants } = existing;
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
        self.load(&scan, file, variants, tx);
        self.take_files(&scan, files, tx);
        let i = self.roll_index(&roll).expect("added above");
        if self.rolls[i].pick.is_none() {
            let first = self.docs[&scan].variants[0].meta.id.clone();
            self.rolls[i].pick = Some(Pick {
                scan: scan.clone(),
                variant: first,
            });
        }
        // Its previews are made at import too (§9.4). Analysing reads every
        // frame, which the import's progress counts.
        self.render_scan_again(&scan, tx);
        tx.roll(&roll);
        self.track_import(&scan, tx);
        Ok((roll, scan))
    }

    /// Take a scan's files as read from its folder: its variants in display
    /// order, conformed to its frames, with a first one if it has none.
    pub(super) fn load(
        &mut self,
        scan: &ScanId,
        mut file: ScanFile,
        variants: Vec<Variant>,
        tx: &mut Tx,
    ) {
        // A scan from before schema v3 has no copy of its setup: it takes the
        // library's setup of that ID, as it is now.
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
        self.docs
            .insert(scan.clone(), ScanDocs::new(file, variants));
        self.readable(scan, tx);
        self.set_offline(scan, false, tx);
        self.sync_roll_copy(scan, tx);
        self.pick_one_there(scan, tx);
        self.refresh_summary(scan, tx);
    }

    /// A roll's pick names a variant its scan has (FR-VER-03). One naming a
    /// variant the folder no longer holds moves to the scan's first,
    /// as deleting the picked variant would have moved it.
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

    /// Match a loaded scan's frames to the RAW files its folder holds now
    /// (FR-DATA-07): a renamed file is found again, and its frame renders
    /// from it; a gone one leaves its frame, shown as missing.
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

    /// Count an imported scan's frames as they are read (FR-IMP-04).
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

    /// An import's progress, after a stage moved on; a finished import is
    /// no longer tracked.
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

    /// An imported frame read, or not (FR-IMP-04).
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

    /// An imported frame that can't be read or rendered: it counts in every
    /// stage, and its file is named (FR-IMP-04). Whether it's news.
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

    /// Its progress (FR-IMP-04), and whether its reporting is over: every
    /// frame rendered.
    fn progress(&self, scan: &ScanId) -> (Event, bool) {
        let count = |stage: &BTreeSet<FrameId>| {
            self.frames
                .iter()
                .filter(|f| stage.contains(*f) || self.unreadable.contains(*f))
                .count() as u32
        };
        let (total, read, rendered) = (
            self.frames.len() as u32,
            count(&self.read),
            count(&self.rendered),
        );
        let event = Event::ImportProgress {
            scan: scan.clone(),
            total,
            read,
            detected: count(&self.detected),
            rendered,
            failed: self.failed.clone(),
            check: self.check.iter().cloned().collect(),
            done: read == total,
        };
        (event, rendered == total)
    }
}

/// A new scan's frames, one per file in frame order (FR-IMP-01), each with
/// what its file is, to find it again if it's renamed (FR-DATA-07), and its
/// date. It keeps its own copy of its setup (FR-LENS-02).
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

/// A new scan, as [`Core::new_import`] finds it can be made.
struct NewImport {
    frames: Vec<RawFile>,
    /// The roll it joins, by index; none for a new roll.
    existing: Option<usize>,
    recipe: Option<Recipe>,
}

/// `files` without the setup's flat-field, when it is in the folder: it
/// is not a frame (FR-IMP-06).
fn frames_of(folder: &Path, files: &[RawFile], flat: Option<&Path>) -> Vec<RawFile> {
    files
        .iter()
        .filter(|f| is_frame(folder, &f.name, flat))
        .cloned()
        .collect()
}

/// Whether a RAW file of a folder is a frame of its import: any but the
/// flat-field of its setup (FR-IMP-06).
fn is_frame(folder: &Path, name: &str, flat: Option<&Path>) -> bool {
    flat.is_none_or(|flat| folder.join(name) != flat)
}

/// An import's frames: its folder's RAW files but its setup's flat-field.
fn import_frames(f: &FolderImport) -> Vec<RawFile> {
    frames_of(
        &f.path,
        &f.files,
        f.setup.as_ref().and_then(|s| s.flat.as_deref()),
    )
}

/// The flat-field a scan's setup names.
fn flat_of(setup: Option<&ScanSetup>) -> Option<&Path> {
    setup.and_then(|s| s.flat_field.as_deref()).map(Path::new)
}

/// A scan's variants in display order: the library's order when it knows
/// them, then `default`, then the rest by ID.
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
