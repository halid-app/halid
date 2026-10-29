//! The engine's files (§9.6), through halid-io: the library and the config
//! files in the app's directories, and each scan's state in its folder (or
//! in the data directory when the folder is read-only).

use std::path::{Path, PathBuf};

use halid_core::model::{IdSource, Preferences, ScanSetup, Stock};
use halid_io::{library_store, Loaded, ScanStore, StoreError};
use halid_state::{Doc, ExistingScan, FolderState, StateProblem};

/// Where the app keeps its own files (FR-DATA-02, FR-DATA-06).
#[derive(Clone, Debug)]
pub struct Dirs {
    /// `library.json`, and the state of read-only scan folders.
    pub data: PathBuf,
    /// Custom stocks, scan setups and preferences.
    pub config: PathBuf,
    /// Preview proxies and thumbnails (§9.4): safe to delete.
    pub cache: PathBuf,
}

/// Keeps the app's files under one directory instead of the user's (for
/// tests, and for trying the app without touching a real library).
pub const DIR_VAR: &str = "HALID_DIR";

impl Dirs {
    /// The user's directories for the app, or `$HALID_DIR/data`,
    /// `/config` and `/cache` when that is set.
    pub fn user() -> Option<Self> {
        if let Some(root) = std::env::var_os(DIR_VAR).filter(|v| !v.is_empty()).map(PathBuf::from) {
            return Some(Self::under(&root));
        }
        Some(Self { data: halid_io::dirs::data_dir()?, config: halid_io::dirs::config_dir()?, cache: halid_io::dirs::cache_dir()? })
    }

    /// [`Dirs::user`], for the app's start: its directories that still have
    /// their old name are moved to the new one first (#155). Under
    /// `HALID_DIR` nothing moves.
    pub fn user_at_start() -> Option<Self> {
        if std::env::var_os(DIR_VAR).filter(|v| !v.is_empty()).is_none() {
            halid_io::dirs::move_from_old_name();
        }
        Self::user()
    }

    /// Everything under one directory: `data`, `config` and `cache`.
    pub fn under(root: &Path) -> Self {
        Self { data: root.join("data"), config: root.join("config"), cache: root.join("cache") }
    }

    fn scan(&self, folder: &Path) -> ScanStore {
        ScanStore::new(folder, Some(&self.data))
    }
}

/// What the app starts from.
pub struct Saved {
    pub library: halid_core::model::LibraryFile,
    pub custom_stocks: Vec<Stock>,
    pub setups: Vec<ScanSetup>,
    pub preferences: Preferences,
    /// The files that were damaged, and came back from their `.bak`.
    pub restored: Vec<PathBuf>,
}

pub fn load(dirs: &Dirs) -> Result<Saved, StoreError> {
    let mut restored = Vec::new();
    Ok(Saved {
        library: kept(library_store::load_library(&dirs.data)?, &mut restored),
        custom_stocks: kept(library_store::load_custom_stocks(&dirs.config)?, &mut restored),
        setups: kept(library_store::load_setups(&dirs.config)?, &mut restored),
        preferences: kept(library_store::load_preferences(&dirs.config)?, &mut restored),
        restored,
    })
}

/// A file's value, noting it in `restored` if it came from its `.bak`.
fn kept<T>(file: Loaded<T>, restored: &mut Vec<PathBuf>) -> T {
    restored.extend(file.restored);
    file.value
}

/// Write a document, atomically.
pub fn save(dirs: &Dirs, doc: &Doc) -> Result<(), StoreError> {
    match doc {
        Doc::Library { file } => library_store::save_library(&dirs.data, file),
        Doc::CustomStocks { file } => library_store::save_custom_stocks(&dirs.config, &file.stocks),
        Doc::Setups { file } => library_store::save_setups(&dirs.config, &file.setups),
        Doc::Preferences { file } => library_store::save_preferences(&dirs.config, &file.preferences),
        Doc::Scan { folder, file } => dirs.scan(folder).save_scan(file).map(drop),
        Doc::Variant { folder, variant, .. } => dirs.scan(folder).save_variant(variant).map(drop),
    }
}

pub fn delete_variant(dirs: &Dirs, folder: &Path, variant: &halid_core::model::VariantId) -> Result<(), StoreError> {
    dirs.scan(folder).delete_variant(variant)
}

/// A scan folder's state, as the core takes it: `scan.json` and its
/// variants, none yet, or why it can't be read (NFR-REL-02). An M0 folder
/// is migrated first; its new roll and scan get IDs from `ids`. With it,
/// the files that were damaged and came back from their `.bak`.
pub fn read_scan(dirs: &Dirs, folder: &Path, ids: &mut dyn IdSource) -> (FolderState, Vec<PathBuf>) {
    match dirs.scan(folder).load(ids) {
        Ok(None) => (FolderState::Fresh, Vec::new()),
        Ok(Some(saved)) => (FolderState::Saved { scan: Box::new(ExistingScan { file: saved.file, variants: saved.variants }) }, saved.restored),
        Err(e) => (FolderState::Unreadable { problem: problem(e) }, Vec::new()),
    }
}

/// What the core is told of a file it can't have.
fn problem(e: StoreError) -> StateProblem {
    let error = e.to_string();
    match e {
        StoreError::TooNew { path, found, supported } => StateProblem::Newer { file: path, found, supported },
        StoreError::Invalid { path, message } => StateProblem::Damaged { file: path, error: message },
        StoreError::Io { path, source } => StateProblem::Unreadable { file: path, error: source.to_string() },
        // Only a migration writes as it reads: an M0 folder that can't take its new files.
        StoreError::ReadOnly { path } | StoreError::Missing { path } => StateProblem::Unreadable { file: path, error },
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

    #[test]
    fn a_folder_is_writable_where_it_or_its_parent_takes_a_file() {
        let d = tempfile::tempdir().unwrap();
        assert!(writable(d.path()));
        assert!(writable(&d.path().join("not/there/yet")), "made in its nearest parent");
        assert!(!d.path().join("not").exists(), "nothing is made");
        assert_eq!(std::fs::read_dir(d.path()).unwrap().count(), 0, "nothing is left behind");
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
