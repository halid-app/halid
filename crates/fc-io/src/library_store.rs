//! `library.json` in the app data directory (FR-LIB-02, §9.6), and the
//! config directory's custom stocks and scan setups (FR-LIB-03, FR-LENS-02,
//! FR-DATA-06). Each file is versioned and written atomically; a missing
//! file reads as empty.

use std::path::{Path, PathBuf};

use fc_core::model::{
    LibraryFile, ScanSetup, SetupsFile, Stock, StocksFile, CONFIG_SCHEMA_VERSION, LIBRARY_SCHEMA_VERSION,
};

use crate::versioned::{self, Migration, StoreError};

pub const LIBRARY_FILE: &str = "library.json";
pub const STOCKS_FILE: &str = "stocks.json";
pub const SETUPS_FILE: &str = "setups.json";

/// Migrations of `library.json`, `(from_version, migration)`. Version 1 is
/// the first; add `(1, migrate_v1_to_v2)` when the schema changes.
pub const LIBRARY_MIGRATIONS: &[(u64, Migration)] = &[];

/// Migrations of `stocks.json` and `setups.json`. Version 1 is the first.
pub const CONFIG_MIGRATIONS: &[(u64, Migration)] = &[];

pub fn library_path(data_dir: &Path) -> PathBuf {
    data_dir.join(LIBRARY_FILE)
}

/// The library; empty when there is no `library.json` yet.
pub fn load_library(data_dir: &Path) -> Result<LibraryFile, StoreError> {
    let file = versioned::read(&library_path(data_dir), LIBRARY_MIGRATIONS, LIBRARY_SCHEMA_VERSION)?;
    Ok(file.unwrap_or_else(|| LibraryFile::new(Vec::new())))
}

pub fn save_library(data_dir: &Path, library: &LibraryFile) -> Result<(), StoreError> {
    versioned::write(&library_path(data_dir), &LibraryFile { schema_version: LIBRARY_SCHEMA_VERSION, ..library.clone() })
}

/// Custom stocks saved for reuse.
pub fn load_custom_stocks(config_dir: &Path) -> Result<Vec<Stock>, StoreError> {
    let file: Option<StocksFile> = versioned::read(&config_dir.join(STOCKS_FILE), CONFIG_MIGRATIONS, CONFIG_SCHEMA_VERSION)?;
    Ok(file.map(|f| f.stocks).unwrap_or_default())
}

pub fn save_custom_stocks(config_dir: &Path, stocks: &[Stock]) -> Result<(), StoreError> {
    versioned::write(&config_dir.join(STOCKS_FILE), &StocksFile { schema_version: CONFIG_SCHEMA_VERSION, stocks: stocks.to_vec() })
}

pub fn load_setups(config_dir: &Path) -> Result<Vec<ScanSetup>, StoreError> {
    let file: Option<SetupsFile> = versioned::read(&config_dir.join(SETUPS_FILE), CONFIG_MIGRATIONS, CONFIG_SCHEMA_VERSION)?;
    Ok(file.map(|f| f.setups).unwrap_or_default())
}

pub fn save_setups(config_dir: &Path, setups: &[ScanSetup]) -> Result<(), StoreError> {
    versioned::write(&config_dir.join(SETUPS_FILE), &SetupsFile { schema_version: CONFIG_SCHEMA_VERSION, setups: setups.to_vec() })
}

#[cfg(test)]
mod tests {
    use fc_core::model::{Pick, Process, RollEntry, RollId, RollMeta, ScanEntry};

    use super::*;

    #[test]
    fn library_round_trips_and_starts_empty() {
        let dir = tempfile::tempdir().unwrap();
        assert!(load_library(dir.path()).unwrap().rolls.is_empty());
        let roll = RollEntry {
            meta: RollMeta::new(RollId::from("r-81d0e4a93f2c"), "Portra 400 · Aug 2026"),
            scans: vec![ScanEntry { id: "s-3f9c2a000000".into(), path: "/Volumes/Film/portra/scan-1".into(), summary: None }],
            pick: Some(Pick { scan: "s-3f9c2a000000".into(), variant: "default".into() }),
        };
        save_library(dir.path(), &LibraryFile::new(vec![roll.clone()])).unwrap();
        let text = std::fs::read_to_string(dir.path().join("library.json")).unwrap();
        assert!(text.contains("\"schemaVersion\": 1"), "{text}");
        assert_eq!(load_library(dir.path()).unwrap().rolls, [roll]);
    }

    #[test]
    fn config_files_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        assert!(load_custom_stocks(dir.path()).unwrap().is_empty());
        assert!(load_setups(dir.path()).unwrap().is_empty());
        let stock = Stock::custom("Rollei Retro 80S", Process::Bw, Some(80));
        save_custom_stocks(dir.path(), std::slice::from_ref(&stock)).unwrap();
        assert_eq!(load_custom_stocks(dir.path()).unwrap(), [stock]);
        let setup = ScanSetup { id: "macro100-panel".into(), name: "Macro 100 · LED panel".into(), flat_field: Some("/flats/flat.NEF".into()), ..Default::default() };
        save_setups(dir.path(), std::slice::from_ref(&setup)).unwrap();
        assert_eq!(load_setups(dir.path()).unwrap(), [setup]);
    }
}
