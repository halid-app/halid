//! The engine's files (§9.6), through fc-io: the library and the config
//! files in the app's directories, and each scan's state in its folder (or
//! in the data directory when the folder is read-only).

use std::path::{Path, PathBuf};

use fc_core::model::{IdSource, Preferences, ScanFile, ScanSetup, Stock, Variant};
use fc_io::{library_store, ScanStore, StoreError};
use fc_state::Doc;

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
pub const DIR_VAR: &str = "FILM_CONVERTER_DIR";

impl Dirs {
    /// The user's directories for the app, or `$FILM_CONVERTER_DIR/data`,
    /// `/config` and `/cache` when that is set.
    pub fn user() -> Option<Self> {
        if let Some(root) = std::env::var_os(DIR_VAR).filter(|v| !v.is_empty()).map(PathBuf::from) {
            return Some(Self::under(&root));
        }
        Some(Self { data: fc_io::dirs::data_dir()?, config: fc_io::dirs::config_dir()?, cache: fc_io::dirs::cache_dir()? })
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
    pub library: fc_core::model::LibraryFile,
    pub custom_stocks: Vec<Stock>,
    pub setups: Vec<ScanSetup>,
    pub preferences: Preferences,
}

pub fn load(dirs: &Dirs) -> Result<Saved, StoreError> {
    Ok(Saved {
        library: library_store::load_library(&dirs.data)?,
        custom_stocks: library_store::load_custom_stocks(&dirs.config)?,
        setups: library_store::load_setups(&dirs.config)?,
        preferences: library_store::load_preferences(&dirs.config)?,
    })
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

pub fn delete_variant(dirs: &Dirs, folder: &Path, variant: &fc_core::model::VariantId) -> Result<(), StoreError> {
    dirs.scan(folder).delete_variant(variant)
}

/// A scan folder's state: `scan.json` and its variants. `None` when the
/// folder has none yet. An M0 folder is migrated first; its new roll and
/// scan get IDs from `ids`.
pub fn read_scan(dirs: &Dirs, folder: &Path, ids: &mut dyn IdSource) -> Result<Option<(ScanFile, Vec<Variant>)>, StoreError> {
    let store = dirs.scan(folder);
    let Some(loaded) = store.load_scan(ids)? else { return Ok(None) };
    Ok(Some((loaded.file, store.load_variants()?)))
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
