//! `library.json` in the app data directory (FR-LIB-02, §9.6), and the
//! config directory's custom stocks, scan setups, recipes, export presets,
//! preferences and key map changes (FR-LIB-03, FR-LENS-02, FR-ADJ-06,
//! FR-EXP-08, FR-DATA-06, FR-KEY-06). Each file is
//! versioned and written atomically; a missing file reads as empty, or as
//! the defaults, and a damaged one comes back from its `.bak`, which
//! [`Loaded::restored`] tells.

use std::path::Path;

use halid_core::model::{
    ExportPresetsFile, KeyMapFile, KeyOverride, LibraryFile, PreferencesFile, RecipesFile,
    SetupsFile, StocksFile, CONFIG_SCHEMA_VERSION, KEYMAP_SCHEMA_VERSION, LIBRARY_SCHEMA_VERSION,
    PREFERENCES_SCHEMA_VERSION,
};
use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::Value;

use crate::atomic::{write_atomic, Overwrite};
use crate::versioned::{self, Loaded, Migration, StoreError};

/// One of the app's own files: [`load`] and [`save`] read and write it in
/// its directory.
pub trait AppFile: Serialize + DeserializeOwned + Default + Clone {
    /// Its name in its directory.
    const NAME: &'static str;
    /// The schema version this build reads and writes.
    const VERSION: u32;
    /// Its migrations, `(from_version, migration)`.
    const MIGRATIONS: &'static [(u64, Migration<'static>)];
    /// Its `schemaVersion`.
    fn version_mut(&mut self) -> &mut u32;
}

/// Each file's name, schema version and migrations. Version 1 is the
/// first; add `(1, migrate_v1_to_v2)` to a file's migrations when its
/// schema changes.
macro_rules! app_files {
    ($($file:ty => $name:literal, $version:expr, $migrations:expr;)*) => {$(
        impl AppFile for $file {
            const NAME: &'static str = $name;
            const VERSION: u32 = $version;
            const MIGRATIONS: &'static [(u64, Migration<'static>)] = $migrations;
            fn version_mut(&mut self) -> &mut u32 {
                &mut self.schema_version
            }
        }
    )*};
}

app_files! {
    LibraryFile => "library.json", LIBRARY_SCHEMA_VERSION, &[];
    StocksFile => "stocks.json", CONFIG_SCHEMA_VERSION, CONFIG_MIGRATIONS;
    SetupsFile => "setups.json", CONFIG_SCHEMA_VERSION, CONFIG_MIGRATIONS;
    RecipesFile => "recipes.json", CONFIG_SCHEMA_VERSION, CONFIG_MIGRATIONS;
    ExportPresetsFile => "export-presets.json", CONFIG_SCHEMA_VERSION, CONFIG_MIGRATIONS;
    PreferencesFile => "preferences.json", PREFERENCES_SCHEMA_VERSION, &[(1, &preferences_v1_to_v2)];
    // A key map exported or imported too.
    KeyMapFile => "keymap.json", KEYMAP_SCHEMA_VERSION, &[];
}

