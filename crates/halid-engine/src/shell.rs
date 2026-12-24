//! The shell around the core (§9.3), one input at a time on the engine's thread.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Instant;

use halid_core::model::{Date, ScanId};
use halid_io::{RandomIds, StoreError};
use halid_state::{
    Action, Batch, Command, Core, Decision, DocRef, Effect, ExistingScan, Fact, FileProblem,
    FlatFound, FlatGuess, FlatReport, FolderImport, FolderState, FoundFolder, FoundScan, GoneScan,
    ImportTarget, Input, Outcome, Reply, Response, SampleProblem, SaveProblem, ScanToLoad,
    SettingsChoice, SetupDraft, StateProblem,
};

use crate::autosave::Autosave;
use crate::export::Exports;
use crate::files::{self, Dirs};
use crate::find;
use crate::folder;
use crate::previews::{Previews, SampleError};
use crate::writer::Writer;

pub type OnBatch = Box<dyn FnMut(Batch) + Send>;

pub struct Shell {
    core: Core,
    dirs: Dirs,
    autosave: Autosave,
    writer: Writer,
    previews: Arc<Previews>,
    exports: Arc<Exports>,
    on_batch: OnBatch,
    /// For migrating M0 folders, whose rolls and scans had no IDs.
    ids: RandomIds,
    /// After the batch that asked ([`Effect::ReadScan`]), so the UI hears of them in order.
    reads: Vec<(ScanId, PathBuf, Option<StateProblem>)>,
    folders: folder::Reader,
    look: files::Look,
    /// Its thumbnails held while the core says whether to show it ([`Effect::ShowFolder`]).
    read: Option<folder::Read>,
    /// After the batch that asked ([`Effect::FindFlats`]).
    finds: Vec<FlatGuess>,
    /// Told the core after the batch, in order; a [`Reply::Pending`] input gets the core's answer.
    answers: Vec<Fact>,
    /// After the batch that asked ([`Effect::BringBack`]), as bringing them back saves first.
    bring_backs: Vec<(ScanId, PathBuf, String)>,
    /// After the batch that asked ([`Effect::SaveAll`]): a save may find a folder gone.
    saving_all: bool,
    /// The revision of the search for scans wanted ([`Effect::FindScans`]); 0 for none.
    finding: Arc<AtomicU64>,
    /// The data directory, held while the shell runs ([`halid_io::dirs::hold`]).
    _held: std::fs::File,
}

impl Shell {
    /// A scan's files are read when a command needs them.
    pub fn start(
        dirs: Dirs,
        writer: Writer,
        previews: Arc<Previews>,
        exports: Arc<Exports>,
        folders: folder::Reader,
        look: files::Look,
        on_batch: OnBatch,
    ) -> Result<Self, StoreError> {
        // One copy of Halid writes a library at a time.
        let held = halid_io::dirs::hold(&dirs.data)?;
        let (init, restored) = files::load(&dirs)?;
        let mut shell = Self {
            core: Core::new(init, Box::new(RandomIds)),
            dirs,
            autosave: Autosave::default(),
            writer,
            previews,
            exports,
            on_batch,
            ids: RandomIds,
            reads: Vec::new(),
            folders,
            look,
            read: None,
            finds: Vec::new(),
            answers: Vec::new(),
            bring_backs: Vec::new(),
            saving_all: false,
            finding: Arc::default(),
            _held: held,
        };
        shell.run(Input::Fact(Fact::Started));
        shell.restored(restored);
        Ok(shell)
    }

    pub fn dispatch(&mut self, command: Command) -> Response {
        let accepting = match &command {
            Command::ApplyAction {
                frame,
                action: Action::Accept | Action::ToggleAccept,
                ..
            } => Some(frame.clone()),
            Command::Decide {
                frames,
                decision: Decision::Accept | Decision::ToggleAccept,
                ..
            } => frames.first().cloned(),
            _ => None,
        };
        let response = self.run(Input::Command(command));
        // Each accept's time (FR-HELP-04, NFR-PERF-06).
        if let (Some(frame), Outcome::Ok(Reply::Changed { frames: n @ 1.. })) =
            (accepting, &response.outcome)
        {
            log::info!(target: "halid::accept", "frame {frame}: {n} changed");
        }
        response
    }

