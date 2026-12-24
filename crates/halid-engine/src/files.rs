//! The engine's files through halid-io (§9.6): the library, the config and each scan's state.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use halid_core::model::{
    ExportPresetsFile, IdSource, KeyMapFile, PreferencesFile, RawFile, RawIdentity, RecipesFile,
    ScanFile, ScanFrame, ScanId, SetupsFile, StocksFile,
};
use halid_io::library_store::{self, AppFile};
use halid_io::{Fingerprint, Fingerprints, ScanStore, StoreError, Written};
use halid_state::{
    Doc, EarlierSettings, ExistingScan, FileProblem, FolderCheck, FolderSettings, FolderState,
    FoundFolder, Init, SavedIds, ScanBrief, SettingsFound, Stamp, Stamps, StateProblem,
};

use crate::budget::{on_threads, DECODES};

/// Where the app keeps its own files (FR-DATA-02, FR-DATA-06).
#[derive(Clone, Debug)]
pub struct Dirs {
    /// `library.json`, and the state of read-only scan folders.
    pub data: PathBuf,
    /// Custom stocks, scan setups and preferences.
    pub config: PathBuf,
    /// Preview proxies and thumbnails (§9.4): safe to delete.
    pub cache: PathBuf,
    /// The log file (FR-HELP-04), which the app starts.
    pub log: PathBuf,
}

/// One directory for all the app's files: for tests, and trying the app off a real library.
pub const DIR_VAR: &str = "HALID_DIR";

impl Dirs {
    /// `$HALID_DIR`'s `data`, `config`, `cache` and `logs`, when that is set.
    pub fn from_var() -> Option<Self> {
        std::env::var_os(DIR_VAR)
            .filter(|v| !v.is_empty())
            .map(|root| Self::under(Path::new(&root)))
    }

    /// The user's own, or `from_var`'s when `HALID_DIR` is set.
    pub fn user() -> Option<Self> {
        if let Some(dirs) = Self::from_var() {
            return Some(dirs);
        }
        Some(Self {
            data: halid_io::dirs::data_dir()?,
            config: halid_io::dirs::config_dir()?,
            cache: halid_io::dirs::cache_dir()?,
            log: halid_io::dirs::log_dir()?,
        })
    }

    /// Directories with their old name are moved to the new one first; under `HALID_DIR` none.
    pub fn user_at_start() -> Option<Self> {
        if Self::from_var().is_none() {
            halid_io::dirs::move_from_old_name();
        }
        Self::user()
    }

    pub fn under(root: &Path) -> Self {
        Self {
            data: root.join("data"),
            config: root.join("config"),
            cache: root.join("cache"),
            log: root.join("logs"),
        }
    }

    fn scan(&self, folder: &Path) -> ScanStore {
        ScanStore::new(folder, Some(&self.data))
    }

    /// Where a read-only scan folder's state is kept (FR-DATA-02).
    pub fn scan_fallback(&self, folder: &Path) -> Option<PathBuf> {
        self.scan(folder).fallback_dir().map(Path::to_path_buf)
    }
}

/// With the files that were damaged and came back from their `.bak`.
pub fn load(dirs: &Dirs) -> Result<(Init, Vec<PathBuf>), StoreError> {
    let mut restored = Vec::new();
    let library = kept(&dirs.data, &mut restored)?;
    let StocksFile { stocks, .. } = kept(&dirs.config, &mut restored)?;
    let SetupsFile { setups, .. } = kept(&dirs.config, &mut restored)?;
    let RecipesFile {
        recipes, by_stock, ..
    } = kept(&dirs.config, &mut restored)?;
    let ExportPresetsFile { presets, .. } = kept(&dirs.config, &mut restored)?;
    let PreferencesFile { preferences, .. } = kept(&dirs.config, &mut restored)?;
    let KeyMapFile { overrides, .. } = kept(&dirs.config, &mut restored)?;
    let init = Init {
        library,
        custom_stocks: stocks,
        setups,
        recipes,
        recipe_by_stock: by_stock,
        export_presets: presets,
        preferences,
        keymap: overrides,
    };
    Ok((init, restored))
}

