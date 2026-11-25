//! The engine's files (§9.6), through halid-io: the library and the config
//! files in the app's directories, and each scan's state in its folder (or
//! in the data directory when the folder is read-only).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use halid_core::model::{
    ExportPresetsFile, IdSource, KeyMapFile, PreferencesFile, RawFile, RawIdentity, RecipesFile,
    ScanFile, ScanFrame, ScanId, SetupsFile, StocksFile,
};
use halid_io::library_store::{self, AppFile};
use halid_io::{ScanStore, StoreError};
use halid_state::{
    Doc, EarlierSettings, ExistingScan, FileProblem, FolderCheck, FolderSettings, FolderState,
    Init, ScanBrief, StateProblem,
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

/// Keeps the app's files under one directory instead of the user's (for
/// tests, and for trying the app without touching a real library).
pub const DIR_VAR: &str = "HALID_DIR";

impl Dirs {
    /// The user's directories for the app, or `$HALID_DIR/data`,
    /// `/config`, `/cache` and `/logs` when that is set.
    pub fn user() -> Option<Self> {
        if let Some(root) = std::env::var_os(DIR_VAR)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
        {
            return Some(Self::under(&root));
        }
        Some(Self {
            data: halid_io::dirs::data_dir()?,
            config: halid_io::dirs::config_dir()?,
            cache: halid_io::dirs::cache_dir()?,
            log: halid_io::dirs::log_dir()?,
        })
    }

    /// [`Dirs::user`], for the app's start: its directories that still have
    /// their old name are moved to the new one first. Under
    /// `HALID_DIR` nothing moves.
    pub fn user_at_start() -> Option<Self> {
        if std::env::var_os(DIR_VAR)
            .filter(|v| !v.is_empty())
            .is_none()
        {
            halid_io::dirs::move_from_old_name();
        }
        Self::user()
    }

    /// Everything under one directory: `data`, `config`, `cache` and `logs`.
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
}

/// What the app starts from, and the files that were damaged and came
/// back from their `.bak`.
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

/// A file in `dir`, noted in `restored` if it came from its `.bak`.
fn kept<F: AppFile>(dir: &Path, restored: &mut Vec<PathBuf>) -> Result<F, StoreError> {
    let file = library_store::load(dir)?;
    restored.extend(file.restored);
    Ok(file.value)
}

/// Where a document was written.
pub struct Written {
    /// The file, for a scan's documents.
    pub file: Option<PathBuf>,
    /// The data directory's fallback, when a scan's state went there
    /// because its folder couldn't take it (FR-DATA-02).
    pub kept_at: Option<PathBuf>,
}

/// Write a document, atomically.
pub fn save(dirs: &Dirs, doc: &Doc) -> Result<Written, StoreError> {
    let app = |()| Written {
        file: None,
        kept_at: None,
    };
    let scan = |folder: &Path, at: PathBuf| Written {
        kept_at: kept_at(dirs, folder, &at),
        file: Some(at),
    };
    match doc {
        Doc::Library { file } => library_store::save(&dirs.data, file).map(app),
        Doc::CustomStocks { file } => library_store::save(&dirs.config, file).map(app),
        Doc::Setups { file } => library_store::save(&dirs.config, file).map(app),
        Doc::Recipes { file } => library_store::save(&dirs.config, file).map(app),
        Doc::ExportPresets { file } => library_store::save(&dirs.config, file).map(app),
        Doc::Preferences { file } => library_store::save(&dirs.config, file).map(app),
        Doc::KeyMap { file } => library_store::save(&dirs.config, file).map(app),
        Doc::Scan { folder, file } => dirs.scan(folder).save_scan(file).map(|at| scan(folder, at)),
        Doc::Variant {
            folder,
            scan: id,
            variant,
        } => dirs
            .scan(folder)
            .save_variant(id, variant)
            .map(|at| scan(folder, at)),
    }
}

/// The fallback a scan's file went to, when it went there and not into
/// its folder.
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

/// A scan folder, as the shell read it.
pub struct ReadScan {
    /// Its saved state, as the core takes it: `scan.json` and its variants,
    /// none yet, or why it can't be read (NFR-REL-02).
    pub state: FolderState,
    /// The files that were damaged, and came back from their `.bak`.
    pub restored: Vec<PathBuf>,
    /// The data directory's fallback, when its state was read from there.
    pub kept_at: Option<PathBuf>,
    /// What went wrong, when its state can't be read: for the log.
    pub failed: Option<String>,
}

impl ReadScan {
    /// The frames its saved state has: what its RAW files are known as.
    pub fn frames(&self) -> &[ScanFrame] {
        match &self.state {
            FolderState::Saved { scan } => &scan.file.scan.frames,
            FolderState::Fresh | FolderState::Unreadable { .. } => &[],
        }
    }
}

/// Read a scan folder. An M0 folder is migrated first; its new roll and
/// scan get IDs from `ids`.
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

/// Start a scan over: its state moved aside as
/// `<name>.<suffix>`, nothing deleted. Returns where it went.
pub fn set_aside(dirs: &Dirs, folder: &Path, suffix: &str) -> Result<Vec<PathBuf>, StoreError> {
    dirs.scan(folder).set_aside(suffix)
}

/// The settings a folder to import already has, read without changing
/// anything (FR-LIB-12).
pub fn peek_settings(dirs: &Dirs, folder: &Path) -> Option<FolderSettings> {
    peek(&dirs.scan(folder), false)
}

/// The settings `store` reads, without changing anything: its scan, and
/// with `whole`, every variant too, any of which can make them unreadable.
fn peek(store: &ScanStore, whole: bool) -> Option<FolderSettings> {
    let read = || -> Result<Option<ScanFile>, StoreError> {
        let Some(file) = store.peek_scan()? else {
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
        Ok(Some(file)) => {
            let saved = store
                .last_saved()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs());
            Some(FolderSettings::Saved {
                scan: Box::new(ScanBrief::of(&file)),
                saved,
            })
        }
        Err(e) => Some(FolderSettings::Unreadable {
            problem: state_problem(e),
        }),
    }
}

/// The earlier settings in a scan's folder, set aside by start over
/// (FR-DATA-08), each read whole without changing anything: the newest
/// saved first, those that can't be read last.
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

/// Bring back a scan's earlier settings of `name` (FR-DATA-08), its own
/// set aside in their place, nothing deleted. Returns the name its own were
/// set aside as, if it had any.
pub fn bring_back(dirs: &Dirs, folder: &Path, name: &str) -> Result<Option<String>, StoreError> {
    dirs.scan(folder).bring_back(name)
}

/// Whether a folder is there (FR-LIB-11): [`Path::is_dir`], or a test's,
/// which may never answer.
pub type Look = Arc<dyn Fn(&Path) -> bool + Send + Sync>;

/// Each scan's folder looked for (FR-LIB-11), with the scan whose state it
/// holds and the RAW files in it now for a scan given its frames, whose
/// folder is there (FR-DATA-07). The looks are taken side by side: on a
/// network share each is a round trip.
/// `there` is the look.
pub fn check_folders(
    dirs: &Dirs,
    scans: &[(ScanId, PathBuf, Option<&[ScanFrame]>)],
    there: impl Fn(&Path) -> bool + Sync,
) -> Vec<FolderCheck> {
    on_threads(scans, |(scan, folder, frames)| {
        let there = there(folder);
        let read = frames.filter(|_| there);
        FolderCheck {
            scan: scan.clone(),
            folder: folder.clone(),
            there,
            holds: read.and_then(|_| dirs.scan(folder).holder()),
            files: read.map(|frames| raw_files(folder, frames)),
        }
    })
}

/// The RAW files in `folder` now, each with what it is ([`identify`]).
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

/// `names` in `folder`, each with its size and capture time (FR-DATA-07).
/// A file's capture time is read only when the frame that names it doesn't
/// vouch for it: it recorded the same size. A file that has gone is left
/// out. On a plain thread: a read waits for the budget the whole file takes.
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

/// What went wrong with a file, as the UI words it.
pub fn file_problem(e: &StoreError) -> FileProblem {
    match e {
        StoreError::Io { source, .. } => FileProblem::of(source),
        StoreError::ReadOnly { .. } => FileProblem::ReadOnly,
        StoreError::Missing { .. } | StoreError::NotThisScan { .. } => FileProblem::NotFound,
        StoreError::TooNew { .. } | StoreError::Invalid { .. } | StoreError::InUse { .. } => {
            FileProblem::Other
        }
    }
}

/// What the core is told of a file it can't have.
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
        // Read-only: only a migration writes as it reads, an M0 folder that can't take its new files.
        StoreError::Io { path, .. }
        | StoreError::ReadOnly { path }
        | StoreError::Missing { path }
        | StoreError::NotThisScan { path, .. }
        | StoreError::InUse { path } => StateProblem::Unreadable {
            file: path,
            problem,
        },
    }
}

/// Whether files can be written into `folder` (an export's destination,
/// FR-EXP-10): into it, or, while it isn't there yet, into its nearest
/// parent that is, where it would be made. Found by trying: permissions
/// alone miss a read-only drive and ACLs. Nothing is left behind.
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

    /// The scans' folders are looked for side by side: on a share that's
    /// slow to answer, the engine waits about one look, not one per scan
    /// (#514).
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
            // Each answers once as many as may be are under way, or not
            // for a while: one after another, each would wait it out.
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
            .all(|c| c.there && c.holds.is_none() && c.files.is_none()));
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