    /// Its RAW files and its state, or, starting over, its settings untouched.
    #[allow(clippy::too_many_arguments)]
    fn read_import(
        &mut self,
        path: PathBuf,
        target: ImportTarget,
        setup: Option<SetupDraft>,
        recipe: Option<String>,
        scan_date: Option<Date>,
        settings: Option<SettingsChoice>,
        upside_down: bool,
    ) {
        // The setup's flat-field too: the core leaves it out and puts the rest in frame order.
        let names = folder::names(&path);
        // Start over: the core sets its settings aside first (FR-IMP-09).
        let found = (settings == Some(SettingsChoice::StartOver))
            .then(|| files::peek_settings(&self.dirs, &path))
            .flatten();
        if let Some(found) = found {
            self.answers.push(Fact::Import(Box::new(FolderImport {
                files: files::identify(&path, &names, &[]),
                path,
                target,
                setup,
                recipe,
                scan_date,
                state: FolderState::Fresh,
                settings,
                aside: Some(found),
                upside_down,
            })));
            return;
        }
        // A folder keeps its state (FR-LIB-12), an M0 one migrated; an unreadable one is refused.
        let read = files::read_scan(&self.dirs, &path, &mut self.ids);
        unreadable_logged(&read);
        let files = files::identify(&path, &names, read.frames());
        let carried = match &read.state {
            FolderState::Saved { scan } => Some(scan.file.scan.id.clone()),
            FolderState::Fresh | FolderState::Unreadable { .. } => None,
        };
        self.answers.push(Fact::Import(Box::new(FolderImport {
            path,
            files,
            target,
            setup,
            recipe,
            scan_date,
            state: read.state,
            settings,
            aside: None,
            upside_down,
        })));
        if let (Some(scan), Some(at)) = (carried, read.kept_at) {
            self.answers.push(Fact::KeptAt { scan, at: Some(at) });
        }
        if !read.restored.is_empty() {
            self.answers.push(Fact::Restored {
                files: read.restored,
            });
        }
    }

    /// What the scan has to save is saved first; the two change places, nothing deleted.
    fn bring_back(&mut self, scan: ScanId, folder: PathBuf, name: String) {
        self.save_all();
        let set_aside = match files::bring_back(&self.dirs, &folder, &name) {
            Ok(set_aside) => set_aside,
            Err(e) => {
                log::warn!(
                    "couldn't bring back {}'s settings {name}: {e}",
                    folder.display()
                );
                self.answers.push(Fact::NotBroughtBack {
                    problem: files::file_problem(&e),
                    folder,
                });
                return;
            }
        };
        log::info!(
            "brought back {}'s settings {name}; its own are kept as {set_aside:?}",
            folder.display()
        );
        let names = folder::names(&folder);
        let read = files::read_scan(&self.dirs, &folder, &mut self.ids);
        unreadable_logged(&read);
        self.answers.push(Fact::BroughtBack {
            files: files::identify(&folder, &names, read.frames()),
            scan,
            name,
            path: folder,
            state: read.state,
            set_aside,
            kept_at: read.kept_at,
            restored: read.restored,
        });
    }

    /// As `<.halid>.<name>`, to start it over ([`Effect::SetAside`]).
    fn set_aside(&self, folder: &std::path::Path, name: &str) -> Option<FileProblem> {
        match files::set_aside(&self.dirs, folder, name) {
            Ok(moved) => {
                log::info!(
                    "started {} over: its settings are kept as {moved:?}",
                    folder.display()
                );
                None
            }
            Err(e) => {
                log::warn!("couldn't set {}'s settings aside: {e}", folder.display());
                Some(files::file_problem(&e))
            }
        }
    }

    /// For a relink; files that came back from their `.bak` go in `restored`.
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

    /// Its files, none (no longer this scan's folder) or why not (NFR-REL-02); new problems logged.
    fn read_scan(&mut self, scan: ScanId, folder: PathBuf, unreadable: Option<StateProblem>) {
        let read = files::read_scan(&self.dirs, &folder, &mut self.ids);
        if matches!(&read.state, FolderState::Unreadable { problem } if unreadable.as_ref() != Some(problem))
        {
            unreadable_logged(&read);
        }
        let files = files::raw_files(&folder, read.frames());
        self.answers.push(match read.state {
            FolderState::Saved { scan: saved } => {
                let ExistingScan {
                    file,
                    variants,
                    stamps,
                } = *saved;
                Fact::ScanLoaded {
                    scan,
                    file: Box::new(file),
                    variants,
                    files,
                    kept_at: read.kept_at,
                    stamps,
                }
            }
            FolderState::Fresh => Fact::ScanUnavailable {
                gone: (!(self.look)(&folder)).then(|| files::gone_from(&folder, &*self.look)),
                scan,
            },
            FolderState::Unreadable { problem } => Fact::ScanUnreadable { scan, problem },
        });
        if !read.restored.is_empty() {
            self.answers.push(Fact::Restored {
                files: read.restored,
            });
        }
    }

