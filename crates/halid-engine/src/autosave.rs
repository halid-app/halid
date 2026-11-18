//! Debounced saving (FR-DATA-03): a document is written 500 ms after its
//! last change, so holding a key writes it once. Only which documents
//! changed is kept: their content is the core's when they're written.

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use halid_state::DocRef;

/// How long a document waits after its last change.
pub const DELAY: Duration = Duration::from_millis(500);

#[derive(Default)]
pub struct Autosave {
    pending: BTreeMap<DocRef, Instant>,
    /// Saves that failed, tried again when everything is saved.
    failed: BTreeSet<DocRef>,
}

impl Autosave {
    /// Save `doc` [`DELAY`] after `now`, in place of an earlier pending or
    /// failed save of it.
    pub fn schedule(&mut self, doc: DocRef, now: Instant) {
        self.failed.remove(&doc);
        self.pending.insert(doc, now + DELAY);
    }

    /// Keep a document whose save failed, to try again with the next save
    /// of everything (or its next change).
    pub fn failed(&mut self, doc: DocRef) {
        self.failed.insert(doc);
    }

    /// Save now the failed documents `which` picks: their scan is back.
    pub fn retry(&mut self, now: Instant, which: impl Fn(&DocRef) -> bool) {
        let back: Vec<DocRef> = self.failed.iter().filter(|d| which(d)).cloned().collect();
        for doc in back {
            self.failed.remove(&doc);
            self.pending.insert(doc, now);
        }
    }

    /// Drop a pending save: the document is gone (a deleted variant).
    pub fn cancel(&mut self, doc: &DocRef) {
        self.pending.remove(doc);
        self.failed.remove(doc);
    }

    pub fn next_due(&self) -> Option<Instant> {
        self.pending.values().min().copied()
    }

    /// The documents due by `now`, in document order: the library before
    /// the scans, a scan before its variants.
    pub fn take_due(&mut self, now: Instant) -> Vec<DocRef> {
        let due: Vec<DocRef> = self
            .pending
            .iter()
            .filter(|(_, at)| **at <= now)
            .map(|(k, _)| k.clone())
            .collect();
        for k in &due {
            self.pending.remove(k);
        }
        due
    }

    /// The pending and failed documents `which` picks, in document order: a
    /// scan's, saved when asked.
    pub fn take_where(&mut self, which: impl Fn(&DocRef) -> bool) -> Vec<DocRef> {
        let mut picked: BTreeSet<DocRef> =
            self.failed.iter().filter(|d| which(d)).cloned().collect();
        picked.extend(self.pending.keys().filter(|d| which(d)).cloned());
        for doc in &picked {
            self.failed.remove(doc);
            self.pending.remove(doc);
        }
        picked.into_iter().collect()
    }

    /// Everything pending, and every failed save: when a scan closes and on quit.
    pub fn take_all(&mut self) -> Vec<DocRef> {
        let mut all = std::mem::take(&mut self.failed);
        all.extend(std::mem::take(&mut self.pending).into_keys());
        all.into_iter().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIBRARY: DocRef = DocRef::Library;

    #[test]
    fn waits_from_the_last_change() {
        let t0 = Instant::now();
        let mut a = Autosave::default();
        a.schedule(LIBRARY, t0);
        a.schedule(LIBRARY, t0 + Duration::from_millis(300));
        assert!(
            a.take_due(t0 + DELAY).is_empty(),
            "the second change restarted the wait"
        );
        assert_eq!(a.next_due(), Some(t0 + Duration::from_millis(300) + DELAY));
        assert_eq!(a.take_due(t0 + Duration::from_millis(800)), vec![LIBRARY]);
        assert_eq!(a.next_due(), None);
    }

    #[test]
    fn take_all_flushes_and_cancel_forgets() {
        let t0 = Instant::now();
        let mut a = Autosave::default();
        a.schedule(LIBRARY, t0);
        a.schedule(DocRef::CustomStocks, t0);
        a.cancel(&DocRef::CustomStocks);
        assert_eq!(a.take_all(), vec![LIBRARY]);
        assert!(a.take_all().is_empty());
    }

    #[test]
    fn take_where_picks_pending_and_failed_and_leaves_the_rest() {
        let t0 = Instant::now();
        let mut a = Autosave::default();
        a.schedule(LIBRARY, t0);
        a.schedule(DocRef::Setups, t0);
        a.failed(DocRef::CustomStocks);
        assert_eq!(
            a.take_where(|d| *d != LIBRARY),
            vec![DocRef::CustomStocks, DocRef::Setups]
        );
        assert_eq!(a.take_all(), vec![LIBRARY]);
    }

    #[test]
    fn a_failed_save_waits_for_the_next_save_of_everything_unless_it_changes_again() {
        let t0 = Instant::now();
        let mut a = Autosave::default();
        a.failed(LIBRARY);
        assert_eq!(a.next_due(), None, "no retry loop");
        assert_eq!(a.take_all(), vec![LIBRARY]);
        a.failed(LIBRARY);
        a.schedule(LIBRARY, t0);
        assert_eq!(a.next_due(), Some(t0 + DELAY), "a new change waits again");
        assert_eq!(a.take_all(), vec![LIBRARY], "once");
    }
}
