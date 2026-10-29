//! Memory a kind of work may take at once (NFR-MEM-01): each piece waits
//! until what it will hold fits, unless nothing else holds any, so one too
//! large for the budget still runs, alone.
//!
//! Only plain threads may wait on one ([`on_threads`]). A rayon thread that
//! waited could be the one the holder's own parallel work needs, or steal
//! another piece's job while it waits and block on what it holds itself.

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex};

/// What the RAW decodes may hold at once, the app's over (NFR-MEM-01,
/// #133): the analysis's making proxies, and the import's listing of files
/// without an embedded preview. An export's frames have a budget of their
/// own (`export::Sizing`).
pub(crate) static DECODES: Budget = Budget::new(1 << 30);

/// What decoding a RAW file holds, about: four times its size, for the RAW
/// data and the half-size image made from it.
pub(crate) fn decode_bytes(raw: &Path) -> usize {
    std::fs::metadata(raw).map_or(0, |m| m.len() as usize * 4)
}

/// `f` of each item, on as many plain threads as rayon has, so that one
/// may wait on a budget.
pub(crate) fn on_threads<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let results: Vec<Mutex<Option<R>>> = items.iter().map(|_| Mutex::new(None)).collect();
    std::thread::scope(|scope| {
        for _ in 0..rayon::current_num_threads().min(items.len()) {
            scope.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::SeqCst);
                let Some(item) = items.get(i) else { break };
                *results[i].lock().unwrap() = Some(f(item));
            });
        }
    });
    results.into_iter().map(|r| r.into_inner().unwrap().expect("each item is done")).collect()
}

pub(crate) struct Budget {
    bytes: usize,
    held: Mutex<usize>,
    freed: Condvar,
}

/// What a piece of work holds of a [`Budget`], until it's dropped.
pub(crate) struct Held<'a> {
    budget: &'a Budget,
    bytes: usize,
}

impl Budget {
    pub(crate) const fn new(bytes: usize) -> Self {
        Self { bytes, held: Mutex::new(0), freed: Condvar::new() }
    }

    pub(crate) fn take(&self, bytes: usize) -> Held<'_> {
        let mut held = self.held.lock().unwrap();
        while *held > 0 && *held + bytes > self.bytes {
            held = self.freed.wait(held).unwrap();
        }
        *held += bytes;
        Held { budget: self, bytes }
    }
}

impl Drop for Held<'_> {
    fn drop(&mut self) {
        *self.budget.held.lock().unwrap() -= self.bytes;
        self.budget.freed.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn work_waits_until_it_fits_and_one_too_large_runs_alone() {
        let budget = Budget::new(100);
        let now = AtomicUsize::new(0);
        // What was held at once, at its most, as each kind of piece saw it.
        let (small, large) = (AtomicUsize::new(0), AtomicUsize::new(0));
        std::thread::scope(|scope| {
            for bytes in [60, 60, 60, 150] {
                let (budget, now, most) = (&budget, &now, if bytes == 60 { &small } else { &large });
                scope.spawn(move || {
                    let _held = budget.take(bytes);
                    let n = now.fetch_add(bytes, Ordering::SeqCst) + bytes;
                    most.fetch_max(n, Ordering::SeqCst);
                    std::thread::sleep(Duration::from_millis(20));
                    now.fetch_sub(bytes, Ordering::SeqCst);
                });
            }
        });
        assert_eq!(small.load(Ordering::SeqCst), 60, "two 60s never at once");
        assert_eq!(large.load(Ordering::SeqCst), 150, "the 150 alone");
    }
}
