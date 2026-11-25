//! A scan folder's state (FR-DATA-02/03/05, §9.6).
//!
//! * The state lives in `<scan>/.halid/`: `scan.json`, and one
//!   `variants/<id>.json` per variant. The folder is hidden, with the
//!   hidden attribute on Windows.
//! * Until M4 it was `<scan>/.filmconv/`. A scan that only has that
//!   one is read from it, and its next save moves it to `.halid/`, so a
//!   scan only ever has one.
//! * If the folder is read-only, the same files go to
//!   `<data dir>/scans/<hash of the folder's path>/` instead. For each file,
//!   the more recently written copy wins: a folder that became read-only
//!   after its first save keeps stale files while newer saves go to the
//!   fallback, and a save that reaches the folder again retires the
//!   fallback copy.
//! * Writes are atomic (temp file + rename), and only into a folder that's
//!   there: a scan's folder gone offline is never made again by a save.
//!   Nor into one whose `scan.json` names another scan: a scan's state is
//!   written and deleted only where the folder holds its own, or none.
//! * Each file keeps the one its last save replaced as `<name>.bak`, and a
//!   damaged file is read from it; a file of a newer schema version is never
//!   written over ([`crate::versioned`], NFR-REL-02).
//! * An M0 folder (schema v1: `.filmconv/roll.json`) is migrated on first
//!   load, and its `roll.json` is kept as `roll.json.v1`.
//! * A flat-field file inside the scan's folder is kept by its path from
//!   the folder, so it is found wherever the folder goes: moved, or opened
//!   on another computer. One elsewhere keeps its full path.

use std::io;
use std::path::{Component, Path, PathBuf};
use std::time::SystemTime;

use halid_core::model::{
    IdSource, ScanFile, ScanId, Variant, VariantFile, VariantId, SCHEMA_VERSION,
};

use crate::dirs::Renamed;
use crate::migrate_v1::{self, RollFileV1};
use crate::versioned::{self, is_read_only, Loaded, Migration, StoreError};
use crate::{migrate_v2, migrate_v3};

pub const STATE_DIR: &str = ".halid";
/// The state's folder until M4.
pub const OLD_STATE_DIR: &str = ".filmconv";
pub const SCAN_FILE: &str = "scan.json";
pub const VARIANTS_DIR: &str = "variants";
/// M0's file, and the name it is kept under after migration.
pub const V1_FILE: &str = "roll.json";
pub const V1_KEPT: &str = "roll.json.v1";

