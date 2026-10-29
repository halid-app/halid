//! The preview cache (§9.4), in the OS cache directory:
//!
//! ```text
//! proxies/<key>/tile.fcpx     a frame's stage 1–2 output, ~1024 px
//! proxies/<key>/detail.fcpx   the same, ~2560 px
//! proxies/<key>/meta.json     what rendering needs from the RAW
//! proxies/<key>/detect-<prior>.json  the frame found on it (FR-GEO-01)
//! thumbs/<scan>/<frame>/<look>.jpg   256 px thumbnails, named by look (FR-LIB-11)
//! ```
//!
//! A proxy's key is a digest of its RAW file (path, size and modification
//! time) and its flat-field, so a changed file or flat makes new proxies. A
//! detection is named by what it knew of the roll (its format, and its
//! frame size) and by the detection's version.

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::UNIX_EPOCH;

use halid_core::detect::{self, Detection, Prior};
use halid_core::LinearFrame;
use serde::{Deserialize, Serialize};

use crate::analysis::{self, AnalysisError, Flat, FrameMeta};

/// Bumped when proxies are made differently, so old ones are made again.
const VERSION: u32 = 4;

#[derive(Debug, thiserror::Error)]
pub enum CacheError {
    #[error(transparent)]
    Analysis(#[from] AnalysisError),
    #[error("{path}: {error}")]
    Io { path: PathBuf, error: std::io::Error },
}

fn io(path: &Path) -> impl FnOnce(std::io::Error) -> CacheError + '_ {
    move |error| CacheError::Io { path: path.to_owned(), error }
}

/// What a frame's proxies come with.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProxyMeta {
    version: u32,
    pub frame: FrameMeta,
}

/// A frame's proxies, just made or read back: the tile, and the meta.
pub struct Proxies {
    pub key: String,
    pub meta: ProxyMeta,
    pub tile: LinearFrame,
    /// Only when they were just made.
    pub detail: Option<LinearFrame>,
}

pub struct Cache {
    root: PathBuf,
    /// The key of each RAW file's last proxies, as written under `keys/`.
    last: Mutex<HashMap<PathBuf, String>>,
}

impl Cache {
    pub fn new(root: PathBuf) -> Self {
        Self { root, last: Mutex::default() }
    }

