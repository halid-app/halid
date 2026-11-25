//! What the tests of the engine as a whole share: the engine on a folder of
//! its own, the commands sent to it, and the events it sent back.

#![allow(dead_code)]

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use halid_engine::{Dirs, Engine, Options};
use halid_state::{Batch, Command, CommandError, Event, FolderListing, Outcome, Reply};

/// The engine, and every batch it sent.
pub struct App {
    pub engine: Engine,
    pub batches: Arc<Mutex<Vec<Batch>>>,
}

impl App {
    /// The engine on the files in `dirs`, with two preview workers, once
    /// it has looked for the scans' folders.
    pub fn start(dirs: Dirs) -> Self {
        let batches = Arc::new(Mutex::new(Vec::new()));
        let sink = batches.clone();
        let engine = Engine::start_with(
            dirs,
            Options {
                workers: 2,
                ..Options::default()
            },
            move |b| sink.lock().unwrap().push(b),
        )
        .unwrap();
        assert!(engine.wait_idle(Duration::from_secs(60)).unwrap());
        Self { engine, batches }
    }

    /// The window gets focus: the scans' folders looked for again
    /// (FR-LIB-11), off the engine's thread, and what was found told.
    pub fn check_scans(&self) {
        self.ok(Command::CheckScans);
        assert!(self.engine.wait_idle(Duration::from_secs(60)).unwrap());
    }

    pub fn send(&self, command: Command) -> Result<Reply, CommandError> {
        match self.engine.dispatch(command).unwrap().outcome {
            Outcome::Ok(reply) => Ok(reply),
            Outcome::Error(e) => Err(e),
        }
    }

    pub fn ok(&self, command: Command) -> Reply {
        self.send(command).unwrap()
    }

    /// The first event so far, or within a while, that `pick` takes.
    pub fn wait_for<T>(&self, pick: impl Fn(&Event) -> Option<T>) -> T {
        self.wait_for_after(0, pick)
    }

    /// [`App::wait_for`], among the batches after the first `from`.
    pub fn wait_for_after<T>(&self, from: usize, pick: impl Fn(&Event) -> Option<T>) -> T {
        let until = Instant::now() + Duration::from_secs(60);
        loop {
            if let Some(t) = self
                .batches
                .lock()
                .unwrap()
                .iter()
                .skip(from)
                .flat_map(|b| &b.events)
                .find_map(&pick)
            {
                return t;
            }
            assert!(Instant::now() < until, "timed out");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// A folder to import, summed up once the engine has read its files in
    /// the background: or why it was refused at once.
    pub fn listing(&self, path: &Path) -> Result<FolderListing, CommandError> {
        let from = self.batches.lock().unwrap().len();
        self.send(Command::ScanFolder {
            path: path.to_owned(),
        })?;
        Ok(self.wait_for_after(from, |e| match e {
            Event::FolderListed { listing: Some(l) } if l.path == path => Some(l.clone()),
            _ => None,
        }))
    }

    /// The latest event of a kind.
    pub fn last<T>(&self, pick: impl Fn(&Event) -> Option<T>) -> Option<T> {
        self.batches
            .lock()
            .unwrap()
            .iter()
            .rev()
            .flat_map(|b| b.events.iter().rev())
            .find_map(pick)
    }
}
