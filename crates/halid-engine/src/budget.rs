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

/// What reading RAW files may hold at once, the app's over (NFR-MEM-01):
/// the analysis's making proxies, the import's listing of files without an
/// embedded preview, and the looks at a file's metadata or embedded preview
/// on many files at once. An export's frames have a budget of their own
/// (`export::Sizing`).
pub(crate) static DECODES: Budget = Budget::new(1 << 30);

/// What decoding a RAW file holds, about: four times its size, for the RAW
/// data and the half-size image made from it.
pub(crate) fn decode_bytes(raw: &Path) -> usize {
    std::fs::metadata(raw).map_or(0, |m| m.len() as usize * 4)
}

/// What looking at a RAW file's metadata or embedded preview holds, about:
/// the whole file, which halid-raw reads into memory for rawler.
pub(crate) fn look_bytes(raw: &Path) -> usize {
    std::fs::metadata(raw).map_or(0, |m| m.len() as usize)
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
    results
        .into_iter()
        .map(|r| r.into_inner().unwrap().expect("each item is done"))
        .collect()
}

pub(crate) struct Budget {
    bytes: usize,
    held: Mutex<usize>,
    /// Signalled when some is freed, and at [`Budget::wake`].
    freed: Condvar,
}

/// What a piece of work holds of a [`Budget`], until it's dropped.
pub(crate) struct Held<'a> {
    budget: &'a Budget,
    bytes: usize,
}

impl Budget {
    pub(crate) const fn new(bytes: usize) -> Self {
        Self {
            bytes,
            held: Mutex::new(0),
            freed: Condvar::new(),
        }
    }

    pub(crate) fn take(&self, bytes: usize) -> Held<'_> {
        self.take_unless(bytes, || false).expect("never given up")
    }

    /// [`Budget::take`], unless `give_up` says so, before or while it waits:
    /// it's asked again each time some is freed, and at [`Budget::wake`].
    pub(crate) fn take_unless(&self, bytes: usize, give_up: impl Fn() -> bool) -> Option<Held<'_>> {
        let mut held = self.held.lock().unwrap();
        while *held > 0 && *held + bytes > self.bytes && !give_up() {
            held = self.freed.wait(held).unwrap();
        }
        if give_up() {
            return None;
        }
        *held += bytes;
        Some(Held {
            budget: self,
            bytes,
        })
    }

    /// Have what waits ask its `give_up` again: after it says yes.
    pub(crate) fn wake(&self) {
        // Locked, a waiter is either waiting, or yet to ask.
        let _held = self.held.lock().unwrap();
        self.freed.notify_all();
    }

    #[cfg(test)]
    pub(crate) fn held(&self) -> usize {
        *self.held.lock().unwrap()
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
    use std::sync::atomic::AtomicBool;
    use std::time::Duration;

    #[test]
    fn work_waits_until_it_fits_and_one_too_large_runs_alone() {
        let budget = Budget::new(100);
        let now = AtomicUsize::new(0);
        // What was held at once, at its most, as each kind of piece saw it.
        let (small, large) = (AtomicUsize::new(0), AtomicUsize::new(0));
        std::thread::scope(|scope| {
            for bytes in [60, 60, 60, 150] {
                let (budget, now, most) =
                    (&budget, &now, if bytes == 60 { &small } else { &large });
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

    #[test]
    fn work_waiting_gives_up_when_woken_to_and_holds_nothing() {
        let budget = Budget::new(100);
        let held = budget.take(80);
        let give_up = AtomicBool::new(false);
        std::thread::scope(|scope| {
            let waiting = scope.spawn(|| {
                budget
                    .take_unless(50, || give_up.load(Ordering::SeqCst))
                    .is_none()
            });
            std::thread::sleep(Duration::from_millis(20));
            give_up.store(true, Ordering::SeqCst);
            budget.wake();
            assert!(waiting.join().unwrap(), "given up");
        });
        assert_eq!(budget.held(), 80);
        drop(held);
        assert_eq!(budget.held(), 0);
    }
}
