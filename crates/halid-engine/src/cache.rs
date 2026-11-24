//! The preview cache (§9.4), in the OS cache directory:
//!
//! ```text
//! proxies/<key>/tile.fcpx     a frame's stage 1–2 output, ~1024 px
//! proxies/<key>/detail.fcpx   the same, ~2560 px
//! proxies/<key>/meta.json     what rendering needs from the RAW
//! proxies/<key>/observe.json  what detection saw on it (FR-GEO-01)
//! proxies/<key>/detect.json   the frame placed on it in its roll's setup
//! flats/<digest of its path>.json   a flat-field's exposure, as its check measured it
//! thumbs/<scan>/<frame>/<look>-<edge>.jpg   thumbnails, named by look and long edge (FR-LIB-11)
//! ```
//!
//! A proxy's key is a digest of its RAW file (path, size and modification
//! time) and its flat-field, so a changed file or flat makes new proxies. An
//! observation holds a digest of the detection's version, and a detection
//! one of it and the roll's setup: either is made again when they differ,
//! and only the latest is kept, so a roll whose other frames change places
//! its frames again. A flat-field's exposure holds a digest of its file's
//! identity: its check reads the file again only once that has changed.
//!
//! The cache keeps to a budget on disk: [`Cache::trim`] deletes
//! entries another version made, then the least recently used, by when
//! their `meta.json` was last touched. A frame keeps its latest few
//! thumbnails, and a scan removed from the library leaves nothing behind
//! ([`Cache::forget`]).

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use halid_core::detect::{self, Detection, Observation, Setup};
use halid_core::flatfield::FlatStats;
use halid_core::LinearFrame;
use serde::{Deserialize, Serialize};

use crate::analysis::{self, AnalysisError, Flat, FrameMeta, THUMB_LONG_EDGE};

/// Bumped when proxies are made differently, or their meta holds more, so
/// old ones are made again.
const VERSION: u32 = 5;

/// What the cache may take on disk: a 36-frame roll's proxies take about
/// 0.5–1 GB, so a few rolls' worth.
pub const DISK_BUDGET: u64 = 4 << 30;

/// Thumbnails kept for a frame: its variants' latest looks.
const THUMBS_KEPT: usize = 4;

/// An entry without its `meta.json` this long after it was begun was never
/// finished (the app quit while writing it).
const UNFINISHED: Duration = Duration::from_secs(3600);

/// An entry's meta: written last, it marks the entry complete, and when it
/// was last touched is when the entry was last used.
const META: &str = "meta.json";

#[derive(Debug, thiserror::Error)]
pub enum CacheError {
    #[error(transparent)]
    Analysis(#[from] AnalysisError),
    #[error("{path}: {error}")]
    Io {
        path: PathBuf,
        error: std::io::Error,
    },
}

fn io(path: &Path) -> impl FnOnce(std::io::Error) -> CacheError + '_ {
    move |error| CacheError::Io {
        path: path.to_owned(),
        error,
    }
}

/// A frame's observation and its detection, each one file, overwritten:
/// the latest is the one kept, and says what it was made of.
const OBSERVATION: &str = "observe.json";
const DETECTION: &str = "detect.json";

/// A value kept in the cache, and what it was made of: a digest of the
/// detection's version, and for a detection, of its roll's setup.
#[derive(Serialize, Deserialize)]
struct Kept<T> {
    of: String,
    value: T,
}

fn observation_tag() -> String {
    halid_core::digest::digest(&detect::VERSION)
}

fn detection_tag(setup: &Setup) -> String {
    halid_core::digest::digest(&(detect::VERSION, setup))
}

fn write(path: &Path, bytes: &[u8]) -> Result<(), CacheError> {
    halid_io::atomic::write_atomic(path, halid_io::Overwrite::Replace, |w| {
        std::io::Write::write_all(w, bytes)
    })
    .map_err(io(path))
}

/// What a frame's proxies come with.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProxyMeta {
    version: u32,
    pub frame: FrameMeta,
}

