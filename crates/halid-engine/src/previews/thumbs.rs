//! Thumbnails (FR-LIB-11), and the RAW files' own images: their embedded
//! previews, shown before the frames are converted (FR-IMP-03), their
//! embedded thumbnails, shown in the folder listed for import (FR-IMP-01),
//! and the pictures of the flat-fields checked for it (FR-IMP-06).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use halid_core::model::{FrameId, ScanId};

use crate::analysis::{self, THUMB_LONG_EDGE};
use super::{AnalyseJob, ListedFolder, Previews, Shared};
use super::render::RgbFrame;

impl Previews {
    /// A thumbnail by its look, from the cache (offline too, FR-LIB-11).
    /// When a render that makes it is on its way, waits for it, up to
    /// `timeout`.
    pub fn thumb(&self, scan: &str, frame: &str, look: &str, timeout: Duration) -> Option<Vec<u8>> {
        let s = &self.shared;
        let coming = || s.jobs.lock().unwrap().iter().any(|((sc, _, fr), job)| sc.as_str() == scan && fr.as_str() == frame && job.frame.look == look);
        let deadline = Instant::now() + timeout;
        loop {
            if let Some(t) = s.frames.cache.thumb(scan, frame, look) {
                return Some(t);
            }
            let now = Instant::now();
            if now >= deadline || !coming() {
                return None;
            }
            let done = s.done.lock().unwrap();
            drop(s.finished.wait_timeout(done, (deadline - now).min(Duration::from_millis(250))).unwrap());
        }
    }

    /// A frame's embedded preview, as a JPEG (FR-IMP-03), while it has no
    /// render. One an analysis is making is waited for, up to `timeout`.
    /// `None` when the frame isn't known yet, or its file has none.
    pub fn embedded(&self, scan: &ScanId, frame: &FrameId, timeout: Duration) -> Option<Vec<u8>> {
        let s = &self.shared;
        let k = (scan.clone(), frame.clone());
        let deadline = Instant::now() + timeout;
        let mut e = s.embedded.lock().unwrap();
        loop {
            if let Some(made) = e.made.get(&k) {
                return made.map(|j| j.as_ref().clone());
            }
            let now = Instant::now();
            if !e.making.contains(&k) || now >= deadline {
                break;
            }
            e = s.embedded_made.wait_timeout(e, deadline - now).unwrap().0;
        }
        drop(e);
        let raw = s.files.lock().unwrap().get(&k).cloned()?;
        let made = embedded_jpeg(&raw);
        s.embedded.lock().unwrap().made.insert(k, made.clone());
        made.map(|j| j.as_ref().clone())
    }

    /// The folder listed for import, with its files' embedded thumbnails
    /// as JPEGs, by name: the folder step shows them (FR-IMP-01). They take
    /// the place of the folder listed before.
    pub fn list_folder(&self, folder: PathBuf, thumbnails: HashMap<String, Vec<u8>>) {
        *self.shared.listed.lock().unwrap() = Some(ListedFolder { folder, thumbnails });
    }

    /// A file's embedded thumbnail, in the folder last listed for import:
    /// `None` in any other folder, or for a file without one.
    pub fn listed(&self, folder: &Path, file: &str) -> Option<Vec<u8>> {
        let listed = self.shared.listed.lock().unwrap();
        listed.as_ref().filter(|l| l.folder == folder)?.thumbnails.get(file).cloned()
    }

    /// A flat-field file's picture, as a JPEG, made by its check: the
    /// import's setup step shows it (FR-IMP-06). It takes the place of the
    /// one its last check made, and the last few files checked are kept.
    pub fn keep_flat(&self, flat: PathBuf, picture: Vec<u8>) {
        self.shared.flat_pictures.lock().unwrap().insert(flat, picture);
    }

    /// A flat-field file's picture, if it's one of those checked last.
    pub fn flat(&self, flat: &Path) -> Option<Vec<u8>> {
        self.shared.flat_pictures.lock().unwrap().get(&flat.to_owned())
    }
}

/// A RAW file's embedded preview, ~1024 px, as a JPEG.
fn embedded_jpeg(raw: &Path) -> Option<Arc<Vec<u8>>> {
    let p = halid_raw::embedded_preview(raw, analysis::TILE_LONG_EDGE as u32).ok()??;
    RgbFrame { width: p.width, height: p.height, data: p.rgb }.jpeg().ok().map(Arc::new)
}

/// The embedded previews of the frames read for the first time, all of them
/// before any proxy: they are what those frames show meanwhile.
pub(super) fn embedded_first(s: &Shared, job: &AnalyseJob) {
    use rayon::prelude::*;
    let flat = job.source.flat.as_deref();
    let new: Vec<(ScanId, FrameId, PathBuf)> = {
        let mut e = s.embedded.lock().unwrap();
        job.frames
            .iter()
            .map(|f| (job.scan.clone(), f.frame.clone(), job.source.folder.join(&f.file)))
            .filter(|(scan, frame, raw)| {
                let k = (scan.clone(), frame.clone());
                e.made.get(&k).is_none() && !s.frames.cache.has_proxies(raw, flat) && e.making.insert(k)
            })
            .collect()
    };
    new.into_par_iter().for_each(|(scan, frame, raw)| {
        let made = embedded_jpeg(&raw);
        let mut e = s.embedded.lock().unwrap();
        e.making.remove(&(scan.clone(), frame.clone()));
        e.made.insert((scan, frame), made);
        drop(e);
        s.embedded_made.notify_all();
    });
}

/// A 256 px thumbnail of a render, box-averaged.
pub(super) fn thumbnail(rgb: &RgbFrame) -> Option<Vec<u8>> {
    let k = rgb.width.max(rgb.height).div_ceil(THUMB_LONG_EDGE).max(1);
    let (w, h) = (rgb.width / k, rgb.height / k);
    let mut out = Vec::with_capacity(w * h * 3);
    for by in 0..h {
        for bx in 0..w {
            for c in 0..3 {
                let mut sum = 0u32;
                for y in by * k..(by + 1) * k {
                    for x in bx * k..(bx + 1) * k {
                        sum += rgb.data[(y * rgb.width + x) * 3 + c] as u32;
                    }
                }
                out.push(((sum + (k * k / 2) as u32) / (k * k) as u32) as u8);
            }
        }
    }
    RgbFrame { width: w, height: h, data: out }.jpeg().ok()
}