/// Migrations of the config files that share [`CONFIG_SCHEMA_VERSION`]:
/// `stocks.json`, `setups.json`, `recipes.json` and `export-presets.json`.
const CONFIG_MIGRATIONS: &[(u64, Migration<'static>)] = &[];

/// Version 1's D and C/M/Y step sizes were negative density, which the
/// print saw through each roll's levels; version 2's are print density at
/// mid-grey (§5.2). There's no roll to convert them through, so they go,
/// and take the new defaults.
fn preferences_v1_to_v2(mut file: Value) -> Result<Value, String> {
    if let Some(lab) = file
        .get_mut("preferences")
        .and_then(|p| p.get_mut("lab"))
        .and_then(Value::as_object_mut)
    {
        lab.remove("stepDensity");
        lab.remove("stepColor");
    }
    Ok(file)
}

/// The file `F` in `dir`; its defaults, empty, when there's none yet.
pub fn load<F: AppFile>(dir: &Path) -> Result<Loaded<F>, StoreError> {
    let file = read(&dir.join(F::NAME))?;
    Ok(file.unwrap_or_else(|| Loaded {
        value: stamped(F::default()),
        restored: None,
    }))
}

/// Write `file` into `dir` atomically, at this build's schema version.
pub fn save<F: AppFile>(dir: &Path, file: &F) -> Result<(), StoreError> {
    versioned::write(&dir.join(F::NAME), &stamped(file.clone()))
}

/// `F` at `path`, migrated to this build's schema version; `Ok(None)` when
/// it isn't there.
fn read<F: AppFile>(path: &Path) -> Result<Option<Loaded<F>>, StoreError> {
    versioned::read(path, F::MIGRATIONS, F::VERSION)
}

/// `file` at this build's schema version.
fn stamped<F: AppFile>(mut file: F) -> F {
    *file.version_mut() = F::VERSION;
    file
}

/// A key map anywhere: the config directory's, or one to import. `Ok(None)` when it isn't there.
pub fn read_keymap(path: &Path) -> Result<Option<Loaded<Vec<KeyOverride>>>, StoreError> {
    Ok(read::<KeyMapFile>(path)?.map(|f| f.map(|f| f.overrides)))
}

/// A key map exported, to `path` the user chose: replaced atomically, with no `.bak` left beside it.
pub fn export_keymap(path: &Path, overrides: &[KeyOverride]) -> Result<(), StoreError> {
    let bytes = versioned::to_json(&KeyMapFile {
        schema_version: KeyMapFile::VERSION,
        overrides: overrides.to_vec(),
    });
    write_atomic(path, Overwrite::Replace, |w| {
        std::io::Write::write_all(w, &bytes)
    })
    .map_err(|e| StoreError::io(path, e))
}

#[cfg(test)]
mod tests {
    use halid_core::model::{
        ExportPreset, KeyPreset, Pick, Preferences, Process, Recipe, RollEntry, RollId, RollMeta,
        ScanEntry, ScanSetup, Stock,
    };

    use super::*;

    #[test]
    fn a_key_map_round_trips_through_the_config_and_an_export() {
        let dir = tempfile::tempdir().unwrap();
        assert!(
            load::<KeyMapFile>(dir.path())
                .unwrap()
                .value
                .overrides
                .is_empty(),
            "none yet"
        );
        let overrides = vec![
            KeyOverride {
                preset: KeyPreset::Letters,
                scope: "edit".into(),
                command: "edit.crop".into(),
                args: None,
                keys: vec!["Shift+C".into()],
            },
            KeyOverride {
                preset: KeyPreset::Numpad,
                scope: "edit".into(),
                command: "edit.tab".into(),
                args: Some(serde_json::json!({ "tab": "Levels" })),
                keys: vec!["Alt+3".into()],
            },
        ];
        save(
            dir.path(),
            &KeyMapFile {
                overrides: overrides.clone(),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(
            load::<KeyMapFile>(dir.path()).unwrap().value.overrides,
            overrides
        );
        let exported = dir.path().join("mine.json");
        export_keymap(&exported, &overrides).unwrap();
        assert_eq!(read_keymap(&exported).unwrap().unwrap().value, overrides);
        assert!(!dir.path().join("mine.json.bak").exists());
        export_keymap(&exported, &overrides[..1]).unwrap();
        assert!(
            !dir.path().join("mine.json.bak").exists(),
            "an export replaced leaves no .bak"
        );
    }

    #[test]
    fn library_round_trips_and_starts_empty() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            load::<LibraryFile>(dir.path()).unwrap().value,
            LibraryFile::new(Vec::new())
        );
        let roll = RollEntry {
            meta: RollMeta::new(RollId::from("r-81d0e4a93f2c"), "Portra 400 · Aug 2026"),
            scans: vec![ScanEntry {
                id: "s-3f9c2a000000".into(),
                path: "/Volumes/Film/portra/scan-1".into(),
                summary: None,
            }],
            pick: Some(Pick {
                scan: "s-3f9c2a000000".into(),
                variant: "default".into(),
            }),
        };
        save(dir.path(), &LibraryFile::new(vec![roll.clone()])).unwrap();
        let text = std::fs::read_to_string(dir.path().join("library.json")).unwrap();
        assert!(text.contains("\"schemaVersion\": 1"), "{text}");
        assert_eq!(
            load::<LibraryFile>(dir.path()).unwrap().value.rolls,
            std::slice::from_ref(&roll)
        );
        // Damaged, it comes back from the copy the last save replaced.
        save(
            dir.path(),
            &LibraryFile::new(vec![roll.clone(), roll.clone()]),
        )
        .unwrap();
        std::fs::write(
            dir.path().join("library.json"),
            b"{\"schemaVersion\": 1, \"rol",
        )
        .unwrap();
        let back = load::<LibraryFile>(dir.path()).unwrap();
        assert_eq!(
            (back.value.rolls, back.restored),
            (vec![roll], Some(dir.path().join("library.json")))
        );
    }

    #[test]
    fn config_files_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            load::<StocksFile>(dir.path()).unwrap().value,
            StocksFile {
                schema_version: CONFIG_SCHEMA_VERSION,
                stocks: Vec::new()
            }
        );
        assert!(load::<SetupsFile>(dir.path())
            .unwrap()
            .value
            .setups
            .is_empty());
        let stock = Stock::custom("Rollei Retro 80S", Process::Bw, Some(80));
        // Written at this build's schema version, whatever the file says.
        save(
            dir.path(),
            &StocksFile {
                schema_version: 0,
                stocks: vec![stock.clone()],
            },
        )
        .unwrap();
        assert_eq!(
            load::<StocksFile>(dir.path()).unwrap().value,
            StocksFile {
                schema_version: CONFIG_SCHEMA_VERSION,
                stocks: vec![stock]
            }
        );
        let setup = ScanSetup {
            id: "macro100-panel".into(),
            name: "Macro 100 · LED panel".into(),
            flat_field: Some("/flats/flat.NEF".into()),
            ..Default::default()
        };
        save(
            dir.path(),
            &SetupsFile {
                setups: vec![setup.clone()],
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(
            load::<SetupsFile>(dir.path()).unwrap().value.setups,
            [setup]
        );
        assert_eq!(
            load::<RecipesFile>(dir.path()).unwrap().value,
            RecipesFile {
                schema_version: CONFIG_SCHEMA_VERSION,
                ..Default::default()
            }
        );
        let recipes = RecipesFile {
            schema_version: 0,
            recipes: vec![Recipe {
                name: "LED panel".into(),
                steps: halid_core::LabCorrection {
                    m: -2,
                    d: 1,
                    ..Default::default()
                },
            }],
            by_stock: [("kodak-portra-400".to_owned(), "LED panel".to_owned())].into(),
        };
        save(dir.path(), &recipes).unwrap();
        assert_eq!(
            load::<RecipesFile>(dir.path()).unwrap().value,
            RecipesFile {
                schema_version: CONFIG_SCHEMA_VERSION,
                ..recipes
            }
        );
        assert!(load::<ExportPresetsFile>(dir.path())
            .unwrap()
            .value
            .presets
            .is_empty());
        let web = halid_core::model::ExportSettings {
            format: halid_core::model::ExportFormat::Jpeg,
            quality: 85,
            ..Default::default()
        };
        let presets = vec![ExportPreset {
            name: "Web".into(),
            settings: web,
        }];
        save(
            dir.path(),
            &ExportPresetsFile {
                presets: presets.clone(),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(dir.path().join("export-presets.json").is_file());
        assert_eq!(
            load::<ExportPresetsFile>(dir.path()).unwrap().value.presets,
            presets
        );
        assert_eq!(
            load::<PreferencesFile>(dir.path()).unwrap().value,
            PreferencesFile {
                schema_version: PREFERENCES_SCHEMA_VERSION,
                preferences: Preferences::default()
            }
        );
        let prefs = Preferences {
            keys: halid_core::model::KeyPreset::Numpad,
            steps: halid_core::StepConvention {
                invert_color: true,
                ..Default::default()
            },
            ..Default::default()
        };
        save(
            dir.path(),
            &PreferencesFile {
                preferences: prefs.clone(),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(
            load::<PreferencesFile>(dir.path())
                .unwrap()
                .value
                .preferences,
            prefs
        );
    }

    #[test]
    fn preferences_left_out_of_the_file_keep_their_defaults() {
        let dir = tempfile::tempdir().unwrap();
        // Step sizes edited by hand, the rest not written (FR-LAB-04).
        std::fs::write(
            dir.path().join(PreferencesFile::NAME),
            r#"{ "schemaVersion": 2, "preferences": { "lab": { "stepDensity": 0.04 } } }"#,
        )
        .unwrap();
        let p = load::<PreferencesFile>(dir.path())
            .unwrap()
            .value
            .preferences;
        assert_eq!(
            (
                p.lab.step_density,
                p.lab.step_color,
                p.steps.coarse_multiplier
            ),
            (0.04, 0.02, 4)
        );
    }

    #[test]
    fn version_1_step_sizes_take_the_new_defaults_and_the_rest_stays() {
        let dir = tempfile::tempdir().unwrap();
        let v1 = r#"{ "schemaVersion": 1, "preferences": { "lab": { "stepDensity": 0.04, "stepColor": 0.005, "stepContrast": 1.1 }, "keys": "numpad" } }"#;
        std::fs::write(dir.path().join(PreferencesFile::NAME), v1).unwrap();
        let p = load::<PreferencesFile>(dir.path())
            .unwrap()
            .value
            .preferences;
        assert_eq!(
            (p.lab.step_density, p.lab.step_color),
            (0.05, 0.02),
            "negative density meant something else"
        );
        assert_eq!(
            (p.lab.step_contrast, p.keys),
            (1.1, halid_core::model::KeyPreset::Numpad)
        );
    }
}
