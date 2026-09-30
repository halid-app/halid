//! `roll.json` persistence (FR-DATA-02/03/05).
//!
//! * State lives in `<roll>/.filmconv/roll.json`.
//! * If the roll folder is read-only, it falls back to
//!   `<data dir>/rolls/<hash of the roll path>/roll.json`.
//! * Writes are atomic (temp file + rename).
//! * Older schema versions are migrated forward on load; newer ones are
//!   refused rather than silently truncated.

use std::io::{self, Write};
use std::path::{Path, PathBuf};

use fc_core::model::{Roll, RollFile, SCHEMA_VERSION};
use serde_json::Value;

use crate::atomic::{write_atomic, Overwrite};

pub const STATE_DIR: &str = ".filmconv";
pub const ROLL_FILE: &str = "roll.json";

#[derive(Debug, thiserror::Error)]
pub enum RollStoreError {
    #[error("I/O error on {path}: {source}")]
    Io { path: PathBuf, source: io::Error },
    #[error("{path}: invalid roll.json: {message}")]
    Invalid { path: PathBuf, message: String },
    #[error("{path}: schemaVersion {found} is newer than this build supports ({supported})")]
    TooNew { path: PathBuf, found: u64, supported: u32 },
}

/// A forward migration from `from` to `from + 1`, on raw JSON.
pub type Migration = fn(Value) -> Result<Value, String>;

/// Registered migrations, `(from_version, migration)`. Version 1 is the
/// first published schema, so there is nothing to migrate yet; add
/// `(1, migrate_v1_to_v2)` here when the schema changes.
pub const MIGRATIONS: &[(u64, Migration)] = &[];

/// Where the state for `roll_dir` lives inside the roll.
pub fn roll_json_path(roll_dir: &Path) -> PathBuf {
    roll_dir.join(STATE_DIR).join(ROLL_FILE)
}

/// Where the state for `roll_dir` lives when the roll folder is read-only.
pub fn fallback_roll_json_path(data_dir: &Path, roll_dir: &Path) -> PathBuf {
    let canonical = roll_dir.canonicalize().unwrap_or_else(|_| roll_dir.to_path_buf());
    data_dir.join("rolls").join(format!("{:016x}", fnv1a64(canonical.to_string_lossy().as_bytes()))).join(ROLL_FILE)
}

/// Stable 64-bit FNV-1a, so the fallback key survives upgrades.
fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

/// The app's per-user data directory (FR-DATA-02 fallback).
pub fn default_data_dir() -> Option<PathBuf> {
    let env = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    let base = if cfg!(target_os = "macos") {
        env("HOME").map(|h| h.join("Library/Application Support"))
    } else if cfg!(windows) {
        env("APPDATA")
    } else {
        env("XDG_DATA_HOME").or_else(|| env("HOME").map(|h| h.join(".local/share")))
    }?;
    Some(base.join("film-converter"))
}

/// Parse `roll.json` bytes, migrating older schema versions.
pub fn parse(bytes: &[u8], path: &Path) -> Result<Roll, RollStoreError> {
    let invalid = |message: String| RollStoreError::Invalid { path: path.to_path_buf(), message };
    let value: Value = serde_json::from_slice(bytes).map_err(|e| invalid(e.to_string()))?;
    let value = migrate(value, MIGRATIONS, SCHEMA_VERSION).map_err(|e| match e {
        MigrateError::TooNew(found) => RollStoreError::TooNew { path: path.to_path_buf(), found, supported: SCHEMA_VERSION },
        MigrateError::Invalid(m) => invalid(m),
    })?;
    let file: RollFile = serde_json::from_value(value).map_err(|e| invalid(e.to_string()))?;
    Ok(file.roll)
}

#[derive(Debug, PartialEq)]
pub enum MigrateError {
    TooNew(u64),
    Invalid(String),
}

/// Run migrations until `value` is at `target`.
pub fn migrate(mut value: Value, migrations: &[(u64, Migration)], target: u32) -> Result<Value, MigrateError> {
    let version = |v: &Value| v.get("schemaVersion").and_then(Value::as_u64);
    let mut current = version(&value).ok_or_else(|| MigrateError::Invalid("missing or non-integer schemaVersion".into()))?;
    if current > target as u64 {
        return Err(MigrateError::TooNew(current));
    }
    while current < target as u64 {
        let (_, step) = migrations
            .iter()
            .find(|(from, _)| *from == current)
            .ok_or_else(|| MigrateError::Invalid(format!("no migration from schemaVersion {current}")))?;
        value = step(value).map_err(MigrateError::Invalid)?;
        let next = version(&value).ok_or_else(|| MigrateError::Invalid("migration dropped schemaVersion".into()))?;
        if next != current + 1 {
            return Err(MigrateError::Invalid(format!("migration from {current} produced version {next}")));
        }
        current = next;
    }
    Ok(value)
}

