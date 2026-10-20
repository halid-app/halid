//! `halid-engine`: the app's backend (SPEC §9.3). It runs `halid-state`, the pure
//! core, on its own thread against real files:
//!
//! * the library and config files in the app's directories, and each
//!   scan's state in its folder (§9.6), read and written through `halid-io`;
//! * autosave: each document is written 500 ms after its last change,
//!   atomically, and everything is saved when a scan closes and on quit
//!   (FR-DATA-03);
//! * the commands that are file I/O: summing up a folder to import (its
//!   frame order, camera, capture window and flat-field candidate),
//!   checking a flat-field, importing, and looking for an offline folder
//!   again ([`folder`]);
//! * previews (§9.4): proxies made at import and cached, the roll's
//!   analysis, and renders on worker threads ([`previews`]);
//! * exports (§9.5): the core's export jobs, written in the background
//!   ([`export`]).
//!
//! Every batch of events goes to one callback, in order. The desktop app
//! (`app/`) sends commands from the UI to [`Engine::dispatch`] and the
//! batches back over a channel.

pub mod analysis;
pub mod export;
mod autosave;
mod budget;
mod cache;
mod files;
mod frames;
pub mod folder;
pub mod previews;
mod shell;

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Instant;

pub use autosave::DELAY as AUTOSAVE_DELAY;
/// Where previews and thumbnails are kept: a large library's are made ahead (`halid golden library`).
pub use cache::Cache;
pub use halid_io::StoreError;
use halid_state::{Batch, Fact, Request, Response};
pub use files::{Dirs, DIR_VAR};
pub use previews::{FrameKey, Previews, SampleError, Size, View};
/// What the previews' requests name: a before, a region, a clipping mask's end.
pub use halid_core::{geometry::Crop, gpu::Parity, model::BeforeShows, render::ClipEnd};
use shell::Shell;

enum Msg {
    Dispatch(Box<Request>, mpsc::Sender<Response>),
    /// A result of background work: an analysis or a render.
    Fact(Box<Fact>),
    /// Panic in the engine thread: how the tests check one is caught.
    #[cfg(test)]
    Panic,
    Shutdown(mpsc::Sender<()>),
}

/// The engine has stopped: it was shut down, or its thread panicked.
#[derive(Debug, thiserror::Error)]
#[error("the engine has stopped")]
pub struct Stopped;

pub struct Engine {
    tx: Mutex<mpsc::Sender<Msg>>,
    thread: Mutex<Option<JoinHandle<()>>>,
    previews: Arc<Previews>,
    exports: Arc<export::Exports>,
}

impl Engine {
    /// Start on the files in `dirs`. `on_batch` gets every batch of events,
    /// in order, on the engine's thread.
    pub fn start(dirs: Dirs, on_batch: impl FnMut(Batch) + Send + 'static) -> Result<Self, StoreError> {
        Self::start_with(dirs, Previews::default_workers(), on_batch)
    }

    /// [`Engine::start`] with `workers` preview threads.
    pub fn start_with(dirs: Dirs, workers: usize, on_batch: impl FnMut(Batch) + Send + 'static) -> Result<Self, StoreError> {
        Self::start_sized(dirs, workers, export::Sizing::here(), on_batch)
    }

    /// [`Engine::start`] with `workers` preview threads and the export
    /// runner sized as `exports` says (the export measurements, #116).
    pub fn start_sized(dirs: Dirs, workers: usize, exports: export::Sizing, on_batch: impl FnMut(Batch) + Send + 'static) -> Result<Self, StoreError> {
        let (tx, rx) = mpsc::channel::<Msg>();
        let facts = Mutex::new(tx.clone());
        let previews = Arc::new(Previews::start(dirs.cache.clone(), workers, move |fact| {
            let _ = facts.lock().expect("not poisoned").send(Msg::Fact(Box::new(fact)));
        }));
        let export_facts = Mutex::new(tx.clone());
        let exports = Arc::new(export::Exports::start_with(previews.clone(), exports, move |fact| {
            let _ = export_facts.lock().expect("not poisoned").send(Msg::Fact(Box::new(fact)));
        }));
        let (started, ready) = mpsc::channel();
        let shell_previews = previews.clone();
        let shell_exports = exports.clone();
        let thread = std::thread::Builder::new()
            .name("halid-engine".into())
            .spawn(move || {
                let mut shell = match Shell::start(dirs, shell_previews, shell_exports, Box::new(on_batch)) {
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
        Ok(Self { tx: Mutex::new(tx), thread: Mutex::new(Some(thread)), previews, exports })
    }

    /// The frames' previews, for the protocol that serves them (§9.4).
    pub fn previews(&self) -> Arc<Previews> {
        self.previews.clone()
    }

    /// Whether an export is being written: quitting asks first (§10.6).
    pub fn exporting(&self) -> bool {
        self.exports.busy()
    }

    /// Handle one command; returns once the core has, its batch already
    /// sent. Commands are handled one at a time, in the order they arrive.
    pub fn dispatch(&self, request: impl Into<Request>) -> Result<Response, Stopped> {
        let (reply, response) = mpsc::channel();
        self.tx.lock().expect("not poisoned").send(Msg::Dispatch(Box::new(request.into()), reply)).map_err(|_| Stopped)?;
        response.recv().map_err(|_| Stopped)
    }

    /// Save everything and stop. Later calls do nothing.
    pub fn shutdown(&self) {
        let Some(thread) = self.thread.lock().expect("not poisoned").take() else { return };
        let (done, wait) = mpsc::channel();
        if self.tx.lock().expect("not poisoned").send(Msg::Shutdown(done)).is_ok() {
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
        let stocks = dirs.config.join(halid_io::library_store::STOCKS_FILE);
        let engine = Engine::start_with(dirs, 1, |_| {}).unwrap();
        // A change autosave would write in 500 ms.
        engine.dispatch(Command::AddCustomStock { name: "Lomo 400".into(), process: Process::C41, iso: Some(400) }).unwrap();
        assert!(!stocks.exists());
        engine.tx.lock().unwrap().send(Msg::Panic).unwrap();
        assert!(matches!(engine.dispatch(Command::Snapshot), Err(Stopped)));
        assert!(std::fs::read_to_string(&stocks).unwrap().contains("Lomo 400"), "saved before it stopped");
    }
}
