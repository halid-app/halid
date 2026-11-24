//! `halid-engine`: the app's backend (SPEC §9.3). It runs `halid-state`, the pure
//! core, on its own thread against real files:
//!
//! * the library and config files in the app's directories, and each
//!   scan's state in its folder (§9.6), read and written through `halid-io`;
//! * autosave: each document is written 500 ms after its last change,
//!   atomically, and everything is saved when a scan closes and on quit
//!   (FR-DATA-03);
//! * the commands that are file I/O: listing a folder to import, and
//!   reading its RAW files in the background for the core to sum up;
//!   checking a flat-field; importing; and looking for an offline folder
//!   again ([`folder`]);
//! * previews (§9.4): proxies made at import and cached, the roll's
//!   analysis, and renders on worker threads ([`previews`]);
//! * exports (§9.5): the core's export jobs, written in the background
//!   ([`export`]).
//!
//! Every batch of events goes to one callback, in order. The desktop app
//! (`app/`) sends commands from the UI to [`Engine::dispatch`] and the
//! batches back over a channel.
//!
//! `halid convert` runs it headless ([`Options`]): it saves only what it's
//! told to ([`Saving::WhenAsked`], [`Engine::save_scan`]), waits for its
//! work to be done ([`Engine::wait_idle`]), and reads back the documents
//! it would save ([`Engine::document`]).

mod activity;
pub mod analysis;
mod autosave;
mod budget;
mod cache;
pub mod export;
mod files;
pub mod folder;
mod frames;
pub mod previews;
mod shell;

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub use autosave::DELAY as AUTOSAVE_DELAY;
/// Where previews and thumbnails are kept: a large library's are made ahead (`halid golden library`).
pub use cache::Cache;
pub use files::{state_problem, Dirs, DIR_VAR};
use halid_core::model::ScanId;
/// What the previews' requests name: a before, a region, a clipping mask's end.
pub use halid_core::{geometry::Crop, gpu::Parity, model::BeforeShows, render::ClipEnd};
pub use halid_io::StoreError;
use halid_state::{Batch, Doc, DocRef, Fact, Request, Response};
pub use previews::{Ask, FrameKey, PreviewSize, Previews, SampleError, Size, View};
use shell::Shell;

enum Msg {
    Dispatch(Box<Request>, mpsc::Sender<Response>),
    /// A result of background work.
    Fact(Box<Fact>),
    /// A folder to import, read in the background.
    FolderRead(Box<folder::Read>),
    /// Save a scan's documents now ([`Saving::WhenAsked`]).
    SaveScan(ScanId, mpsc::Sender<Result<Vec<PathBuf>, StoreError>>),
    /// A document as the core has it.
    Document(DocRef, mpsc::Sender<Option<Doc>>),
    /// Answered once every message sent before it has been handled.
    Ping(mpsc::Sender<()>),
    /// Panic in the engine thread: how the tests check one is caught.
    #[cfg(test)]
    Panic,
    Shutdown(mpsc::Sender<()>),
}

/// The engine has stopped: it was shut down, or its thread panicked.
#[derive(Debug, thiserror::Error)]
#[error("the engine has stopped")]
pub struct Stopped;

/// Why [`Engine::save_scan`] didn't save.
#[derive(Debug, thiserror::Error)]
pub enum NotSaved {
    #[error(transparent)]
    Stopped(#[from] Stopped),
    #[error(transparent)]
    Store(#[from] StoreError),
}

/// When the engine writes its documents.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Saving {
    /// As they change, 500 ms after the last change, and everything when a
    /// scan closes and on quit (FR-DATA-03): the app. The engine holds the
    /// data directory while it runs ([`halid_io::dirs::hold`]), and doesn't
    /// start while another does.
    #[default]
    AsYouGo,
    /// Only a scan's, when [`Engine::save_scan`] is called: `halid convert`,
    /// which writes nothing it isn't told to (`--save`, which holds the
    /// data directory itself).
    WhenAsked,
}

/// Knobs for tuning experiments, from `halid convert`: never saved, and
/// never set by the app, whose renders and exports always use the defaults.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tuning {
    /// Exports with this print curve instead of the look's.
    pub print: Option<halid_core::PrintCurve>,
    /// The roll's levels leave outlier frames out (the default); without,
    /// every frame is pooled, as plain FR-LVL-01 says.
    pub outlier_rejection: bool,
    /// Exports from the superpixel decode (½ or ⅓ size), for quick drafts.
    pub draft: bool,
}

impl Default for Tuning {
    fn default() -> Self {
        Self {
            print: None,
            outlier_rejection: true,
            draft: false,
        }
    }
}

