//! The shell around the core (§9.3): it reads what a command needs before
//! the core sees it, answers the commands that are file I/O itself, and
//! carries out the effects the core returns. Everything runs on the
//! engine's thread, one input at a time.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use fc_core::model::ScanId;
use fc_io::{RandomIds, StoreError};
use fc_state::{
    Batch, Command, CommandError, Core, DocRef, Effect, ExistingScan, Fact, FolderImport, FolderListing, FoundFolder, FoundScan, Init, Input, Outcome, Reply, Response,
    ScanToLoad,
};
use fc_state::jobs::FrameOutcome;

use crate::autosave::Autosave;
use crate::files::{self, Dirs};
use crate::folder;
use crate::previews::Previews;

pub type OnBatch = Box<dyn FnMut(Batch) + Send>;

pub struct Shell {
    core: Core,
    dirs: Dirs,
    autosave: Autosave,
    previews: Arc<Previews>,
    on_batch: OnBatch,
    /// For migrating M0 folders, whose rolls and scans had no IDs.
    ids: RandomIds,
    /// The folder last summed up: its import, unchanged, uses that summary.
    listed: Option<FolderListing>,
}

impl Shell {
    /// Start from the files the app saved, and mark the scans whose
    /// folders are gone offline (FR-LIB-11). A scan's files are read when a
    /// command needs them.
    pub fn start(dirs: Dirs, previews: Arc<Previews>, on_batch: OnBatch) -> Result<Self, StoreError> {
        let saved = files::load(&dirs)?;
        let init = Init { library: saved.library, custom_stocks: saved.custom_stocks, setups: saved.setups, preferences: saved.preferences };
        let core = Core::new(init, Box::new(RandomIds));
        let mut shell = Self { core, dirs, autosave: Autosave::default(), previews, on_batch, ids: RandomIds, listed: None };
        for (scan, folder) in shell.core.scans() {
            if !folder.is_dir() {
                shell.run(Input::Fact(Fact::ScanUnavailable { scan }));
            }
        }
        Ok(shell)
    }