    /// Tell the user which damaged files came back from their `.bak`.
    fn restored(&mut self, files: Vec<PathBuf>) {
        if !files.is_empty() {
            self.run(Input::Fact(Fact::Restored { files }));
        }
    }

    pub fn fact(&mut self, fact: Fact) {
        self.run(Input::Fact(fact));
    }

    /// A read the core no longer wants is dropped; the folder on show keeps its thumbnails.
    pub fn folder_read(&mut self, mut read: folder::Read) {
        let fact = Fact::FolderRead {
            rev: read.rev,
            files: std::mem::take(&mut read.files),
        };
        self.read = Some(read);
        self.fact(fact);
        self.read = None;
    }

    fn run(&mut self, input: Input) -> Response {
        let out = self.core.handle(input);
        // Before the UI hears of the change, so a preview it asks for is already on its way.
        self.carry_out(out.effects);
        (self.on_batch)(out.batch);
        for (scan, folder, name) in std::mem::take(&mut self.bring_backs) {
            self.bring_back(scan, folder, name);
        }
        if std::mem::take(&mut self.saving_all) {
            self.save_all();
            self.answers.push(Fact::SavedAll);
        }
        for (scan, folder, unreadable) in std::mem::take(&mut self.reads) {
            self.read_scan(scan, folder, unreadable);
        }
        // An input waiting on the shell's answers gets the core's reply to them.
        let mut response = out.response;
        for answer in std::mem::take(&mut self.answers) {
            let answered = self.run(Input::Fact(answer));
            if response.outcome == Outcome::Ok(Reply::Pending) {
                response = answered;
            }
        }
        let found: Vec<FlatFound> = std::mem::take(&mut self.finds)
            .into_iter()
            .filter(|f| !f.flat.exists())
            .filter_map(|f| {
                Some(FlatFound {
                    scan: f.scan,
                    at: f.places.into_iter().find(|p| p.is_file())?,
                })
            })
            .collect();
        if !found.is_empty() {
            self.run(Input::Fact(Fact::FlatsFound { flats: found }));
        }
        response
    }