/// How an engine runs: [`Options::default`] is the app's.
#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// The preview worker threads.
    pub workers: usize,
    /// How the export runner is sized.
    pub exports: export::Sizing,
    pub saving: Saving,
    pub tuning: Tuning,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            workers: Previews::default_workers(),
            exports: export::Sizing::here(),
            saving: Saving::AsYouGo,
            tuning: Tuning::default(),
        }
    }
}

pub struct Engine {
    tx: mpsc::Sender<Msg>,
    thread: Mutex<Option<JoinHandle<()>>>,
    previews: Arc<Previews>,
    exports: Arc<export::Exports>,
}

impl Engine {
    /// Start on the files in `dirs`. `on_batch` gets every batch of events,
    /// in order, on the engine's thread.
    pub fn start(
        dirs: Dirs,
        on_batch: impl FnMut(Batch) + Send + 'static,
    ) -> Result<Self, StoreError> {
        Self::start_with(dirs, Options::default(), on_batch)
    }

    /// [`Engine::start`], run as `options` say.
    pub fn start_with(
        dirs: Dirs,
        options: Options,
        on_batch: impl FnMut(Batch) + Send + 'static,
    ) -> Result<Self, StoreError> {
        let (tx, rx) = mpsc::channel::<Msg>();
        let previews = Arc::new(Previews::start_with(
            dirs.cache.clone(),
            options.workers,
            options.tuning,
            report_to(tx.clone()),
        ));
        let exports = Arc::new(export::Exports::start(
            previews.clone(),
            options.exports,
            options.tuning,
            report_to(tx.clone()),
        ));
        let done = tx.clone();
        let folders = folder::Reader::new(report_to(tx.clone()), move |read| {
            let _ = done.send(Msg::FolderRead(Box::new(read)));
        });
        let (started, ready) = mpsc::channel();
        let shell_previews = previews.clone();
        let shell_exports = exports.clone();
        let thread = std::thread::Builder::new()
            .name("halid-engine".into())
            .spawn(move || {
                let mut shell = match Shell::start(
                    dirs,
                    options.saving,
                    shell_previews,
                    shell_exports,
                    folders,
                    Box::new(on_batch),
                ) {
                    Ok(shell) => {
                        let _ = started.send(Ok(()));
                        shell
                    }
                    Err(e) => {
                        let _ = started.send(Err(e));
                        return;
                    }
                };
                run(&mut shell, &rx);
            })
            .expect("can spawn the engine thread");
        ready.recv().expect("the engine reports its start")?;
        Ok(Self {
            tx,
            thread: Mutex::new(Some(thread)),
            previews,
            exports,
        })
    }

    /// The frames' previews, for the protocol that serves them (§9.4).
    pub fn previews(&self) -> Arc<Previews> {
        self.previews.clone()
    }

    /// Hear when the engine starts and stops having work under way: an
    /// analysis, a render or an export. The app keeps the system from
    /// napping it meanwhile.
    pub fn on_busy(&self, hook: impl Fn(bool) + Send + Sync + 'static) {
        self.previews.activity().on_change(hook);
    }

    /// Whether an export is being written: quitting asks first (§10.6).
    pub fn exporting(&self) -> bool {
        self.exports.busy()
    }

    /// Handle one command; returns once the core has, its batch already
    /// sent. Commands are handled one at a time, in the order they arrive.
    pub fn dispatch(&self, request: impl Into<Request>) -> Result<Response, Stopped> {
        self.ask(|reply| Msg::Dispatch(Box::new(request.into()), reply))
    }

    /// Save a scan's documents now, those that changed: its `scan.json` and
    /// variants, in its folder or the data directory's fallback
    /// (FR-DATA-02). The files written, in document order.
    pub fn save_scan(&self, scan: &ScanId) -> Result<Vec<PathBuf>, NotSaved> {
        Ok(self.ask(|reply| Msg::SaveScan(scan.clone(), reply))??)
    }

    /// A document as the core has it now, as it would be saved.
    pub fn document(&self, doc: DocRef) -> Result<Option<Doc>, Stopped> {
        self.ask(|reply| Msg::Document(doc, reply))
    }

    /// Wait, at most `at_most`, until the engine has nothing left to do: no
    /// analysis or render queued or under way, and what they found handed
    /// to the core, which set nothing new off. False if it never was.
    /// Exports aren't waited for: their jobs say when they're done.
    pub fn wait_idle(&self, at_most: Duration) -> Result<bool, Stopped> {
        let until = Instant::now() + at_most;
        loop {
            if !self
                .previews
                .wait_idle(until.saturating_duration_since(Instant::now()))
            {
                return Ok(false);
            }
            // What the work found was sent before this: once it's handled,
            // anything it set off is queued.
            self.ask(Msg::Ping)?;
            if self.previews.idle() {
                return Ok(true);
            }
        }
    }

