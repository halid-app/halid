//! The engine's files (§9.6), through fc-io: the library and the config
//! files in the app's directories, and each scan's state in its folder (or
//! in the data directory when the folder is read-only).

use std::path::{Path, PathBuf};

use fc_core::model::{IdSource, ScanFile, ScanSetup, Stock, Variant};
use fc_io::{folder, library_store, ScanStore, StoreError};
use fc_state::{Doc, FolderListing};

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
}

pub fn load(dirs: &Dirs) -> Result<Saved, StoreError> {
    Ok(Saved {
        library: library_store::load_library(&dirs.data)?,
        custom_stocks: library_store::load_custom_stocks(&dirs.config)?,
        setups: library_store::load_setups(&dirs.config)?,
    })
}

/// Write a document, atomically.
pub fn save(dirs: &Dirs, doc: &Doc) -> Result<(), StoreError> {
    match doc {
        Doc::Library { file } => library_store::save_library(&dirs.data, file),
        Doc::CustomStocks { file } => library_store::save_custom_stocks(&dirs.config, &file.stocks),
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

/// A folder to import: its RAW files, sorted by name (FR-IMP-01). The
/// camera, the capture window and the flat-field candidate need the files'
/// metadata (#14).
pub fn list(path: &Path) -> std::io::Result<FolderListing> {
    let files = folder::list_raw_files(path, None)?
        .into_iter()
        .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .collect();
    Ok(FolderListing { path: path.to_owned(), files, camera: None, captured: None, flat_field: None })
}
