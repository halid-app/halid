//! Debounced saving (FR-DATA-03): a document is written 500 ms after its
//! last change, so holding a key writes it once. Each change carries the
//! document's whole content, so only the latest is kept.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use fc_state::{Doc, DocRef};

/// How long a document waits after its last change.
pub const DELAY: Duration = Duration::from_millis(500);

#[derive(Default)]
pub struct Autosave {
    pending: BTreeMap<DocRef, (Doc, Instant)>,
    /// Saves that failed, tried again when everything is saved.
    failed: BTreeMap<DocRef, Doc>,
}

impl Autosave {
    /// Save `doc` [`DELAY`] after `now`, replacing an earlier pending or
    /// failed save of it.
    pub fn schedule(&mut self, doc: Doc, now: Instant) {
        self.failed.remove(&doc.key());
        self.pending.insert(doc.key(), (doc, now + DELAY));
    }

    /// Keep a document whose save failed, to try again with the next save
    /// of everything (or its next change).
    pub fn failed(&mut self, doc: Doc) {
        self.failed.insert(doc.key(), doc);
    }

    /// Drop a pending save: the document is gone (a deleted variant).
    pub fn cancel(&mut self, doc: &DocRef) {
        self.pending.remove(doc);
        self.failed.remove(doc);
    }

    /// When the next save is due.
    pub fn next_due(&self) -> Option<Instant> {
        self.pending.values().map(|(_, at)| *at).min()
    }

    /// The documents due by `now`, in document order: the library before
    /// the scans, a scan before its variants.
    pub fn take_due(&mut self, now: Instant) -> Vec<Doc> {
        let due: Vec<DocRef> = self.pending.iter().filter(|(_, (_, at))| *at <= now).map(|(k, _)| k.clone()).collect();
        due.iter().filter_map(|k| self.pending.remove(k)).map(|(doc, _)| doc).collect()
    }

    /// Everything pending, and every failed save: when a scan closes and on quit.
    pub fn take_all(&mut self) -> Vec<Doc> {
        let mut all = std::mem::take(&mut self.failed);
        all.extend(std::mem::take(&mut self.pending).into_iter().map(|(k, (doc, _))| (k, doc)));
        all.into_values().collect()
    }
}

#[cfg(test)]
mod tests {
    use fc_core::model::{LibraryFile, RollEntry, RollMeta, StocksFile};

    use super::*;

    /// The library with one roll called `name`: versions told apart by name.
    fn library(name: &str) -> Doc {
        let roll = RollEntry { meta: RollMeta::new("r-1".into(), name), scans: Vec::new(), pick: None };
        Doc::Library { file: LibraryFile::new(vec![roll]) }
    }

    #[test]
    fn keeps_the_latest_content_and_waits_from_the_last_change() {
        let t0 = Instant::now();
        let mut a = Autosave::default();
        a.schedule(library("first"), t0);
        a.schedule(library("second"), t0 + Duration::from_millis(300));
        assert!(a.take_due(t0 + DELAY).is_empty(), "the second change restarted the wait");
        assert_eq!(a.next_due(), Some(t0 + Duration::from_millis(300) + DELAY));
        let saved = a.take_due(t0 + Duration::from_millis(800));
        assert_eq!(saved, vec![library("second")]);
        assert_eq!(a.next_due(), None);
    }

    #[test]
    fn take_all_flushes_and_cancel_forgets() {
        let t0 = Instant::now();
        let mut a = Autosave::default();
        a.schedule(library("first"), t0);
        a.schedule(Doc::CustomStocks { file: StocksFile { schema_version: 1, stocks: Vec::new() } }, t0);
        a.cancel(&DocRef::CustomStocks);
        assert_eq!(a.take_all(), vec![library("first")]);
        assert!(a.take_all().is_empty());
    }

    #[test]
    fn a_failed_save_waits_for_the_next_save_of_everything_unless_it_changes_again() {
        let t0 = Instant::now();
        let mut a = Autosave::default();
        a.failed(library("first"));
        assert_eq!(a.next_due(), None, "no retry loop");
        assert_eq!(a.take_all(), vec![library("first")]);
        a.failed(library("first"));
        a.schedule(library("second"), t0);
        assert_eq!(a.take_all(), vec![library("second")], "the newer content replaces it");
    }
}
