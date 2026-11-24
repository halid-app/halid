//! The shell around the core (§9.3): it reads what a command needs before
//! the core sees it, answers the commands that are file I/O itself, and
//! carries out the effects the core returns. Everything runs on the
//! engine's thread, one input at a time.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use halid_core::model::{Date, FrameId, ScanId};
use halid_io::{RandomIds, StoreError};
use halid_state::{
    Action, Batch, Command, CommandError, Core, Doc, DocRef, Effect, ExistingScan, Fact,
    FileProblem, FolderImport, FolderSettings, FolderState, FoundFolder, FoundScan, ImportTarget,
    Input, Outcome, Reply, Request, Response, SampleJob, SaveProblem, ScanToLoad, SettingsChoice,
    SetupDraft, ShellCommand, StateProblem, Thing,
};

use crate::autosave::Autosave;
use crate::export::Exports;
use crate::files::{self, Dirs};
use crate::folder;
use crate::previews::{Previews, SampleError};
use crate::Saving;

pub type OnBatch = Box<dyn FnMut(Batch) + Send>;

pub struct Shell {
    core: Core,
    dirs: Dirs,
    saving: Saving,
    autosave: Autosave,
    previews: Arc<Previews>,
    exports: Arc<Exports>,
    on_batch: OnBatch,
    /// For migrating M0 folders, whose rolls and scans had no IDs.
    ids: RandomIds,
    /// Scans to read again ([`Effect::ReadScan`]): after the batch that
    /// asked, so the UI hears of them in order.
    reads: Vec<(ScanId, PathBuf)>,
    /// What carrying out a batch's effects found, told the core after the
    /// batch, so the UI hears of it in order.
    answers: Vec<Fact>,
    folders: folder::Reader,
    /// The data directory, held while the shell runs ([`halid_io::dirs::hold`]).
    _held: Option<std::fs::File>,
}

impl Shell {
    /// Start from the files the app saved, and mark the scans whose
    /// folders are gone offline (FR-LIB-11). A scan's files are read when a
    /// command needs them.
    pub fn start(
        dirs: Dirs,
        saving: Saving,
        previews: Arc<Previews>,
        exports: Arc<Exports>,
        folders: folder::Reader,
        on_batch: OnBatch,
    ) -> Result<Self, StoreError> {
        // One copy of Halid writes a library at a time; `halid convert`
        // holds it only for `--save`.
        let held = match saving {
            Saving::AsYouGo => Some(halid_io::dirs::hold(&dirs.data)?),
            Saving::WhenAsked => None,
        };
        let (init, restored) = files::load(&dirs)?;
        let core = Core::new(init, Box::new(RandomIds));
        // Thumbnails of scans the library no longer has go (§9.4).
        let scans: Vec<ScanId> = core.scans().into_iter().map(|(scan, _)| scan).collect();
        previews.keep_thumbs_of(&scans);
        let mut shell = Self {
            core,
            dirs,
            saving,
            autosave: Autosave::default(),
            previews,
            exports,
            on_batch,
            ids: RandomIds,
            reads: Vec::new(),
            answers: Vec::new(),
            folders,
            _held: held,
        };
        let scans: Vec<_> = shell
            .core
            .scans()
            .into_iter()
            .map(|(scan, folder)| (scan, folder, None))
            .collect();
        for check in files::check_folders(&scans, Path::is_dir) {
            if !check.there {
                shell.run(Input::Fact(Fact::ScanUnavailable { scan: check.scan }));
            }
        }
        shell.restored(restored);
        Ok(shell)
    }

    pub fn dispatch(&mut self, request: Request) -> Response {
        match request {
            Request::Shell(command) => self.shell_command(command),
            Request::Core(command) => self.core_command(command),
        }
    }