fn kept<F: AppFile>(dir: &Path, restored: &mut Vec<PathBuf>) -> Result<F, StoreError> {
    let file = library_store::load(dir)?;
    restored.extend(file.restored);
    Ok(file.value)
}

/// What a scan's file holds once saved, and the data directory's fallback when the folder couldn't take it.
#[derive(Clone, Debug, PartialEq)]
pub struct Wrote {
    pub stamp: Stamp,
    pub kept_at: Option<PathBuf>,
}

/// As the core tells files apart (FR-DATA-09).
pub fn stamp(fingerprint: Fingerprint) -> Stamp {
    Stamp(format!("{fingerprint:016x}"))
}

/// One this shell didn't make expects nothing, as none did.
fn fingerprint_of(stamp: &Option<Stamp>) -> Option<Fingerprint> {
    stamp
        .as_ref()
        .and_then(|s| Fingerprint::from_str_radix(&s.0, 16).ok())
}

fn stamps(f: Fingerprints) -> Stamps {
    Stamps {
        scan: f.scan.map(stamp),
        variants: f.variants.into_iter().map(|(v, f)| (v, stamp(f))).collect(),
    }
}

/// A scan's files as they are now (FR-DATA-09).
pub fn saved_stamps(dirs: &Dirs, folder: &Path) -> Result<Stamps, StoreError> {
    dirs.scan(folder).fingerprints().map(stamps)
}

/// Atomically, over only the file the core last knew; a scan's file says what it holds now.
pub fn save(dirs: &Dirs, doc: &Doc) -> Result<Option<Wrote>, StoreError> {
    let app = |()| None;
    let scan = |folder: &Path, w: Written| {
        Some(Wrote {
            stamp: stamp(w.fingerprint),
            kept_at: kept_at(dirs, folder, &w.path),
        })
    };
    match doc {
        Doc::Library { file } => library_store::save(&dirs.data, file).map(app),
        Doc::CustomStocks { file } => library_store::save(&dirs.config, file).map(app),
        Doc::Setups { file } => library_store::save(&dirs.config, file).map(app),
        Doc::Recipes { file } => library_store::save(&dirs.config, file).map(app),
        Doc::ExportPresets { file } => library_store::save(&dirs.config, file).map(app),
        Doc::Preferences { file } => library_store::save(&dirs.config, file).map(app),
        Doc::KeyMap { file } => library_store::save(&dirs.config, file).map(app),
        Doc::Scan { folder, file, base } => dirs
            .scan(folder)
            .of_frames(&file.scan.frames, raw_files)
            .save_scan_over(file, fingerprint_of(base))
            .map(|w| scan(folder, w)),
        Doc::Variant {
            folder,
            scan: id,
            frames,
            variant,
            base,
        } => dirs
            .scan(folder)
            .of_frames(frames, raw_files)
            .save_variant_over(id, variant, fingerprint_of(base))
            .map(|w| scan(folder, w)),
    }
}

fn kept_at(dirs: &Dirs, folder: &Path, written: &Path) -> Option<PathBuf> {
    dirs.scan(folder)
        .fallback_dir()
        .filter(|fb| written.starts_with(fb))
        .map(Path::to_path_buf)
}

pub fn delete_variant(
    dirs: &Dirs,
    folder: &Path,
    scan: &ScanId,
    variant: &halid_core::model::VariantId,
) -> Result<(), StoreError> {
    dirs.scan(folder).delete_variant(scan, variant)
}

pub struct ReadScan {
    /// `scan.json` and its variants, none yet, or why it can't be read (NFR-REL-02).
    pub state: FolderState,
    /// The files that were damaged, and came back from their `.bak`.
    pub restored: Vec<PathBuf>,
    /// The data directory's fallback, when its state was read from there.
    pub kept_at: Option<PathBuf>,
    /// What went wrong, when its state can't be read: for the log.
    pub failed: Option<String>,
}

impl ReadScan {
    /// What its RAW files are known as.
    pub fn frames(&self) -> &[ScanFrame] {
        match &self.state {
            FolderState::Saved { scan } => &scan.file.scan.frames,
            FolderState::Fresh | FolderState::Unreadable { .. } => &[],
        }
    }
}

