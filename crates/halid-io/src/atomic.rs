//! Atomic writes: a temp file beside the target, flushed, then renamed (FR-DATA-03).

use std::io::{self, Write};
use std::path::{Path, PathBuf};

use halid_core::model::IfExists;
use tempfile::{NamedTempFile, PersistError};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Overwrite {
    Replace,
    /// Fails with `AlreadyExists`: FR-EXP-04 never overwrites silently.
    Refuse,
}

/// Seekable: TIFF encoding seeks back to patch offsets.
pub type Writer<'a> = io::BufWriter<&'a std::fs::File>;

fn folder_of(path: &Path) -> &Path {
    match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    }
}

/// Beside `path`, in full and on disk; dropped, it's removed.
fn written(
    path: &Path,
    write: impl FnOnce(&mut Writer) -> io::Result<()>,
) -> io::Result<NamedTempFile> {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let prefix = format!(".{name}.");
    let mut builder = tempfile::Builder::new();
    builder.prefix(&prefix).suffix(".tmp");
    // The temp file is owner-only (0600); the file it becomes is made like any new one.
    #[cfg(unix)]
    builder.permissions(std::os::unix::fs::PermissionsExt::from_mode(0o666));
    let tmp = builder.tempfile_in(folder_of(path))?;
    {
        let mut buf = io::BufWriter::with_capacity(1 << 20, tmp.as_file());
        write(&mut buf)?;
        buf.flush()?;
    }
    tmp.as_file().sync_all()?;
    Ok(tmp)
}

pub fn write_atomic(
    path: &Path,
    overwrite: Overwrite,
    write: impl FnOnce(&mut Writer) -> io::Result<()>,
) -> io::Result<()> {
    let dir = folder_of(path);
    if overwrite == Overwrite::Refuse && path.exists() {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            format!("{} already exists", path.display()),
        ));
    }
    let tmp = written(path, write)?;
    match overwrite {
        Overwrite::Replace => replace(tmp, path)?,
        Overwrite::Refuse => {
            // Atomic check-and-create: fails if something appeared meanwhile.
            persist_new(tmp, path).map_err(|e| e.error)?;
        }
    }
    sync_dir(dir);
    Ok(())
}

/// Never over another file silently (FR-EXP-04).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Placed {
    Written(PathBuf),
    /// The new one at the next free `_2`, `_3`.
    KeptBoth(PathBuf),
    Replaced(PathBuf),
    /// Nothing was written.
    Skipped(PathBuf),
}

/// `path` with `_n` before its extension: `a/dsc_0001_2.tif`.
pub fn numbered(path: &Path, n: u32) -> PathBuf {
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let name = match path.extension() {
        Some(ext) => format!("{stem}_{n}.{}", ext.to_string_lossy()),
        None => format!("{stem}_{n}"),
    };
    path.with_file_name(name)
}

/// Decided at the rename itself, so nothing can appear between a check and the write.
pub fn write_new(
    path: &Path,
    if_exists: IfExists,
    write: impl FnOnce(&mut Writer) -> io::Result<()>,
) -> io::Result<Placed> {
    if if_exists == IfExists::Skip && path.exists() {
        return Ok(Placed::Skipped(path.to_owned()));
    }
    let mut tmp = written(path, write)?;
    let placed = match if_exists {
        IfExists::Replace => {
            let there = path.exists();
            replace(tmp, path)?;
            if there {
                Placed::Replaced(path.to_owned())
            } else {
                Placed::Written(path.to_owned())
            }
        }
        IfExists::Skip => match persist_new(tmp, path) {
            Ok(_) => Placed::Written(path.to_owned()),
            Err(e) if e.error.kind() == io::ErrorKind::AlreadyExists => {
                Placed::Skipped(path.to_owned())
            }
            Err(e) => return Err(e.error),
        },
        IfExists::KeepBoth => {
            let mut target = path.to_owned();
            let mut n = 1;
            loop {
                match persist_new(tmp, &target) {
                    Ok(_) if n == 1 => break Placed::Written(target),
                    Ok(_) => break Placed::KeptBoth(target),
                    Err(e) if e.error.kind() == io::ErrorKind::AlreadyExists => {
                        tmp = e.file;
                        n += 1;
                        target = numbered(path, n);
                    }
                    Err(e) => return Err(e.error),
                }
            }
        }
    };
    sync_dir(folder_of(path));
    Ok(placed)
}