/// Just the version of a [`ProxyMeta`].
#[derive(Deserialize)]
struct Version {
    version: u32,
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
    /// The entries noted as used this session.
    touched: Mutex<HashSet<String>>,
}

impl Cache {
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            last: Mutex::default(),
            touched: Mutex::default(),
        }
    }

    /// Note an entry as used, once a session: the trim keeps it longest.
    fn touch(&self, key: &str) {
        if self.touched.lock().unwrap().insert(key.to_owned()) {
            if let Ok(f) = std::fs::File::options()
                .append(true)
                .open(self.dir(key).join(META))
            {
                let _ = f.set_modified(SystemTime::now());
            }
        }
    }

    /// Keep the cache under `budget` bytes: entries another version made,
    /// or never finished, go first; then the least recently used, until the
    /// rest fit. What it deleted, in bytes.
    pub fn trim(&self, budget: u64) -> u64 {
        let Ok(dir) = std::fs::read_dir(self.root.join("proxies")) else {
            return 0;
        };
        let mut freed = 0;
        let mut kept: Vec<(SystemTime, u64, PathBuf)> = Vec::new();
        for entry in dir.flatten() {
            let path = entry.path();
            let size = dir_size(&path);
            let meta = path.join(META);
            let used = std::fs::metadata(&meta).and_then(|m| m.modified()).ok();
            let current = std::fs::read(&meta)
                .ok()
                .and_then(|b| serde_json::from_slice::<Version>(&b).ok())
                .is_some_and(|m| m.version == VERSION);
            let begun = entry
                .metadata()
                .and_then(|m| m.modified())
                .unwrap_or_else(|_| SystemTime::now());
            let unfinished = used.is_none() && begun.elapsed().unwrap_or_default() > UNFINISHED;
            match used {
                Some(used) if current => kept.push((used, size, path)),
                // Another version's, or never finished.
                _ if (used.is_some() || unfinished) && std::fs::remove_dir_all(&path).is_ok() => {
                    freed += size
                }
                // Being written now, or it couldn't be deleted.
                _ => {}
            }
        }
        let mut total: u64 = kept.iter().map(|(_, size, _)| size).sum();
        kept.sort_by_key(|(used, _, _)| *used);
        for (_, size, path) in kept {
            if total <= budget {
                break;
            }
            if std::fs::remove_dir_all(&path).is_ok() {
                total -= size;
                freed += size;
            }
        }
        freed
    }

    /// Only these scans' thumbnails stay.
    pub fn keep_thumbs_of(&self, scans: &[&str]) {
        let Ok(dir) = std::fs::read_dir(self.root.join("thumbs")) else {
            return;
        };
        for entry in dir.flatten() {
            if !scans.iter().any(|s| entry.file_name() == *s) {
                let _ = std::fs::remove_dir_all(entry.path());
            }
        }
    }

    /// A scan's previews, gone: its RAW files' proxies and their keys, and
    /// its thumbnails (FR-LIB-02: its files are never touched).
    pub fn forget(&self, scan: &str, raws: &[PathBuf]) {
        for raw in raws {
            if let Some(key) = self.last_key(raw) {
                let _ = std::fs::remove_dir_all(self.dir(&key));
            }
            let _ = std::fs::remove_file(self.key_file(raw));
            self.last.lock().unwrap().remove(raw);
        }
        if let Some(thumbs) = self.thumbs_of(scan) {
            let _ = std::fs::remove_dir_all(thumbs);
        }
    }

    /// The key of a RAW file's proxies with this flat-field.
    fn key(raw: &Path, flat: Option<&Path>) -> Result<String, CacheError> {
        let flat = flat.map(identity).transpose()?;
        Ok(halid_core::digest::digest(&(VERSION, identity(raw)?, flat)))
    }

    fn dir(&self, key: &str) -> PathBuf {
        self.root.join("proxies").join(key)
    }

    /// A frame's proxies: read from the cache, or decoded from the RAW and
    /// cached. Both sizes are quantised as stored, so a frame renders the
    /// same from memory as from disk. The flat-field is in the key by its
    /// file's identity, and `load_flat` decodes it only to make them: a
    /// roll whose proxies are cached opens without reading it, which on a
    /// slow share is most of the wait.
    pub fn proxies(
        &self,
        raw: &Path,
        flat: Option<&Path>,
        load_flat: impl FnOnce(&Path) -> Result<Arc<Flat>, AnalysisError>,
    ) -> Result<Proxies, CacheError> {
        let key = Self::key(raw, flat)?;
        self.remember(raw, &key);
        if let (Ok(meta), Ok(tile)) = (self.meta(&key), self.tile(&key)) {
            self.touch(&key);
            return Ok(Proxies {
                key,
                meta,
                tile,
                detail: None,
            });
        }
        let flat = flat.map(load_flat).transpose()?;
        let (proxy, frame) = analysis::decode(raw, flat.as_deref())?;
        let tile = analysis::tile(&proxy);
        let detail = analysis::detail(&proxy);
        drop(proxy);
        let dir = self.dir(&key);
        std::fs::create_dir_all(&dir).map_err(io(&dir))?;
        let meta = ProxyMeta {
            version: VERSION,
            frame,
        };
        let proxy = |name: &str, frame: &LinearFrame| {
            let p = dir.join(name);
            halid_io::proxy::write(&p, frame).map_err(io(&p))
        };
        proxy("tile.fcpx", &tile)?;
        proxy("detail.fcpx", &detail)?;
        // The meta last: it marks the entry complete.
        write(
            &dir.join(META),
            &serde_json::to_vec(&meta).expect("serialises"),
        )?;
        Ok(Proxies {
            key,
            meta,
            tile,
            detail: Some(detail),
        })
    }

    /// The proxies a RAW file that's gone last had (its scan offline,
    /// FR-LIB-11), with whatever flat-field: the frame as it last was.
    pub fn last_proxies(&self, raw: &Path) -> Result<Proxies, CacheError> {
        let missing = || CacheError::Io {
            path: raw.to_owned(),
            error: std::io::ErrorKind::NotFound.into(),
        };
        let key = self.last_key(raw).ok_or_else(missing)?;
        Ok(Proxies {
            meta: self.meta(&key)?,
            tile: self.tile(&key)?,
            key,
            detail: None,
        })
    }

    /// Note a RAW file's proxies' key, on disk when it's new.
    fn remember(&self, raw: &Path, key: &str) {
        let mut last = self.last.lock().unwrap();
        if last.get(raw).map(String::as_str) == Some(key) {
            return;
        }
        let p = self.key_file(raw);
        let written = p
            .parent()
            .is_some_and(|d| std::fs::create_dir_all(d).is_ok())
            && write(&p, key.as_bytes()).is_ok();
        if written {
            last.insert(raw.to_owned(), key.to_owned());
        }
    }

    fn last_key(&self, raw: &Path) -> Option<String> {
        if let Some(key) = self.last.lock().unwrap().get(raw) {
            return Some(key.clone());
        }
        let key = std::fs::read_to_string(self.key_file(raw)).ok()?;
        self.last
            .lock()
            .unwrap()
            .insert(raw.to_owned(), key.clone());
        Some(key)
    }

    /// Where a RAW file's last key is kept: named by its path.
    fn key_file(&self, raw: &Path) -> PathBuf {
        self.root
            .join("keys")
            .join(halid_core::digest::digest(&raw.display().to_string()))
    }

    /// Whether a RAW file's proxies with this flat-field are cached.
    pub fn has_proxies(&self, raw: &Path, flat: Option<&Path>) -> bool {
        Self::key(raw, flat).is_ok_and(|key| self.dir(&key).join(META).is_file())
    }

    pub fn meta(&self, key: &str) -> Result<ProxyMeta, CacheError> {
        let p = self.dir(key).join(META);
        let bytes = std::fs::read(&p).map_err(io(&p))?;
        let meta: ProxyMeta = serde_json::from_slice(&bytes).map_err(|e| CacheError::Io {
            path: p.clone(),
            error: e.into(),
        })?;
        if meta.version != VERSION {
            return Err(CacheError::Io {
                path: p,
                error: std::io::Error::other("made by another version"),
            });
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

    /// A frame's observation, when this version of detection made it.
    pub fn observation(&self, key: &str) -> Option<Observation> {
        let kept: Kept<Observation> =
            serde_json::from_slice(&std::fs::read(self.dir(key).join(OBSERVATION)).ok()?).ok()?;
        (kept.of == observation_tag()).then_some(kept.value)
    }

    pub fn save_observation(&self, key: &str, observation: &Observation) -> Result<(), CacheError> {
        write(
            &self.dir(key).join(OBSERVATION),
            &serde_json::to_vec(&Kept {
                of: observation_tag(),
                value: observation,
            })
            .expect("serialises"),
        )
    }

    /// A frame's detection, when it was placed in this setup by this
    /// version of detection.
    pub fn detection(&self, key: &str, setup: &Setup) -> Option<Detection> {
        let kept: Kept<Detection> =
            serde_json::from_slice(&std::fs::read(self.dir(key).join(DETECTION)).ok()?).ok()?;
        (kept.of == detection_tag(setup)).then_some(kept.value)
    }

    pub fn save_detection(
        &self,
        key: &str,
        setup: &Setup,
        detection: &Detection,
    ) -> Result<(), CacheError> {
        write(
            &self.dir(key).join(DETECTION),
            &serde_json::to_vec(&Kept {
                of: detection_tag(setup),
                value: detection,
            })
            .expect("serialises"),
        )
    }

    /// A flat-field file's exposure (FR-LENS-03), as its last check
    /// measured it while the file is the same (its path, size and
    /// modification time), else `measure`d and kept: its check at open
    /// needs only the file's size and date, where reading it on a slow
    /// share takes as long as a RAW file. `None` when it can't be measured.
    pub fn flat_stats(
        &self,
        flat: &Path,
        measure: impl FnOnce() -> Option<FlatStats>,
    ) -> Option<FlatStats> {
        // How proxies are made covers how a flat-field is read.
        let of = halid_core::digest::digest(&(VERSION, identity(flat).ok()?));
        let dir = self.root.join("flats");
        let p = dir.join(format!(
            "{}.json",
            halid_core::digest::digest(&flat.display().to_string())
        ));
        let kept = std::fs::read(&p)
            .ok()
            .and_then(|b| serde_json::from_slice::<Kept<FlatStats>>(&b).ok());
        if let Some(kept) = kept.filter(|k| k.of == of) {
            return Some(kept.value);
        }
        let stats = measure()?;
        // One not kept is measured again at the next check.
        if std::fs::create_dir_all(&dir).is_ok() {
            let kept = Kept { of, value: stats };
            let _ = write(&p, &serde_json::to_vec(&kept).expect("serialises"));
        }
        Some(stats)
    }

    /// Where a scan's thumbnails are kept: `None` for a name that could
    /// reach outside the cache.
    fn thumbs_of(&self, scan: &str) -> Option<PathBuf> {
        safe(scan).then(|| self.root.join("thumbs").join(scan))
    }

    /// Where a frame's thumbnail is kept, by its look and its size: a new
    /// size is a new file.
    pub fn thumb_path(&self, scan: &str, frame: &str, look: &str) -> Option<PathBuf> {
        self.thumb_named(scan, frame, look, &format!("{look}-{THUMB_LONG_EDGE}.jpg"))
    }

    fn thumb_named(&self, scan: &str, frame: &str, look: &str, name: &str) -> Option<PathBuf> {
        if !(safe(frame) && safe(look)) {
            return None;
        }
        Some(self.thumbs_of(scan)?.join(frame).join(name))
    }

    pub fn thumb(&self, scan: &str, frame: &str, look: &str) -> Option<Vec<u8>> {
        std::fs::read(self.thumb_path(scan, frame, look)?).ok()
    }

    /// A thumbnail of the look at the size thumbnails had before they were
    /// named by it: what an offline scan, or one not opened since, shows
    /// until its frames render again.
    pub fn older_thumb(&self, scan: &str, frame: &str, look: &str) -> Option<Vec<u8>> {
        std::fs::read(self.thumb_named(scan, frame, look, &format!("{look}.jpg"))?).ok()
    }

    pub fn has_thumb(&self, scan: &str, frame: &str, look: &str) -> bool {
        self.thumb_path(scan, frame, look)
            .is_some_and(|p| p.exists())
    }

    /// Keep a frame's thumbnail for a look; only its latest few looks stay.
    pub fn save_thumb(
        &self,
        scan: &str,
        frame: &str,
        look: &str,
        jpeg: &[u8],
    ) -> Result<(), CacheError> {
        let Some(p) = self.thumb_path(scan, frame, look) else {
            return Ok(());
        };
        let Some(dir) = p.parent() else { return Ok(()) };
        std::fs::create_dir_all(dir).map_err(io(dir))?;
        write(&p, jpeg)?;
        let mut thumbs: Vec<(SystemTime, PathBuf)> = std::fs::read_dir(dir)
            .map_err(io(dir))?
            .flatten()
            .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
            .collect();
        thumbs.sort_by_key(|(made, _)| std::cmp::Reverse(*made));
        for (_, old) in thumbs.into_iter().skip(THUMBS_KEPT) {
            let _ = std::fs::remove_file(old);
        }
        Ok(())
    }
}

/// What names a file's content in a key: its path, size and modification
/// time.
fn identity(p: &Path) -> Result<(String, u64, u128), CacheError> {
    let m = std::fs::metadata(p).map_err(io(p))?;
    let modified = m
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_nanos());
    Ok((p.display().to_string(), m.len(), modified))
}