    /// The shell's commands: file I/O and pixels, whose findings it hands
    /// the core as facts.
    fn shell_command(&mut self, command: ShellCommand) -> Response {
        match command {
            // The shell lists the folder; the core has its files read
            // ([`Effect::ReadFolder`]), then sums it up.
            ShellCommand::ScanFolder { path } => match folder::names(&path) {
                Ok(files) => {
                    let settings = files::peek_settings(&self.dirs, &path);
                    let beside = folder::beside(&path);
                    self.run(Input::Fact(Fact::FolderFound {
                        path,
                        files,
                        settings,
                        beside,
                    }))
                }
                Err(e) => self.refuse(e),
            },
            ShellCommand::CheckFlat { flat, folder } => {
                match folder::check_flat(&flat, folder.as_deref()) {
                    Ok(r) => {
                        // Kept before the reply, so the picture is there once the UI hears.
                        if let Some(picture) = r.picture {
                            self.previews.keep_flat(flat, picture);
                        }
                        self.reply(Reply::FlatChecked {
                            warnings: r.warnings,
                            peak: r.peak,
                            camera: r.camera,
                        })
                    }
                    Err(e) => self.refuse(e),
                }
            }
            ShellCommand::ImportScan {
                path,
                target,
                setup,
                recipe,
                scan_date,
                settings,
            } => self.import_scan(path, target, setup, recipe, scan_date, settings),
            // The samplers read the frame's pixels, then the core decides (§9.3).
            ShellCommand::PickNeutral {
                frame,
                region,
                apply,
            } => self.sampled(
                frame,
                |p, job| p.sample_neutral(job, region),
                |job, frame, n| Fact::NeutralSampled {
                    scan: job.scan,
                    variant: job.variant,
                    frame,
                    n,
                    apply,
                },
            ),
            ShellCommand::SampleBase {
                frame,
                region,
                apply,
            } => self.sampled(
                frame,
                |p, job| p.sample_base(job, region),
                |job, frame, (on, base)| Fact::BaseSampled {
                    scan: job.scan,
                    variant: job.variant,
                    frame,
                    on,
                    base,
                    apply,
                },
            ),
            ShellCommand::ExportKeyMap { path } => {
                match halid_io::library_store::export_keymap(&path, self.core.keymap()) {
                    Ok(()) => self.reply(Reply::Done),
                    Err(e) => {
                        log::warn!("couldn't export the key map: {e}");
                        self.refuse(CommandError::NotWritten {
                            file: path,
                            problem: files::file_problem(&e),
                        })
                    }
                }
            }
            ShellCommand::ReadKeyMap { path } => {
                match halid_io::library_store::read_keymap(&path) {
                    Ok(Some(read)) => self.reply(Reply::KeyMap {
                        overrides: read.value,
                    }),
                    Ok(None) => self.refuse(CommandError::UnreadableState {
                        problem: StateProblem::Unreadable {
                            file: path,
                            problem: FileProblem::NotFound,
                        },
                    }),
                    Err(e) => {
                        log::warn!("couldn't read the key map: {e}");
                        self.refuse(CommandError::UnreadableState {
                            problem: files::state_problem(e),
                        })
                    }
                }
            }
            ShellCommand::ScanCamera => {
                let scan = self.core.open_scan().cloned();
                let raw =
                    scan.and_then(|s| Some(self.core.folder(&s)?.join(self.core.first_file(&s)?)));
                self.reply(Reply::ScanCamera {
                    camera: raw.as_deref().and_then(folder::camera),
                })
            }
            ShellCommand::CheckScans => self.check_scans(),
            ShellCommand::RelinkScan { scan, path } => self.relink_scan(scan, path),
            ShellCommand::StartOver { scan } => self.start_over(scan),
            ShellCommand::EarlierSettings { scan } => match self.core.folder(&scan) {
                Some(folder) => self.reply(Reply::EarlierSettings {
                    earlier: files::earlier_settings(&self.dirs, &folder),
                }),
                None => self.refuse(CommandError::NotFound {
                    what: Thing::Scan,
                    id: scan.to_string(),
                }),
            },
            ShellCommand::BringBack { scan, name } => self.bring_back(scan, name),
        }
    }