#[cfg(not(windows))]
fn replace(tmp: NamedTempFile, target: &Path) -> io::Result<()> {
    tmp.persist(target).map(drop).map_err(|e| e.error)
}

/// Windows refuses a rename over a file another program holds open, an indexer or a virus scanner, for a
/// moment: tried again, so it isn't taken for a read-only folder.
#[cfg(windows)]
fn replace(mut tmp: NamedTempFile, target: &Path) -> io::Result<()> {
    use std::time::{Duration, Instant};
    const ERROR_SHARING_VIOLATION: i32 = 32;
    let until = Instant::now() + Duration::from_secs(2);
    loop {
        match tmp.persist(target) {
            Ok(_) => return Ok(()),
            Err(e)
                if (e.error.kind() == io::ErrorKind::PermissionDenied
                    || e.error.raw_os_error() == Some(ERROR_SHARING_VIOLATION))
                    && Instant::now() < until =>
            {
                tmp = e.file;
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(e) => return Err(e.error),
        }
    }
}

/// On exFAT, without an exclusive rename, the name is claimed first: a crash leaves it empty.
fn persist_new(tmp: NamedTempFile, target: &Path) -> Result<(), PersistError> {
    let e = match tmp.persist_noclobber(target) {
        Ok(_) => return Ok(()),
        Err(e) if e.error.kind() == io::ErrorKind::AlreadyExists => return Err(e),
        Err(e) => e,
    };
    if let Err(error) = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(target)
    {
        return Err(PersistError {
            error,
            file: e.file,
        });
    }
    e.file.persist(target).map(drop).inspect_err(|_| {
        let _ = std::fs::remove_file(target);
    })
}

#[cfg(unix)]
fn sync_dir(dir: &Path) {
    if let Ok(f) = std::fs::File::open(dir) {
        let _ = f.sync_all();
    }
}

#[cfg(not(unix))]
fn sync_dir(_dir: &Path) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn a_file_another_program_holds_for_a_moment_is_still_replaced() {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_SHARE_READ: u32 = 1;
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("a.json");
        std::fs::write(&p, b"one").unwrap();
        // As a virus scanner reads it: no one may rename over it meanwhile.
        let held = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .open(&p)
            .unwrap();
        let free = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(300));
            drop(held);
        });
        write_atomic(&p, Overwrite::Replace, |w| w.write_all(b"two")).unwrap();
        free.join().unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), b"two");
    }

    #[test]
    fn replace_and_refuse() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("a.txt");
        write_atomic(&p, Overwrite::Replace, |w| w.write_all(b"one")).unwrap();
        write_atomic(&p, Overwrite::Replace, |w| w.write_all(b"two")).unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), b"two");
        let err = write_atomic(&p, Overwrite::Refuse, |w| w.write_all(b"three")).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read(&p).unwrap(), b"two");
        // No temporary files are left behind.
        let names: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names.len(), 1, "{names:?}");
    }

    #[test]
    fn a_new_file_never_goes_over_another_silently() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("dsc_0001.tif");
        let w = |text: &'static [u8]| move |out: &mut Writer| out.write_all(text);
        assert_eq!(
            write_new(&p, IfExists::KeepBoth, w(b"one")).unwrap(),
            Placed::Written(p.clone())
        );
        let second = dir.path().join("dsc_0001_2.tif");
        assert_eq!(
            write_new(&p, IfExists::KeepBoth, w(b"two")).unwrap(),
            Placed::KeptBoth(second.clone())
        );
        assert_eq!(
            write_new(&p, IfExists::KeepBoth, w(b"three")).unwrap(),
            Placed::KeptBoth(dir.path().join("dsc_0001_3.tif"))
        );
        assert_eq!(std::fs::read(&second).unwrap(), b"two");
        let wrote = std::cell::Cell::new(false);
        let skipped = write_new(&p, IfExists::Skip, |out| {
            wrote.set(true);
            out.write_all(b"four")
        });
        assert_eq!(
            (skipped.unwrap(), wrote.get()),
            (Placed::Skipped(p.clone()), false),
            "nothing written"
        );
        assert_eq!(
            write_new(&p, IfExists::Replace, w(b"five")).unwrap(),
            Placed::Replaced(p.clone())
        );
        assert_eq!(std::fs::read(&p).unwrap(), b"five");
        assert_eq!(
            write_new(&dir.path().join("x.tif"), IfExists::Replace, w(b"x")).unwrap(),
            Placed::Written(dir.path().join("x.tif"))
        );
        // A failed write leaves nothing: no file, no temporary file.
        let failed = write_new(&dir.path().join("y.tif"), IfExists::KeepBoth, |_| {
            Err(io::Error::from(io::ErrorKind::Interrupted))
        });
        assert!(failed.is_err() && !dir.path().join("y.tif").exists());
        let names: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert!(names.iter().all(|n| !n.ends_with(".tmp")), "{names:?}");
        assert_eq!(numbered(Path::new("a/b.tif"), 4), Path::new("a/b_4.tif"));
    }

    /// exFAT (a drive shared with a PC) has no exclusive rename; skipped without a disk image.
    #[cfg(target_os = "macos")]
    #[test]
    fn a_new_file_never_goes_over_another_on_exfat() {
        use std::process::Command;
        let dir = tempfile::tempdir().unwrap();
        let (image, mount) = (dir.path().join("exfat.dmg"), dir.path().join("mnt"));
        std::fs::create_dir(&mount).unwrap();
        let ran = |c: &mut Command| c.output().is_ok_and(|o| o.status.success());
        let hdiutil = || Command::new("hdiutil");
        if !(ran(hdiutil()
            .args(["create", "-quiet", "-size", "8m", "-fs", "ExFAT"])
            .arg(&image))
            && ran(hdiutil()
                .args(["attach", "-quiet", "-nobrowse", "-mountpoint"])
                .arg(&mount)
                .arg(&image)))
        {
            eprintln!("skipped: no exFAT disk image here");
            return;
        }
        struct Detach(PathBuf);
        impl Drop for Detach {
            fn drop(&mut self) {
                let _ = Command::new("hdiutil")
                    .args(["detach", "-quiet", "-force"])
                    .arg(&self.0)
                    .output();
            }
        }
        let _detach = Detach(mount.clone());

        let p = mount.join("dsc_0001.tif");
        let w = |text: &'static [u8]| move |out: &mut Writer| out.write_all(text);
        assert_eq!(
            write_new(&p, IfExists::KeepBoth, w(b"one")).unwrap(),
            Placed::Written(p.clone())
        );
        let second = mount.join("dsc_0001_2.tif");
        assert_eq!(
            write_new(&p, IfExists::KeepBoth, w(b"two")).unwrap(),
            Placed::KeptBoth(second.clone())
        );
        assert_eq!(
            write_new(&p, IfExists::Skip, w(b"three")).unwrap(),
            Placed::Skipped(p.clone())
        );
        let refused = write_atomic(&p, Overwrite::Refuse, |w| w.write_all(b"four"));
        assert_eq!(refused.unwrap_err().kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(
            (std::fs::read(&p).unwrap(), std::fs::read(&second).unwrap()),
            (b"one".to_vec(), b"two".to_vec())
        );
        let new = mount.join("new.tif");
        write_atomic(&new, Overwrite::Refuse, |w| w.write_all(b"five")).unwrap();
        assert_eq!(std::fs::read(&new).unwrap(), b"five");
        let names: Vec<_> = std::fs::read_dir(&mount)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert!(names.iter().all(|n| !n.ends_with(".tmp")), "{names:?}");
    }

    /// Not the temporary file's owner-only permissions.
    #[cfg(unix)]
    #[test]
    fn a_written_file_gets_the_usual_permissions() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        let plain = dir.path().join("plain");
        std::fs::write(&plain, b"x").unwrap();
        let atomic = dir.path().join("atomic");
        write_atomic(&atomic, Overwrite::Refuse, |w| w.write_all(b"x")).unwrap();
        assert_eq!(mode(&atomic), mode(&plain));
        assert_ne!(mode(&atomic), 0o600, "not the temporary file's mode");
    }

    #[test]
    fn failed_write_leaves_destination_untouched() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("b.txt");
        write_atomic(&p, Overwrite::Replace, |w| w.write_all(b"good")).unwrap();
        let r = write_atomic(&p, Overwrite::Replace, |w| {
            w.write_all(b"partial")?;
            Err(io::Error::other("simulated crash"))
        });
        assert!(r.is_err());
        assert_eq!(std::fs::read(&p).unwrap(), b"good");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}
