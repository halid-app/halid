//! Versioned JSON files (FR-DATA-02/03/05): every file carries a
//! `schemaVersion`; older versions are migrated forward on load, newer ones
//! are refused rather than silently truncated, and writes are atomic.
//!
//! A file the app can't read is never written over (NFR-REL-02):
//! * Each write keeps the file it replaces as `<name>.bak`, when that one
//!   is a file of ours, so a damaged file has its last good copy beside it.
//! * A write over a file of a newer `schemaVersion` is refused.
//! * A damaged file is read from its `.bak`, which then takes its place;
//!   the damaged file is kept as `<name>.damaged`.

use std::io::{self, Write};
use std::path::{Path, PathBuf};

use halid_core::model::ScanId;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::atomic::{write_atomic, Overwrite};

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("I/O error on {path}: {source}")]
    Io { path: PathBuf, source: io::Error },
    #[error("{path}: invalid file: {message}")]
    Invalid { path: PathBuf, message: String },
    #[error("{path}: schemaVersion {found} is newer than this build supports ({supported})")]
    TooNew {
        path: PathBuf,
        found: u64,
        supported: u32,
    },
    #[error("{path}: the folder is read-only")]
    ReadOnly { path: PathBuf },
    /// A scan's folder isn't there (FR-LIB-11): its state is never written
    /// to a folder made in its place.
    #[error("{path}: the folder is gone")]
    Missing { path: PathBuf },
    /// A scan's folder holds another scan's state (FR-LIB-11): it isn't
    /// this scan's folder any more, and the other's isn't written over.
    #[error("{path}: the folder holds scan {found}'s state")]
    NotThisScan { path: PathBuf, found: ScanId },
    /// Another copy of Halid holds the data directory
    /// ([`crate::dirs::hold`]): two would write over each other's changes.
    #[error("{path}: another copy of Halid has this library open")]
    InUse { path: PathBuf },
}

impl StoreError {
    pub fn io(path: &Path, source: io::Error) -> Self {
        StoreError::Io {
            path: path.to_path_buf(),
            source,
        }
    }
}

/// A file as read.
#[derive(Clone, Debug, PartialEq)]
pub struct Loaded<T> {
    pub value: T,
    /// The file, when it was damaged and this came from its `.bak`
    /// instead: what the user is told (NFR-REL-02).
    pub restored: Option<PathBuf>,
}

impl<T> Loaded<T> {
    pub fn map<U>(self, f: impl FnOnce(T) -> U) -> Loaded<U> {
        Loaded {
            value: f(self.value),
            restored: self.restored,
        }
    }
}

/// `<name>.bak` beside `path`: the file its last write replaced.
pub fn backup_path(path: &Path) -> PathBuf {
    beside(path, "bak")
}

/// `<name>.damaged` beside `path`: a damaged file, kept when its `.bak`
/// took its place.
pub fn damaged_path(path: &Path) -> PathBuf {
    beside(path, "damaged")
}

fn beside(path: &Path, ext: &str) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".");
    name.push(ext);
    path.with_file_name(name)
}

/// A file's `schemaVersion`, if it is a JSON object that has one: one of
/// ours, readable or not by this build.
fn schema_version(bytes: &[u8]) -> Option<u64> {
    #[derive(Deserialize)]
    struct Versioned {
        #[serde(rename = "schemaVersion")]
        schema_version: u64,
    }
    serde_json::from_slice::<Versioned>(bytes)
        .ok()
        .map(|v| v.schema_version)
}

/// A forward migration from `from` to `from + 1`, on raw JSON: what changes
/// between the two, as [`migrate`] then sets its `schemaVersion`. A closure
/// when it needs more than its file says.
pub type Migration<'a> = &'a dyn Fn(Value) -> Result<Value, String>;

/// The migration of a version that only gains fields with defaults, or
/// doesn't change.
pub const UNCHANGED: Migration<'static> = &|file| Ok(file);

#[derive(Debug, PartialEq)]
pub enum MigrateError {
    TooNew(u64),
    Invalid(String),
}