    fn carry_out(&mut self, effects: Vec<Effect>) {
        let now = Instant::now();
        for effect in effects {
            if touches_saved_state(&effect) {
                self.writer.settle();
            }
            match effect {
                Effect::Write { doc } => self.autosave.schedule(doc, now),
                Effect::ReadScan {
                    scan,
                    folder,
                    unreadable,
                } => self.reads.push((scan, folder, unreadable)),
                Effect::LookFor { folders } => {
                    let scans: Vec<_> = folders
                        .into_iter()
                        .map(|f| (f.scan, f.folder, None))
                        .collect();
                    self.answers.push(Fact::LookedFor {
                        gone: files::check_folders(&self.dirs, &scans, &*self.look)
                            .into_iter()
                            .filter_map(|c| {
                                Some(GoneScan {
                                    gone: c.gone?,
                                    scan: c.scan,
                                })
                            })
                            .collect(),
                    });
                }
                Effect::LookAfter { scan, folder } => {
                    let look = self.look.clone();
                    self.previews.aside(move |report| {
                        let gone = (!look(&folder)).then(|| files::gone_from(&folder, &*look));
                        report(Fact::LookedAfter { scan, folder, gone });
                    });
                }
                Effect::CheckDestination { folder, names } => {
                    let writable = files::writable(&folder);
                    let existing = names
                        .into_iter()
                        .filter(|n| folder.join(n).exists())
                        .collect();
                    self.answers.push(Fact::DestinationChecked {
                        folder,
                        writable,
                        existing,
                    });
                }
                Effect::CheckWritable { folder } => self.previews.aside(move |report| {
                    let writable = files::writable(&folder);
                    report(Fact::DestinationChecked {
                        folder,
                        writable,
                        existing: Vec::new(),
                    });
                }),
                Effect::SaveAll => self.saving_all = true,
                Effect::KeepThumbs { scans } => self.previews.keep_thumbs_of(&scans),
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
                    if let Err(e) = files::delete_variant(&self.dirs, &folder, &scan, &variant) {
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
                    stock_axis,
                } => self
                    .previews
                    .analyse(scan, variant, rev, source, look, frames, stock_axis),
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
                Effect::FindFlats { flats } => self.finds.extend(flats),
                Effect::CheckFlat { flat, folder } => {
                    let check = match folder::check_flat(&flat, folder.as_deref()) {
                        Ok(r) => {
                            // Kept before the core hears, so the picture is there once the UI does.
                            if let Some(picture) = r.picture {
                                self.previews.keep_flat(flat, picture);
                            }
                            FlatReport::Checked {
                                warnings: r.warnings,
                                peak: r.peak,
                                camera: r.camera,
                            }
                        }
                        Err(error) => FlatReport::Refused { error },
                    };
                    self.answers.push(Fact::FlatChecked { check });
                }
                Effect::WriteKeyMap { path, overrides } => {
                    let problem = halid_io::library_store::export_keymap(&path, &overrides)
                        .err()
                        .map(|e| {
                            log::warn!("couldn't export the key map: {e}");
                            files::file_problem(&e)
                        });
                    self.answers.push(Fact::KeyMapWritten { path, problem });
                }
                Effect::ReadKeyMap { path } => {
                    let (overrides, problem) = match halid_io::library_store::read_keymap(&path) {
                        Ok(Some(read)) => (read.value, None),
                        Ok(None) => (
                            Vec::new(),
                            Some(StateProblem::Unreadable {
                                file: path,
                                problem: FileProblem::NotFound,
                            }),
                        ),
                        Err(e) => {
                            log::warn!("couldn't read the key map: {e}");
                            (Vec::new(), Some(files::state_problem(e)))
                        }
                    };
                    self.answers.push(Fact::KeyMapRead { overrides, problem });
                }
                // The samplers read the frame's pixels, then the core decides (§9.3).
                Effect::SampleNeutral { job, region, apply } => {
                    let fact = match self.previews.sample_neutral(&job, region) {
                        Ok(n) => Fact::NeutralSampled {
                            scan: job.scan,
                            variant: job.variant,
                            frame: job.frame.frame,
                            n,
                            apply,
                        },
                        Err(e) => Fact::SampleFailed {
                            scan: job.scan,
                            file: job.frame.file,
                            problem: sample_problem(e),
                        },
                    };
                    self.answers.push(fact);
                }
                Effect::SampleBase { job, region, apply } => {
                    let fact = match self.previews.sample_base(&job, region) {
                        Ok((on, base)) => Fact::BaseSampled {
                            scan: job.scan,
                            variant: job.variant,
                            frame: job.frame.frame,
                            on,
                            base,
                            apply,
                        },
                        Err(e) => Fact::SampleFailed {
                            scan: job.scan,
                            file: job.frame.file,
                            problem: sample_problem(e),
                        },
                    };
                    self.answers.push(fact);
                }
                Effect::PeekEarlier { scan, folder, name } => {
                    let settings = files::peek_earlier(&self.dirs, &folder, &name);
                    let files = folder::names(&folder);
                    self.answers.push(Fact::EarlierPeeked {
                        scan,
                        name,
                        settings,
                        files,
                    });
                }
                Effect::BringBack { scan, folder, name } => {
                    self.bring_backs.push((scan, folder, name));
                }
                Effect::SwapBack { folder, own, name } => {
                    let back = match &own {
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
                Effect::ReadImport {
                    path,
                    target,
                    setup,
                    recipe,
                    scan_date,
                    settings,
                    upside_down,
                } => self.read_import(
                    path,
                    target,
                    setup,
                    recipe,
                    scan_date,
                    settings,
                    upside_down,
                ),
                Effect::ReadRelink {
                    scan,
                    chosen,
                    others,
                } => {
                    let mut restored = Vec::new();
                    let others = others
                        .into_iter()
                        .filter(|o| o.folder.is_dir())
                        .map(|ScanToLoad { scan, folder }| FoundScan {
                            scan,
                            folder: self.found(folder, &mut restored),
                        })
                        .collect();
                    let chosen = Box::new(self.found(chosen, &mut restored));
                    self.answers.push(Fact::Relink {
                        scan,
                        chosen,
                        others,
                    });
                    if !restored.is_empty() {
                        self.answers.push(Fact::Restored { files: restored });
                    }
                }
                Effect::CheckFolders { folders } => {
                    let (dirs, look) = (self.dirs.clone(), self.look.clone());
                    self.previews.aside(move |report| {
                        // Its folder's state and RAW files now, renamed or gone (FR-DATA-07).
                        let scans: Vec<_> = folders
                            .iter()
                            .map(|f| (f.scan.clone(), f.folder.clone(), f.frames.as_deref()))
                            .collect();
                        let folders = files::check_folders(&dirs, &scans, &*look);
                        report(Fact::FoldersChecked { folders });
                    });
                }
                Effect::FindScans { root, rev } => {
                    self.finding.store(rev, Ordering::SeqCst);
                    let (dirs, finding) = (self.dirs.clone(), self.finding.clone());
                    self.previews.aside(move |report| {
                        let wanted = || finding.load(Ordering::SeqCst) == rev;
                        let progress = |looked, found| {
                            if wanted() {
                                report(Fact::FindProgress { rev, looked, found });
                            }
                        };
                        let Some((looked, found)) = find::walk(&dirs, &root, &wanted, &progress)
                        else {
                            return;
                        };
                        if wanted() {
                            report(Fact::ScansFound { rev, looked, found });
                        }
                    });
                }
                Effect::StopFindingScans => self.finding.store(0, Ordering::SeqCst),
                Effect::CheckSaved { scan, folder, rev } => {
                    // What it has to save first: a change made elsewhere then refuses that save, and is asked about.
                    let due = self.autosave.take(|d| scan_of(d) == Some(&scan));
                    self.save(due);
                    self.settle();
                    let dirs = self.dirs.clone();
                    self.previews.aside(move |report| {
                        let stamps = files::saved_stamps(&dirs, &folder)
                            .inspect_err(|e| log::warn!("couldn't look at {scan}'s state: {e}"))
                            .ok();
                        report(Fact::SavedChecked { scan, rev, stamps });
                    });
                }
                Effect::ReadFound { rev, folders } => {
                    let dirs = self.dirs.clone();
                    self.previews.aside(move |report| {
                        let (folders, restored) = files::read_found(&dirs, &folders);
                        report(Fact::FoundRead {
                            rev,
                            folders,
                            restored,
                        });
                    });
                }
                Effect::SaveAgain { scans } => self
                    .autosave
                    .retry(now, |doc| scan_of(doc).is_some_and(|s| scans.contains(s))),
                Effect::ListFolder { path } => {
                    let files = folder::names(&path);
                    let settings = files::peek_settings(&self.dirs, &path);
                    let beside = folder::beside(&path);
                    self.answers.push(Fact::FolderFound {
                        path,
                        files,
                        settings,
                        beside,
                    });
                }
                Effect::StartOver { scan, folder } => self.answers.push(Fact::StartingOver {
                    scan,
                    files: files::raw_files(&folder, &[]),
                }),
                Effect::ReadCamera { raw } => self.answers.push(Fact::CameraRead {
                    camera: folder::camera(&raw),
                }),
                Effect::ReadEarlier { folder } => self.answers.push(Fact::EarlierRead {
                    earlier: files::earlier_settings(&self.dirs, &folder),
                }),
                Effect::SetAside { folder, name } => {
                    let problem = self.set_aside(&folder, &name);
                    self.answers.push(Fact::SetAside { folder, problem });
                }
                Effect::CheckImportFlat { flat, folder, rev } => {
                    self.previews.check_import_flat(flat, folder, rev)
                }
                Effect::ReadFolder { path, rev, files } => self.folders.read(path, rev, files),
                Effect::StopReadingFolder => self.folders.stop(),
                Effect::ShowFolder { rev } => {
                    if let Some(read) = self.read.take_if(|r| r.rev == rev) {
                        self.previews.list_folder(read.path, read.thumbnails);
                    }
                }
                Effect::Export { job } => self.exports.run(*job),
                Effect::CancelExport { job } => self.exports.cancel(job),
            }
        }
    }

    pub fn next_save(&self) -> Option<Instant> {
        self.autosave.next_due()
    }

    pub fn save_due(&mut self, now: Instant) {
        let due = self.autosave.take_due(now);
        self.save(due);
    }

    /// When a scan closes or the app quits: a failed save is tried again.
    pub fn save_all(&mut self) {
        self.settle();
        let all = self.autosave.take_all();
        self.save(all);
        self.settle();
    }

    /// The content now, written on the writer's thread; one gone since is skipped.
    fn save(&mut self, docs: Vec<DocRef>) {
        for key in docs {
            // Its last save's word first: the core expects to find what that wrote.
            if self.writer.holds(&key) {
                self.settle();
            }
            if let Some(doc) = self.core.document(&key) {
                self.writer.save(key, doc);
            }
        }
    }

    fn settle(&mut self) {
        self.writer.settle();
        self.saved();
    }

    /// Where a scan's state went, or why it couldn't be saved.
    pub fn saved(&mut self) {
        for (key, result) in self.writer.take_done() {
            match result.unwrap_or_else(|panic| std::panic::resume_unwind(panic)) {
                Ok(None) => {}
                Ok(Some(files::Wrote { stamp, kept_at })) => {
                    self.run(Input::Fact(Fact::Saved {
                        doc: key,
                        stamp,
                        kept_at,
                    }));
                }
                Err(e) => self.save_failed(key, e),
            }
        }
    }

    /// A scan whose folder has gone, or holds another's, goes offline.
    fn save_failed(&mut self, key: DocRef, e: StoreError) {
        self.autosave.failed(key.clone());
        match (&e, scan_of(&key)) {
            // Its folder has gone: the core puts it offline.
            (StoreError::Missing { .. } | StoreError::NotThisScan { .. }, Some(scan)) => {
                let gone = match &e {
                    StoreError::Missing { path } => Some(files::gone_from(path, &*self.look)),
                    _ => None,
                };
                let scan = scan.clone();
                self.run(Input::Fact(Fact::ScanUnavailable { scan, gone }));
            }
            (StoreError::ChangedElsewhere { found, .. }, _) => {
                let stamp = files::stamp(*found);
                self.run(Input::Fact(Fact::ChangedElsewhere { doc: key, stamp }));
            }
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

/// What reads, moves or deletes a scan's saved state waits for the saves in hand.
fn touches_saved_state(effect: &Effect) -> bool {
    match effect {
        Effect::ReadScan { .. }
        | Effect::DeleteVariant { .. }
        | Effect::PeekEarlier { .. }
        | Effect::BringBack { .. }
        | Effect::SwapBack { .. }
        | Effect::ReadImport { .. }
        | Effect::ReadRelink { .. }
        | Effect::ListFolder { .. }
        | Effect::ReadFound { .. }
        | Effect::ReadEarlier { .. }
        | Effect::SetAside { .. } => true,
        // A look is only whether the folder is there: it never waits.
        Effect::LookFor { .. }
        | Effect::LookAfter { .. }
        | Effect::Write { .. }
        | Effect::SaveAll
        | Effect::SaveAgain { .. }
        | Effect::CheckDestination { .. }
        | Effect::CheckWritable { .. }
        | Effect::KeepThumbs { .. }
        | Effect::DropPreviews { .. }
        | Effect::Analyse { .. }
        | Effect::Render { .. }
        | Effect::FrameFiles { .. }
        | Effect::CheckFlats { .. }
        | Effect::FindFlats { .. }
        | Effect::CheckFlat { .. }
        | Effect::WriteKeyMap { .. }
        | Effect::ReadKeyMap { .. }
        | Effect::SampleNeutral { .. }
        | Effect::SampleBase { .. }
        | Effect::CheckFolders { .. }
        | Effect::FindScans { .. }
        | Effect::StopFindingScans
        // It saves what it must and settles on its own.
        | Effect::CheckSaved { .. }
        | Effect::StartOver { .. }
        | Effect::ReadCamera { .. }
        | Effect::CheckImportFlat { .. }
        | Effect::ReadFolder { .. }
        | Effect::StopReadingFolder
        | Effect::ShowFolder { .. }
        | Effect::Export { .. }
        | Effect::CancelExport { .. } => false,
    }
}

fn unreadable_logged(read: &files::ReadScan) {
    if let Some(why) = &read.failed {
        log::warn!("couldn't read saved state: {why}");
    }
}

fn sample_problem(e: SampleError) -> SampleProblem {
    match e {
        SampleError::NotAnalysed => SampleProblem::NotAnalysed,
        SampleError::Unreadable(problem) => SampleProblem::Unreadable { problem },
        SampleError::EmptyRegion => SampleProblem::EmptyRegion,
    }
}

/// What went wrong goes in the log.
fn save_problem(e: &StoreError) -> SaveProblem {
    match e {
        StoreError::TooNew {
            found, supported, ..
        } => SaveProblem::Newer {
            found: *found,
            supported: *supported,
        },
        StoreError::Missing { .. } | StoreError::NotThisScan { .. } => SaveProblem::FolderGone,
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