    /// The key of a RAW file's proxies with this flat-field.
    fn key(raw: &Path, flat: Option<&Path>) -> Result<String, CacheError> {
        let identity = |p: &Path| -> Result<(String, u64, u128), CacheError> {
            let m = std::fs::metadata(p).map_err(io(p))?;
            let modified = m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos());
            Ok((p.display().to_string(), m.len(), modified))
        };
        let flat = flat.map(identity).transpose()?;
        Ok(halid_core::digest::digest(&(VERSION, identity(raw)?, flat)))
    }

    fn dir(&self, key: &str) -> PathBuf {
        self.root.join("proxies").join(key)
    }

    /// A frame's proxies: read from the cache, or decoded from the RAW and
    /// cached. Both sizes are quantised as stored, so a frame renders the
    /// same from memory as from disk.
    pub fn proxies(&self, raw: &Path, flat: Option<(&Path, &Flat)>) -> Result<Proxies, CacheError> {
        let key = Self::key(raw, flat.map(|(p, _)| p))?;
        self.remember(raw, &key);
        if let (Ok(meta), Ok(tile)) = (self.meta(&key), self.tile(&key)) {
            return Ok(Proxies { key, meta, tile, detail: None });
        }
        let (proxy, frame) = analysis::decode(raw, flat.map(|(_, f)| f))?;
        let tile = analysis::tile(&proxy);
        let detail = analysis::detail(&proxy);
        drop(proxy);
        let dir = self.dir(&key);
        std::fs::create_dir_all(&dir).map_err(io(&dir))?;
        let meta = ProxyMeta { version: VERSION, frame };
        let write = |name: &str, frame: &LinearFrame| {
            let p = dir.join(name);
            halid_io::proxy::write(&p, frame).map_err(io(&p))
        };
        write("tile.fcpx", &tile)?;
        write("detail.fcpx", &detail)?;
        // The meta last: it marks the entry complete.
        let p = dir.join("meta.json");
        let json = serde_json::to_vec(&meta).expect("serialises");
        halid_io::atomic::write_atomic(&p, halid_io::Overwrite::Replace, |w| std::io::Write::write_all(w, &json)).map_err(io(&p))?;
        Ok(Proxies { key, meta, tile, detail: Some(detail) })
    }

    /// The proxies a RAW file that's gone last had (its scan offline,
    /// FR-LIB-11), with whatever flat-field: the frame as it last was.
    pub fn last_proxies(&self, raw: &Path) -> Result<Proxies, CacheError> {
        let missing = || CacheError::Io { path: raw.to_owned(), error: std::io::ErrorKind::NotFound.into() };
        let key = self.last_key(raw).ok_or_else(missing)?;
        Ok(Proxies { meta: self.meta(&key)?, tile: self.tile(&key)?, key, detail: None })
    }

    /// Note a RAW file's proxies' key, on disk when it's new.
    fn remember(&self, raw: &Path, key: &str) {
        let mut last = self.last.lock().unwrap();
        if last.get(raw).map(String::as_str) == Some(key) {
            return;
        }
        let p = self.key_file(raw);
        let written = p.parent().is_some_and(|d| std::fs::create_dir_all(d).is_ok())
            && halid_io::atomic::write_atomic(&p, halid_io::Overwrite::Replace, |w| std::io::Write::write_all(w, key.as_bytes())).is_ok();
        if written {
            last.insert(raw.to_owned(), key.to_owned());
        }
    }

    fn last_key(&self, raw: &Path) -> Option<String> {
        if let Some(key) = self.last.lock().unwrap().get(raw) {
            return Some(key.clone());
        }
        let key = std::fs::read_to_string(self.key_file(raw)).ok()?;
        self.last.lock().unwrap().insert(raw.to_owned(), key.clone());
        Some(key)
    }

    /// Where a RAW file's last key is kept: named by its path.
    fn key_file(&self, raw: &Path) -> PathBuf {
        self.root.join("keys").join(halid_core::digest::digest(&raw.display().to_string()))
    }

    /// Whether a RAW file's proxies with this flat-field are cached.
    pub fn has_proxies(&self, raw: &Path, flat: Option<&Path>) -> bool {
        Self::key(raw, flat).is_ok_and(|key| self.dir(&key).join("meta.json").is_file())
    }

    pub fn meta(&self, key: &str) -> Result<ProxyMeta, CacheError> {
        let p = self.dir(key).join("meta.json");
        let bytes = std::fs::read(&p).map_err(io(&p))?;
        let meta: ProxyMeta = serde_json::from_slice(&bytes).map_err(|e| CacheError::Io { path: p.clone(), error: e.into() })?;
        if meta.version != VERSION {
            return Err(CacheError::Io { path: p, error: std::io::Error::other("made by another version") });
        }
        Ok(meta)
    }

    pub fn tile(&self, key: &str) -> Result<LinearFrame, CacheError> {
        let p = self.dir(key).join("tile.fcpx");
        halid_io::proxy::read(&p).map_err(io(&p))
    }

    pub fn detail(&self, key: &str) -> Result<LinearFrame, CacheError> {
        let p = self.dir(key).join("detail.fcpx");
        halid_io::proxy::read(&p).map_err(io(&p))
    }

    fn detection_path(&self, key: &str, prior: &Prior) -> PathBuf {
        self.dir(key).join(format!("detect-{}.json", halid_core::digest::digest(&(detect::VERSION, prior))))
    }

    /// A frame's detection with this prior, when it was made before.
    pub fn detection(&self, key: &str, prior: &Prior) -> Option<Detection> {
        serde_json::from_slice(&std::fs::read(self.detection_path(key, prior)).ok()?).ok()
    }

    pub fn save_detection(&self, key: &str, prior: &Prior, detection: &Detection) -> Result<(), CacheError> {
        let p = self.detection_path(key, prior);
        let json = serde_json::to_vec(detection).expect("serialises");
        halid_io::atomic::write_atomic(&p, halid_io::Overwrite::Replace, |w| std::io::Write::write_all(w, &json)).map_err(io(&p))
    }

    /// Where a frame's thumbnail is kept, by its look: `None` for a name that
    /// could reach outside the cache.
    pub fn thumb_path(&self, scan: &str, frame: &str, look: &str) -> Option<PathBuf> {
        let safe = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
        (safe(scan) && safe(frame) && safe(look)).then(|| self.root.join("thumbs").join(scan).join(frame).join(format!("{look}.jpg")))
    }

    pub fn thumb(&self, scan: &str, frame: &str, look: &str) -> Option<Vec<u8>> {
        std::fs::read(self.thumb_path(scan, frame, look)?).ok()
    }

    pub fn has_thumb(&self, scan: &str, frame: &str, look: &str) -> bool {
        self.thumb_path(scan, frame, look).is_some_and(|p| p.exists())
    }

    pub fn save_thumb(&self, scan: &str, frame: &str, look: &str, jpeg: &[u8]) -> Result<(), CacheError> {
        let Some(p) = self.thumb_path(scan, frame, look) else { return Ok(()) };
        if let Some(dir) = p.parent() {
            std::fs::create_dir_all(dir).map_err(io(dir))?;
        }
        halid_io::atomic::write_atomic(&p, halid_io::Overwrite::Replace, |w| std::io::Write::write_all(w, jpeg)).map_err(io(&p))
    }
}

/// A small least-recently-used cache.
pub struct Lru<K, V> {
    capacity: usize,
    items: VecDeque<(K, V)>,
}

impl<K: PartialEq, V: Clone> Lru<K, V> {
    pub fn new(capacity: usize) -> Self {
        Self { capacity: capacity.max(1), items: VecDeque::new() }
    }

    pub fn get(&mut self, key: &K) -> Option<V> {
        let i = self.items.iter().position(|(k, _)| k == key)?;
        let item = self.items.remove(i).expect("found");
        let value = item.1.clone();
        self.items.push_back(item);
        Some(value)
    }

    pub fn insert(&mut self, key: K, value: V) {
        if let Some(i) = self.items.iter().position(|(k, _)| *k == key) {
            self.items.remove(i);
        }
        self.items.push_back((key, value));
        while self.items.len() > self.capacity {
            self.items.pop_front();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_least_recently_used_goes_first() {
        let mut l = Lru::new(2);
        l.insert(1, "a");
        l.insert(2, "b");
        assert_eq!(l.get(&1), Some("a"));
        l.insert(3, "c");
        assert_eq!((l.get(&1), l.get(&2), l.get(&3)), (Some("a"), None, Some("c")));
    }

    #[test]
    fn thumbs_are_named_by_look_and_only_by_safe_names() {
        let dir = tempfile::tempdir().unwrap();
        let c = Cache::new(dir.path().to_owned());
        c.save_thumb("s-1", "f001", "abc123", b"jpeg").unwrap();
        assert_eq!(c.thumb("s-1", "f001", "abc123").as_deref(), Some(&b"jpeg"[..]));
        assert!(c.thumb("s-1", "f001", "other").is_none());
        assert!(c.thumb("..", "f001", "abc123").is_none(), "no way out of the cache");
    }
}