/// Per-file migrations of `scan.json`, `(from_version, migration)`.
/// Version 2 is the first version of these files: v1→v2 splits M0's
/// `roll.json` (see [`ScanStore::load_scan`]). From v2 on, `scan.json` only
/// gains fields with defaults.
pub const SCAN_MIGRATIONS: &[(u64, Migration<'static>)] =
    &[(2, versioned::UNCHANGED), (3, versioned::UNCHANGED)];

/// Per-file migrations of the variant files, as [`SCAN_MIGRATIONS`], given
/// to `run`. From v3 a step needs to know whether the scan is mirrored,
/// which its `scan.json` says: `scan_mirrored` reads it, only when a step
/// does.
pub(crate) fn with_variant_migrations<R>(
    scan_mirrored: &dyn Fn() -> Result<bool, String>,
    run: impl FnOnce(&[(u64, Migration<'_>)]) -> R,
) -> R {
    let v3 = |file| migrate_v3::variant_v3_to_v4(file, scan_mirrored()?);
    run(&[(2, &migrate_v2::variant_v2_to_v3), (3, &v3)])
}

/// A variant file's bytes, migrated to this build's version.
pub fn parse_variant(
    bytes: &[u8],
    path: &Path,
    scan_mirrored: &dyn Fn() -> Result<bool, String>,
) -> Result<VariantFile, StoreError> {
    with_variant_migrations(scan_mirrored, |steps| {
        versioned::parse(bytes, path, steps, SCHEMA_VERSION)
    })
}

/// The state of one scan folder.
#[derive(Clone, Debug)]
pub struct ScanStore {
    folder: PathBuf,
    fallback: Option<PathBuf>,
    /// Where M0 kept the state of a read-only folder.
    v1_fallback: Option<PathBuf>,
    /// The name of earlier settings, set aside as `<dir>.<name>`, that this
    /// store reads ([`ScanStore::earlier`]); none for the folder's own.
    earlier: Option<String>,
}

/// A loaded `scan.json`.
#[derive(Clone, Debug, PartialEq)]
pub struct LoadedScan {
    pub file: ScanFile,
    /// Where it was read from (the folder or the fallback).
    pub path: PathBuf,
    /// Set when this load migrated an M0 folder: the `roll.json` it came from.
    pub migrated_from: Option<PathBuf>,
    /// Set when it was damaged and came from its `.bak`.
    pub restored: bool,
}

/// A scan folder's whole state: `scan.json` and every variant.
#[derive(Clone, Debug, PartialEq)]
pub struct SavedScan {
    pub file: ScanFile,
    pub variants: Vec<Variant>,
    /// The files that were damaged, and came from their `.bak`.
    pub restored: Vec<PathBuf>,
    /// The data directory's fallback, when the state was read from there:
    /// the folder couldn't take it (FR-DATA-02).
    pub kept_at: Option<PathBuf>,
}

impl ScanStore {
    /// The state of `folder`. `data_dir` holds the fallback for read-only
    /// folders; without one, saving to a read-only folder fails.
    pub fn new(folder: impl Into<PathBuf>, data_dir: Option<&Path>) -> Self {
        let folder = folder.into();
        let key = path_key(&folder);
        Self {
            fallback: data_dir.map(|d| d.join("scans").join(&key)),
            v1_fallback: data_dir.map(|d| d.join("rolls").join(&key)),
            folder,
            earlier: None,
        }
    }

    /// The folder's earlier settings of `name`, set aside by start over
    /// ([`ScanStore::set_aside`]) as `<dir>.<name>` in every place the state
    /// is kept: a store to read them, as the folder's own are read.
    pub fn earlier(&self, name: &str) -> ScanStore {
        Self {
            folder: self.folder.clone(),
            fallback: self.fallback.as_deref().map(|f| named(f, name)),
            v1_fallback: self.v1_fallback.as_deref().map(|f| named(f, name)),
            earlier: Some(name.to_owned()),
        }
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// `<scan>/.halid`, which was `.filmconv` until M4.
    fn state_dirs(&self) -> Renamed {
        match &self.earlier {
            None => Renamed::new(&self.folder, STATE_DIR, OLD_STATE_DIR),
            Some(name) => Renamed::new(
                &self.folder,
                &format!("{STATE_DIR}.{name}"),
                &format!("{OLD_STATE_DIR}.{name}"),
            ),
        }
    }

    /// Every place the state is kept: the folder's (`.halid`, or the
    /// `.filmconv` before it) and the data directory's fallbacks.
    fn places(&self) -> impl Iterator<Item = PathBuf> {
        let Renamed { new, old } = self.state_dirs();
        [
            Some(new),
            Some(old),
            self.fallback.clone(),
            self.v1_fallback.clone(),
        ]
        .into_iter()
        .flatten()
    }

    /// `<scan>/.halid`, or the scan's `.filmconv` while it has only that.
    pub fn state_dir(&self) -> PathBuf {
        self.state_dirs().current()
    }

    /// Where a save goes: `<scan>/.halid`, moved there from `.filmconv` if
    /// the scan has only that. If it can't be moved, the save goes where the
    /// state is, so a scan never has both.
    fn state_dir_to_write(&self) -> PathBuf {
        let (dir, moved) = self.state_dirs().settle();
        if moved {
            hide(&dir);
        }
        dir
    }

    /// Where the state goes when the folder is read-only.
    pub fn fallback_dir(&self) -> Option<&Path> {
        self.fallback.as_deref()
    }

    /// Read `scan.json`, migrating an M0 folder first if that is all there
    /// is (the new roll and scan get IDs from `ids`). `Ok(None)` when the
    /// folder has no state yet.
    pub fn load_scan(&self, ids: &mut dyn IdSource) -> Result<Option<LoadedScan>, StoreError> {
        if let Some(path) = self.locate(Path::new(SCAN_FILE))? {
            let Some(Loaded {
                value: file,
                restored,
            }) = versioned::read(&path, SCAN_MIGRATIONS, SCHEMA_VERSION)?
            else {
                return Ok(None);
            };
            // A migration interrupted after its commit point leaves roll.json behind.
            self.retire_v1();
            return Ok(Some(LoadedScan {
                file: self.loaded(file),
                path,
                migrated_from: None,
                restored: restored.is_some(),
            }));
        }
        let Some((v1_path, v1)) = self.read_v1()? else {
            return Ok(None);
        };
        let (file, variant) = migrate_v1::split(v1, ids);
        // The variant first: scan.json is the commit point, so a crash in
        // between leaves the folder to be migrated again.
        self.save_variant(&file.scan.id, &variant)?;
        let path = self.save_scan(&file)?;
        self.retire_v1();
        log::info!(
            "migrated {} to schema v{SCHEMA_VERSION} (kept as {V1_KEPT})",
            v1_path.display()
        );
        Ok(Some(LoadedScan {
            file,
            path,
            migrated_from: Some(v1_path),
            restored: false,
        }))
    }

    /// The folder's `scan.json` as [`ScanStore::load_scan`] would read it,
    /// without writing anything: from its `.bak` when it is damaged,
    /// and an M0 folder's `roll.json` split in memory, its IDs made up.
    /// `Ok(None)` when it has no state.
    pub fn peek_scan(&self) -> Result<Option<ScanFile>, StoreError> {
        if let Some(path) = self.locate(Path::new(SCAN_FILE))? {
            let file = versioned::peek(&path, |bytes, path| {
                versioned::parse(bytes, path, SCAN_MIGRATIONS, SCHEMA_VERSION)
            })?;
            return Ok(file.map(|f| self.loaded(f)));
        }
        let Some((_, v1)) = self.read_v1()? else {
            return Ok(None);
        };
        Ok(Some(
            migrate_v1::split(v1, &mut halid_core::model::CountingIds::default()).0,
        ))
    }

    /// When the folder's state was last written: the newest of its scan and
    /// variant files, the folder's and the fallback's. `None` when it has
    /// none, or the system doesn't say.
    pub fn last_saved(&self) -> Option<SystemTime> {
        let dirs = [Some(self.state_dir()), self.fallback.clone()];
        let files = dirs.into_iter().flatten().flat_map(|dir| {
            let variants = std::fs::read_dir(dir.join(VARIANTS_DIR))
                .into_iter()
                .flatten()
                .flatten()
                .map(|e| e.path());
            std::iter::once(dir.join(SCAN_FILE))
                .chain(variants.filter(|p| p.extension().is_some_and(|x| x == "json")))
        });
        files
            .filter_map(|f| std::fs::metadata(f).and_then(|m| m.modified()).ok())
            .max()
    }

    /// An M0 folder's `roll.json`, the folder's or M0's fallback's, and
    /// where it is. `Ok(None)` when there's none.
    fn read_v1(&self) -> Result<Option<(PathBuf, RollFileV1)>, StoreError> {
        let Some(path) = self.newest_of(Path::new(V1_FILE), self.v1_fallback.as_deref())? else {
            return Ok(None);
        };
        let bytes = std::fs::read(&path).map_err(|e| StoreError::io(&path, e))?;
        let v1: RollFileV1 = versioned::parse(&bytes, &path, &[], 1)?;
        debug_assert_eq!(v1.schema_version, 1);
        Ok(Some((path, v1)))
    }

    /// The folder's whole state: [`ScanStore::load_scan`], then every
    /// variant. `Ok(None)` when it has none yet.
    pub fn load(&self, ids: &mut dyn IdSource) -> Result<Option<SavedScan>, StoreError> {
        let Some(scan) = self.load_scan(ids)? else {
            return Ok(None);
        };
        let mut restored: Vec<PathBuf> = scan
            .restored
            .then(|| scan.path.clone())
            .into_iter()
            .collect();
        let mut variants = Vec::new();
        for id in self.variant_ids()? {
            if let Some(v) = self.read_variant(&id)? {
                restored.extend(v.restored);
                variants.push(v.value);
            }
        }
        let kept_at = self.fallback.clone().filter(|fb| scan.path.starts_with(fb));
        Ok(Some(SavedScan {
            file: scan.file,
            variants,
            restored,
            kept_at,
        }))
    }

    pub fn save_scan(&self, file: &ScanFile) -> Result<PathBuf, StoreError> {
        let saved = with_flat(file.clone(), |flat| saved_flat(flat, &self.folder));
        self.write(
            &file.scan.id,
            Path::new(SCAN_FILE),
            &versioned::to_json(&saved),
        )
    }

    /// The scan whose state the folder holds: the one its `scan.json`
    /// names, read as [`ScanStore::load_scan`] reads it. `None` when it has
    /// none, or it can't be read.
    pub fn holder(&self) -> Option<ScanId> {
        let path = self.locate(Path::new(SCAN_FILE)).ok()??;
        let file: ScanFile = versioned::peek(&path, |bytes, path| {
            versioned::parse(bytes, path, SCAN_MIGRATIONS, SCHEMA_VERSION)
        })
        .ok()??;
        Some(file.scan.id)
    }

    /// Refuse `scan`'s state for a folder that holds another scan's: it
    /// isn't this scan's folder any more (FR-LIB-11), and the other's
    /// isn't written over.
    fn holds(&self, scan: &ScanId) -> Result<(), StoreError> {
        match self.holder() {
            Some(found) if &found != scan => Err(StoreError::NotThisScan {
                path: self.folder.clone(),
                found,
            }),
            _ => Ok(()),
        }
    }

    /// A `scan.json` as read, its flat-field where it is.
    fn loaded(&self, file: ScanFile) -> ScanFile {
        with_flat(file, |flat| loaded_flat(flat, &self.folder))
    }

    /// The scan's variants, by ID, sorted.
    pub fn variant_ids(&self) -> Result<Vec<VariantId>, StoreError> {
        let mut ids = Vec::new();
        for dir in [Some(&self.state_dir()), self.fallback.as_ref()]
            .into_iter()
            .flatten()
        {
            let dir = dir.join(VARIANTS_DIR);
            let entries = match std::fs::read_dir(&dir) {
                Ok(e) => e,
                Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
                Err(e) => return Err(StoreError::io(&dir, e)),
            };
            for entry in entries {
                let name = entry.map_err(|e| StoreError::io(&dir, e))?.file_name();
                let name = name.to_string_lossy();
                if let Some(stem) = name
                    .strip_suffix(".json")
                    .filter(|s| !s.starts_with('.') && is_safe_id(s))
                {
                    ids.push(VariantId::from(stem));
                }
            }
        }
        ids.sort();
        ids.dedup();
        Ok(ids)
    }

    pub fn load_variant(&self, id: &VariantId) -> Result<Option<Variant>, StoreError> {
        Ok(self.read_variant(id)?.map(|v| v.value))
    }

    /// [`ScanStore::load_variant`], saying whether it was damaged and came
    /// from its `.bak`.
    pub fn read_variant(&self, id: &VariantId) -> Result<Option<Loaded<Variant>>, StoreError> {
        let rel = variant_path(id)?;
        let Some(path) = self.locate(&rel)? else {
            return Ok(None);
        };
        versioned::load(&path, |bytes, path| self.parse_variant_of(id, bytes, path))
    }

    /// A variant as [`ScanStore::load_variant`] would read it, without
    /// writing anything: from its `.bak` when it is damaged.
    pub fn peek_variant(&self, id: &VariantId) -> Result<Option<Variant>, StoreError> {
        let rel = variant_path(id)?;
        let Some(path) = self.locate(&rel)? else {
            return Ok(None);
        };
        versioned::peek(&path, |bytes, path| self.parse_variant_of(id, bytes, path))
    }

    /// The variant `id` from its file's bytes, migrated.
    fn parse_variant_of(
        &self,
        id: &VariantId,
        bytes: &[u8],
        path: &Path,
    ) -> Result<Variant, StoreError> {
        let file = parse_variant(bytes, path, &|| self.scan_mirrored())?;
        if &file.variant.meta.id != id {
            return Err(StoreError::Invalid {
                path: path.to_path_buf(),
                message: format!("holds variant '{}', not '{id}'", file.variant.meta.id),
            });
        }
        Ok(file.variant)
    }

    /// Whether the scan's copy of its setup is mirrored, as its `scan.json`
    /// says at any version: what a variant's migration from v3 needs.
    fn scan_mirrored(&self) -> Result<bool, String> {
        let Some(path) = self
            .locate(Path::new(SCAN_FILE))
            .map_err(|e| e.to_string())?
        else {
            return Ok(false);
        };
        let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
        let file: serde_json::Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        Ok(file
            .pointer("/scan/setup/mirrored")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false))
    }

    /// Every variant of the scan, sorted by ID.
    pub fn load_variants(&self) -> Result<Vec<Variant>, StoreError> {
        let mut out = Vec::new();
        for id in self.variant_ids()? {
            out.extend(self.load_variant(&id)?);
        }
        Ok(out)
    }

    /// Write a variant of `scan`.
    pub fn save_variant(&self, scan: &ScanId, variant: &Variant) -> Result<PathBuf, StoreError> {
        let rel = variant_path(&variant.meta.id)?;
        self.write(
            scan,
            &rel,
            &versioned::to_json(&VariantFile::new(variant.clone())),
        )
    }

    /// Delete a variant of `scan`: its file, and its `.bak`. Fails with
    /// [`StoreError::ReadOnly`] when the folder is read-only, and with
    /// [`StoreError::Missing`] when it's gone, rather than leaving a copy
    /// that comes back.
    pub fn delete_variant(&self, scan: &ScanId, id: &VariantId) -> Result<(), StoreError> {
        if !self.folder.is_dir() {
            return Err(StoreError::Missing {
                path: self.folder.clone(),
            });
        }
        self.holds(scan)?;
        let rel = variant_path(id)?;
        let primary = self.state_dir().join(&rel);
        remove_with_bak(&primary).map_err(|e| {
            if is_read_only(&e) {
                StoreError::ReadOnly {
                    path: self.folder.clone(),
                }
            } else {
                StoreError::io(&primary, e)
            }
        })?;
        if let Some(fb) = &self.fallback {
            let path = fb.join(&rel);
            remove_with_bak(&path).map_err(|e| StoreError::io(&path, e))?;
        }
        Ok(())
    }

    /// The newer of the folder's and the fallback's copy of `rel`.
    fn locate(&self, rel: &Path) -> Result<Option<PathBuf>, StoreError> {
        self.newest_of(rel, self.fallback.as_deref())
    }

    /// The newer of the folder's copy of `rel` and `fallback`'s.
    fn newest_of(
        &self,
        rel: &Path,
        fallback: Option<&Path>,
    ) -> Result<Option<PathBuf>, StoreError> {
        newest(
            [
                Some(self.state_dir().join(rel)),
                fallback.map(|f| f.join(rel)),
            ]
            .into_iter()
            .flatten(),
        )
    }

    /// Write `rel` of `scan`'s state into the folder, or into the fallback
    /// when the folder is read-only. Returns where it went.
    fn write(&self, scan: &ScanId, rel: &Path, bytes: &[u8]) -> Result<PathBuf, StoreError> {
        if !self.folder.is_dir() {
            return Err(StoreError::Missing {
                path: self.folder.clone(),
            });
        }
        self.holds(scan)?;
        let state = self.state_dir_to_write();
        let new = !state.exists();
        let primary = state.join(rel);
        match versioned::write_bytes(&primary, bytes) {
            Ok(()) => {
                if new {
                    hide(&state);
                }
                // A copy from a time the folder was read-only is now stale.
                if let Some(fb) = &self.fallback {
                    let _ = std::fs::remove_file(fb.join(rel));
                }
                Ok(primary)
            }
            Err(StoreError::Io { source, .. }) if is_read_only(&source) => match &self.fallback {
                Some(fb) => {
                    let path = fb.join(rel);
                    versioned::write_bytes(&path, bytes)?;
                    Ok(path)
                }
                None => Err(StoreError::ReadOnly {
                    path: self.folder.clone(),
                }),
            },
            Err(e) => Err(e),
        }
    }

    /// Keep migrated M0 files as `roll.json.v1`. Best effort: a read-only
    /// folder keeps its `roll.json`, and the newer `scan.json` wins over it.
    fn retire_v1(&self) {
        for dir in [Some(&self.state_dir()), self.v1_fallback.as_ref()]
            .into_iter()
            .flatten()
        {
            let v1 = dir.join(V1_FILE);
            if v1.exists() {
                let _ = std::fs::rename(&v1, dir.join(V1_KEPT));
            }
        }
    }

    /// Start the scan over: every place its state is kept, the
    /// folder's and the fallbacks, moved aside as `<name>.<suffix>` (its
    /// `.halid` as `.halid.damaged`, say), so the folder reads as having
    /// none. Nothing is deleted. Returns where each went. When one can't be
    /// moved, those moved already go back.
    pub fn set_aside(&self, suffix: &str) -> Result<Vec<PathBuf>, StoreError> {
        Ok(self
            .move_aside(suffix)?
            .into_iter()
            .map(|(_, to)| to)
            .collect())
    }

    fn move_aside(&self, suffix: &str) -> Result<Vec<(PathBuf, PathBuf)>, StoreError> {
        let moves = self.places().filter(|d| d.is_dir()).map(|d| {
            let to = aside(&d, suffix);
            (d, to)
        });
        self.rename_all(moves.collect())
    }

    /// The names of the earlier settings in the folder, set aside by start
    /// over (FR-DATA-08): "previous", "previous-2", "damaged"… in every
    /// place the state is kept.
    pub fn earlier_names(&self) -> Vec<String> {
        let mut names = std::collections::BTreeSet::new();
        for dir in self.places() {
            let (Some(parent), Some(base)) = (dir.parent(), dir.file_name()) else {
                continue;
            };
            let prefix = format!("{}.", base.to_string_lossy());
            for entry in std::fs::read_dir(parent).into_iter().flatten().flatten() {
                let file = entry.file_name();
                if let Some(name) = file
                    .to_string_lossy()
                    .strip_prefix(&prefix)
                    .filter(|n| is_safe_id(n))
                {
                    if entry.path().is_dir() {
                        names.insert(name.to_owned());
                    }
                }
            }
        }
        names.into_iter().collect()
    }

    /// Bring back the earlier settings of `name` (FR-DATA-08): the folder's
    /// own, if it has any, are set aside first, as "previous" (numbered),
    /// then the earlier ones take their place, in every place they're kept.
    /// Nothing is deleted, and when one can't be moved every move goes back.
    /// Returns the name the folder's own were set aside as.
    pub fn bring_back(&self, name: &str) -> Result<Option<String>, StoreError> {
        let earlier = self.earlier(name);
        let back: Vec<(PathBuf, PathBuf)> = earlier
            .places()
            .zip(self.places())
            .filter(|(from, _)| from.is_dir())
            .collect();
        if back.is_empty() {
            return Err(StoreError::Missing {
                path: earlier.state_dir(),
            });
        }
        let own = self.move_aside("previous")?;
        if let Err(e) = self.rename_all(back) {
            undo(&own);
            return Err(e);
        }
        Ok(own.first().and_then(|(from, to)| {
            let prefix = format!("{}.", from.file_name()?.to_string_lossy());
            Some(
                to.file_name()?
                    .to_string_lossy()
                    .strip_prefix(&prefix)?
                    .to_owned(),
            )
        }))
    }

    /// Each of `moves`, in turn; when one can't be made, those made go back.
    fn rename_all(
        &self,
        moves: Vec<(PathBuf, PathBuf)>,
    ) -> Result<Vec<(PathBuf, PathBuf)>, StoreError> {
        for (i, (from, to)) in moves.iter().enumerate() {
            if let Err(e) = std::fs::rename(from, to) {
                undo(&moves[..i]);
                return Err(if is_read_only(&e) {
                    StoreError::ReadOnly {
                        path: self.folder.clone(),
                    }
                } else {
                    StoreError::io(from, e)
                });
            }
        }
        Ok(moves)
    }
}

/// `moves` made, taken back, the last first.
fn undo(moves: &[(PathBuf, PathBuf)]) {
    for (from, to) in moves.iter().rev() {
        let _ = std::fs::rename(to, from);
    }
}

/// `<dir>.<name>`, beside `dir`.
fn named(dir: &Path, name: &str) -> PathBuf {
    let base = dir
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    dir.with_file_name(format!("{base}.{name}"))
}

/// `<dir>.<suffix>`, or the first of `<dir>.<suffix>-2`, `-3`… that isn't taken.
fn aside(dir: &Path, suffix: &str) -> PathBuf {
    let name = dir
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    (1..)
        .map(|n| {
            dir.with_file_name(if n == 1 {
                format!("{name}.{suffix}")
            } else {
                format!("{name}.{suffix}-{n}")
            })
        })
        .find(|p| !p.exists())
        .expect("a name that isn't taken")
}

/// The state's folder hidden on Windows too, where a leading dot doesn't
/// hide it. Best effort: it only changes how the folder shows.
#[cfg(windows)]
fn hide(dir: &Path) {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{
        GetFileAttributesW, SetFileAttributesW, FILE_ATTRIBUTE_HIDDEN, INVALID_FILE_ATTRIBUTES,
    };
    let wide: Vec<u16> = dir.as_os_str().encode_wide().chain(Some(0)).collect();
    // SAFETY: `wide` is a NUL-terminated UTF-16 path that outlives both calls.
    unsafe {
        let attributes = GetFileAttributesW(wide.as_ptr());
        if attributes != INVALID_FILE_ATTRIBUTES {
            SetFileAttributesW(wide.as_ptr(), attributes | FILE_ATTRIBUTE_HIDDEN);
        }
    }
}

#[cfg(not(windows))]
fn hide(_dir: &Path) {}

/// Remove `path`, and then its `.bak`. One that isn't there is gone already.
fn remove_with_bak(path: &Path) -> io::Result<()> {
    match std::fs::remove_file(path) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    let _ = std::fs::remove_file(versioned::backup_path(path));
    Ok(())
}

/// The most recently written of `candidates`. On a tie, the later candidate
/// (the fallback) wins: it is only written when the folder was read-only.
fn newest(candidates: impl Iterator<Item = PathBuf>) -> Result<Option<PathBuf>, StoreError> {
    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
    for path in candidates {
        match std::fs::metadata(&path) {
            Ok(meta) => {
                let modified = meta.modified().unwrap_or(std::time::UNIX_EPOCH);
                if best.as_ref().is_none_or(|(t, _)| modified >= *t) {
                    best = Some((modified, path));
                }
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => return Err(StoreError::io(&path, e)),
        }
    }
    Ok(best.map(|(_, p)| p))
}

/// `file`, its setup's flat-field changed by `change`.
fn with_flat(mut file: ScanFile, change: impl FnOnce(&str) -> String) -> ScanFile {
    if let Some(flat) = file.scan.setup.as_mut().and_then(|s| s.flat_field.as_mut()) {
        *flat = change(flat);
    }
    file
}

/// A flat-field as `scan.json` keeps it: inside `folder`, by its path from
/// there, its parts joined by `/` whichever computer saves it; elsewhere,
/// as it is.
fn saved_flat(flat: &str, folder: &Path) -> String {
    let parts: Option<Vec<&str>> = Path::new(flat)
        .strip_prefix(folder)
        .ok()
        .and_then(|inside| {
            inside
                .components()
                .map(|c| match c {
                    Component::Normal(part) => part.to_str(),
                    _ => None,
                })
                .collect()
        });
    match parts {
        Some(parts) if !parts.is_empty() => parts.join("/"),
        _ => flat.to_owned(),
    }
}

/// A flat-field `scan.json` keeps, where it is: a path from the folder,
/// joined to `folder`; a full path, as it is.
fn loaded_flat(saved: &str, folder: &Path) -> String {
    if saved.is_empty() || is_full_path(saved) {
        return saved.to_owned();
    }
    saved
        .split('/')
        .fold(folder.to_path_buf(), |path, part| path.join(part))
        .display()
        .to_string()
}

/// Whether a saved path is a full one on some computer: `/…` on macOS and
/// Linux, `C:\…` or `\\server\…` on Windows. [`Path::is_absolute`] knows
/// only this computer's.
fn is_full_path(path: &str) -> bool {
    let b = path.as_bytes();
    matches!(b.first(), Some(b'/' | b'\\'))
        || (b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':')
}

pub use halid_core::model::saved_file_name;

/// Variant IDs become file names, so only plain ones are accepted.
fn is_safe_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn variant_path(id: &VariantId) -> Result<PathBuf, StoreError> {
    if !is_safe_id(id.as_str()) {
        return Err(StoreError::Invalid {
            path: PathBuf::from(id.as_str()),
            message: "a variant ID may only use letters, digits, '-' and '_'".into(),
        });
    }
    Ok(Path::new(VARIANTS_DIR).join(format!("{id}.json")))
}

/// The fallback key: a stable 64-bit FNV-1a hash of the folder's canonical
/// path, so it survives upgrades (and matches M0's).
fn path_key(folder: &Path) -> String {
    let canonical = folder
        .canonicalize()
        .unwrap_or_else(|_| folder.to_path_buf());
    format!("{:016x}", fnv1a64(canonical.to_string_lossy().as_bytes()))
}

fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

#[cfg(test)]
mod tests {
    use halid_core::model::{
        CountingIds, FilmType, FrameState, RollId, RollMeta, Scan, ScanSetup, VariantMeta,
    };
    use halid_core::LabCorrection;

    use super::*;
    use crate::migrate_v1::tests::V1_EXAMPLE;

    /// The scan [`sample`] makes.
    const SCAN: &str = "s-000000000001";

    fn sample(folder: &Path) -> (ScanFile, Variant) {
        let files: Vec<String> = (1..=3).map(|i| format!("DSC_{i:04}.NEF")).collect();
        let scan = Scan::new(SCAN.into(), &files);
        let mut v = Variant::new(
            VariantMeta {
                id: VariantId::first(),
                name: "default".into(),
                film_type: FilmType::C41,
                bw_source: Default::default(),
            },
            &scan,
        );
        v.base.rgb = Some([0.842, 0.463, 0.271]);
        v.frame_mut(&"f002".into()).unwrap().set_lab(LabCorrection {
            d: 2,
            m: -1,
            ..Default::default()
        });
        let roll = RollMeta::new(
            RollId::from("r-000000000002"),
            folder.file_name().unwrap().to_string_lossy(),
        );
        (ScanFile::new(scan, roll), v)
    }

    /// A folder that holds another scan's state isn't this scan's (#480):
    /// none of its state is written or deleted there, and the other's
    /// stays as it was.
    #[test]
    fn another_scans_state_is_never_written_over() {
        let dir = tempfile::tempdir().unwrap();
        let store = ScanStore::new(dir.path(), None);
        let (file, v) = sample(dir.path());
        store.save_scan(&file).unwrap();
        store.save_variant(&SCAN.into(), &v).unwrap();
        assert_eq!(store.holder(), Some(SCAN.into()));
        let before = store.load(&mut CountingIds::default()).unwrap();
        let mut mine = file.clone();
        mine.scan.id = "s-000000000099".into();
        let refused = |e: Option<StoreError>| matches!(e, Some(StoreError::NotThisScan { found, .. }) if found == SCAN.into());
        assert!(refused(store.save_scan(&mine).err()));
        assert!(refused(store.save_variant(&mine.scan.id, &v).err()));
        assert!(refused(
            store
                .delete_variant(&mine.scan.id, &VariantId::first())
                .err()
        ));
        assert_eq!(store.load(&mut CountingIds::default()).unwrap(), before);
        assert!(!dir.path().join(".halid/scan.json.bak").exists());
        // A folder with none takes it.
        let fresh = tempfile::tempdir().unwrap();
        let store = ScanStore::new(fresh.path(), None);
        assert_eq!(store.holder(), None);
        store.save_variant(&mine.scan.id, &v).unwrap();
        store.save_scan(&mine).unwrap();
        assert_eq!(store.holder(), Some(mine.scan.id));
    }

    #[test]
    fn save_then_load_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let store = ScanStore::new(dir.path(), None);
        let (file, v) = sample(dir.path());
        assert_eq!(
            store.save_scan(&file).unwrap(),
            dir.path().join(".halid/scan.json")
        );
        assert_eq!(
            store.save_variant(&SCAN.into(), &v).unwrap(),
            dir.path().join(".halid/variants/default.json")
        );
        let text = std::fs::read_to_string(dir.path().join(".halid/scan.json")).unwrap();
        assert!(text.contains("\"schemaVersion\": 4"), "{text}");
        let loaded = store
            .load_scan(&mut CountingIds::default())
            .unwrap()
            .unwrap();
        assert_eq!(
            (loaded.file.clone(), loaded.migrated_from, loaded.restored),
            (file.clone(), None, false)
        );
        assert_eq!(store.variant_ids().unwrap(), [VariantId::first()]);
        assert_eq!(store.load_variants().unwrap(), std::slice::from_ref(&v));
        assert_eq!(
            store.load(&mut CountingIds::default()).unwrap().unwrap(),
            SavedScan {
                file,
                variants: vec![v],
                restored: vec![],
                kept_at: None
            }
        );
    }

    /// Each save keeps the file it replaced; a damaged file comes back from
    /// it, and says so (NFR-REL-02).
    #[test]
    fn damaged_files_come_back_from_their_bak() {
        let dir = tempfile::tempdir().unwrap();
        let store = ScanStore::new(dir.path(), None);
        let (file, mut v) = sample(dir.path());
        store.save_scan(&file).unwrap();
        store.save_scan(&file).unwrap();
        store.save_variant(&SCAN.into(), &v).unwrap();
        let saved = v.clone();
        v.frame_mut(&"f001".into()).unwrap().lab.d = 7;
        store.save_variant(&SCAN.into(), &v).unwrap();
        let state = dir.path().join(".halid");
        assert!(
            state.join("scan.json.bak").exists()
                && state.join("variants/default.json.bak").exists()
        );
        std::fs::write(state.join("scan.json"), b"{\"schemaVersion\": 4, \"sc").unwrap();
        std::fs::write(state.join("variants/default.json"), b"").unwrap();
        let back = store.load(&mut CountingIds::default()).unwrap().unwrap();
        assert_eq!(
            (&back.file, &back.variants),
            (&file, &vec![saved]),
            "the save before the last"
        );
        assert_eq!(
            back.restored,
            [state.join("scan.json"), state.join("variants/default.json")]
        );
        assert_eq!(
            store.variant_ids().unwrap(),
            [VariantId::first()],
            "a .bak isn't a variant"
        );
        // Repaired: read again, nothing is restored.
        assert!(store
            .load(&mut CountingIds::default())
            .unwrap()
            .unwrap()
            .restored
            .is_empty());
        // Deleting a variant deletes its .bak too.
        store
            .delete_variant(&SCAN.into(), &VariantId::first())
            .unwrap();
        assert!(!state.join("variants/default.json.bak").exists());
    }

    #[test]
    fn a_damaged_file_without_a_bak_is_refused_and_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let store = ScanStore::new(dir.path(), None);
        let (file, v) = sample(dir.path());
        store.save_scan(&file).unwrap();
        store.save_variant(&SCAN.into(), &v).unwrap();
        let path = dir.path().join(".halid/variants/default.json");
        std::fs::write(&path, b"{").unwrap();
        assert!(matches!(
            store.load(&mut CountingIds::default()),
            Err(StoreError::Invalid { .. })
        ));
        assert_eq!(std::fs::read(&path).unwrap(), b"{");
    }

    /// When a folder's state was last written, for an import to say
    /// (FR-IMP-09): the newest of its scan and variant files, a `.bak` not
    /// among them; none without state.
    #[test]
    fn the_state_was_last_saved_when_its_newest_file_was() {
        let dir = tempfile::tempdir().unwrap();
        let store = ScanStore::new(dir.path(), None);
        assert_eq!(store.last_saved(), None);
        let (file, v) = sample(dir.path());
        store.save_scan(&file).unwrap();
        store.save_variant(&SCAN.into(), &v).unwrap();
        store.save_variant(&SCAN.into(), &v).unwrap();
        let at = |secs: u64| std::time::UNIX_EPOCH + std::time::Duration::from_secs(secs);
        let touch = |rel: &str, secs: u64| {
            std::fs::File::options()
                .write(true)
                .open(dir.path().join(".halid").join(rel))
                .unwrap()
                .set_modified(at(secs))
                .unwrap()
        };
        touch("scan.json", 1_700_000_000);
        touch("variants/default.json", 1_700_000_500);
        touch("variants/default.json.bak", 1_800_000_000);
        assert_eq!(store.last_saved(), Some(at(1_700_000_500)));
    }

    /// A flat-field in the scan's folder goes where the folder goes: moved,
    /// or opened on another computer (#338). One elsewhere keeps its full
    /// path, and so does one another computer wrote.
    #[test]
    fn a_flat_field_in_the_folder_is_kept_by_its_path_from_there() {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("roll");
        std::fs::create_dir(&folder).unwrap();
        let (file, _) = sample(&folder);
        let with = |flat: &str| ScanFile {
            scan: Scan {
                setup: Some(ScanSetup {
                    flat_field: Some(flat.to_owned()),
                    ..Default::default()
                }),
                ..file.scan.clone()
            },
            ..file.clone()
        };
        let flat_of = |f: &ScanFile| {
            f.scan
                .setup
                .as_ref()
                .and_then(|s| s.flat_field.clone())
                .unwrap()
        };
        let saved = |store: &ScanStore, flat: &str| {
            store.save_scan(&with(flat)).unwrap();
            let text = std::fs::read_to_string(store.folder().join(".halid/scan.json")).unwrap();
            let kept: serde_json::Value = serde_json::from_str(&text).unwrap();
            (
                kept["scan"]["setup"]["flatField"]
                    .as_str()
                    .unwrap()
                    .to_owned(),
                flat_of(
                    &store
                        .load_scan(&mut CountingIds::default())
                        .unwrap()
                        .unwrap()
                        .file,
                ),
            )
        };
        let store = ScanStore::new(&folder, None);
        let path = |p: PathBuf| p.display().to_string();
        let beside = path(folder.join("flat.dng"));
        assert_eq!(saved(&store, &beside), ("flat.dng".to_owned(), beside));
        let nested = path(folder.join("flats").join("flat.dng"));
        assert_eq!(
            saved(&store, &nested),
            ("flats/flat.dng".to_owned(), nested.clone())
        );
        // Elsewhere, on this computer or another: as it is.
        for flat in [
            path(root.path().join("flat.dng")),
            r"Z:\Photos\negatives\flat.RW2".to_owned(),
            "/Volumes/Film/flat.dng".to_owned(),
        ] {
            assert_eq!(saved(&store, &flat), (flat.clone(), flat));
        }
        // The folder moved: its flat-field with it, read or peeked at.
        store.save_scan(&with(&nested)).unwrap();
        let moved = root.path().join("moved");
        std::fs::rename(&folder, &moved).unwrap();
        let store = ScanStore::new(&moved, None);
        let there = path(moved.join("flats").join("flat.dng"));
        assert_eq!(
            flat_of(
                &store
                    .load_scan(&mut CountingIds::default())
                    .unwrap()
                    .unwrap()
                    .file
            ),
            there
        );
        assert_eq!(flat_of(&store.peek_scan().unwrap().unwrap()), there);
    }

    #[test]
    fn a_saved_paths_file_name_is_found_whichever_computer_wrote_it() {
        assert_eq!(
            saved_file_name(r"Z:\Photos\negatives\2\_1122942.RW2"),
            "_1122942.RW2"
        );
        assert_eq!(
            saved_file_name("/Volumes/Photos/negatives/2/_1122942.RW2"),
            "_1122942.RW2"
        );
        assert_eq!(saved_file_name("_1122942.RW2"), "_1122942.RW2");
    }

    /// A peek at a folder's scan (#228) reads it as a load would, and
    /// writes nothing: not the `.bak` back, nor an M0 folder's migration.
    #[test]
    fn a_peek_at_a_scan_writes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let store = ScanStore::new(dir.path(), None);
        assert_eq!(store.peek_scan().unwrap(), None);
        let (file, _) = sample(dir.path());
        store.save_scan(&file).unwrap();
        store.save_scan(&file).unwrap();
        let path = dir.path().join(".halid/scan.json");
        std::fs::write(&path, b"{").unwrap();
        assert_eq!(store.peek_scan().unwrap(), Some(file), "from its .bak");
        assert_eq!(std::fs::read(&path).unwrap(), b"{");
        // An M0 folder: its roll.json, read in memory.
        let m0 = tempfile::tempdir().unwrap();
        std::fs::create_dir(m0.path().join(".filmconv")).unwrap();
        std::fs::write(m0.path().join(".filmconv/roll.json"), V1_EXAMPLE).unwrap();
        let peeked = ScanStore::new(m0.path(), None)
            .peek_scan()
            .unwrap()
            .unwrap();
        assert!(!peeked.scan.frames.is_empty());
        let names: Vec<_> = std::fs::read_dir(m0.path().join(".filmconv"))
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names, ["roll.json"], "not migrated");
    }

    #[test]
    fn a_peek_at_a_variant_writes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let store = ScanStore::new(dir.path(), None);
        let (file, v) = sample(dir.path());
        store.save_scan(&file).unwrap();
        assert_eq!(store.peek_variant(&VariantId::first()).unwrap(), None);
        store.save_variant(&SCAN.into(), &v).unwrap();
        store.save_variant(&SCAN.into(), &v).unwrap();
        let path = dir.path().join(".halid/variants/default.json");
        std::fs::write(&path, b"{").unwrap();
        assert_eq!(
            store.peek_variant(&VariantId::first()).unwrap(),
            Some(v),
            "from its .bak"
        );
        assert_eq!(std::fs::read(&path).unwrap(), b"{");
    }

    /// Starting a scan over (#224) moves its state aside, the fallback's
    /// too, and deletes nothing: the folder then reads as new.
    #[test]
    fn a_scan_set_aside_reads_as_new() {
        let (dir, data) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let store = ScanStore::new(dir.path(), Some(data.path()));
        let (file, v) = sample(dir.path());
        store.save_scan(&file).unwrap();
        store.save_variant(&SCAN.into(), &v).unwrap();
        let fallback = store.fallback_dir().unwrap().to_path_buf();
        std::fs::create_dir_all(&fallback).unwrap();
        std::fs::write(fallback.join("scan.json"), b"{").unwrap();
        // One set aside before: the next is numbered.
        std::fs::create_dir(dir.path().join(".halid.damaged")).unwrap();
        let moved = store.set_aside("damaged").unwrap();
        let state = dir.path().join(".halid.damaged-2");
        assert_eq!(
            moved,
            [
                state.clone(),
                fallback.with_file_name(format!(
                    "{}.damaged",
                    fallback.file_name().unwrap().to_string_lossy()
                ))
            ]
        );
        assert!(state.join("scan.json").exists() && state.join("variants/default.json").exists());
        assert!(!dir.path().join(".halid").exists() && !fallback.exists());
        assert_eq!(store.load(&mut CountingIds::default()).unwrap(), None);
        // Nothing left to move.
        assert_eq!(store.set_aside("damaged").unwrap(), Vec::<PathBuf>::new());
    }

    /// When one of the scan's state folders can't be moved, the ones moved
    /// before it go back: nothing changes.
    #[cfg(unix)]
    #[test]
    fn a_set_aside_that_fails_changes_nothing() {
        use std::os::unix::fs::PermissionsExt;
        let (dir, data) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let store = ScanStore::new(dir.path(), Some(data.path()));
        let (file, _) = sample(dir.path());
        store.save_scan(&file).unwrap();
        let fallback = store.fallback_dir().unwrap().to_path_buf();
        std::fs::create_dir_all(&fallback).unwrap();
        let scans = fallback.parent().unwrap().to_path_buf();
        std::fs::set_permissions(&scans, std::fs::Permissions::from_mode(0o555)).unwrap();
        let result = store.set_aside("damaged");
        std::fs::set_permissions(&scans, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(result.is_err());
        assert!(dir.path().join(".halid/scan.json").exists() && fallback.exists());
        assert!(!dir.path().join(".halid.damaged").exists());
    }

    /// Earlier settings, set aside by start over, are listed and read as
    /// the folder's own are, and come back (FR-DATA-08): the folder's own
    /// set aside in their place, nothing deleted, so they can come back
    /// in turn.
    #[test]
    fn earlier_settings_are_read_and_come_back() {
        let dir = tempfile::tempdir().unwrap();
        let store = ScanStore::new(dir.path(), None);
        let (first, v) = sample(dir.path());
        store.save_scan(&first).unwrap();
        store.save_variant(&SCAN.into(), &v).unwrap();
        assert!(store.earlier_names().is_empty());
        store.set_aside("previous").unwrap();
        let mut second = first.clone();
        second.scan.id = "s-000000000099".into();
        store.save_scan(&second).unwrap();
        assert_eq!(store.earlier_names(), ["previous"]);
        let earlier = store.earlier("previous");
        assert_eq!(earlier.peek_scan().unwrap(), Some(first.clone()));
        assert_eq!(earlier.variant_ids().unwrap(), [VariantId::first()]);
        assert!(earlier.last_saved().is_some());
        assert_eq!(
            store.bring_back("previous").unwrap().as_deref(),
            Some("previous-2")
        );
        assert_eq!(
            store
                .load(&mut CountingIds::default())
                .unwrap()
                .unwrap()
                .file,
            first
        );
        assert_eq!(store.earlier_names(), ["previous-2"]);
        assert_eq!(
            store.bring_back("previous-2").unwrap().as_deref(),
            Some("previous")
        );
        assert_eq!(store.peek_scan().unwrap(), Some(second));
        // None of that name: nothing moves.
        assert!(matches!(
            store.bring_back("damaged"),
            Err(StoreError::Missing { .. })
        ));
        assert_eq!(store.earlier_names(), ["previous"]);
    }

    /// When earlier settings can't all be moved back, every move goes back:
    /// the folder's own are where they were, and the earlier ones too.
    #[cfg(unix)]
    #[test]
    fn a_bring_back_that_fails_changes_nothing() {
        use std::os::unix::fs::PermissionsExt;
        let (dir, data) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let store = ScanStore::new(dir.path(), Some(data.path()));
        let (file, _) = sample(dir.path());
        store.save_scan(&file).unwrap();
        let fallback = store.fallback_dir().unwrap().to_path_buf();
        std::fs::create_dir_all(&fallback).unwrap();
        store.set_aside("previous").unwrap();
        store.save_scan(&file).unwrap();
        let before = (
            store.earlier_names(),
            dir.path().join(".halid/scan.json").exists(),
        );
        let scans = fallback.parent().unwrap().to_path_buf();
        std::fs::set_permissions(&scans, std::fs::Permissions::from_mode(0o555)).unwrap();
        let result = store.bring_back("previous");
        std::fs::set_permissions(&scans, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(result.is_err());
        assert_eq!(
            (
                store.earlier_names(),
                dir.path().join(".halid/scan.json").exists()
            ),
            before
        );
        assert!(
            dir.path().join(".halid.previous/scan.json").exists()
                && named(&fallback, "previous").exists()
        );
    }

    #[test]
    fn a_newer_file_is_never_saved_over() {
        let dir = tempfile::tempdir().unwrap();
        let store = ScanStore::new(dir.path(), None);
        let (file, _) = sample(dir.path());
        std::fs::create_dir_all(dir.path().join(".halid")).unwrap();
        let newer = br#"{"schemaVersion": 5, "scan": {}}"#;
        std::fs::write(dir.path().join(".halid/scan.json"), newer).unwrap();
        assert!(matches!(
            store.save_scan(&file),
            Err(StoreError::TooNew {
                found: 5,
                supported: 4,
                ..
            })
        ));
        assert_eq!(
            std::fs::read(dir.path().join(".halid/scan.json")).unwrap(),
            newer
        );
    }

    #[test]
    fn a_folder_gone_is_never_made_again_by_a_save() {
        let dir = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let folder = dir.path().join("unplugged");
        let store = ScanStore::new(&folder, Some(data.path()));
        let (file, v) = sample(&folder);
        assert!(matches!(
            store.save_scan(&file),
            Err(StoreError::Missing { .. })
        ));
        assert!(matches!(
            store.save_variant(&SCAN.into(), &v),
            Err(StoreError::Missing { .. })
        ));
        // Not made, and nothing in the read-only fallback either.
        assert!(!folder.exists());
        assert!(!data.path().join("scans").exists());
    }

    /// The state's folder before M4 is read while it is the only one, and
    /// its next save moves it, everything in it, to the new name (#155).
    #[test]
    fn the_old_state_folder_is_read_then_moved_by_a_save() {
        let dir = tempfile::tempdir().unwrap();
        let store = ScanStore::new(dir.path(), None);
        let (file, mut v) = sample(dir.path());
        store.save_scan(&file).unwrap();
        store.save_variant(&SCAN.into(), &v).unwrap();
        std::fs::rename(dir.path().join(".halid"), dir.path().join(".filmconv")).unwrap();
        assert_eq!(store.state_dir(), dir.path().join(".filmconv"));
        assert_eq!(
            store
                .load(&mut CountingIds::default())
                .unwrap()
                .unwrap()
                .variants,
            [v.clone()]
        );
        v.frame_mut(&"f003".into()).unwrap().lab.y = 2;
        assert_eq!(
            store.save_variant(&SCAN.into(), &v).unwrap(),
            dir.path().join(".halid/variants/default.json")
        );
        assert!(!dir.path().join(".filmconv").exists());
        assert!(
            dir.path().join(".halid/scan.json").exists(),
            "everything moved"
        );
        assert_eq!(store.load_variants().unwrap(), [v]);
        // Both there (an older build ran since): the new one is the scan's.
        std::fs::create_dir(dir.path().join(".filmconv")).unwrap();
        assert_eq!(store.state_dir(), dir.path().join(".halid"));
    }

    #[test]
    fn empty_folder_has_no_state() {
        let dir = tempfile::tempdir().unwrap();
        let store = ScanStore::new(dir.path(), None);
        assert!(store
            .load_scan(&mut CountingIds::default())
            .unwrap()
            .is_none());
        assert!(store.variant_ids().unwrap().is_empty());
        assert!(store.load_variant(&VariantId::first()).unwrap().is_none());
    }

    #[test]
    fn variants_are_listed_loaded_and_deleted() {
        let dir = tempfile::tempdir().unwrap();
        let store = ScanStore::new(dir.path(), None);
        let (file, mut v) = sample(dir.path());
        store.save_scan(&file).unwrap();
        store.save_variant(&SCAN.into(), &v).unwrap();
        v.meta = VariantMeta {
            id: "v-0000abcd".into(),
            name: "warm".into(),
            film_type: FilmType::C41,
            bw_source: Default::default(),
        };
        store.save_variant(&SCAN.into(), &v).unwrap();
        // Temporary files from an interrupted write are not variants.
        std::fs::write(
            dir.path().join(".halid/variants/.default.json.x1.tmp"),
            b"{",
        )
        .unwrap();
        assert_eq!(
            store.variant_ids().unwrap(),
            [VariantId::first(), "v-0000abcd".into()]
        );
        store
            .delete_variant(&SCAN.into(), &VariantId::first())
            .unwrap();
        assert_eq!(store.variant_ids().unwrap(), ["v-0000abcd".into()]);
        store
            .delete_variant(&SCAN.into(), &VariantId::first())
            .unwrap(); // already gone: fine
        assert!(matches!(
            store.load_variant(&"../scan".into()),
            Err(StoreError::Invalid { .. })
        ));
    }

    #[test]
    fn a_variant_file_must_hold_its_own_variant() {
        let dir = tempfile::tempdir().unwrap();
        let store = ScanStore::new(dir.path(), None);
        let (_, v) = sample(dir.path());
        store.save_variant(&SCAN.into(), &v).unwrap();
        std::fs::rename(
            dir.path().join(".halid/variants/default.json"),
            dir.path().join(".halid/variants/v-1.json"),
        )
        .unwrap();
        assert!(matches!(
            store.load_variant(&"v-1".into()),
            Err(StoreError::Invalid { .. })
        ));
    }

    #[test]
    fn newer_files_are_refused() {
        let dir = tempfile::tempdir().unwrap();
        let store = ScanStore::new(dir.path(), None);
        std::fs::create_dir_all(dir.path().join(".halid")).unwrap();
        std::fs::write(
            dir.path().join(".halid/scan.json"),
            br#"{"schemaVersion": 5}"#,
        )
        .unwrap();
        assert!(matches!(
            store.load_scan(&mut CountingIds::default()),
            Err(StoreError::TooNew {
                found: 5,
                supported: 4,
                ..
            })
        ));
    }

    #[test]
    fn migrates_an_m0_folder_once() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join(".filmconv")).unwrap();
        std::fs::write(dir.path().join(".filmconv/roll.json"), V1_EXAMPLE).unwrap();
        let store = ScanStore::new(dir.path(), None);
        let loaded = store
            .load_scan(&mut CountingIds::default())
            .unwrap()
            .unwrap();
        assert_eq!(
            loaded.migrated_from,
            Some(dir.path().join(".filmconv/roll.json"))
        );
        assert!(
            !dir.path().join(".filmconv").exists(),
            "moved to the new name by its first save"
        );
        assert_eq!(loaded.path, dir.path().join(".halid/scan.json"));
        assert_eq!(loaded.file.scan.frames.len(), 2);
        assert!(!dir.path().join(".halid/roll.json").exists());
        assert_eq!(
            std::fs::read_to_string(dir.path().join(".halid/roll.json.v1")).unwrap(),
            V1_EXAMPLE,
            "kept as it was"
        );
        let v = store.load_variant(&VariantId::first()).unwrap().unwrap();
        assert_eq!(
            v.frame(&"f012".into()).unwrap().lab.d,
            5,
            "D+2 in M0's steps"
        );
        assert_eq!(v.frame(&"f013".into()).unwrap().state, FrameState::Skipped);
        // The second load reads the v2 files: same IDs, no new migration.
        let again = store.load_scan(&mut CountingIds(100)).unwrap().unwrap();
        assert_eq!((again.file, again.migrated_from), (loaded.file, None));
    }

    /// A crash after the variant but before scan.json migrates again; a
    /// crash after scan.json (the commit point) only has the rename left.
    #[test]
    fn interrupted_migrations_complete() {
        let dir = tempfile::tempdir().unwrap();
        let state = dir.path().join(".halid");
        std::fs::create_dir_all(state.join("variants")).unwrap();
        std::fs::write(state.join("roll.json"), V1_EXAMPLE).unwrap();
        std::fs::write(state.join("variants/default.json"), "half-written").unwrap();
        let store = ScanStore::new(dir.path(), None);
        let loaded = store
            .load_scan(&mut CountingIds::default())
            .unwrap()
            .unwrap();
        assert!(loaded.migrated_from.is_some());
        assert!(store.load_variant(&VariantId::first()).unwrap().is_some());

        std::fs::rename(state.join("roll.json.v1"), state.join("roll.json")).unwrap();
        let after_commit = store.load_scan(&mut CountingIds(50)).unwrap().unwrap();
        assert_eq!(
            (after_commit.file, after_commit.migrated_from),
            (loaded.file, None),
            "scan.json wins"
        );
        assert!(state.join("roll.json.v1").exists() && !state.join("roll.json").exists());
    }

    #[cfg(unix)]
    fn read_only(path: &Path) -> bool {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o555)).unwrap();
        // Root ignores permissions; nothing to test then.
        std::fs::create_dir(path.join("probe")).is_err()
    }

    #[cfg(unix)]
    fn writable(path: &Path) {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn read_only_folder_falls_back_to_the_data_dir() {
        let folder = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        if !read_only(folder.path()) {
            return;
        }
        let store = ScanStore::new(folder.path(), Some(data.path()));
        let (file, v) = sample(folder.path());
        let path = store.save_scan(&file).unwrap();
        assert!(
            path.starts_with(data.path().join("scans")),
            "{}",
            path.display()
        );
        store.save_variant(&SCAN.into(), &v).unwrap();
        let loaded = store
            .load_scan(&mut CountingIds::default())
            .unwrap()
            .unwrap();
        assert_eq!((&loaded.file, &loaded.path), (&file, &path));
        assert_eq!(store.load_variants().unwrap(), [v]);
        assert_eq!(
            store
                .load(&mut CountingIds::default())
                .unwrap()
                .unwrap()
                .kept_at
                .as_deref(),
            store.fallback_dir(),
            "says where"
        );
        // Without a data dir there is nowhere to save.
        assert!(matches!(
            ScanStore::new(folder.path(), None).save_scan(&file),
            Err(StoreError::ReadOnly { .. })
        ));
        // The variant only exists in the fallback, so deleting it works.
        store
            .delete_variant(&SCAN.into(), &VariantId::first())
            .unwrap();
        assert!(store.variant_ids().unwrap().is_empty());
        writable(folder.path());
    }

    /// The folder was writable for the first save and read-only later: the
    /// newer fallback save must win over the stale in-folder file, and a
    /// save that reaches the folder again retires the fallback copy.
    #[cfg(unix)]
    #[test]
    fn newer_fallback_wins_over_stale_folder_state() {
        let folder = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let store = ScanStore::new(folder.path(), Some(data.path()));
        let (file, mut v) = sample(folder.path());
        store.save_scan(&file).unwrap();
        store.save_variant(&SCAN.into(), &v).unwrap();
        let variants = folder.path().join(".halid/variants");
        if !read_only(&variants) {
            return;
        }
        v.frame_mut(&"f001".into()).unwrap().lab.d = 5;
        let path = store.save_variant(&SCAN.into(), &v).unwrap();
        assert!(path.starts_with(data.path()));
        assert_eq!(
            store
                .load_variant(&VariantId::first())
                .unwrap()
                .unwrap()
                .frame(&"f001".into())
                .unwrap()
                .lab
                .d,
            5
        );
        // The folder's copy can't be deleted, so deleting fails and leaves both.
        assert!(matches!(
            store.delete_variant(&SCAN.into(), &VariantId::first()),
            Err(StoreError::ReadOnly { .. })
        ));
        assert!(path.exists() && variants.join("default.json").exists());

        writable(&variants);
        v.frame_mut(&"f001".into()).unwrap().lab.d = 6;
        assert_eq!(
            store.save_variant(&SCAN.into(), &v).unwrap(),
            variants.join("default.json")
        );
        assert!(!path.exists(), "the stale fallback copy is gone");
        assert_eq!(
            store
                .load_variant(&VariantId::first())
                .unwrap()
                .unwrap()
                .frame(&"f001".into())
                .unwrap()
                .lab
                .d,
            6
        );
    }

    /// An M0 folder that was read-only kept its state in M0's fallback,
    /// `<data>/rolls/<key>/roll.json`; it migrates from there.
    #[cfg(unix)]
    #[test]
    fn migrates_from_the_m0_fallback() {
        let folder = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let v1_dir = data.path().join("rolls").join(path_key(folder.path()));
        std::fs::create_dir_all(&v1_dir).unwrap();
        std::fs::write(v1_dir.join("roll.json"), V1_EXAMPLE).unwrap();
        if !read_only(folder.path()) {
            return;
        }
        let store = ScanStore::new(folder.path(), Some(data.path()));
        let loaded = store
            .load_scan(&mut CountingIds::default())
            .unwrap()
            .unwrap();
        assert_eq!(loaded.migrated_from, Some(v1_dir.join("roll.json")));
        assert!(loaded.path.starts_with(data.path().join("scans")));
        assert!(v1_dir.join("roll.json.v1").exists());
        assert_eq!(
            store
                .load_variant(&VariantId::first())
                .unwrap()
                .unwrap()
                .strip
                .active_frame,
            14
        );
        writable(folder.path());
    }

    #[test]
    fn fallback_key_is_stable() {
        assert_eq!(fnv1a64(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a64(b"a"), 0xaf63_dc4c_8601_ec8c);
        assert_eq!(
            path_key(Path::new("/no/such/scan")),
            path_key(Path::new("/no/such/scan"))
        );
        let store = ScanStore::new("/no/such/scan", Some(Path::new("/data")));
        assert_eq!(
            store.fallback_dir().unwrap(),
            Path::new("/data/scans").join(path_key(Path::new("/no/such/scan")))
        );
    }
}
