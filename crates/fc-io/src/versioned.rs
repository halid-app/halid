//! Versioned JSON files (FR-DATA-02/03/05): every file carries a
//! `schemaVersion`; older versions are migrated forward on load, newer ones
//! are refused rather than silently truncated, and writes are atomic.

use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::Value;

use crate::atomic::{write_atomic, Overwrite};

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("I/O error on {path}: {source}")]
    Io { path: PathBuf, source: io::Error },
    #[error("{path}: invalid file: {message}")]
    Invalid { path: PathBuf, message: String },
    #[error("{path}: schemaVersion {found} is newer than this build supports ({supported})")]
    TooNew { path: PathBuf, found: u64, supported: u32 },
    #[error("{path}: the folder is read-only")]
    ReadOnly { path: PathBuf },
    /// A scan's folder isn't there (FR-LIB-11): its state is never written
    /// to a folder made in its place.
    #[error("{path}: the folder is gone")]
    Missing { path: PathBuf },
}

impl StoreError {
    pub fn io(path: &Path, source: io::Error) -> Self {
        StoreError::Io { path: path.to_path_buf(), source }
    }
}

/// A forward migration from `from` to `from + 1`, on raw JSON. A closure
/// when it needs more than its file says.
pub type Migration<'a> = &'a dyn Fn(Value) -> Result<Value, String>;

#[derive(Debug, PartialEq)]
pub enum MigrateError {
    TooNew(u64),
    Invalid(String),
}

/// Run `migrations` until `value` is at `target`.
pub fn migrate(mut value: Value, migrations: &[(u64, Migration<'_>)], target: u32) -> Result<Value, MigrateError> {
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

/// Parse a versioned file's bytes, migrating older schema versions to `target`.
pub fn parse<T: DeserializeOwned>(bytes: &[u8], path: &Path, migrations: &[(u64, Migration<'_>)], target: u32) -> Result<T, StoreError> {
    let invalid = |message: String| StoreError::Invalid { path: path.to_path_buf(), message };
    let value: Value = serde_json::from_slice(bytes).map_err(|e| invalid(e.to_string()))?;
    let value = migrate(value, migrations, target).map_err(|e| match e {
        MigrateError::TooNew(found) => StoreError::TooNew { path: path.to_path_buf(), found, supported: target },
        MigrateError::Invalid(m) => invalid(m),
    })?;
    serde_json::from_value(value).map_err(|e| invalid(e.to_string()))
}

/// Read and parse `path`; `Ok(None)` when it doesn't exist.
pub fn read<T: DeserializeOwned>(path: &Path, migrations: &[(u64, Migration<'_>)], target: u32) -> Result<Option<T>, StoreError> {
    match std::fs::read(path) {
        Ok(bytes) => parse(&bytes, path, migrations, target).map(Some),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(StoreError::io(path, e)),
    }
}

/// Pretty-printed JSON with a trailing newline.
pub fn to_json<T: Serialize>(value: &T) -> Vec<u8> {
    let mut v = serde_json::to_vec_pretty(value).expect("state serialises");
    v.push(b'\n');
    v
}

/// Write `bytes` to `path` atomically, creating its folder.
pub fn write_bytes(path: &Path, bytes: &[u8]) -> io::Result<()> {
    std::fs::create_dir_all(path.parent().expect("a file path has a parent"))?;
    write_atomic(path, Overwrite::Replace, |w| w.write_all(bytes))
}

/// Write `value` to `path` atomically.
pub fn write<T: Serialize>(path: &Path, value: &T) -> Result<(), StoreError> {
    write_bytes(path, &to_json(value)).map_err(|e| StoreError::io(path, e))
}

pub fn is_read_only(e: &io::Error) -> bool {
    matches!(e.kind(), io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_newer_and_unversioned_files() {
        let p = Path::new("x.json");
        let newer = br#"{"schemaVersion": 99}"#;
        assert!(matches!(parse::<Value>(newer, p, &[], 2), Err(StoreError::TooNew { found: 99, supported: 2, .. })));
        let missing = br#"{"rolls": []}"#;
        assert!(matches!(parse::<Value>(missing, p, &[], 2), Err(StoreError::Invalid { .. })));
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
        let migrations: &[(u64, Migration)] = &[(2, &v2_to_v3), (1, &v1_to_v2)];
        let old: Value = serde_json::from_str(r#"{"schemaVersion": 1, "roll": {"title": "r"}, "levels": {"clip": 0.002}}"#).unwrap();
        let new = migrate(old, migrations, 3).unwrap();
        assert_eq!(new["schemaVersion"], 3);
        assert_eq!(new["roll"]["name"], "r");
        assert_eq!(new["levels"]["clipHigh"], 0.002);
        // A gap in the chain is an error, not a silent pass.
        let gap: &[(u64, Migration)] = &[(1, &v1_to_v2)];
        let old: Value = serde_json::from_str(r#"{"schemaVersion": 1, "roll": {"title": "r"}, "levels": {"clip": 0.002}}"#).unwrap();
        assert!(matches!(migrate(old, gap, 3), Err(MigrateError::Invalid(_))));
    }

    #[test]
    fn read_missing_is_none_and_write_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("sub/x.json");
        assert!(read::<Value>(&p, &[], 1).unwrap().is_none());
        write(&p, &serde_json::json!({"schemaVersion": 1, "a": [1, 2]})).unwrap();
        let back: Value = read(&p, &[], 1).unwrap().unwrap();
        assert_eq!(back["a"][1], 2);
        assert!(std::fs::read_to_string(&p).unwrap().ends_with("}\n"));
    }
}
