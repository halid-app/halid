//! The app's backend (§9.3): `halid-state` on its own thread, against real files.

mod activity;
pub mod analysis;
mod autosave;
mod budget;
mod cache;
pub mod export;
mod files;
mod find;
pub mod folder;
mod frames;
pub mod previews;
mod shell;
mod writer;

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub use autosave::DELAY as AUTOSAVE_DELAY;
/// Public so `halid golden library` can make a large library's previews ahead.
pub use cache::Cache;
pub use files::{state_problem, Dirs, DIR_VAR};
/// What the previews' requests name: a before, a region, a clipping mask's end.
pub use halid_core::{geometry::Crop, gpu::Parity, model::BeforeShows, render::ClipEnd};
pub use halid_io::StoreError;
use halid_state::{Batch, Command, Fact, Response};
pub use previews::{Ask, FrameKey, PixelSize, PreviewSize, Previews, Proxy, SampleError, View};
use shell::Shell;

enum Msg {
    Dispatch(Box<Command>, mpsc::Sender<Response>),
    Fact(Box<Fact>),
    FolderRead(Box<folder::Read>),
    /// The writer has saved a document, or couldn't.
    Saved,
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

/// [`Options::default`] is the app's.
#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// The preview worker threads.
    pub workers: usize,
    pub exports: export::Sizing,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            workers: Previews::default_workers(),
            exports: export::Sizing::here(),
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
    /// Batches go to `on_batch` in order; [`StoreError::InUse`] while another engine holds `dirs`.
    pub fn start(
        dirs: Dirs,
        on_batch: impl FnMut(Batch) + Send + 'static,
    ) -> Result<Self, StoreError> {
        Self::start_with(dirs, Options::default(), on_batch)
    }

    pub fn start_with(
        dirs: Dirs,
        options: Options,
        on_batch: impl FnMut(Batch) + Send + 'static,
    ) -> Result<Self, StoreError> {
        let at = dirs.clone();
        let save: writer::Save = Arc::new(move |doc| files::save(&at, doc));
        Self::start_io(
            dirs,
            options,
            Arc::new(|p: &Path| p.is_dir()),
            save,
            on_batch,
        )
    }