/// A name that can't reach outside the cache.
fn safe(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// The size of a directory's files, not looking further down.
fn dir_size(dir: &Path) -> u64 {
    std::fs::read_dir(dir).map_or(0, |d| {
        d.flatten()
            .filter_map(|e| e.metadata().ok())
            .filter(|m| m.is_file())
            .map(|m| m.len())
            .sum()
    })
}

/// A small least-recently-used cache.
pub struct Lru<K, V> {
    capacity: usize,
    items: VecDeque<(K, V)>,
}

impl<K: PartialEq, V: Clone> Lru<K, V> {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity: capacity.max(1),
            items: VecDeque::new(),
        }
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

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// The value of `key`, put in by `make` when there's none.
    pub fn get_or_insert_with(&mut self, key: K, make: impl FnOnce() -> V) -> V {
        if let Some(value) = self.get(&key) {
            return value;
        }
        let value = make();
        self.insert(key, value.clone());
        value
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
        assert_eq!(
            (l.get(&1), l.get(&2), l.get(&3)),
            (Some("a"), None, Some("c"))
        );
    }

    /// A finished entry of `bytes`, made by `version`, last used at `used`.
    fn entry(c: &Cache, key: &str, bytes: usize, version: u32, used: SystemTime) {
        let dir = c.dir(key);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("tile.fcpx"), vec![0u8; bytes]).unwrap();
        std::fs::write(dir.join(META), format!(r#"{{"version":{version}}}"#)).unwrap();
        std::fs::File::options()
            .append(true)
            .open(dir.join(META))
            .unwrap()
            .set_modified(used)
            .unwrap();
    }

    #[test]
    fn the_cache_keeps_to_its_budget_the_least_recently_used_going_first() {
        let dir = tempfile::tempdir().unwrap();
        let c = Cache::new(dir.path().to_owned());
        let at = |s: u64| UNIX_EPOCH + Duration::from_secs(1_700_000_000 + s);
        entry(&c, "a", 1000, VERSION, at(1));
        entry(&c, "b", 1000, VERSION, at(3));
        entry(&c, "c", 1000, VERSION, at(2));
        entry(&c, "old", 10, VERSION - 1, at(4));
        // Begun just now, its meta not written yet: left alone.
        std::fs::create_dir_all(c.dir("writing")).unwrap();
        let freed = c.trim(2100);
        let left = |k: &str| c.dir(k).exists();
        assert_eq!(
            (
                left("a"),
                left("b"),
                left("c"),
                left("old"),
                left("writing")
            ),
            (false, true, true, false, true)
        );
        assert!(freed >= 1010, "{freed}");
        // Used again this session, an entry is kept longest.
        c.touch("c");
        let b = dir_size(&c.dir("b"));
        assert_eq!(c.trim(1100), b);
        assert!(!left("b") && left("c"));
    }

    #[test]
    fn a_scan_forgotten_leaves_nothing_of_it() {
        let dir = tempfile::tempdir().unwrap();
        let c = Cache::new(dir.path().to_owned());
        let raw = dir.path().join("roll/DSC_0001.NEF");
        entry(&c, "k1", 10, VERSION, SystemTime::now());
        c.remember(&raw, "k1");
        c.save_thumb("s-1", "f001", "look", b"jpeg").unwrap();
        c.save_thumb("s-2", "f001", "look", b"jpeg").unwrap();
        c.forget("s-1", std::slice::from_ref(&raw));
        assert!(!c.dir("k1").exists() && !c.key_file(&raw).exists());
        assert!(c.thumb("s-1", "f001", "look").is_none());
        assert!(
            c.thumb("s-2", "f001", "look").is_some(),
            "another scan's stay"
        );
        // At start, only the library's scans keep theirs.
        c.save_thumb("s-3", "f001", "look", b"jpeg").unwrap();
        c.keep_thumbs_of(&["s-3"]);
        assert!(
            c.thumb("s-2", "f001", "look").is_none() && c.thumb("s-3", "f001", "look").is_some()
        );
    }

    #[test]
    fn a_frame_keeps_its_latest_thumbnails() {
        let dir = tempfile::tempdir().unwrap();
        let c = Cache::new(dir.path().to_owned());
        for look in ["l1", "l2", "l3", "l4", "l5", "l6"] {
            c.save_thumb("s-1", "f001", look, b"jpeg").unwrap();
        }
        let kept: Vec<bool> = ["l1", "l2", "l3", "l4", "l5", "l6"]
            .iter()
            .map(|l| c.has_thumb("s-1", "f001", l))
            .collect();
        assert_eq!(kept, [false, false, true, true, true, true]);
    }

    #[test]
    fn thumbs_are_named_by_look_and_only_by_safe_names() {
        let dir = tempfile::tempdir().unwrap();
        let c = Cache::new(dir.path().to_owned());
        c.save_thumb("s-1", "f001", "abc123", b"jpeg").unwrap();
        assert_eq!(
            c.thumb("s-1", "f001", "abc123").as_deref(),
            Some(&b"jpeg"[..])
        );
        assert!(c.thumb("s-1", "f001", "other").is_none());
        assert!(
            c.thumb("..", "f001", "abc123").is_none(),
            "no way out of the cache"
        );
    }

    #[test]
    fn a_thumbnail_made_at_the_size_before_serves_as_an_older_one() {
        let dir = tempfile::tempdir().unwrap();
        let c = Cache::new(dir.path().to_owned());
        let older = dir.path().join("thumbs/s-1/f001/abc123.jpg");
        std::fs::create_dir_all(older.parent().unwrap()).unwrap();
        std::fs::write(&older, b"older").unwrap();
        assert!(!c.has_thumb("s-1", "f001", "abc123"), "not at today's size");
        assert_eq!(
            c.older_thumb("s-1", "f001", "abc123").as_deref(),
            Some(&b"older"[..])
        );
    }
}