    /// Import a folder: its RAW files, and the state it carries.
    fn import_scan(
        &mut self,
        path: PathBuf,
        target: ImportTarget,
        setup: Option<SetupDraft>,
        recipe: Option<String>,
        scan_date: Option<Date>,
        settings: Option<SettingsChoice>,
    ) -> Response {
        // Every RAW file, the setup's flat-field too: the core leaves it
        // out, and puts the rest in frame order.
        let names = match folder::names(&path) {
            Ok(names) => names,
            Err(e) => return self.refuse(e),
        };
        if settings == Some(SettingsChoice::StartOver) {
            if let Some(found) = files::peek_settings(&self.dirs, &path) {
                return self.import_over(
                    found,
                    FolderImport {
                        files: files::identify(&path, &names, &[]),
                        path,
                        target,
                        setup,
                        recipe,
                        scan_date,
                        state: FolderState::Fresh,
                        settings,
                    },
                );
            }
        }
        // A folder that carries its state keeps it (FR-LIB-12), an M0
        // one migrated; one whose state can't be read is refused.
        let read = files::read_scan(&self.dirs, &path, &mut self.ids);
        unreadable_logged(&read);
        let files = files::identify(&path, &names, read.frames());
        let import = FolderImport {
            path,
            files,
            target,
            setup,
            recipe,
            scan_date,
            state: read.state,
            settings,
        };
        let response = self.run(Input::Fact(Fact::Import(Box::new(import))));
        if let Outcome::Ok(Reply::Imported { scan, .. }) = &response.outcome {
            self.kept(scan.clone(), read.kept_at);
            // A folder that carried its state: its flat-field may be beside its RAWs, not where it says.
            self.find_flats_beside_scans();
        }
        self.restored(read.restored);
        response
    }

    /// "Start over" (FR-IMP-09): `import`, the folder as it will be once
    /// what it has, `found`, is set aside, nothing deleted. The core says
    /// first whether both may go ahead, so a refused import moves nothing
    /// (#349).
    fn import_over(&mut self, found: FolderSettings, import: FolderImport) -> Response {
        if let Err(e) = self.core.importing_over(&found, &import) {
            return self.refuse(e);
        }
        let suffix = if matches!(found, FolderSettings::Unreadable { .. }) {
            "damaged"
        } else {
            "previous"
        };
        if let Err(e) = self.set_aside(&import.path, suffix) {
            return self.refuse(e);
        }
        let response = self.run(Input::Fact(Fact::Import(Box::new(import))));
        if let Outcome::Ok(Reply::Imported { scan, .. }) = &response.outcome {
            self.kept(scan.clone(), None);
        }
        response
    }

    /// A sampler (§9.3): `sample` reads the frame's pixels, and the core
    /// decides from the `fact` they make.
    fn sampled<T>(
        &mut self,
        frame: FrameId,
        sample: impl FnOnce(&Previews, &SampleJob) -> Result<T, SampleError>,
        fact: impl FnOnce(SampleJob, FrameId, T) -> Fact,
    ) -> Response {
        let job = match self.core.sample_job(&frame) {
            Ok(job) => job,
            Err(e) => return self.refuse(e),
        };
        match sample(&self.previews, &job) {
            Ok(found) => self.run(Input::Fact(fact(job, frame, found))),
            Err(e) => self.refuse(sample_refused(e, job)),
        }
    }

    /// Folders gone and come back (FR-LIB-11): the core decides what
    /// follows from which are there.
    fn check_scans(&mut self) -> Response {
        // A scan the core has read: its RAW files now, renamed or gone since (FR-DATA-07).
        let scans: Vec<_> = self
            .core
            .scans()
            .into_iter()
            .map(|(scan, folder)| {
                let frames = self
                    .core
                    .is_loaded(&scan)
                    .then(|| self.core.frames_of(&scan));
                (scan, folder, frames)
            })
            .collect();
        let folders = files::check_folders(&scans, Path::is_dir);
        self.run(Input::Fact(Fact::FoldersChecked { folders }));
        self.save_back_online();
        // And their flat-field files: one beside a scan's RAWs is
        // found there; one gone is left out of the renders, and
        // says so, rather than failing them.
        self.find_flats_beside_scans();
        self.previews.check_flats(self.core.flats_in_use());
        self.reply(Reply::Done)
    }

    /// "Locate…": the chosen folder, and those the other offline scans
    /// would be at if they moved with it; the core decides.
    fn relink_scan(&mut self, scan: ScanId, path: PathBuf) -> Response {
        let mut restored = Vec::new();
        let others = self
            .core
            .relink_candidates(&scan, &path)
            .into_iter()
            .filter(|(_, p)| p.is_dir())
            .map(|(scan, p)| FoundScan {
                scan,
                folder: self.found(p, &mut restored),
            })
            .collect();
        let chosen = Box::new(self.found(path, &mut restored));
        let response = self.run(Input::Fact(Fact::Relink {
            scan,
            chosen,
            others,
        }));
        self.save_back_online();
        self.find_flats_beside_scans();
        self.restored(restored);
        response
    }