/// An M0 folder is migrated first; its new roll and scan get IDs from `ids`.
pub fn read_scan(dirs: &Dirs, folder: &Path, ids: &mut dyn IdSource) -> ReadScan {
    match dirs.scan(folder).load(ids) {
        Ok(None) => ReadScan {
            state: FolderState::Fresh,
            restored: Vec::new(),
            kept_at: None,
            failed: None,
        },
        Ok(Some(saved)) => {
            let state = FolderState::Saved {
                scan: Box::new(ExistingScan {
                    file: saved.file,
                    variants: saved.variants,
                    stamps: stamps(saved.fingerprints),
                }),
            };
            ReadScan {
                state,
                restored: saved.restored,
                kept_at: saved.kept_at,
                failed: None,
            }
        }
        Err(e) => {
            let failed = Some(e.to_string());
            ReadScan {
                state: FolderState::Unreadable {
                    problem: state_problem(e),
                },
                restored: Vec::new(),
                kept_at: None,
                failed,
            }
        }
    }
}

/// What the search found, read as an import reads them, side by side; and the files back from their `.bak`.
pub fn read_found(dirs: &Dirs, folders: &[PathBuf]) -> (Vec<FoundFolder>, Vec<PathBuf>) {
    let read = on_threads(folders, |path| {
        let read = read_scan(dirs, path, &mut halid_io::RandomIds);
        if let Some(why) = &read.failed {
            log::warn!("couldn't read {}'s saved state: {why}", path.display());
        }
        let folder = FoundFolder {
            path: path.clone(),
            files: raw_files(path, read.frames()),
            state: read.state,
        };
        (folder, read.restored)
    });
    let (folders, restored): (Vec<_>, Vec<_>) = read.into_iter().unzip();
    (folders, restored.into_iter().flatten().collect())
}

/// As `<name>.<suffix>`, nothing deleted: returns where it went.
pub fn set_aside(dirs: &Dirs, folder: &Path, suffix: &str) -> Result<Vec<PathBuf>, StoreError> {
    dirs.scan(folder).set_aside(suffix)
}

/// Read without changing anything (FR-LIB-12).
pub fn peek_settings(dirs: &Dirs, folder: &Path) -> Option<FolderSettings> {
    peek(&dirs.scan(folder), false)
}

/// A folder the search found with settings (FR-LIB-15), read without changing anything.
pub fn peek_found(dirs: &Dirs, folder: &Path) -> Option<SettingsFound> {
    let (settings, ids) = peek_ids(&dirs.scan(folder), false)?;
    Some(SettingsFound {
        path: folder.to_path_buf(),
        ids,
        settings,
    })
}

fn peek(store: &ScanStore, whole: bool) -> Option<FolderSettings> {
    peek_ids(store, whole).map(|(settings, _)| settings)
}

/// With `whole`, every variant too, any of which can make them unreadable; the IDs when they're its own.
fn peek_ids(store: &ScanStore, whole: bool) -> Option<(FolderSettings, Option<SavedIds>)> {
    let read = || -> Result<Option<(ScanFile, bool)>, StoreError> {
        let Some(file) = store.peek_scan_ids()? else {
            return Ok(None);
        };
        if whole {
            for id in store.variant_ids()? {
                store.peek_variant(&id)?;
            }
        }
        Ok(Some(file))
    };
    match read() {
        Ok(None) => None,
        Ok(Some((file, own))) => {
            let saved = store
                .last_saved()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs());
            let ids = own.then(|| SavedIds {
                roll: file.roll.id.clone(),
                scan: file.scan.id.clone(),
            });
            let settings = FolderSettings::Saved {
                scan: Box::new(ScanBrief::of(&file)),
                saved,
            };
            Some((settings, ids))
        }
        Err(e) => Some((
            FolderSettings::Unreadable {
                problem: state_problem(e),
            },
            None,
        )),
    }
}

