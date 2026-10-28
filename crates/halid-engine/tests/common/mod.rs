//! What the tests of the engine as a whole share: the engine on a folder of
//! its own, the commands sent to it, and the events it sent back.

#![allow(dead_code)]

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use halid_engine::{Dirs, Engine, Options};
use halid_state::{Batch, CommandError, Event, Outcome, Reply, Request};

/// The engine, and every batch it sent.
pub struct App {
    pub engine: Engine,
    pub batches: Arc<Mutex<Vec<Batch>>>,
}

impl App {
    /// The engine on the files in `dirs`, with two preview workers.
    pub fn start(dirs: Dirs) -> Self {
        let batches = Arc::new(Mutex::new(Vec::new()));
        let sink = batches.clone();
        let engine = Engine::start_with(dirs, Options { workers: 2, ..Options::default() }, move |b| sink.lock().unwrap().push(b)).unwrap();
        Self { engine, batches }
    }

    pub fn send(&self, command: impl Into<Request>) -> Result<Reply, CommandError> {
        match self.engine.dispatch(command).unwrap().outcome {
            Outcome::Ok(reply) => Ok(reply),
            Outcome::Error(e) => Err(e),
        }
    }

    pub fn ok(&self, command: impl Into<Request>) -> Reply {
        self.send(command).unwrap()
    }

    /// The first event so far, or within a while, that `pick` takes.
    pub fn wait_for<T>(&self, pick: impl Fn(&Event) -> Option<T>) -> T {
        let until = Instant::now() + Duration::from_secs(60);
        loop {
            if let Some(t) = self.batches.lock().unwrap().iter().flat_map(|b| &b.events).find_map(&pick) {
                return t;
            }
            assert!(Instant::now() < until, "timed out");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// The latest event of a kind.
    pub fn last<T>(&self, pick: impl Fn(&Event) -> Option<T>) -> Option<T> {
        self.batches.lock().unwrap().iter().rev().flat_map(|b| b.events.iter().rev()).find_map(pick)
    }
}