/// Serialise a roll with the current schema version.
pub fn to_json(roll: &Roll) -> Vec<u8> {
    let mut v = serde_json::to_vec_pretty(&RollFile::new(roll.clone())).expect("roll state serialises");
    v.push(b'\n');
    v
}

/// Load the state for `roll_dir` from the in-roll file or the fallback
/// location. When both exist the most recently written one wins: a roll
/// folder that became read-only after its first save keeps a stale in-roll
/// file while newer saves go to the fallback. `Ok(None)` when neither
/// exists.
pub fn load(roll_dir: &Path, data_dir: Option<&Path>) -> Result<Option<(Roll, PathBuf)>, RollStoreError> {
    let mut candidates = vec![roll_json_path(roll_dir)];
    if let Some(d) = data_dir {
        candidates.push(fallback_roll_json_path(d, roll_dir));
    }
    let mut newest: Option<(std::time::SystemTime, PathBuf)> = None;
    for path in candidates {
        match std::fs::metadata(&path) {
            Ok(meta) => {
                let modified = meta.modified().unwrap_or(std::time::UNIX_EPOCH);
                // `>=`: on a tie the fallback (listed second) wins, since it is
                // only ever written when the in-roll save failed.
                if newest.as_ref().is_none_or(|(t, _)| modified >= *t) {
                    newest = Some((modified, path));
                }
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(source) => return Err(RollStoreError::Io { path, source }),
        }
    }
    let Some((_, path)) = newest else { return Ok(None) };
    let bytes = std::fs::read(&path).map_err(|source| RollStoreError::Io { path: path.clone(), source })?;
    parse(&bytes, &path).map(|r| Some((r, path)))
}

fn is_read_only(e: &io::Error) -> bool {
    matches!(e.kind(), io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem)
}

/// Save atomically into the roll folder, or into the data directory when the
/// roll folder is read-only. Returns where it was written.
pub fn save(roll_dir: &Path, data_dir: Option<&Path>, roll: &Roll) -> Result<PathBuf, RollStoreError> {
    let bytes = to_json(roll);
    let primary = roll_json_path(roll_dir);
    let attempt = |path: &Path| -> io::Result<()> {
        std::fs::create_dir_all(path.parent().expect("has parent"))?;
        write_atomic(path, Overwrite::Replace, |w| w.write_all(&bytes))
    };
    match attempt(&primary) {
        Ok(()) => {
            // A fallback copy from a time the folder was read-only is now
            // stale; remove it so it can't shadow this save.
            if let Some(d) = data_dir {
                let _ = std::fs::remove_file(fallback_roll_json_path(d, roll_dir));
            }
            Ok(primary)
        }
        Err(e) if is_read_only(&e) && data_dir.is_some() => {
            let fallback = fallback_roll_json_path(data_dir.unwrap(), roll_dir);
            attempt(&fallback).map_err(|source| RollStoreError::Io { path: fallback.clone(), source })?;
            Ok(fallback)
        }
        Err(source) => Err(RollStoreError::Io { path: primary, source }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fc_core::model::FilmType;
    use fc_core::LabCorrection;

    fn sample_roll() -> Roll {
        let files: Vec<String> = (1..=3).map(|i| format!("DSC_{i:04}.NEF")).collect();
        let mut roll = Roll::new("2026-09 Portra 400", FilmType::C41, &files);
        roll.base.rgb = Some([0.842, 0.463, 0.271]);
        roll.frames[1].set_lab(LabCorrection { d: 2, m: -1, ..Default::default() });
        roll
    }

    #[test]
    fn save_then_load_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let roll = sample_roll();
        let path = save(dir.path(), None, &roll).unwrap();
        assert_eq!(path, dir.path().join(".filmconv/roll.json"));
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("\"schemaVersion\": 1"));
        let (back, from) = load(dir.path(), None).unwrap().unwrap();
        assert_eq!(back, roll);
        assert_eq!(from, path);
    }

    #[test]
    fn load_missing_is_none() {
        let dir = tempfile::tempdir().unwrap();
        assert!(load(dir.path(), None).unwrap().is_none());
    }

    #[cfg(unix)]
    #[test]
    fn read_only_roll_falls_back_to_data_dir() {
        use std::os::unix::fs::PermissionsExt;
        let roll_dir = tempfile::tempdir().unwrap();
        let data_dir = tempfile::tempdir().unwrap();
        std::fs::set_permissions(roll_dir.path(), std::fs::Permissions::from_mode(0o555)).unwrap();
        // Root ignores permissions; nothing to test then.
        if std::fs::create_dir(roll_dir.path().join("probe")).is_ok() {
            return;
        }
        let roll = sample_roll();
        let path = save(roll_dir.path(), Some(data_dir.path()), &roll).unwrap();
        assert!(path.starts_with(data_dir.path()), "{}", path.display());
        let (back, from) = load(roll_dir.path(), Some(data_dir.path())).unwrap().unwrap();
        assert_eq!(back, roll);
        assert_eq!(from, path);
        std::fs::set_permissions(roll_dir.path(), std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// The folder was writable for the first save and read-only later: the
    /// newer fallback save must win over the stale in-roll file.
    #[cfg(unix)]
    #[test]
    fn newer_fallback_wins_over_stale_in_roll_state() {
        use std::os::unix::fs::PermissionsExt;
        let roll_dir = tempfile::tempdir().unwrap();
        let data_dir = tempfile::tempdir().unwrap();
        let mut roll = sample_roll();
        save(roll_dir.path(), Some(data_dir.path()), &roll).unwrap();
        let state_dir = roll_dir.path().join(STATE_DIR);
        std::fs::set_permissions(&state_dir, std::fs::Permissions::from_mode(0o555)).unwrap();
        if std::fs::write(state_dir.join("probe"), b"x").is_ok() {
            return; // running as root; permissions are not enforced
        }
        roll.frames[0].set_lab(LabCorrection { d: 5, ..Default::default() });
        let path = save(roll_dir.path(), Some(data_dir.path()), &roll).unwrap();
        assert!(path.starts_with(data_dir.path()));
        let (back, from) = load(roll_dir.path(), Some(data_dir.path())).unwrap().unwrap();
        assert_eq!(from, path);
        assert_eq!(back.frames[0].lab.d, 5);

        // Writable again: the next save goes in-roll and retires the fallback.
        std::fs::set_permissions(&state_dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        roll.frames[0].set_lab(LabCorrection { d: 6, ..Default::default() });
        let path = save(roll_dir.path(), Some(data_dir.path()), &roll).unwrap();
        assert_eq!(path, roll_json_path(roll_dir.path()));
        assert!(!fallback_roll_json_path(data_dir.path(), roll_dir.path()).exists());
        assert_eq!(load(roll_dir.path(), Some(data_dir.path())).unwrap().unwrap().0.frames[0].lab.d, 6);
    }

    #[test]
    fn rejects_newer_and_unversioned_files() {
        let p = Path::new("roll.json");
        let newer = br#"{"schemaVersion": 99, "roll": {"name": "x"}}"#;
        assert!(matches!(parse(newer, p), Err(RollStoreError::TooNew { found: 99, .. })));
        let missing = br#"{"roll": {"name": "x"}}"#;
        assert!(matches!(parse(missing, p), Err(RollStoreError::Invalid { .. })));
    }

    #[test]
    fn migration_chain_runs_in_order() {
        // A hypothetical history, to exercise the machinery: v1 stored
        // `clip` as one number, v2 split it, v3 renamed a key.
        fn v1_to_v2(mut v: Value) -> Result<Value, String> {
            let clip = v["levels"]["clip"].take();
            v["levels"]["clipLow"] = clip.clone();
            v["levels"]["clipHigh"] = clip;
            v["levels"].as_object_mut().unwrap().remove("clip");
            v["schemaVersion"] = 2.into();
            Ok(v)
        }
        fn v2_to_v3(mut v: Value) -> Result<Value, String> {
            let name = v["roll"]["title"].take();
            v["roll"]["name"] = name;
            v["roll"].as_object_mut().unwrap().remove("title");
            v["schemaVersion"] = 3.into();
            Ok(v)
        }
        let migrations: &[(u64, Migration)] = &[(2, v2_to_v3), (1, v1_to_v2)];
        let old: Value = serde_json::from_str(r#"{"schemaVersion": 1, "roll": {"title": "r"}, "levels": {"clip": 0.002}}"#).unwrap();
        let new = migrate(old, migrations, 3).unwrap();
        assert_eq!(new["schemaVersion"], 3);
        assert_eq!(new["roll"]["name"], "r");
        assert_eq!(new["levels"]["clipHigh"], 0.002);
        // A gap in the chain is an error, not a silent pass.
        let gap: &[(u64, Migration)] = &[(1, v1_to_v2)];
        let old: Value = serde_json::from_str(r#"{"schemaVersion": 1, "roll": {"title": "r"}, "levels": {"clip": 0.002}}"#).unwrap();
        assert!(matches!(migrate(old, gap, 3), Err(MigrateError::Invalid(_))));
    }

    #[test]
    fn fallback_key_is_stable() {
        assert_eq!(fnv1a64(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a64(b"a"), 0xaf63_dc4c_8601_ec8c);
        let a = fallback_roll_json_path(Path::new("/data"), Path::new("/no/such/roll"));
        let b = fallback_roll_json_path(Path::new("/data"), Path::new("/no/such/roll"));
        assert_eq!(a, b);
        assert!(a.ends_with("roll.json"));
    }
}
