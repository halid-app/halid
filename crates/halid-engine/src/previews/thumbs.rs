//! Thumbnails (FR-LIB-11), and the RAW files' own images: their embedded
//! previews, shown before the frames are converted (FR-IMP-03), and their
//! embedded thumbnails, shown in the folder listed for import (FR-IMP-01).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use halid_core::model::{FrameId, ScanId};
use halid_state::AnalyseFrame;

use super::render::{Pixels, RgbFrame, Sized};
use super::{AnalyseJob, ListedFolder, Previews, Shared, Size, View};
use crate::analysis::{self, THUMB_LONG_EDGE};
use crate::budget::{look_bytes, on_threads, DECODES};
use crate::frames::{linear, Job, RenderError};

impl Previews {
    /// A thumbnail by its look, from the cache (offline too, FR-LIB-11).
    /// When a render that makes it is on its way, waits for it, up to
    /// `timeout`; with none coming, one made at the size thumbnails had
    /// before serves.
    pub fn thumb(&self, scan: &str, frame: &str, look: &str, timeout: Duration) -> Option<Vec<u8>> {
        let s = &self.shared;
        let coming = || {
            s.jobs.lock().unwrap().iter().any(|((sc, _, fr), job)| {
                sc.as_str() == scan && fr.as_str() == frame && job.frame.look == look
            })
        };
        let deadline = Instant::now() + timeout;
        loop {
            if let Some(t) = s.frames.cache.thumb(scan, frame, look) {
                return Some(t);
            }
            let now = Instant::now();
            if now >= deadline || !coming() {
                return s.frames.cache.older_thumb(scan, frame, look);
            }
            let done = s.done.lock().unwrap();
            drop(
                s.finished
                    .wait_timeout(done, (deadline - now).min(Duration::from_millis(250)))
                    .unwrap(),
            );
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
        listed
            .as_ref()
            .filter(|l| l.folder == folder)?
            .thumbnails
            .get(file)
            .cloned()
    }
}

/// A RAW file's embedded preview, ~1024 px, as a JPEG. On a plain thread:
/// it waits for the budget the whole file takes.
fn embedded_jpeg(raw: &Path) -> Option<Arc<Vec<u8>>> {
    let _held = DECODES.take(look_bytes(raw));
    let p = halid_raw::embedded_preview(raw, analysis::TILE_LONG_EDGE as u32).ok()??;
    RgbFrame {
        width: p.width,
        height: p.height,
        data: p.rgb,
    }
    .jpeg()
    .ok()
    .map(Arc::new)
}

/// The embedded previews of the frames read for the first time, all of them
/// before any proxy: they are what those frames show meanwhile.
pub(super) fn embedded_first(s: &Shared, job: &AnalyseJob) {
    let flat = job.source.flat.as_deref();
    make_embedded(s, job, |raw| s.frames.cache.has_proxies(raw, flat));
}

/// [`embedded_first`], `cached` saying whether a RAW file's proxies are in
/// the cache. That takes a look at the file and its flat-field, a round trip
/// each on a network share: the looks are taken side by side, and not under
/// the lock [`Previews::embedded`] waits on, so a frame's preview isn't held
/// up by another's. A request for one of these frames meanwhile waits for
/// it, rather than make it too.
fn make_embedded(s: &Shared, job: &AnalyseJob, cached: impl Fn(&Path) -> bool + Sync) {
    let key = |f: &AnalyseFrame| (job.scan.clone(), f.frame.clone());
    let marked: Vec<&AnalyseFrame> = {
        let mut e = s.embedded.lock().unwrap();
        job.frames
            .iter()
            .filter(|f| e.made.get(&key(f)).is_none() && e.making.insert(key(f)))
            .collect()
    };
    let cached = on_threads(&marked, |f| cached(&job.source.folder.join(&f.file)));
    // One whose proxies are cached shows them instead: a request for it
    // makes its preview itself, if it comes.
    let (new, shown): (Vec<_>, Vec<_>) = marked
        .into_iter()
        .zip(cached)
        .partition(|(_, cached)| !cached);
    if !shown.is_empty() {
        let mut e = s.embedded.lock().unwrap();
        for (f, _) in shown {
            e.making.remove(&key(f));
        }
        drop(e);
        s.embedded_made.notify_all();
    }
    let new: Vec<(ScanId, FrameId, PathBuf)> = new
        .into_iter()
        .map(|(f, _)| {
            (
                job.scan.clone(),
                f.frame.clone(),
                job.source.folder.join(&f.file),
            )
        })
        .collect();
    on_threads(&new, |(scan, frame, raw)| {
        let made = embedded_jpeg(raw);
        let k = (scan.clone(), frame.clone());
        let mut e = s.embedded.lock().unwrap();
        e.making.remove(&k);
        e.made.insert(k, made);
        drop(e);
        s.embedded_made.notify_all();
    });
}

/// A frame's thumbnail as it renders now: [`THUMB_LONG_EDGE`] across its
/// long edge, or its tile proxy's pixels if fewer, from that proxy as a view
/// of that size is (§9.4).
pub(super) fn thumbnail(s: &Shared, job: &Job) -> Result<Vec<u8>, RenderError> {
    let sized = Sized::new(s, job, View::Final, None, Pixels::LongEdge(THUMB_LONG_EDGE))?;
    let tile = linear(&s.frames, &sized.key, Size::Tile)?;
    Ok(sized.at_most(tile.scale).render(&tile, None).jpeg()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Condvar, Mutex};

    use halid_core::model::{ScanFrame, VariantLook};
    use halid_io::dng::{Cfa, Synthetic};
    use halid_state::Source;

    /// A frame the shell was told of by its file alone (`Effect::FrameFiles`),
    /// with no analysis or render yet, has its embedded preview read from
    /// that file (#409).
    #[test]
    fn a_frame_told_of_by_its_file_alone_has_its_embedded_preview_read() {
        let dir = tempfile::tempdir().unwrap();
        let grey = halid_core::RgbImage::from_vec(48, 32, vec![[0.2198; 3]; 48 * 32]);
        halid_io::dng::write_linear(
            &dir.path().join("DSC_0001.dng"),
            &grey,
            &Synthetic {
                cfa: Cfa::Bayer,
                make: "Halid",
                model: "synthetic",
                captured: None,
                exposure: None,
            },
        )
        .unwrap();
        let previews = Previews::start(dir.path().join("cache"), 1, |_| {});
        let (scan, frame) = (ScanId::from("s-1"), FrameId::for_index(1));
        let read = |p: &Previews| {
            p.shared
                .embedded
                .lock()
                .unwrap()
                .made
                .get(&(scan.clone(), frame.clone()))
                .is_some()
        };
        // Unknown: refused at once, its file not read.
        assert!(previews.embedded(&scan, &frame, Duration::ZERO).is_none());
        assert!(!read(&previews));
        previews.frame_files(
            &scan,
            dir.path(),
            &[ScanFrame {
                id: frame.clone(),
                file: "DSC_0001.dng".into(),
                index: 1,
                identity: None,
            }],
        );
        // Known: read (a synthetic DNG has no preview).
        assert!(previews.embedded(&scan, &frame, Duration::ZERO).is_none());
        assert!(read(&previews), "read from its file");
    }

    /// An analysis looking up its frames in the cache, a round trip each on
    /// a share, holds up no request for an embedded preview, and looks them
    /// up side by side (#404). Its frames are being made meanwhile, so a
    /// request for one waits for it rather than read the file too.
    #[test]
    fn an_analysis_looking_up_its_frames_holds_up_no_embedded_preview() {
        let dir = tempfile::tempdir().unwrap();
        let previews = Previews::start(dir.path().join("cache"), 1, |_| {});
        let s = &previews.shared;
        // Another scan's frame, its embedded preview made: what a request serves.
        let other = (ScanId::from("s-2"), FrameId::for_index(1));
        s.embedded.lock().unwrap().made.insert(other.clone(), None);
        let frames = (1..=2)
            .map(|i| AnalyseFrame {
                frame: FrameId::for_index(i),
                file: format!("DSC_{i:04}.dng"),
                geometry: Default::default(),
                skipped: false,
                find_blank: false,
            })
            .collect();
        let source = Source {
            folder: dir.path().to_owned(),
            flat: None,
            optics: Default::default(),
        };
        let job = AnalyseJob {
            scan: "s-1".into(),
            variant: "default".into(),
            rev: 1,
            source,
            look: VariantLook::default(),
            frames,
        };
        // Each lookup waits, under way, until the test lets it go: how many
        // are under way, and whether they may go.
        let lookups = (Mutex::new((0, false)), Condvar::new());
        let together = rayon::current_num_threads().min(2);
        let (at_once, marked, served) = std::thread::scope(|scope| {
            scope.spawn(|| {
                make_embedded(s, &job, |raw| {
                    let (state, changed) = &lookups;
                    let mut st = state.lock().unwrap();
                    st.0 += 1;
                    changed.notify_all();
                    drop(
                        changed
                            .wait_timeout_while(st, Duration::from_secs(30), |st| !st.1)
                            .unwrap(),
                    );
                    // The second's proxies are cached.
                    raw.ends_with("DSC_0002.dng")
                })
            });
            let (state, changed) = &lookups;
            let at_once = changed
                .wait_timeout_while(state.lock().unwrap(), Duration::from_secs(10), |st| {
                    st.0 < together
                })
                .unwrap()
                .0
                 .0;
            let marked = (1..=2).all(|i| {
                s.embedded
                    .lock()
                    .unwrap()
                    .making
                    .contains(&("s-1".into(), FrameId::for_index(i)))
            });
            let (tx, rx) = std::sync::mpsc::channel();
            let (p, other) = (&previews, other.clone());
            scope.spawn(move || drop(tx.send(p.embedded(&other.0, &other.1, Duration::ZERO))));
            let served = rx.recv_timeout(Duration::from_secs(10)).is_ok();
            state.lock().unwrap().1 = true;
            changed.notify_all();
            (at_once, marked, served)
        });
        assert_eq!(at_once, together, "looked up side by side");
        assert!(marked, "being made while they're looked up");
        assert!(served, "a request served while the lookups were under way");
        // Then the first is made (its file has none), and the second, cached, is left to a request.
        let mut e = s.embedded.lock().unwrap();
        let (first, second) = (
            ("s-1".into(), FrameId::for_index(1)),
            ("s-1".into(), FrameId::for_index(2)),
        );
        assert_eq!(e.made.get(&first), Some(None));
        assert!(e.made.get(&second).is_none() && !e.making.contains(&second));
    }
}
