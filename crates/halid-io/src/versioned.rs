//! Versioned JSON files (FR-DATA-05): one the app can't read is never written over (NFR-REL-02).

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
    Io {
        path: PathBuf,
        source: io::Error,
    },
    #[error("{path}: invalid file: {message}")]
    Invalid {
        path: PathBuf,
        message: String,
    },
    #[error("{path}: schemaVersion {found} is newer than this build supports ({supported})")]
    TooNew {
        path: PathBuf,
        found: u64,
        supported: u32,
    },
    #[error("{path}: the folder is read-only")]
    ReadOnly {
        path: PathBuf,
    },
    /// Its state is never written to a folder made in its place (FR-LIB-11).
    #[error("{path}: the folder is gone")]
    Missing {
        path: PathBuf,
    },
    /// It isn't this scan's folder any more, and the other's isn't written over (FR-LIB-11).
    #[error("{path}: the folder holds {}", holding(.found))]
    NotThisScan {
        path: PathBuf,
        /// The scan whose state it holds; none when it holds other RAW files and no state.
        found: Option<ScanId>,
    },
    /// Changed since the caller last read or wrote it, by another computer or another program: never written over.
    #[error("{path}: changed since it was last read")]
    ChangedElsewhere {
        path: PathBuf,
        found: Fingerprint,
    },
    /// Another copy of Halid holds the data directory: they'd write over each other.
    #[error("{path}: another copy of Halid has this library open")]
    InUse {
        path: PathBuf,
    },
}

/// A file's content, as a hash: compared only within one run of the app, so std's hasher does.
pub type Fingerprint = u64;

pub fn fingerprint(bytes: &[u8]) -> Fingerprint {
    use std::hash::{DefaultHasher, Hasher};
    let mut h = DefaultHasher::new();
    h.write(bytes);
    h.finish()
}

fn holding(found: &Option<ScanId>) -> String {
    match found {
        Some(scan) => format!("scan {scan}'s state"),
        None => "other RAW files and no saved state".into(),
    }
}

impl StoreError {
    pub fn io(path: &Path, source: io::Error) -> Self {
        StoreError::Io {
            path: path.to_path_buf(),
            source,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Loaded<T> {
    pub value: T,
    /// The damaged file, when this came from its `.bak`: what the user is told (NFR-REL-02).
    pub restored: Option<PathBuf>,
    /// The file as it is on disk now.
    pub fingerprint: Fingerprint,
}

impl<T> Loaded<T> {
    pub fn map<U>(self, f: impl FnOnce(T) -> U) -> Loaded<U> {
        Loaded {
            value: f(self.value),
            restored: self.restored,
            fingerprint: self.fingerprint,
        }
    }
}

/// The file its last write replaced.
pub fn backup_path(path: &Path) -> PathBuf {
    beside(path, "bak")
}

/// A damaged file, kept when its `.bak` took its place.
pub fn damaged_path(path: &Path) -> PathBuf {
    beside(path, "damaged")
}

fn beside(path: &Path, ext: &str) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".");
    name.push(ext);
    path.with_file_name(name)
}

/// One of ours, readable or not by this build.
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

/// From `from` to `from + 1` on raw JSON; [`migrate`] then sets the `schemaVersion`.
pub type Migration<'a> = &'a dyn Fn(Value) -> Result<Value, String>;

/// For a version that only gains fields with defaults.
pub const UNCHANGED: Migration<'static> = &|file| Ok(file);

#[derive(Debug, PartialEq)]
pub enum MigrateError {
    TooNew(u64),
    Invalid(String),
}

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

/// `Ok(None)` when it doesn't exist; a damaged file is read from its `.bak` ([`load`]).
pub fn read<T: DeserializeOwned>(
    path: &Path,
    migrations: &[(u64, Migration<'_>)],
    target: u32,
) -> Result<Option<Loaded<T>>, StoreError> {
    load(path, |bytes, path| parse(bytes, path, migrations, target))
}

/// A damaged file gives way to a `.bak` that parses, kept as `.damaged`; a newer one never does.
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
            fingerprint: read.fingerprint,
        }));
    };
    // Best effort: a read-only folder reads from the `.bak` again next time.
    let put_back = write_atomic(&damaged_path(path), Overwrite::Replace, |w| {
        w.write_all(&damaged)
    })
    .is_ok()
        && write_atomic(path, Overwrite::Replace, |w| w.write_all(&good)).is_ok();
    Ok(Some(Loaded {
        value: read.value,
        restored: Some(path.to_path_buf()),
        fingerprint: fingerprint(if put_back { &good } else { &damaged }),
    }))
}

/// What [`load`] would read, writing nothing.
pub fn peek<T>(
    path: &Path,
    parse: impl Fn(&[u8], &Path) -> Result<T, StoreError>,
) -> Result<Option<T>, StoreError> {
    Ok(read_or_bak(path, &parse)?.map(|read| read.value))
}

/// When damaged, its bytes and its `.bak`'s, which it came from.
struct ReadOrBak<T> {
    value: T,
    /// The bytes read from the file itself.
    fingerprint: Fingerprint,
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
                fingerprint: fingerprint(&bytes),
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
            fingerprint: fingerprint(&bytes),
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

/// Keeps the file it replaces as `<name>.bak`; never replaces a newer one ([`StoreError::TooNew`]).
pub fn write_bytes(path: &Path, bytes: &[u8]) -> Result<(), StoreError> {
    write_over(path, bytes, None).map(|_| ())
}

/// [`write_bytes`], over the file only if it's still the one `base` fingerprints; none when there was none.
pub fn write_over(
    path: &Path,
    bytes: &[u8],
    base: Option<Fingerprint>,
) -> Result<Fingerprint, StoreError> {
    std::fs::create_dir_all(path.parent().expect("a file path has a parent"))
        .map_err(|e| StoreError::io(path, e))?;
    match std::fs::read(path) {
        Ok(old) => {
            let version = schema_version(&old);
            if let Some(found) = version {
                let ours = schema_version(bytes).unwrap_or(0);
                if found > ours {
                    return Err(StoreError::TooNew {
                        path: path.to_path_buf(),
                        found,
                        supported: ours as u32,
                    });
                }
            }
            let found = fingerprint(&old);
            if base.is_some_and(|base| base != found) {
                return Err(StoreError::ChangedElsewhere {
                    path: path.to_path_buf(),
                    found,
                });
            }
            if version.is_some() {
                let bak = backup_path(path);
                write_atomic(&bak, Overwrite::Replace, |w| w.write_all(&old))
                    .map_err(|e| StoreError::io(&bak, e))?;
            }
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(StoreError::io(path, e)),
    }
    write_atomic(path, Overwrite::Replace, |w| w.write_all(bytes))
        .map_err(|e| StoreError::io(path, e))?;
    Ok(fingerprint(bytes))
}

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
        // A made-up history: v1 stored `clip` as one number, v2 split it, v3 renamed a key.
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