    /// "Start over": a damaged scan's state set aside, nothing
    /// deleted, and the scan made anew from its folder's RAW files. The
    /// core says first whether it can be.
    fn start_over(&mut self, scan: ScanId) -> Response {
        let files = self
            .core
            .folder(&scan)
            .map(|folder| files::raw_files(&folder, &[]))
            .unwrap_or_default();
        let folder = match self.core.starting_over(&scan, &files) {
            Ok(folder) => folder,
            Err(e) => return self.refuse(e),
        };
        if let Err(e) = self.set_aside(&folder, "damaged") {
            return self.refuse(e);
        }
        let response = self.run(Input::Fact(Fact::StartedOver {
            scan: scan.clone(),
            files,
        }));
        self.kept(scan, None);
        response
    }

    /// Bring back a scan's earlier settings (FR-DATA-08). They're read whole
    /// first, and the core says whether they may come back; then what the
    /// scan has still to save is saved, the two change places, nothing
    /// deleted, and the core takes the folder's scan as it is now. If it
    /// can't, they change places again.
    fn bring_back(&mut self, scan: ScanId, name: String) -> Response {
        let Some(settings) = self
            .core
            .folder(&scan)
            .and_then(|f| files::peek_earlier(&self.dirs, &f, &name))
        else {
            return self.refuse(CommandError::NotFound {
                what: Thing::EarlierSettings,
                id: name,
            });
        };
        // A folder that can't be listed has none.
        let names = self
            .core
            .folder(&scan)
            .and_then(|f| folder::names(&f).ok())
            .unwrap_or_default();
        let folder = match self.core.bringing_back(&scan, &settings, &names) {
            Ok(folder) => folder,
            Err(e) => return self.refuse(e),
        };
        self.save_all();
        let set_aside = match files::bring_back(&self.dirs, &folder, &name) {
            Ok(set_aside) => set_aside,
            Err(e) => {
                log::warn!(
                    "couldn't bring back {}'s settings {name}: {e}",
                    folder.display()
                );
                return self.refuse(CommandError::NotWritten {
                    problem: files::file_problem(&e),
                    file: folder,
                });
            }
        };
        log::info!(
            "brought back {}'s settings {name}; its own are kept as {set_aside:?}",
            folder.display()
        );
        let read = files::read_scan(&self.dirs, &folder, &mut self.ids);
        unreadable_logged(&read);
        let files = files::identify(&folder, &names, read.frames());
        let response = match read.state {
            FolderState::Saved { scan: state } => self.run(Input::Fact(Fact::BroughtBack {
                scan,
                path: folder.clone(),
                files,
                state,
                set_aside: set_aside.clone(),
            })),
            FolderState::Unreadable { problem } => {
                self.refuse(CommandError::UnreadableState { problem })
            }
            FolderState::Fresh => self.refuse(CommandError::NotFound {
                what: Thing::EarlierSettings,
                id: name.clone(),
            }),
        };
        match &response.outcome {
            Outcome::Ok(Reply::BroughtBack { scan, .. }) => {
                self.kept(scan.clone(), read.kept_at);
                self.restored(read.restored);
            }
            // The two change places again: the scan's own settings back
            // where they were, the earlier ones aside as before.
            _ => {
                let back = match &set_aside {
                    Some(own) => files::bring_back(&self.dirs, &folder, own).map(|_| ()),
                    None => files::set_aside(&self.dirs, &folder, &name).map(|_| ()),
                };
                if let Err(e) = back {
                    log::warn!(
                        "couldn't put {}'s settings back as they were: {e}",
                        folder.display()
                    );
                }
            }
        }
        response
    }