    pub fn dispatch(&mut self, command: Command) -> Response {
        match command {
            Command::ScanFolder { path } => match folder::scan(&path, None) {
                Ok(listing) => {
                    self.listed = Some(listing.clone());
                    self.reply(Reply::Folder { listing })
                }
                Err(e) => self.refuse(e),
            },
            Command::CheckFlat { flat, folder } => match folder::check_flat(&flat, folder.as_deref()) {
                Ok(r) => self.reply(Reply::FlatChecked { warnings: r.warnings, peak: r.peak, camera: r.camera }),
                Err(e) => self.refuse(e),
            },
            Command::ImportScan { path, target, setup, scan_date } => {
                // The setup's flat-field is not a frame, if it is in the folder.
                let flat = setup.as_ref().and_then(|s| s.flat.as_deref());
                let summed = self.listed.take().filter(|l| l.path == path).and_then(|l| folder::frames_of(&l, flat));
                let files = match summed {
                    Some(files) => files,
                    None => match folder::scan(&path, flat) {
                        Ok(l) => l.files,
                        Err(e) => return self.refuse(e),
                    },
                };
                // A folder that carries its state keeps it (FR-LIB-12), an M0 one migrated.
                let existing = match files::read_scan(&self.dirs, &path, &mut self.ids) {
                    Ok(e) => e.map(|(file, variants)| ExistingScan { file, variants }),
                    Err(e) => {
                        log(&format!("couldn't read {}: {e}", path.display()));
                        None
                    }
                };
                let import = FolderImport { path, files, target, setup, scan_date, existing };
                self.run(Input::Fact(Fact::Import(Box::new(import))))
            }
            // The samplers read the frame's pixels, then the core decides (§9.3).
            Command::PickNeutral { frame, region, apply } => {
                let job = match self.core.sample_job(&frame) {
                    Ok(job) => job,
                    Err(e) => return self.refuse(e),
                };
                match self.previews.sample_neutral(&job, region) {
                    Ok(n) => self.run(Input::Fact(Fact::NeutralSampled { scan: job.scan, variant: job.variant, frame, n, apply })),
                    Err(error) => self.refuse(CommandError::Unreadable { file: job.frame.file, error }),
                }
            }
            Command::SampleBase { frame, region, apply } => {
                let job = match self.core.sample_job(&frame) {
                    Ok(job) => job,
                    Err(e) => return self.refuse(e),
                };
                match self.previews.sample_base(&job, region) {
                    Ok((on, base)) => self.run(Input::Fact(Fact::BaseSampled { scan: job.scan, variant: job.variant, frame, on, base, apply })),
                    Err(error) => self.refuse(CommandError::Unreadable { file: job.frame.file, error }),
                }
            }
            // Folders gone and come back (FR-LIB-11): a scan whose files the
            // core has keeps them, newer than the folder's.
            Command::CheckScans => {
                for (scan, folder) in self.core.scans() {
                    match (folder.is_dir(), self.core.is_offline(&scan)) {
                        (true, true) if self.core.is_loaded(&scan) => {
                            self.run(Input::Fact(Fact::ScanAvailable { scan }));
                            self.save_back_online();
                        }
                        (true, true) => {
                            self.load(scan, folder);
                        }
                        (false, false) => {
                            self.run(Input::Fact(Fact::ScanUnavailable { scan }));
                        }
                        _ => {}
                    }
                }
                // And their flat-field files: one beside a scan's RAWs is
                // found there; one gone is left out of the renders, and
                // says so, rather than failing them.
                self.find_flats_beside_scans();
                self.previews.check_flats(self.core.flats_in_use());
                self.reply(Reply::Done)
            }
            // "Locate…": the chosen folder, and those the other offline scans
            // would be at if they moved with it; the core decides.
            Command::RelinkScan { scan, path } => {
                let others = self
                    .core
                    .relink_candidates(&scan, &path)
                    .into_iter()
                    .filter(|(_, p)| p.is_dir())
                    .map(|(scan, p)| FoundScan { scan, folder: self.found(p) })
                    .collect();
                let chosen = Box::new(self.found(path));
                let response = self.run(Input::Fact(Fact::Relink { scan, chosen, others }));
                self.save_back_online();
                self.find_flats_beside_scans();
                response
            }
            command => {
                // A folder gone since it was last looked at is offline before
                // the command: the scan it opens, or the one open, which it
                // may edit. An edit never waits for the window's focus to
                // find out (FR-LIB-11).
                let opening = if let Command::OpenScan { scan, .. } = &command { Some(scan.clone()) } else { None };
                for scan in opening.into_iter().chain(self.core.open_scan().cloned()) {
                    self.offline_if_gone(&scan);
                }
                // Removed from the library, a scan is forgotten: what it has still to save goes first.
                if matches!(command, Command::RemoveFromLibrary { .. }) {
                    self.save_all();
                }
                let needs = self.core.needs(&command);
                let loading = !needs.scans.is_empty();
                for ScanToLoad { scan, folder } in needs.scans {
                    self.load(scan, folder);
                }
                // A scan just read: its flat-field may be beside its RAWs, not where it says.
                if loading {
                    self.find_flats_beside_scans();
                }
                // An export's destination: can it be written to (FR-EXP-10)?
                if let Some(folder) = needs.writable {
                    let writable = files::writable(&folder);
                    self.run(Input::Fact(Fact::DestinationChecked { folder, writable }));
                }
                let closing = matches!(command, Command::CloseScan);
                let response = self.run(Input::Command(command));
                // Everything is saved when a scan closes (FR-DATA-03).
                if closing {
                    self.save_all();
                }
                response
            }
        }
    }

    /// A folder for a relink: its RAW files by name, and its saved state.
    fn found(&mut self, path: PathBuf) -> FoundFolder {
        let files = fc_io::folder::list_raw_files(&path, None)
            .map(|fs| fs.iter().filter_map(|f| f.file_name().map(|n| n.to_string_lossy().into_owned())).collect())
            .unwrap_or_default();
        let existing = match files::read_scan(&self.dirs, &path, &mut self.ids) {
            Ok(e) => e.map(|(file, variants)| ExistingScan { file, variants }),
            Err(e) => {
                log(&format!("couldn't read {}: {e}", path.display()));
                None
            }
        };
        FoundFolder { path, files, existing }
    }

    /// Read a scan's folder and tell the core what was found.
    fn load(&mut self, scan: ScanId, folder: PathBuf) -> Response {
        let fact = match files::read_scan(&self.dirs, &folder, &mut self.ids) {
            Ok(Some((file, variants))) => Fact::ScanLoaded { scan, file: Box::new(file), variants },
            Ok(None) => Fact::ScanUnavailable { scan },
            Err(e) => {
                log(&format!("couldn't read {}: {e}", folder.display()));
                Fact::ScanUnavailable { scan }
            }
        };
        self.run(Input::Fact(fact))
    }

    /// A result of background work.
    pub fn fact(&mut self, fact: Fact) {
        self.run(Input::Fact(fact));
    }

    fn run(&mut self, input: Input) -> Response {
        let out = self.core.handle(input);
        // Renders are queued before the UI hears of the change, so a preview
        // it asks for is already on its way.
        let known = self.carry_out(out.effects);
        (self.on_batch)(out.batch);
        // What the shell knew at once, after the change it answers.
        for fact in known {
            self.run(Input::Fact(fact));
        }
        out.response
    }

