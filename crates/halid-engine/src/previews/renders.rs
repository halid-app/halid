//! The finished renders the views are served from (§9.4): each frame's
//! latest tile and detail, and its views at their own sizes, kept to a
//! budget in bytes. The least
//! recently used go first, and the store remembers what it let go, so a
//! request for one renders it again instead of waiting for a render that
//! isn't coming.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use halid_core::model::ScanId;

use super::{FrameKey, PreviewSize};

/// What the finished renders may keep in memory: a few rolls' tiles, and
/// the details of the frames looked at in Edit.
pub(super) const BUDGET: usize = 192 << 20;

/// A finished render.
#[derive(Clone)]
pub(super) struct Done {
    pub(super) rev: u64,
    pub(super) png: Arc<Vec<u8>>,
}

type Key = (FrameKey, PreviewSize);

#[derive(Default)]
pub(super) struct Renders {
    kept: HashMap<Key, (Done, u64)>,
    bytes: usize,
    /// Counts uses: an entry's last use, to find the least recent.
    clock: u64,
    /// Let go over the budget, and not rendered since.
    gone: HashSet<Key>,
}

impl Renders {
    /// A render, counted as used.
    pub(super) fn get(&mut self, key: &Key) -> Option<Done> {
        self.clock += 1;
        let (done, used) = self.kept.get_mut(key)?;
        *used = self.clock;
        Some(done.clone())
    }

    /// Whether a render was let go over the budget, and not made again.
    pub(super) fn gone(&self, key: &Key) -> bool {
        self.gone.contains(key)
    }

    /// A render made: kept unless one of a later revision is, and the least
    /// recently used others let go while the renders are over `budget`.
    pub(super) fn store(&mut self, key: Key, done: Done, budget: usize) {
        self.clock += 1;
        self.gone.remove(&key);
        if self.kept.get(&key).is_some_and(|(d, _)| d.rev > done.rev) {
            return;
        }
        self.bytes += done.png.len();
        if let Some((was, _)) = self.kept.insert(key.clone(), (done, self.clock)) {
            self.bytes -= was.png.len();
        }
        while self.bytes > budget {
            let Some(oldest) = self
                .kept
                .iter()
                .filter(|(k, _)| **k != key)
                .min_by_key(|(_, (_, used))| *used)
                .map(|(k, _)| k.clone())
            else {
                break;
            };
            let (was, _) = self.kept.remove(&oldest).expect("found");
            self.bytes -= was.png.len();
            self.gone.insert(oldest);
        }
    }

    /// A scan's renders gone, as the scan is.
    pub(super) fn forget(&mut self, scan: &ScanId) {
        let bytes = &mut self.bytes;
        self.kept.retain(|((sc, _, _), _), (d, _)| {
            let keep = sc != scan;
            if !keep {
                *bytes -= d.png.len();
            }
            keep
        });
        self.gone.retain(|((sc, _, _), _)| sc != scan);
    }

    #[cfg(test)]
    pub(super) fn bytes(&self) -> usize {
        self.bytes
    }
}

#[cfg(test)]
mod tests {
    use halid_core::model::FrameId;

    use super::*;
    use crate::previews::Proxy;

    fn key(scan: &str, frame: u32, proxy: Proxy) -> Key {
        (
            (scan.into(), "default".into(), FrameId::for_index(frame)),
            PreviewSize::Proxy(proxy),
        )
    }

    fn done(rev: u64, bytes: usize) -> Done {
        Done {
            rev,
            png: Arc::new(vec![0; bytes]),
        }
    }

    #[test]
    fn the_renders_keep_to_their_budget_the_least_recently_used_going_first() {
        let mut r = Renders::default();
        r.store(key("s-1", 1, Proxy::Tile), done(1, 40), 100);
        r.store(key("s-1", 2, Proxy::Tile), done(1, 40), 100);
        assert!(
            r.get(&key("s-1", 1, Proxy::Tile)).is_some(),
            "used: kept longer"
        );
        r.store(key("s-1", 1, Proxy::Detail), done(1, 40), 100);
        assert_eq!(r.bytes(), 80);
        assert!(
            r.get(&key("s-1", 2, Proxy::Tile)).is_none() && r.gone(&key("s-1", 2, Proxy::Tile)),
            "the least recent went"
        );
        assert!(
            r.get(&key("s-1", 1, Proxy::Tile)).is_some() && !r.gone(&key("s-1", 1, Proxy::Tile))
        );
        // Made again, it's no longer gone; a later revision replaces, an earlier one doesn't.
        r.store(key("s-1", 2, Proxy::Tile), done(2, 10), 100);
        assert!(!r.gone(&key("s-1", 2, Proxy::Tile)));
        r.store(key("s-1", 2, Proxy::Tile), done(1, 20), 100);
        assert_eq!(r.get(&key("s-1", 2, Proxy::Tile)).map(|d| d.rev), Some(2));
        assert_eq!(r.bytes(), 90);
        // One bigger than the budget is kept by itself.
        r.store(key("s-1", 3, Proxy::Detail), done(1, 150), 100);
        assert_eq!(r.bytes(), 150);
        r.forget(&"s-1".into());
        assert_eq!((r.bytes(), r.gone(&key("s-1", 1, Proxy::Tile))), (0, false));
    }
}