    /// Send a message that has a reply, and wait for it.
    fn ask<T>(&self, msg: impl FnOnce(mpsc::Sender<T>) -> Msg) -> Result<T, Stopped> {
        let (reply, answer) = mpsc::channel();
        self.tx.send(msg(reply)).map_err(|_| Stopped)?;
        answer.recv().map_err(|_| Stopped)
    }

    /// Save everything and stop. Later calls do nothing.
    pub fn shutdown(&self) {
        let Some(thread) = self.thread.lock().expect("not poisoned").take() else {
            return;
        };
        let (done, wait) = mpsc::channel();
        if self.tx.send(Msg::Shutdown(done)).is_ok() {
            let _ = wait.recv();
        }
        let _ = thread.join();
        // Frames being written leave no file.
        self.exports.stop();
        self.previews.stop();
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Where background work's facts go: to the engine's thread, in order.
fn report_to(tx: mpsc::Sender<Msg>) -> impl Fn(Fact) + Send + Sync + 'static {
    move |fact| {
        let _ = tx.send(Msg::Fact(Box::new(fact)));
    }
}

/// The engine's loop: commands as they come, saves as they fall due.
///
/// A panic ends it (NFR-REL-03), once what was due to be saved is on disk:
/// the input that panicked gets no reply, and every later one is refused
/// with [`Stopped`]. The panic is in the log (FR-HELP-04).
fn run(shell: &mut Shell, rx: &mpsc::Receiver<Msg>) {
    loop {
        let msg = match shell.next_save() {
            Some(at) => rx.recv_timeout(at.saturating_duration_since(Instant::now())),
            None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        match catch_unwind(AssertUnwindSafe(|| step(shell, msg))) {
            Ok(true) => {}
            Ok(false) => return,
            Err(_) => {
                log::error!("the engine stopped after a panic; saving what it has");
                if catch_unwind(AssertUnwindSafe(|| shell.save_all())).is_err() {
                    log::error!("saving after the panic panicked too");
                }
                return;
            }
        }
    }
}

/// One message, then the saves that are due. False once the engine is to stop.
fn step(shell: &mut Shell, msg: Result<Msg, RecvTimeoutError>) -> bool {
    match msg {
        Ok(Msg::Dispatch(command, reply)) => {
            let _ = reply.send(shell.dispatch(*command));
        }
        Ok(Msg::Fact(fact)) => shell.fact(*fact),
        Ok(Msg::FolderRead(read)) => shell.folder_read(*read),
        Ok(Msg::SaveScan(scan, reply)) => {
            let _ = reply.send(shell.save_scan(&scan));
        }
        Ok(Msg::Document(doc, reply)) => {
            let _ = reply.send(shell.document(&doc));
        }
        Ok(Msg::Ping(reply)) => {
            let _ = reply.send(());
        }
        #[cfg(test)]
        Ok(Msg::Panic) => panic!("a panic in the engine thread, for a test"),
        Ok(Msg::Shutdown(done)) => {
            shell.save_all();
            let _ = done.send(());
            return false;
        }
        Err(RecvTimeoutError::Timeout) => {}
        Err(RecvTimeoutError::Disconnected) => {
            shell.save_all();
            return false;
        }
    }
    shell.save_due(Instant::now());
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use halid_core::model::Process;
    use halid_state::Command;

    #[test]
    fn a_panic_in_the_engine_thread_saves_what_was_due_then_stops() {
        let root = tempfile::tempdir().unwrap();
        let dirs = Dirs::under(root.path());
        let stocks = dirs
            .config
            .join(<halid_core::model::StocksFile as halid_io::library_store::AppFile>::NAME);
        let engine = Engine::start_with(
            dirs,
            Options {
                workers: 1,
                ..Options::default()
            },
            |_| {},
        )
        .unwrap();
        // A change autosave would write in 500 ms.
        engine
            .dispatch(Command::AddCustomStock {
                name: "Lomo 400".into(),
                process: Process::C41,
                iso: Some(400),
            })
            .unwrap();
        assert!(!stocks.exists());
        engine.tx.send(Msg::Panic).unwrap();
        assert!(matches!(engine.dispatch(Command::Snapshot), Err(Stopped)));
        assert!(
            std::fs::read_to_string(&stocks)
                .unwrap()
                .contains("Lomo 400"),
            "saved before it stopped"
        );
    }
}
