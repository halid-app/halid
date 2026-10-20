//! `library.json` in the app data directory (FR-LIB-02, §9.6), and the
//! config directory's custom stocks, scan setups and preferences (FR-LIB-03,
//! FR-LENS-02, FR-DATA-06). Each file is versioned and written atomically;
//! a missing file reads as empty, or as the defaults, and a damaged one
//! comes back from its `.bak`, which [`Loaded::restored`] tells.

use std::path::{Path, PathBuf};

use halid_core::model::{
    LibraryFile, Preferences, PreferencesFile, ScanSetup, SetupsFile, Stock, StocksFile, CONFIG_SCHEMA_VERSION, LIBRARY_SCHEMA_VERSION,
    PREFERENCES_SCHEMA_VERSION,
};
use serde_json::Value;

use crate::versioned::{self, Loaded, Migration, StoreError};

pub const LIBRARY_FILE: &str = "library.json";
pub const STOCKS_FILE: &str = "stocks.json";
pub const SETUPS_FILE: &str = "setups.json";
pub const PREFERENCES_FILE: &str = "preferences.json";

/// Migrations of `library.json`, `(from_version, migration)`. Version 1 is
/// the first; add `(1, migrate_v1_to_v2)` when the schema changes.
pub const LIBRARY_MIGRATIONS: &[(u64, Migration<'static>)] = &[];

/// Migrations of `stocks.json` and `setups.json`. Version 1 is the first.
pub const CONFIG_MIGRATIONS: &[(u64, Migration<'static>)] = &[];

/// Migrations of `preferences.json`.
pub const PREFERENCES_MIGRATIONS: &[(u64, Migration<'static>)] = &[(1, &preferences_v1_to_v2)];

/// Version 1's D and C/M/Y step sizes were negative density, which the
/// print saw through each roll's levels; version 2's are print density at
/// mid-grey (§5.2). There's no roll to convert them through, so they go,
/// and take the new defaults.
fn preferences_v1_to_v2(mut file: Value) -> Result<Value, String> {
    let Some(obj) = file.as_object_mut() else { return Err("not a JSON object".into()) };
    if let Some(lab) = obj.get_mut("preferences").and_then(|p| p.get_mut("lab")).and_then(Value::as_object_mut) {
        lab.remove("stepDensity");
        lab.remove("stepColor");
    }
    obj.insert("schemaVersion".into(), 2.into());
    Ok(file)
}

pub fn library_path(data_dir: &Path) -> PathBuf {
    data_dir.join(LIBRARY_FILE)
}

/// A file as read, or `default` when there's none.
fn or_default<T>(file: Option<Loaded<T>>, default: impl FnOnce() -> T) -> Loaded<T> {
    file.unwrap_or_else(|| Loaded { value: default(), restored: None })
}

/// The library; empty when there is no `library.json` yet.
pub fn load_library(data_dir: &Path) -> Result<Loaded<LibraryFile>, StoreError> {
    let file = versioned::read(&library_path(data_dir), LIBRARY_MIGRATIONS, LIBRARY_SCHEMA_VERSION)?;
    Ok(or_default(file, || LibraryFile::new(Vec::new())))
}

pub fn save_library(data_dir: &Path, library: &LibraryFile) -> Result<(), StoreError> {
    versioned::write(&library_path(data_dir), &LibraryFile { schema_version: LIBRARY_SCHEMA_VERSION, ..library.clone() })
}

/// Custom stocks saved for reuse.
pub fn load_custom_stocks(config_dir: &Path) -> Result<Loaded<Vec<Stock>>, StoreError> {
    let file: Option<Loaded<StocksFile>> = versioned::read(&config_dir.join(STOCKS_FILE), CONFIG_MIGRATIONS, CONFIG_SCHEMA_VERSION)?;
    Ok(or_default(file.map(|f| f.map(|f| f.stocks)), Vec::new))
}

pub fn save_custom_stocks(config_dir: &Path, stocks: &[Stock]) -> Result<(), StoreError> {
    versioned::write(&config_dir.join(STOCKS_FILE), &StocksFile { schema_version: CONFIG_SCHEMA_VERSION, stocks: stocks.to_vec() })
}

pub fn load_setups(config_dir: &Path) -> Result<Loaded<Vec<ScanSetup>>, StoreError> {
    let file: Option<Loaded<SetupsFile>> = versioned::read(&config_dir.join(SETUPS_FILE), CONFIG_MIGRATIONS, CONFIG_SCHEMA_VERSION)?;
    Ok(or_default(file.map(|f| f.map(|f| f.setups)), Vec::new))
}

pub fn save_setups(config_dir: &Path, setups: &[ScanSetup]) -> Result<(), StoreError> {
    versioned::write(&config_dir.join(SETUPS_FILE), &SetupsFile { schema_version: CONFIG_SCHEMA_VERSION, setups: setups.to_vec() })
}

/// The user's preferences; the defaults when there are none yet. A field
/// the file leaves out keeps its default.
pub fn load_preferences(config_dir: &Path) -> Result<Loaded<Preferences>, StoreError> {
    let file: Option<Loaded<PreferencesFile>> = versioned::read(&config_dir.join(PREFERENCES_FILE), PREFERENCES_MIGRATIONS, PREFERENCES_SCHEMA_VERSION)?;
    Ok(or_default(file.map(|f| f.map(|f| f.preferences)), Preferences::default))
}

pub fn save_preferences(config_dir: &Path, preferences: &Preferences) -> Result<(), StoreError> {
    versioned::write(&config_dir.join(PREFERENCES_FILE), &PreferencesFile { schema_version: PREFERENCES_SCHEMA_VERSION, preferences: preferences.clone() })
}

#[cfg(test)]
mod tests {
    use halid_core::model::{Pick, Process, RollEntry, RollId, RollMeta, ScanEntry};

    use super::*;

    #[test]
    fn library_round_trips_and_starts_empty() {
        let dir = tempfile::tempdir().unwrap();
        assert!(load_library(dir.path()).unwrap().value.rolls.is_empty());
        let roll = RollEntry {
            meta: RollMeta::new(RollId::from("r-81d0e4a93f2c"), "Portra 400 · Aug 2026"),
            scans: vec![ScanEntry { id: "s-3f9c2a000000".into(), path: "/Volumes/Film/portra/scan-1".into(), summary: None }],
            pick: Some(Pick { scan: "s-3f9c2a000000".into(), variant: "default".into() }),
        };
        save_library(dir.path(), &LibraryFile::new(vec![roll.clone()])).unwrap();
        let text = std::fs::read_to_string(dir.path().join("library.json")).unwrap();
        assert!(text.contains("\"schemaVersion\": 1"), "{text}");
        assert_eq!(load_library(dir.path()).unwrap().value.rolls, std::slice::from_ref(&roll));
        // Damaged, it comes back from the copy the last save replaced.
        save_library(dir.path(), &LibraryFile::new(vec![roll.clone(), roll.clone()])).unwrap();
        std::fs::write(dir.path().join("library.json"), b"{\"schemaVersion\": 1, \"rol").unwrap();
        let back = load_library(dir.path()).unwrap();
        assert_eq!((back.value.rolls, back.restored), (vec![roll], Some(dir.path().join("library.json"))));
    }

    #[test]
    fn config_files_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        assert!(load_custom_stocks(dir.path()).unwrap().value.is_empty());
        assert!(load_setups(dir.path()).unwrap().value.is_empty());
        let stock = Stock::custom("Rollei Retro 80S", Process::Bw, Some(80));
        save_custom_stocks(dir.path(), std::slice::from_ref(&stock)).unwrap();
        assert_eq!(load_custom_stocks(dir.path()).unwrap().value, [stock]);
        let setup = ScanSetup { id: "macro100-panel".into(), name: "Macro 100 · LED panel".into(), flat_field: Some("/flats/flat.NEF".into()), ..Default::default() };
        save_setups(dir.path(), std::slice::from_ref(&setup)).unwrap();
        assert_eq!(load_setups(dir.path()).unwrap().value, [setup]);
        assert_eq!(load_preferences(dir.path()).unwrap().value, Preferences::default());
        let prefs = Preferences {
            keys: halid_core::model::KeyPreset::Numpad,
            steps: halid_core::StepConvention { invert_color: true, ..Default::default() },
            ..Default::default()
        };
        save_preferences(dir.path(), &prefs).unwrap();
        assert_eq!(load_preferences(dir.path()).unwrap().value, prefs);
    }

    #[test]
    fn preferences_left_out_of_the_file_keep_their_defaults() {
        let dir = tempfile::tempdir().unwrap();
        // Step sizes edited by hand, the rest not written (FR-LAB-04).
        std::fs::write(dir.path().join(PREFERENCES_FILE), r#"{ "schemaVersion": 2, "preferences": { "lab": { "stepDensity": 0.04 } } }"#).unwrap();
        let p = load_preferences(dir.path()).unwrap().value;
        assert_eq!((p.lab.step_density, p.lab.step_color, p.steps.coarse_multiplier), (0.04, 0.02, 4));
    }

    #[test]
    fn version_1_step_sizes_take_the_new_defaults_and_the_rest_stays() {
        let dir = tempfile::tempdir().unwrap();
        let v1 = r#"{ "schemaVersion": 1, "preferences": { "lab": { "stepDensity": 0.04, "stepColor": 0.005, "stepContrast": 1.1 }, "keys": "numpad" } }"#;
        std::fs::write(dir.path().join(PREFERENCES_FILE), v1).unwrap();
        let p = load_preferences(dir.path()).unwrap().value;
        assert_eq!((p.lab.step_density, p.lab.step_color), (0.05, 0.02), "negative density meant something else");
        assert_eq!((p.lab.step_contrast, p.keys), (1.1, halid_core::model::KeyPreset::Numpad));
    }
}