    /// The core's commands, once the shell has read what they need.
    fn core_command(&mut self, command: Command) -> Response {
        // A folder gone since it was last looked at is offline before
        // the command: the scan it opens, or the one open, which it
        // may edit. An edit never waits for the window's focus to
        // find out (FR-LIB-11).
        let opening = if let Command::OpenScan { scan, .. } = &command {
            Some(scan.clone())
        } else {
            None
        };
        for scan in opening.into_iter().chain(self.core.open_scan().cloned()) {
            self.offline_if_gone(&scan);
        }
        // Removed from the library, a scan is forgotten: what it has still to save goes first.
        if matches!(command, Command::RemoveFromLibrary { apply: true, .. }) {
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
        let accepting = match &command {
            Command::ApplyAction {
                frame,
                action: Action::Accept | Action::ToggleAccept | Action::AcceptStrip,
            } => Some(frame.clone()),
            _ => None,
        };
        let response = self.run(Input::Command(command));
        // Each accept's time, for the usability test (FR-HELP-04, NFR-PERF-06).
        if let (Some(frame), Outcome::Ok(Reply::Changed { frames: n @ 1.. })) =
            (accepting, &response.outcome)
        {
            log::info!(target: "halid::accept", "frame {frame}: {n} changed");
        }
        // Everything is saved when a scan closes (FR-DATA-03).
        if closing {
            self.save_all();
        }
        response
    }

    /// Set a scan folder's state aside as `<name>.<suffix>`, to start it
    /// over: what the user is told when it can't be.
    fn set_aside(&self, folder: &std::path::Path, suffix: &str) -> Result<(), CommandError> {
        match files::set_aside(&self.dirs, folder, suffix) {
            Ok(moved) => {
                log::info!(
                    "started {} over: its settings are kept as {moved:?}",
                    folder.display()
                );
                Ok(())
            }
            Err(e) => {
                log::warn!("couldn't set {}'s settings aside: {e}", folder.display());
                Err(CommandError::NotWritten {
                    problem: files::file_problem(&e),
                    file: folder.to_path_buf(),
                })
            }
        }
    }

    /// A folder for a relink: its RAW files by name, and its saved state.
    /// The files of it that came back from their `.bak` go in `restored`.
    fn found(&mut self, path: PathBuf, restored: &mut Vec<PathBuf>) -> FoundFolder {
        let read = files::read_scan(&self.dirs, &path, &mut self.ids);
        unreadable_logged(&read);
        let files = files::raw_files(&path, read.frames());
        restored.extend(read.restored);
        FoundFolder {
            path,
            files,
            state: read.state,
        }
    }

    /// Read a scan's folder and tell the core what was found: its files,
    /// none (it isn't this scan's folder any more), or why they can't be
    /// read (NFR-REL-02).
    fn load(&mut self, scan: ScanId, folder: PathBuf) -> Response {
        let read = files::read_scan(&self.dirs, &folder, &mut self.ids);
        // Once, not at every command that reads it again.
        if matches!(&read.state, FolderState::Unreadable { problem } if self.core.unreadable(&scan) != Some(problem))
        {
            unreadable_logged(&read);
        }
        let files = files::raw_files(&folder, read.frames());
        let fact = match read.state {
            FolderState::Saved { scan: saved } => {
                let ExistingScan { file, variants } = *saved;
                Fact::ScanLoaded {
                    scan: scan.clone(),
                    file: Box::new(file),
                    variants,
                    files,
                }
            }
            FolderState::Fresh => Fact::ScanUnavailable { scan: scan.clone() },
            FolderState::Unreadable { problem } => Fact::ScanUnreadable {
                scan: scan.clone(),
                problem,
            },
        };
        let response = self.run(Input::Fact(fact));
        if self.core.is_loaded(&scan) {
            self.kept(scan, read.kept_at);
        }
        self.restored(read.restored);
        response
    }

    /// Tell the core where a scan's state is kept, when that changed: in its
    /// folder, or in the data directory's fallback (FR-DATA-02).
    fn kept(&mut self, scan: ScanId, at: Option<PathBuf>) {
        if self.core.kept_at(&scan) != at.as_deref() {
            self.run(Input::Fact(Fact::KeptAt { scan, at }));
        }
    }

    /// Tell the user which damaged files came back from their `.bak`.
    fn restored(&mut self, files: Vec<PathBuf>) {
        if !files.is_empty() {
            self.run(Input::Fact(Fact::Restored { files }));
        }
    }

    /// A result of background work.
    pub fn fact(&mut self, fact: Fact) {
        self.run(Input::Fact(fact));
    }

    /// A folder to import, read: its thumbnails are served (`listed`,
    /// §9.4) before the UI hears of its listing. A read the core no longer
    /// wants is dropped, and the folder on show keeps its thumbnails.
    pub fn folder_read(&mut self, read: folder::Read) {
        if self.core.reading_folder() != Some(read.rev) {
            return;
        }
        self.previews.list_folder(read.path, read.thumbnails);
        self.fact(Fact::FolderRead {
            rev: read.rev,
            files: read.files,
        });
    }

    fn run(&mut self, input: Input) -> Response {
        let out = self.core.handle(input);
        // Renders are queued before the UI hears of the change, so a preview
        // it asks for is already on its way.
        self.carry_out(out.effects);
        (self.on_batch)(out.batch);
        for (scan, folder) in std::mem::take(&mut self.reads) {
            self.load(scan, folder);
        }
        for answer in std::mem::take(&mut self.answers) {
            self.run(Input::Fact(answer));
        }
        out.response
    }

    fn carry_out(&mut self, effects: Vec<Effect>) {
        let now = Instant::now();
        for effect in effects {
            match effect {
                Effect::Write { doc } => self.autosave.schedule(doc, now),
                Effect::ReadScan { scan, folder } => self.reads.push((scan, folder)),
                Effect::DropPreviews {
                    scan,
                    folder,
                    files,
                } => self.previews.forget(&scan, &folder, &files),
                Effect::DeleteVariant {
                    folder,
                    scan,
                    variant,
                } => {
                    self.autosave.cancel(&DocRef::Variant {
                        scan: scan.clone(),
                        variant: variant.clone(),
                    });
                    if let Err(e) = files::delete_variant(&self.dirs, &folder, &variant) {
                        log::warn!(
                            "couldn't delete variant {variant} in {}: {e}",
                            folder.display()
                        );
                        self.answers.push(Fact::VariantNotDeleted {
                            scan,
                            variant,
                            problem: save_problem(&e),
                        });
                    }
                }
                Effect::Analyse {
                    scan,
                    variant,
                    rev,
                    source,
                    look,
                    frames,
                } => self
                    .previews
                    .analyse(scan, variant, rev, source, look, frames),
                Effect::Render {
                    scan,
                    variant,
                    source,
                    look,
                    lab,
                    frames,
                } => self
                    .previews
                    .render(scan, variant, source, look, lab, frames),
                Effect::FrameFiles {
                    scan,
                    folder,
                    frames,
                } => self.previews.frame_files(&scan, &folder, &frames),
                Effect::CheckFlats { flats } => self.previews.check_flats(flats),
                Effect::CheckImportFlat { flat, folder, rev } => {
                    self.previews.check_import_flat(flat, folder, rev)
                }
                Effect::ReadFolder { path, rev, files } => self.folders.read(path, rev, files),
                Effect::StopReadingFolder => self.folders.stop(),
                Effect::Export { job } => self.exports.run(*job),
                Effect::CancelExport { job } => self.exports.cancel(job),
            }
        }
    }

    /// When the next autosave is due: never, when the engine saves only
    /// when asked.
    pub fn next_save(&self) -> Option<Instant> {
        self.autosave
            .next_due()
            .filter(|_| self.saving == Saving::AsYouGo)
    }

    pub fn save_due(&mut self, now: Instant) {
        if self.saving == Saving::AsYouGo {
            let due = self.autosave.take_due(now);
            self.save(due);
        }
    }

    /// Save everything now: a scan closed, or the app quits. Nothing, when
    /// the engine saves only when asked.
    pub fn save_all(&mut self) {
        if self.saving == Saving::AsYouGo {
            let all = self.autosave.take_all();
            self.save(all);
        }
    }

    /// Save a scan's documents that changed, now ([`Saving::WhenAsked`]):
    /// the files written, or why one wasn't. What isn't saved is kept to
    /// try again.
    pub fn save_scan(&mut self, scan: &ScanId) -> Result<Vec<PathBuf>, StoreError> {
        let docs = self.autosave.take_where(|doc| scan_of(doc) == Some(scan));
        let mut written = Vec::new();
        let mut first_error = None;
        for key in docs {
            match self.save_one(&key) {
                Ok(Some(file)) => written.push(file),
                Ok(None) => {}
                Err(e) => {
                    self.autosave.failed(key);
                    first_error.get_or_insert(e);
                }
            }
        }
        first_error.map_or(Ok(written), Err)
    }

    /// A document as the core has it now.
    pub fn document(&self, doc: &DocRef) -> Option<Doc> {
        self.core.document(doc)
    }

    /// Write documents as the core has them now; one that's gone since
    /// (a deleted variant) is skipped. A scan whose folder has gone goes
    /// offline instead: what it has to save waits until it's back.
    fn save(&mut self, docs: Vec<DocRef>) {
        for key in docs {
            if let Err(e) = self.save_one(&key) {
                self.autosave.failed(key.clone());
                match (&e, scan_of(&key)) {
                    (StoreError::Missing { .. }, Some(scan)) => self.offline_if_gone(&scan.clone()),
                    _ => {
                        log::warn!("couldn't save {key:?}: {e}");
                        self.run(Input::Fact(Fact::SaveFailed {
                            doc: key,
                            problem: save_problem(&e),
                        }));
                    }
                }
            }
        }
    }

    /// Write one document, telling the core where a scan's state went: the
    /// scan's file written, if it's a scan's.
    fn save_one(&mut self, key: &DocRef) -> Result<Option<PathBuf>, StoreError> {
        let Some(doc) = self.core.document(key) else {
            return Ok(None);
        };
        let written = files::save(&self.dirs, &doc)?;
        if let DocRef::Scan { scan } = key {
            self.kept(scan.clone(), written.kept_at);
        }
        Ok(written.file)
    }

    /// A loaded scan's flat-field file missing from where its setup says,
    /// but beside the scan's RAWs by its name, is located there: its folder
    /// was moved, or renamed, some way a relink didn't see, or its setup was
    /// saved on another computer.
    fn find_flats_beside_scans(&mut self) {
        for (scan, flat, folder) in self.core.scan_flats() {
            let beside = folder.join(halid_io::scan_store::saved_file_name(
                &flat.to_string_lossy(),
            ));
            if !flat.exists() && beside != flat && beside.is_file() {
                self.run(Input::Command(Command::RelinkFlat { scan, flat: beside }));
            }
        }
    }

    /// A scan offline once its folder has gone (FR-LIB-11).
    fn offline_if_gone(&mut self, scan: &ScanId) {
        if self.core.folder(scan).is_some_and(|f| !f.is_dir()) && !self.core.is_offline(scan) {
            self.run(Input::Fact(Fact::ScanUnavailable { scan: scan.clone() }));
        }
    }

    /// What scans back online have still to save, saved now: a change from
    /// just before their folder went, or roll details edited meanwhile.
    fn save_back_online(&mut self) {
        let core = &self.core;
        self.autosave.retry(Instant::now(), |doc| {
            scan_of(doc).is_some_and(|scan| !core.is_offline(scan))
        });
    }

    /// A reply from the shell itself: nothing changed, so it is caught up
    /// with the last batch.
    fn reply(&self, value: Reply) -> Response {
        Response {
            seq: self.core.seq(),
            outcome: Outcome::Ok(value),
        }
    }

    fn refuse(&self, error: CommandError) -> Response {
        Response {
            seq: self.core.seq(),
            outcome: Outcome::Error(error),
        }
    }
}

/// What went wrong reading a folder's saved state, logged.
fn unreadable_logged(read: &files::ReadScan) {
    if let Some(why) = &read.failed {
        log::warn!("couldn't read saved state: {why}");
    }
}

/// Why a sampler was refused.
fn sample_refused(e: SampleError, job: SampleJob) -> CommandError {
    match e {
        SampleError::NotAnalysed => CommandError::NotAnalysed { scan: job.scan },
        SampleError::Unreadable(problem) => CommandError::Unreadable {
            file: job.frame.file,
            problem,
        },
        SampleError::EmptyRegion => CommandError::EmptyRegion,
    }
}

/// What the UI is told of a save that failed: what went wrong is logged.
fn save_problem(e: &StoreError) -> SaveProblem {
    match e {
        StoreError::TooNew {
            found, supported, ..
        } => SaveProblem::Newer {
            found: *found,
            supported: *supported,
        },
        StoreError::Missing { .. } => SaveProblem::FolderGone,
        e => SaveProblem::File {
            problem: files::file_problem(e),
        },
    }
}

fn scan_of(doc: &DocRef) -> Option<&ScanId> {
    match doc {
        DocRef::Scan { scan } | DocRef::Variant { scan, .. } => Some(scan),
        _ => None,
    }
}