/// Run `migrations` until `value` is at `target`, each step's file then
/// at the version after.
pub fn migrate(
    mut value: Value,
    migrations: &[(u64, Migration<'_>)],
    target: u32,
) -> Result<Value, MigrateError> {
    let mut current = value
        .get("schemaVersion")
        .and_then(Value::as_u64)
        .ok_or_else(|| MigrateError::Invalid("missing or non-integer schemaVersion".into()))?;
    if current > target as u64 {
        return Err(MigrateError::TooNew(current));
    }
    while current < target as u64 {
        let (_, step) = migrations
            .iter()
            .find(|(from, _)| *from == current)
            .ok_or_else(|| {
                MigrateError::Invalid(format!("no migration from schemaVersion {current}"))
            })?;
        value = step(value).map_err(MigrateError::Invalid)?;
        let Some(file) = value.as_object_mut() else {
            return Err(MigrateError::Invalid("not a JSON object".into()));
        };
        current += 1;
        file.insert("schemaVersion".into(), current.into());
    }
    Ok(value)
}

/// Parse a versioned file's bytes, migrating older schema versions to `target`.
pub fn parse<T: DeserializeOwned>(
    bytes: &[u8],
    path: &Path,
    migrations: &[(u64, Migration<'_>)],
    target: u32,
) -> Result<T, StoreError> {
    let invalid = |message: String| StoreError::Invalid {
        path: path.to_path_buf(),
        message,
    };
    let value: Value = serde_json::from_slice(bytes).map_err(|e| invalid(e.to_string()))?;
    let value = migrate(value, migrations, target).map_err(|e| match e {
        MigrateError::TooNew(found) => StoreError::TooNew {
            path: path.to_path_buf(),
            found,
            supported: target,
        },
        MigrateError::Invalid(m) => invalid(m),
    })?;
    serde_json::from_value(value).map_err(|e| invalid(e.to_string()))
}

/// Read and parse `path`, migrating older schema versions to `target`;
/// `Ok(None)` when it doesn't exist. A damaged file is read from its `.bak`
/// ([`load`]).
pub fn read<T: DeserializeOwned>(
    path: &Path,
    migrations: &[(u64, Migration<'_>)],
    target: u32,
) -> Result<Option<Loaded<T>>, StoreError> {
    load(path, |bytes, path| parse(bytes, path, migrations, target))
}

/// Read `path` with `parse`; `Ok(None)` when it doesn't exist.
///
/// A file `parse` finds damaged ([`StoreError::Invalid`]) is read from its
/// `.bak` instead, if that one parses: the `.bak` then takes its place and
/// the damaged file is kept as `.damaged`, as far as the folder lets it.
/// Anything else is refused as it is: a file that can't be read, or one of
/// a newer schema version, whose `.bak` is never used in its place.
pub fn load<T>(
    path: &Path,
    parse: impl Fn(&[u8], &Path) -> Result<T, StoreError>,
) -> Result<Option<Loaded<T>>, StoreError> {
    let Some(read) = read_or_bak(path, &parse)? else {
        return Ok(None);
    };
    let Some((damaged, good)) = read.from_bak else {
        return Ok(Some(Loaded {
            value: read.value,
            restored: None,
        }));
    };
    // Best effort: a read-only folder reads from the `.bak` again next time.
    if write_atomic(&damaged_path(path), Overwrite::Replace, |w| {
        w.write_all(&damaged)
    })
    .is_ok()
    {
        let _ = write_atomic(path, Overwrite::Replace, |w| w.write_all(&good));
    }
    Ok(Some(Loaded {
        value: read.value,
        restored: Some(path.to_path_buf()),
    }))
}

/// What [`load`] would read, without writing anything: a damaged file with
/// a good `.bak` reads as its `.bak`, and stays as it is.
pub fn peek<T>(
    path: &Path,
    parse: impl Fn(&[u8], &Path) -> Result<T, StoreError>,
) -> Result<Option<T>, StoreError> {
    Ok(read_or_bak(path, &parse)?.map(|read| read.value))
}

/// A file as read, and when it was damaged, its bytes and its `.bak`'s,
/// which it came from.
struct ReadOrBak<T> {
    value: T,
    from_bak: Option<(Vec<u8>, Vec<u8>)>,
}

fn read_or_bak<T>(
    path: &Path,
    parse: &impl Fn(&[u8], &Path) -> Result<T, StoreError>,
) -> Result<Option<ReadOrBak<T>>, StoreError> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(StoreError::io(path, e)),
    };
    let damage = match parse(&bytes, path) {
        Ok(value) => {
            return Ok(Some(ReadOrBak {
                value,
                from_bak: None,
            }))
        }
        Err(e @ StoreError::Invalid { .. }) => e,
        Err(e) => return Err(e),
    };
    let Ok(good) = std::fs::read(backup_path(path)) else {
        return Err(damage);
    };
    match parse(&good, path) {
        Ok(value) => Ok(Some(ReadOrBak {
            value,
            from_bak: Some((bytes, good)),
        })),
        Err(StoreError::Invalid { .. }) => Err(damage),
        Err(e) => Err(e),
    }
}

/// Pretty-printed JSON with a trailing newline.
pub fn to_json<T: Serialize>(value: &T) -> Vec<u8> {
    let mut v = serde_json::to_vec_pretty(value).expect("state serialises");
    v.push(b'\n');
    v
}

/// Write a versioned file's `bytes` to `path` atomically, creating its
/// folder. The file it replaces is kept as `<name>.bak` when it is one of
/// ours; one of a newer schema version than `bytes` is never replaced
/// ([`StoreError::TooNew`]).
pub fn write_bytes(path: &Path, bytes: &[u8]) -> Result<(), StoreError> {
    std::fs::create_dir_all(path.parent().expect("a file path has a parent"))
        .map_err(|e| StoreError::io(path, e))?;
    match std::fs::read(path) {
        Ok(old) => {
            if let Some(found) = schema_version(&old) {
                let ours = schema_version(bytes).unwrap_or(0);
                if found > ours {
                    return Err(StoreError::TooNew {
                        path: path.to_path_buf(),
                        found,
                        supported: ours as u32,
                    });
                }
                let bak = backup_path(path);
                write_atomic(&bak, Overwrite::Replace, |w| w.write_all(&old))
                    .map_err(|e| StoreError::io(&bak, e))?;
            }
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(StoreError::io(path, e)),
    }
    write_atomic(path, Overwrite::Replace, |w| w.write_all(bytes))
        .map_err(|e| StoreError::io(path, e))
}

/// Write `value` to `path` atomically ([`write_bytes`]).
pub fn write<T: Serialize>(path: &Path, value: &T) -> Result<(), StoreError> {
    write_bytes(path, &to_json(value))
}

pub fn is_read_only(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_newer_and_unversioned_files() {
        let p = Path::new("x.json");
        let newer = br#"{"schemaVersion": 99}"#;
        assert!(matches!(
            parse::<Value>(newer, p, &[], 2),
            Err(StoreError::TooNew {
                found: 99,
                supported: 2,
                ..
            })
        ));
        let missing = br#"{"rolls": []}"#;
        assert!(matches!(
            parse::<Value>(missing, p, &[], 2),
            Err(StoreError::Invalid { .. })
        ));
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
            Ok(v)
        }
        fn v2_to_v3(mut v: Value) -> Result<Value, String> {
            let name = v["roll"]["title"].take();
            v["roll"]["name"] = name;
            v["roll"].as_object_mut().unwrap().remove("title");
            Ok(v)
        }
        let migrations: &[(u64, Migration)] = &[(2, &v2_to_v3), (1, &v1_to_v2)];
        let old: Value = serde_json::from_str(
            r#"{"schemaVersion": 1, "roll": {"title": "r"}, "levels": {"clip": 0.002}}"#,
        )
        .unwrap();
        let new = migrate(old, migrations, 3).unwrap();
        assert_eq!(new["schemaVersion"], 3);
        assert_eq!(new["roll"]["name"], "r");
        assert_eq!(new["levels"]["clipHigh"], 0.002);
        // A gap in the chain is an error, not a silent pass.
        let gap: &[(u64, Migration)] = &[(1, &v1_to_v2)];
        let old: Value = serde_json::from_str(
            r#"{"schemaVersion": 1, "roll": {"title": "r"}, "levels": {"clip": 0.002}}"#,
        )
        .unwrap();
        assert!(matches!(
            migrate(old, gap, 3),
            Err(MigrateError::Invalid(_))
        ));
    }

    #[test]
    fn read_missing_is_none_and_write_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("sub/x.json");
        assert!(read::<Value>(&p, &[], 1).unwrap().is_none());
        write(&p, &serde_json::json!({"schemaVersion": 1, "a": [1, 2]})).unwrap();
        let back: Loaded<Value> = read(&p, &[], 1).unwrap().unwrap();
        assert_eq!(
            (back.value["a"][1].as_u64(), back.restored),
            (Some(2), None)
        );
        assert!(std::fs::read_to_string(&p).unwrap().ends_with("}\n"));
    }

    fn file(n: u64) -> Value {
        serde_json::json!({"schemaVersion": 1, "n": n})
    }

    /// A peek reads what a load would, and writes nothing (#228).
    #[test]
    fn a_peek_reads_a_damaged_file_from_its_bak_and_leaves_both() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("x.json");
        write(&p, &file(1)).unwrap();
        write(&p, &file(2)).unwrap();
        std::fs::write(&p, b"{\"schemaVersion\": 1, \"n").unwrap();
        let parse = |bytes: &[u8], path: &Path| parse::<Value>(bytes, path, &[], 1);
        assert_eq!(peek(&p, parse).unwrap().unwrap()["n"], 1, "the .bak");
        assert_eq!(
            std::fs::read(&p).unwrap(),
            b"{\"schemaVersion\": 1, \"n",
            "left as it is"
        );
        assert!(!damaged_path(&p).exists());
        std::fs::write(backup_path(&p), b"").unwrap();
        assert!(matches!(peek(&p, parse), Err(StoreError::Invalid { .. })));
        assert!(peek(&dir.path().join("none.json"), parse)
            .unwrap()
            .is_none());
    }

    #[test]
    fn a_write_keeps_the_file_it_replaces_as_bak() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("x.json");
        write(&p, &file(1)).unwrap();
        assert!(!backup_path(&p).exists(), "nothing replaced yet");
        write(&p, &file(2)).unwrap();
        write(&p, &file(3)).unwrap();
        let bak: Value = serde_json::from_slice(&std::fs::read(backup_path(&p)).unwrap()).unwrap();
        assert_eq!(bak["n"], 2, "the one replaced last");
        assert_eq!(backup_path(&p), dir.path().join("x.json.bak"));
    }

    #[test]
    fn a_damaged_file_is_replaced_but_never_kept_as_bak() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("x.json");
        write(&p, &file(1)).unwrap();
        write(&p, &file(2)).unwrap();
        std::fs::write(&p, b"{\"schemaVersion\": 1, \"n\": ").unwrap();
        write(&p, &file(3)).unwrap();
        let bak: Value = serde_json::from_slice(&std::fs::read(backup_path(&p)).unwrap()).unwrap();
        assert_eq!(bak["n"], 1, "the last good copy stays");
    }

    #[test]
    fn a_newer_file_is_never_written_over() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("x.json");
        let newer = br#"{"schemaVersion": 7, "from": "a newer build"}"#;
        std::fs::write(&p, newer).unwrap();
        assert!(matches!(
            write(&p, &file(1)),
            Err(StoreError::TooNew {
                found: 7,
                supported: 1,
                ..
            })
        ));
        assert_eq!(std::fs::read(&p).unwrap(), newer);
        assert!(!backup_path(&p).exists());
    }

    #[test]
    fn a_damaged_file_is_read_from_its_bak_which_takes_its_place() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("x.json");
        write(&p, &file(1)).unwrap();
        write(&p, &file(2)).unwrap();
        let damaged = b"{\"schemaVersion\": 1, \"n\": 2".to_vec();
        std::fs::write(&p, &damaged).unwrap();
        let back: Loaded<Value> = read(&p, &[], 1).unwrap().unwrap();
        assert_eq!(
            (back.value["n"].as_u64(), back.restored.as_deref()),
            (Some(1), Some(p.as_path()))
        );
        assert_eq!(
            std::fs::read(damaged_path(&p)).unwrap(),
            damaged,
            "kept, to look at"
        );
        let now: Loaded<Value> = read(&p, &[], 1).unwrap().unwrap();
        assert_eq!(
            (now.value["n"].as_u64(), now.restored),
            (Some(1), None),
            "repaired"
        );
    }

    #[test]
    fn a_damaged_file_without_a_good_bak_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("x.json");
        std::fs::write(&p, b"not json").unwrap();
        assert!(matches!(
            read::<Value>(&p, &[], 1),
            Err(StoreError::Invalid { .. })
        ));
        std::fs::write(backup_path(&p), b"not json either").unwrap();
        assert!(matches!(
            read::<Value>(&p, &[], 1),
            Err(StoreError::Invalid { .. })
        ));
        assert_eq!(std::fs::read(&p).unwrap(), b"not json", "left as it was");
        // A newer file's .bak never stands in for it, and a newer .bak is newer.
        std::fs::write(&p, br#"{"schemaVersion": 2}"#).unwrap();
        write_atomic(&backup_path(&p), Overwrite::Replace, |w| {
            w.write_all(&serde_json::to_vec(&file(1)).unwrap())
        })
        .unwrap();
        assert!(matches!(
            read::<Value>(&p, &[], 1),
            Err(StoreError::TooNew { found: 2, .. })
        ));
        std::fs::write(&p, b"not json").unwrap();
        std::fs::write(backup_path(&p), br#"{"schemaVersion": 2}"#).unwrap();
        assert!(matches!(
            read::<Value>(&p, &[], 1),
            Err(StoreError::TooNew { found: 2, .. })
        ));
    }
}