    /// Carry out effects; returns the facts known at once.
    fn carry_out(&mut self, effects: Vec<Effect>) -> Vec<Fact> {
        let now = Instant::now();
        let mut known = Vec::new();
        for effect in effects {
            match effect {
                Effect::Write { doc } => self.autosave.schedule(doc, now),
                Effect::DeleteVariant { folder, scan, variant } => {
                    self.autosave.cancel(&DocRef::Variant { scan, variant: variant.clone() });
                    if let Err(e) = files::delete_variant(&self.dirs, &folder, &variant) {
                        log(&format!("couldn't delete variant {variant} in {}: {e}", folder.display()));
                    }
                }
                Effect::Analyse { scan, variant, source, look, frames } => self.previews.analyse(scan, variant, source, look, frames),
                Effect::Render { scan, variant, source, look, lab, frames } => self.previews.render(scan, variant, source, look, lab, frames),
                Effect::CheckFlats { flats } => self.previews.check_flats(flats),
                // The export runner comes with #113: until then each frame says so.
                Effect::Export { job } => {
                    for f in &job.frames {
                        let reason = "exporting isn't built yet (#113)".to_string();
                        let fact = Fact::ExportFrameEnded { job: job.job, frame: f.render.frame.clone(), outcome: FrameOutcome::Failed { reason } };
                        known.push(fact);
                    }
                }
                Effect::CancelExport { .. } => {}
            }
        }
        known
    }

    /// When the next autosave is due.
    pub fn next_save(&self) -> Option<Instant> {
        self.autosave.next_due()
    }

    pub fn save_due(&mut self, now: Instant) {
        let due = self.autosave.take_due(now);
        self.save(due);
    }

    /// Save everything now: a scan closed, or the app quits.
    pub fn save_all(&mut self) {
        let all = self.autosave.take_all();
        self.save(all);
    }

    /// Write documents as the core has them now; one that's gone since
    /// (a deleted variant) is skipped. A scan whose folder has gone goes
    /// offline instead: what it has to save waits until it's back.
    fn save(&mut self, docs: Vec<DocRef>) {
        for key in docs {
            let Some(doc) = self.core.document(&key) else { continue };
            if let Err(e) = files::save(&self.dirs, &doc) {
                self.autosave.failed(key.clone());
                match (&e, scan_of(&key)) {
                    (StoreError::Missing { .. }, Some(scan)) => self.offline_if_gone(&scan.clone()),
                    _ => {
                        self.run(Input::Fact(Fact::SaveFailed { doc: key, error: e.to_string() }));
                    }
                }
            }
        }
    }

    /// A loaded scan's flat-field file missing from where its setup says,
    /// but beside the scan's RAWs by its name, is located there: its folder
    /// was moved, or renamed, some way a relink didn't see.
    fn find_flats_beside_scans(&mut self) {
        for (scan, flat, folder) in self.core.scan_flats() {
            let Some(beside) = flat.file_name().map(|name| folder.join(name)) else { continue };
            if !flat.exists() && beside != flat && beside.is_file() {
                self.run(Input::Command(Command::RelinkFlat { scan, flat: beside }));
            }
        }
    }

    /// A scan offline once its folder has gone (FR-LIB-11).
    fn offline_if_gone(&mut self, scan: &ScanId) {
        if self.core.folder_of(scan).is_some_and(|f| !f.is_dir()) && !self.core.is_offline(scan) {
            self.run(Input::Fact(Fact::ScanUnavailable { scan: scan.clone() }));
        }
    }

    /// What scans back online have still to save, saved now: a change from
    /// just before their folder went, or roll details edited meanwhile.
    fn save_back_online(&mut self) {
        let core = &self.core;
        self.autosave.retry(Instant::now(), |doc| scan_of(doc).is_some_and(|scan| !core.is_offline(scan)));
    }

    /// A reply from the shell itself: nothing changed, so it is caught up
    /// with the last batch.
    fn reply(&self, value: Reply) -> Response {
        Response { seq: self.core.seq(), outcome: Outcome::Ok(value) }
    }

    fn refuse(&self, error: CommandError) -> Response {
        Response { seq: self.core.seq(), outcome: Outcome::Error(error) }
    }
}

fn log(message: &str) {
    eprintln!("film-converter: {message}");
}

/// The scan a document belongs to.
fn scan_of(doc: &DocRef) -> Option<&ScanId> {
    match doc {
        DocRef::Scan { scan } | DocRef::Variant { scan, .. } => Some(scan),
        _ => None,
    }
}
