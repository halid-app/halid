//! Documents written on a thread of their own (FR-DATA-03), so no command waits for a save.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::mpsc;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;

use halid_io::StoreError;
use halid_state::{Doc, DocRef};

/// Where a scan's state went (FR-DATA-02).
pub type SaveResult = Result<Option<crate::files::Wrote>, StoreError>;

/// How each document is written: [`crate::files::save`], or a test's.
pub type Save = Arc<dyn Fn(&Doc) -> SaveResult + Send + Sync>;

/// A save that panicked carries its panic back to the engine's thread (NFR-REL-03).
pub type Saved = (DocRef, std::thread::Result<SaveResult>);

#[derive(Default)]
struct Saves {
    in_hand: Vec<DocRef>,
    done: Vec<Saved>,
}

pub struct Writer {
    tx: Option<mpsc::Sender<(DocRef, Doc)>>,
    saves: Arc<(Mutex<Saves>, Condvar)>,
    thread: Option<JoinHandle<()>>,
}

impl Writer {
    /// In the order they're given; `wake` after each, so the engine takes what it did in order with its other inputs.
    pub fn start(save: Save, wake: impl Fn() + Send + 'static) -> Self {
        let (tx, rx) = mpsc::channel::<(DocRef, Doc)>();
        let saves = Arc::new((Mutex::new(Saves::default()), Condvar::new()));
        let shared = saves.clone();
        let thread = std::thread::Builder::new()
            .name("halid-writer".into())
            .spawn(move || {
                for (key, doc) in rx {
                    let result = catch_unwind(AssertUnwindSafe(|| save(&doc)));
                    let (saves, settled) = &*shared;
                    let mut s = saves.lock().unwrap();
                    if let Some(i) = s.in_hand.iter().position(|k| k == &key) {
                        s.in_hand.remove(i);
                    }
                    s.done.push((key, result));
                    settled.notify_all();
                    drop(s);
                    wake();
                }
            })
            .expect("can spawn the writer thread");
        Self {
            tx: Some(tx),
            saves,
            thread: Some(thread),
        }
    }

    pub fn save(&self, key: DocRef, doc: Doc) {
        self.saves.0.lock().unwrap().in_hand.push(key.clone());
        let tx = self
            .tx
            .as_ref()
            .expect("the writer runs until it's dropped");
        tx.send((key, doc))
            .expect("the writer runs until it's dropped");
    }

    /// Once every save given is on disk.
    pub fn settle(&self) {
        let (saves, settled) = &*self.saves;
        drop(
            settled
                .wait_while(saves.lock().unwrap(), |s| !s.in_hand.is_empty())
                .unwrap(),
        );
    }

    /// A save of `key` given and not yet taken back: what the next one expects to find isn't known yet (FR-DATA-09).
    pub fn holds(&self, key: &DocRef) -> bool {
        let s = self.saves.0.lock().unwrap();
        s.in_hand.contains(key) || s.done.iter().any(|(k, _)| k == key)
    }

    pub fn take_done(&self) -> Vec<Saved> {
        std::mem::take(&mut self.saves.0.lock().unwrap().done)
    }
}

impl Drop for Writer {
    fn drop(&mut self) {
        drop(self.tx.take());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use halid_core::model::StocksFile;

    fn stocks() -> Doc {
        Doc::CustomStocks {
            file: StocksFile::default(),
        }
    }

    #[test]
    fn saves_in_the_order_given_and_settles_once_all_are_written() {
        let written = Arc::new(Mutex::new(Vec::new()));
        let w = written.clone();
        let save: Save = Arc::new(move |doc| {
            std::thread::sleep(std::time::Duration::from_millis(20));
            w.lock().unwrap().push(matches!(doc, Doc::Library { .. }));
            Ok(None)
        });
        let writer = Writer::start(save, || {});
        writer.save(DocRef::CustomStocks, stocks());
        writer.save(
            DocRef::Library,
            Doc::Library {
                file: halid_core::model::LibraryFile::new(Vec::new()),
            },
        );
        writer.settle();
        assert_eq!(*written.lock().unwrap(), [false, true]);
        let done: Vec<DocRef> = writer.take_done().into_iter().map(|(k, _)| k).collect();
        assert_eq!(done, [DocRef::CustomStocks, DocRef::Library]);
        assert!(writer.take_done().is_empty());
    }

    #[test]
    fn a_save_that_panics_is_carried_back_and_the_writer_goes_on() {
        let save: Save = Arc::new(|doc| match doc {
            Doc::CustomStocks { .. } => panic!("a save that panics, for a test"),
            _ => Ok(None),
        });
        let writer = Writer::start(save, || {});
        writer.save(DocRef::CustomStocks, stocks());
        writer.save(
            DocRef::Library,
            Doc::Library {
                file: halid_core::model::LibraryFile::new(Vec::new()),
            },
        );
        writer.settle();
        let done = writer.take_done();
        assert!(done[0].1.is_err(), "the panic, for the engine's thread");
        assert!(matches!(done[1].1, Ok(Ok(None))));
    }
}
