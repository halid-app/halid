//! A folder about to be imported (FR-IMP-01, -02, -06): what the shell
//! reads of its RAW files, in the background, for the core to sum up, and
//! their embedded thumbnails; and the check of a flat-field frame against
//! it (FR-LENS-03).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::Arc;

use halid_core::flatfield::{unevenness, validate_flat};
use halid_core::{FlatWarning, RgbImage};
use halid_io::folder;
use halid_raw::{DecodeOptions, Preview};
use halid_state::{CommandError, Fact, FileProblem, Neighbour, RawGlance};

use crate::analysis;
use crate::budget::{decode_bytes, look_bytes, on_threads, DECODES};
use crate::previews::JPEG_QUALITY;

/// What the shell read of a folder to import, at revision `rev`
/// ([`halid_state::Effect::ReadFolder`]).
pub struct Read {
    pub path: PathBuf,
    pub rev: u64,
    /// Each RAW file at a glance: the core sums them up
    /// (`halid_state::folder`).
    pub files: Vec<RawGlance>,
    /// The files' embedded thumbnails as JPEGs, by name: what the import's
    /// folder step shows of them (FR-IMP-01). A file without one isn't here.
    pub thumbnails: HashMap<String, Vec<u8>>,
}

/// Reads folders to import, each on a thread of its own, off the engine's:
/// a read opens every RAW file, which takes a while on a large roll or a
/// slow drive, and another folder may be chosen meanwhile. Only the latest
/// asked for is wanted, as the core keeps its revision: one that a newer
/// read or a stop supersedes stops after the files it has started, since
/// the core drops what it would find.
pub struct Reader {
    /// The revision of the read wanted; 0 for none.
    wanted: Arc<AtomicU64>,
    progress: Arc<dyn Fn(Fact) + Send + Sync>,
    done: Arc<dyn Fn(Read) + Send + Sync>,
}

impl Reader {
    /// `progress` gets each [`Fact::FolderProgress`] as files are read;
    /// `done`, the whole read, once every file has been.
    pub fn new(
        progress: impl Fn(Fact) + Send + Sync + 'static,
        done: impl Fn(Read) + Send + Sync + 'static,
    ) -> Self {
        Self {
            wanted: Arc::default(),
            progress: Arc::new(progress),
            done: Arc::new(done),
        }
    }

    /// Read each of `files` in `path`: its metadata and embedded
    /// thumbnail, and how even it is.
    pub fn read(&self, path: PathBuf, rev: u64, files: Vec<String>) {
        self.wanted.store(rev, Ordering::SeqCst);
        DECODES.wake();
        let (wanted, progress, done) = (
            self.wanted.clone(),
            self.progress.clone(),
            self.done.clone(),
        );
        let spawned = std::thread::Builder::new()
            .name("halid-folder".into())
            .spawn(move || {
                let current = || wanted.load(Ordering::SeqCst) == rev;
                let paths: Vec<PathBuf> = files.iter().map(|f| path.join(f)).collect();
                let read = AtomicU32::new(0);
                let looked = on_threads(&paths, |p| {
                    let looked = current().then(|| look_at(p, &current))?;
                    let n = read.fetch_add(1, Ordering::SeqCst) + 1;
                    if current() {
                        progress(Fact::FolderProgress { rev, read: n });
                    }
                    Some(looked)
                });
                let Some(looked) = looked
                    .into_iter()
                    .collect::<Option<Vec<_>>>()
                    .filter(|_| current())
                else {
                    return;
                };
                let (files, thumbnails): (Vec<RawGlance>, Vec<Option<Vec<u8>>>) =
                    looked.into_iter().unzip();
                let thumbnails = files
                    .iter()
                    .zip(thumbnails)
                    .filter_map(|(f, t)| Some((f.name.clone(), t?)))
                    .collect();
                done(Read {
                    path,
                    rev,
                    files,
                    thumbnails,
                });
            });
        if let Err(e) = spawned {
            log::error!("couldn't start reading a folder to import: {e}");
        }
    }

    /// Stop the read under way: a new import let its folder go.
    pub fn stop(&self) {
        self.wanted.store(0, Ordering::SeqCst);
        DECODES.wake();
    }
}

/// The names of a folder's RAW files, as a folder to import: one that
/// can't be listed is refused as having none.
pub fn names(path: &Path) -> Result<Vec<String>, CommandError> {
    let files = folder::list_raw_files(path, None).map_err(|_| CommandError::EmptyFolder)?;
    Ok(files
        .iter()
        .filter_map(|p| p.file_name())
        .map(|n| n.to_string_lossy().into_owned())
        .collect())
}

/// The folders beside one to import: its parent's, its own among them,
/// each with how many RAW files it holds (FR-IMP-01). None at a drive's
/// root, or when the parent can't be read.
pub fn beside(path: &Path) -> Vec<Neighbour> {
    let found = path
        .parent()
        .and_then(|parent| folder::folders_in(parent).ok())
        .unwrap_or_default();
    found
        .into_iter()
        .map(|(path, n)| Neighbour {
            path,
            files: n as u32,
        })
        .collect()
}