    /// Folders looked for with `look`, and documents written with `save`: a test's.
    fn start_io(
        dirs: Dirs,
        options: Options,
        look: files::Look,
        save: writer::Save,
        on_batch: impl FnMut(Batch) + Send + 'static,
    ) -> Result<Self, StoreError> {
        let (tx, rx) = mpsc::channel::<Msg>();
        let previews = Arc::new(Previews::start(
            dirs.cache.clone(),
            options.workers,
            report_to(tx.clone()),
        ));
        let exports = Arc::new(export::Exports::start(
            previews.clone(),
            options.exports,
            report_to(tx.clone()),
        ));
        let done = tx.clone();
        let folders = folder::Reader::new(report_to(tx.clone()), move |read| {
            let _ = done.send(Msg::FolderRead(Box::new(read)));
        });
        let saved = tx.clone();
        let writer = writer::Writer::start(save, move || {
            let _ = saved.send(Msg::Saved);
        });
        let (started, ready) = mpsc::channel();
        let shell_previews = previews.clone();
        let shell_exports = exports.clone();
        let thread = std::thread::Builder::new()
            .name("halid-engine".into())
            .spawn(move || {
                let mut shell = match Shell::start(
                    dirs,
                    writer,
                    shell_previews,
                    shell_exports,
                    folders,
                    look,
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

    /// For the protocol that serves them (§9.4).
    pub fn previews(&self) -> Arc<Previews> {
        self.previews.clone()
    }

    /// An analysis, a render or an export: the app keeps the system from napping it meanwhile.
    pub fn on_busy(&self, hook: impl Fn(bool) + Send + Sync + 'static) {
        self.previews.activity().on_change(hook);
    }

    /// Whether an export is being written: quitting asks first (§10.6).
    pub fn exporting(&self) -> bool {
        self.exports.busy()
    }

    /// Returns once the core has handled it, its batch already sent; one at a time, in order.
    pub fn dispatch(&self, command: Command) -> Result<Response, Stopped> {
        self.ask(|reply| Msg::Dispatch(Box::new(command), reply))
    }

    /// Exports aren't waited for: their jobs say when they're done. False if it never was idle.
    pub fn wait_idle(&self, at_most: Duration) -> Result<bool, Stopped> {
        let until = Instant::now() + at_most;
        loop {
            if !self
                .previews
                .wait_idle(until.saturating_duration_since(Instant::now()))
            {
                return Ok(false);
            }
            // What the work found was sent before this: once handled, what it set off is queued.
            self.ask(Msg::Ping)?;
            if self.previews.idle() {
                return Ok(true);
            }
        }
    }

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

/// A panic ends it (NFR-REL-03) once what was due is saved; later inputs get [`Stopped`].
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

/// False once the engine is to stop.
fn step(shell: &mut Shell, msg: Result<Msg, RecvTimeoutError>) -> bool {
    match msg {
        Ok(Msg::Dispatch(command, reply)) => {
            let _ = reply.send(shell.dispatch(*command));
        }
        Ok(Msg::Fact(fact)) => shell.fact(*fact),
        Ok(Msg::FolderRead(read)) => shell.folder_read(*read),
        Ok(Msg::Saved) => shell.saved(),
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

    /// The custom stocks' saves under way, and whether the test lets them go on.
    struct Saves {
        taken: usize,
        go: bool,
    }

    type Gate = Arc<(Mutex<Saves>, std::sync::Condvar)>;

    fn add_stock(engine: &Engine, name: &str) -> Response {
        engine
            .dispatch(Command::AddCustomStock {
                name: name.into(),
                process: halid_core::model::Process::C41,
                iso: Some(400),
            })
            .unwrap()
    }

    fn stocks_file(dirs: &Dirs) -> std::path::PathBuf {
        dirs.config
            .join(<halid_core::model::StocksFile as halid_io::library_store::AppFile>::NAME)
    }

    /// A stock added, and its save under way, held until `go`; then `then` does it, told which save it is.
    fn saving_a_stock(
        root: &Path,
        then: impl Fn(&Dirs, &halid_state::Doc, usize) -> writer::SaveResult + Send + Sync + 'static,
    ) -> (Engine, Gate) {
        let dirs = Dirs::under(root);
        let gate: Gate = Arc::new((
            Mutex::new(Saves {
                taken: 0,
                go: false,
            }),
            std::sync::Condvar::new(),
        ));
        let held = gate.clone();
        let at = dirs.clone();
        let save: writer::Save = Arc::new(move |doc| {
            if !matches!(doc, halid_state::Doc::CustomStocks { .. }) {
                return files::save(&at, doc);
            }
            let (saves, changed) = &*held;
            let mut s = saves.lock().unwrap();
            s.taken += 1;
            let n = s.taken;
            changed.notify_all();
            // Should a command wait for the save, it ends after a while: the test fails, not hangs.
            drop(
                changed
                    .wait_timeout_while(s, Duration::from_secs(10), |s| !s.go)
                    .unwrap(),
            );
            then(&at, doc, n)
        });
        let workers = Options {
            workers: 1,
            ..Options::default()
        };
        let engine =
            Engine::start_io(dirs, workers, Arc::new(|p: &Path| p.is_dir()), save, |_| {}).unwrap();
        add_stock(&engine, "Lomo 400");
        let (saves, changed) = &*gate;
        drop(
            changed
                .wait_timeout_while(saves.lock().unwrap(), Duration::from_secs(10), |s| {
                    s.taken == 0
                })
                .unwrap(),
        );
        (engine, gate)
    }

    fn go(gate: &Gate) {
        gate.0.lock().unwrap().go = true;
        gate.1.notify_all();
    }

    /// On a share a save is several round trips: a key pressed meanwhile isn't held up by it (FR-DATA-03).
    #[test]
    fn a_save_under_way_holds_up_no_command() {
        let root = tempfile::tempdir().unwrap();
        let stocks = stocks_file(&Dirs::under(root.path()));
        let (engine, gate) = saving_a_stock(root.path(), |dirs, doc, _| files::save(dirs, doc));
        let asked = Instant::now();
        let reply = add_stock(&engine, "Lomo 800");
        assert!(
            asked.elapsed() < Duration::from_secs(5),
            "answered while the save is under way, not {:?} later",
            asked.elapsed()
        );
        assert!(matches!(reply.outcome, halid_state::Outcome::Ok(_)));
        assert!(!stocks.exists(), "the save is still under way");
        go(&gate);
        engine.shutdown();
        let text = std::fs::read_to_string(&stocks).unwrap();
        assert!(
            text.contains("Lomo 400") && text.contains("Lomo 800"),
            "both saved by the time it stopped: {text}"
        );
    }

    /// Quitting tries a failed save again, however late the writer says it failed.
    #[test]
    fn a_save_that_failed_is_tried_again_when_everything_is_saved() {
        let root = tempfile::tempdir().unwrap();
        let stocks = stocks_file(&Dirs::under(root.path()));
        let (engine, gate) = saving_a_stock(root.path(), |dirs, doc, n| match n {
            1 => Err(StoreError::io(
                &stocks_file(dirs),
                std::io::Error::other("a share that didn't answer"),
            )),
            _ => files::save(dirs, doc),
        });
        // Quitting comes before the writer says the save failed.
        let (done, quit) = mpsc::channel();
        engine.tx.send(Msg::Shutdown(done)).unwrap();
        go(&gate);
        quit.recv().unwrap();
        let text = std::fs::read_to_string(&stocks).unwrap();
        assert!(text.contains("Lomo 400"), "tried again on quitting: {text}");
    }

    /// Looks taken and answered, and whether the test lets them answer.
    #[derive(Default)]
    struct Looks {
        taken: usize,
        answered: usize,
        go: bool,
    }

    type LookGate = Arc<(Mutex<Looks>, std::sync::Condvar)>;

    /// A look that answers only once the test lets it: a share that's mounted but doesn't answer.
    fn gated(go: bool) -> (LookGate, files::Look) {
        let gate: LookGate = Arc::new((
            Mutex::new(Looks {
                go,
                ..Looks::default()
            }),
            Default::default(),
        ));
        let held = gate.clone();
        let look: files::Look = Arc::new(move |_| {
            let (looks, changed) = &*held;
            let mut l = looks.lock().unwrap();
            l.taken += 1;
            changed.notify_all();
            // Should a command wait for the look, it ends after a while: the test fails, not hangs.
            let mut l = changed
                .wait_timeout_while(l, Duration::from_secs(10), |l| !l.go)
                .unwrap()
                .0;
            l.answered += 1;
            changed.notify_all();
            true
        });
        (gate, look)
    }

    /// On a share that's mounted but doesn't answer, no command waits for a look (FR-LIB-11).
    #[test]
    fn a_look_that_never_answers_holds_up_no_command() {
        use halid_core::model::{LibraryFile, RollEntry, RollMeta, ScanEntry};
        use halid_state::{Outcome, Reply};

        let root = tempfile::tempdir().unwrap();
        let dirs = Dirs::under(root.path());
        let folder = root.path().join("scans/portra");
        std::fs::create_dir_all(&folder).unwrap();
        let library = LibraryFile::new(vec![RollEntry {
            meta: RollMeta::new("r-000000000aaa".into(), "Portra 400"),
            scans: vec![ScanEntry {
                id: "s-000000000bbb".into(),
                path: folder,
                summary: None,
            }],
            pick: None,
        }]);
        halid_io::library_store::save(&dirs.data, &library).unwrap();
        let (gate, look) = gated(false);
        let at = dirs.clone();
        let engine = Engine::start_io(
            dirs,
            Options {
                workers: 1,
                ..Options::default()
            },
            look,
            Arc::new(move |doc| files::save(&at, doc)),
            |_| {},
        )
        .unwrap();
        let (looks, changed) = &*gate;
        let counts = || {
            let l = looks.lock().unwrap();
            (l.taken, l.answered)
        };
        // Start-up looks for the scan's folder.
        drop(
            changed
                .wait_timeout_while(looks.lock().unwrap(), Duration::from_secs(10), |l| {
                    l.taken == 0
                })
                .unwrap(),
        );
        assert!(matches!(
            engine.dispatch(Command::Snapshot).unwrap().outcome,
            Outcome::Ok(_)
        ));
        // The window gets focus: it says so at once.
        assert_eq!(
            engine.dispatch(Command::CheckScans).unwrap().outcome,
            Outcome::Ok(Reply::Done)
        );
        assert_eq!(counts(), (1, 0), "answered while the look is under way");
        looks.lock().unwrap().go = true;
        changed.notify_all();
        assert!(engine.wait_idle(Duration::from_secs(30)).unwrap());
        assert_eq!(counts(), (2, 2), "one look at a time, and one more after");
    }

    /// #713: on a share, a key on the open scan waits for no look at its folder; it's looked for after.
    #[test]
    fn a_key_on_the_open_scan_waits_for_no_look() {
        use halid_core::model::{FrameId, RollMeta, VariantId};
        use halid_core::LabControl;
        use halid_state::{Action, Direction, ImportTarget, Outcome, Reply};

        let root = tempfile::tempdir().unwrap();
        let dirs = Dirs::under(root.path());
        let folder = root.path().join("scans/portra");
        std::fs::create_dir_all(&folder).unwrap();
        for i in 1..=2 {
            std::fs::write(folder.join(format!("DSC_{i:04}.NEF")), b"raw").unwrap();
        }
        let (gate, look) = gated(true);
        let at = dirs.clone();
        let engine = Engine::start_io(
            dirs,
            Options {
                workers: 1,
                ..Options::default()
            },
            look,
            Arc::new(move |doc| files::save(&at, doc)),
            |_| {},
        )
        .unwrap();
        let ok = |command| match engine.dispatch(command).unwrap().outcome {
            Outcome::Ok(reply) => reply,
            other => panic!("{other:?}"),
        };
        let Reply::Imported { scan, .. } = ok(Command::ImportScan {
            settings: None,
            path: folder,
            target: ImportTarget::NewRoll {
                meta: RollMeta::new("".into(), ""),
            },
            setup: None,
            recipe: None,
            scan_date: None,
            upside_down: false,
        }) else {
            panic!("not imported")
        };
        ok(Command::OpenScan {
            scan,
            variant: VariantId::first(),
        });
        assert!(engine.wait_idle(Duration::from_secs(60)).unwrap());
        let (looks, changed) = &*gate;
        let answered = {
            let mut l = looks.lock().unwrap();
            l.go = false;
            l.answered
        };
        ok(Command::ApplyAction {
            frame: FrameId::for_index(1),
            action: Action::Step {
                control: LabControl::D,
                direction: Direction::Increase,
                coarse: false,
                run: None,
            },
            moves_to: None,
        });
        assert_eq!(
            looks.lock().unwrap().answered,
            answered,
            "answered while its folder's look is under way"
        );
        looks.lock().unwrap().go = true;
        changed.notify_all();
        assert!(engine.wait_idle(Duration::from_secs(30)).unwrap());
        assert_eq!(
            looks.lock().unwrap().answered,
            answered + 1,
            "looked for after"
        );
    }
}