/// Set aside by start over (FR-DATA-08), read whole: newest first, unreadable ones last.
pub fn earlier_settings(dirs: &Dirs, folder: &Path) -> Vec<EarlierSettings> {
    let store = dirs.scan(folder);
    let mut earlier: Vec<EarlierSettings> = store
        .earlier_names()
        .into_iter()
        .filter_map(|name| {
            Some(EarlierSettings {
                settings: peek(&store.earlier(&name), true)?,
                name,
            })
        })
        .collect();
    let saved = |e: &EarlierSettings| {
        if let FolderSettings::Saved { saved, .. } = e.settings {
            saved
        } else {
            None
        }
    };
    earlier.sort_by_key(|e| std::cmp::Reverse(saved(e)));
    earlier
}

/// A scan's earlier settings of `name`, read whole; none when there are none.
pub fn peek_earlier(dirs: &Dirs, folder: &Path, name: &str) -> Option<FolderSettings> {
    peek(&dirs.scan(folder).earlier(name), true)
}

/// Its own set aside in their place (FR-DATA-08), nothing deleted: returns the name they took.
pub fn bring_back(dirs: &Dirs, folder: &Path, name: &str) -> Result<Option<String>, StoreError> {
    dirs.scan(folder).bring_back(name)
}

/// [`Path::is_dir`], or a test's, which may never answer.
pub type Look = Arc<dyn Fn(&Path) -> bool + Send + Sync>;

/// Looked for side by side: on a network share each look is a round trip (FR-LIB-11).
pub fn check_folders(
    dirs: &Dirs,
    scans: &[(ScanId, PathBuf, Option<&[ScanFrame]>)],
    there: impl Fn(&Path) -> bool + Sync,
) -> Vec<FolderCheck> {
    on_threads(scans, |(scan, folder, frames)| {
        let gone = (!there(folder)).then(|| gone_from(folder, &there));
        let read = frames.filter(|_| gone.is_none());
        FolderCheck {
            scan: scan.clone(),
            folder: folder.clone(),
            gone,
            holds: read.and_then(|_| dirs.scan(folder).holder()),
            files: read.map(|frames| raw_files(folder, frames)),
        }
    })
}

/// The topmost folder of a gone folder's path that's gone: the drive's own, when it isn't connected (FR-LIB-11).
pub fn gone_from(folder: &Path, there: impl Fn(&Path) -> bool) -> PathBuf {
    folder
        .ancestors()
        .take_while(|up| !there(up))
        .last()
        .unwrap_or(folder)
        .to_owned()
}

pub fn raw_files(folder: &Path, known: &[ScanFrame]) -> Vec<RawFile> {
    let names: Vec<String> = halid_io::folder::list_raw_files(folder, None)
        .map(|fs| {
            fs.iter()
                .filter_map(|f| f.file_name().map(|n| n.to_string_lossy().into_owned()))
                .collect()
        })
        .unwrap_or_default();
    identify(folder, &names, known)
}

/// Capture time read only when a file's size isn't its frame's (FR-DATA-07); waits on the budget.
pub fn identify(folder: &Path, names: &[String], known: &[ScanFrame]) -> Vec<RawFile> {
    on_threads(names, |name| {
        let path = folder.join(name);
        let size = std::fs::metadata(&path).ok()?.len();
        let captured = match known
            .iter()
            .find(|f| &f.file == name)
            .and_then(|f| f.identity)
        {
            Some(id) if id.size == size => id.captured,
            _ => {
                let _held = DECODES.take(size as usize);
                halid_raw::captured(&path).ok().flatten()
            }
        };
        Some(RawFile {
            name: name.clone(),
            identity: RawIdentity { size, captured },
        })
    })
    .into_iter()
    .flatten()
    .collect()
}

pub fn file_problem(e: &StoreError) -> FileProblem {
    match e {
        StoreError::Io { source, .. } => FileProblem::of(source),
        StoreError::ReadOnly { .. } => FileProblem::ReadOnly,
        StoreError::Missing { .. } | StoreError::NotThisScan { .. } => FileProblem::NotFound,
        StoreError::TooNew { .. }
        | StoreError::Invalid { .. }
        | StoreError::InUse { .. }
        | StoreError::ChangedElsewhere { .. } => FileProblem::Other,
    }
}