/// The names of a folder's RAW files, to import: one with none is refused.
pub fn raw_names(path: &Path) -> Result<Vec<String>, CommandError> {
    let names = names(path)?;
    if names.is_empty() {
        return Err(CommandError::EmptyFolder);
    }
    Ok(names)
}

/// The camera a RAW file's metadata names.
pub fn camera(raw: &Path) -> Option<String> {
    halid_raw::glance(raw).ok()?.camera
}

/// A file's metadata (its camera, capture time and exposure), its embedded
/// thumbnail as a JPEG, and from that or
/// else its RAW data at proxy size, how even it is: unless the read is no
/// longer `wanted` by the time the decode's budget allows it.
fn look_at(path: &Path, wanted: &dyn Fn() -> bool) -> (RawGlance, Option<Vec<u8>>) {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let glance = DECODES
        .take_unless(look_bytes(path), || !wanted())
        .and_then(|_held| halid_raw::glance(path).ok());
    let embedded = glance.as_ref().and_then(|g| g.thumbnail.as_ref());
    // The camera's own image, the negative as it saw it: no thumbnail is
    // made from the RAW data, which would need converting to be shown.
    let thumbnail = embedded.and_then(|p| {
        halid_io::encode_jpeg(
            halid_io::Layout::rgb(p.width as u32, p.height as u32),
            &p.rgb,
            JPEG_QUALITY,
            &halid_io::Embedded::NONE,
        )
        .ok()
    });
    // No embedded preview: decoded, under the decodes' budget (budget.rs).
    let image = embedded.map(linear).or_else(|| {
        let _held = DECODES.take_unless(decode_bytes(path), || !wanted())?;
        halid_raw::decode_file(path, &DecodeOptions::proxy())
            .ok()
            .map(|d| {
                d.frame
                    .downsample(halid_raw::GLANCE_LONG_EDGE as usize)
                    .image
            })
    });
    let (camera, captured, exposure) = glance
        .map(|g| (g.camera, g.captured, g.exposure))
        .unwrap_or_default();
    (
        RawGlance {
            name,
            camera,
            captured,
            exposure,
            unevenness: image.as_ref().and_then(unevenness),
        },
        thumbnail,
    )
}

/// An embedded thumbnail, sRGB-decoded to linear light.
fn linear(p: &Preview) -> RgbImage {
    let lin = |v: u8| {
        let v = v as f32 / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    RgbImage::from_vec(
        p.width,
        p.height,
        p.rgb
            .as_chunks::<3>()
            .0
            .iter()
            .map(|&[r, g, b]| [lin(r), lin(g), lin(b)])
            .collect(),
    )
}

/// A flat-field frame as checked (FR-LENS-03): what is wrong with it, its
/// brightest channel's peak, the camera of the frames it was checked
/// against, and its picture as a JPEG, for the import's setup step.
pub struct FlatReport {
    pub warnings: Vec<FlatWarning>,
    pub peak: f32,
    pub camera: Option<String>,
    pub picture: Option<Vec<u8>>,
}

/// Check a flat-field frame (FR-LENS-03): its exposure, and with a folder,
/// the camera and size of the folder's first frame. Its picture is made
/// from the same decode.
pub fn check_flat(flat: &Path, path: Option<&Path>) -> Result<FlatReport, CommandError> {
    let unreadable = |file: &Path, problem: FileProblem, error: &dyn std::fmt::Display| {
        // That it isn't there, the reply says as well as the log would.
        if problem != FileProblem::NotFound {
            log::warn!("couldn't read {} to check it: {error}", file.display());
        }
        CommandError::Unreadable {
            file: file.display().to_string(),
            problem,
        }
    };
    let (f, decoded) = analysis::read_flat(flat).map_err(|e| unreadable(flat, e.problem(), &e))?;
    let peak = f.field.stats.peak.iter().copied().fold(0.0, f32::max);
    let picture = crate::previews::flat_picture(&decoded, &f.meta);
    let Some(path) = path else {
        return Ok(FlatReport {
            warnings: halid_core::flatfield::validate_exposure(&f.field.stats),
            peak,
            camera: None,
            picture,
        });
    };
    let files = folder::list_raw_files(path, Some(flat)).map_err(|_| CommandError::EmptyFolder)?;
    let first = files.first().ok_or(CommandError::EmptyFolder)?;
    let frame = halid_raw::probe_file(first)
        .map_err(|e| unreadable(first, analysis::raw_problem(&e), &e))?;
    let scans = frame.source_info();
    let camera = format!("{} {}", scans.make, scans.model).trim().to_owned();
    Ok(FlatReport {
        warnings: validate_flat(&f.field, &f.meta.source_info(), &scans),
        peak,
        camera: Some(camera).filter(|c| !c.is_empty()),
        picture,
    })
}