pub fn state_problem(e: StoreError) -> StateProblem {
    let problem = file_problem(&e);
    match e {
        StoreError::TooNew {
            path,
            found,
            supported,
        } => StateProblem::Newer {
            file: path,
            found,
            supported,
        },
        StoreError::Invalid { path, .. } => StateProblem::Damaged { file: path },
        // Read-only: only a migration writes as it reads (an M0 folder that can't take its files).
        StoreError::Io { path, .. }
        | StoreError::ReadOnly { path }
        | StoreError::Missing { path }
        | StoreError::NotThisScan { path, .. }
        | StoreError::ChangedElsewhere { path, .. }
        | StoreError::InUse { path } => StateProblem::Unreadable {
            file: path,
            problem,
        },
    }
}

/// Found by trying, in its nearest parent while it isn't there: permissions miss read-only drives.
pub fn writable(folder: &Path) -> bool {
    let mut dir = folder;
    while !dir.is_dir() {
        match dir.parent() {
            Some(parent) if !parent.as_os_str().is_empty() => dir = parent,
            _ => return false,
        }
    }
    tempfile::tempfile_in(dir).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// On a slow share the engine waits about one look, not one per scan (#514).
    #[test]
    fn the_scans_folders_are_looked_for_side_by_side() {
        use std::sync::{Condvar, Mutex};
        use std::time::Duration;
        let scans: Vec<(ScanId, PathBuf, Option<&[ScanFrame]>)> = (0..8)
            .map(|i| {
                let folder = PathBuf::from(format!("/Volumes/Scans/roll {i}"));
                (ScanId::from(format!("s-{i}").as_str()), folder, None)
            })
            .collect();
        let together = rayon::current_num_threads().min(scans.len());
        // Looks under way, and the most at once.
        let (looking, changed) = (Mutex::new((0, 0)), Condvar::new());
        let dirs = Dirs::under(Path::new("/nowhere"));
        let checks = check_folders(&dirs, &scans, |_| {
            let mut n = looking.lock().unwrap();
            n.0 += 1;
            n.1 = n.1.max(n.0);
            changed.notify_all();
            // Answers once as many as may be are under way: in turn, each would wait its timeout.
            let mut n = changed
                .wait_timeout_while(n, Duration::from_secs(2), |n| {
                    n.0 < together && n.1 < together
                })
                .unwrap()
                .0;
            n.0 -= 1;
            true
        });
        assert_eq!(looking.lock().unwrap().1, together, "at once");
        assert!(checks
            .iter()
            .all(|c| c.gone.is_none() && c.holds.is_none() && c.files.is_none()));
    }

    #[test]
    fn a_gone_folder_is_gone_from_the_topmost_folder_of_its_path_not_there() {
        let d = tempfile::tempdir().unwrap();
        let drive = d.path().join("Volumes/ARCHIVE-02");
        let roll = drive.join("2026/trix-june");
        let there = |p: &Path| p.is_dir();
        assert_eq!(
            gone_from(&roll, there),
            drive.parent().unwrap(),
            "all but its root"
        );
        std::fs::create_dir_all(d.path().join("Volumes")).unwrap();
        assert_eq!(gone_from(&roll, there), drive, "the drive isn't connected");
        std::fs::create_dir_all(drive.join("2026")).unwrap();
        assert_eq!(gone_from(&roll, there), roll, "only its own folder");
    }

    #[test]
    fn a_folder_is_writable_where_it_or_its_parent_takes_a_file() {
        let d = tempfile::tempdir().unwrap();
        assert!(writable(d.path()));
        assert!(
            writable(&d.path().join("not/there/yet")),
            "made in its nearest parent"
        );
        assert!(!d.path().join("not").exists(), "nothing is made");
        assert_eq!(
            std::fs::read_dir(d.path()).unwrap().count(),
            0,
            "nothing is left behind"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let locked = d.path().join("locked");
            std::fs::create_dir(&locked).unwrap();
            std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o555)).unwrap();
            // Root can write anywhere: then there's nothing to check.
            if std::fs::File::create(locked.join("probe")).is_err() {
                assert!(!writable(&locked));
                assert!(!writable(&locked.join("export")));
            }
            std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
    }
}
