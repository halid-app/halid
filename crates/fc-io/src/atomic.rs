//! Atomic file writes: write a temporary file in the target directory,
//! flush it to disk, then rename it into place (FR-DATA-03, §9.5).

use std::io::{self, Write};
use std::path::Path;

/// What to do when the destination already exists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Overwrite {
    /// Replace it atomically (roll state).
    Replace,
    /// Fail with `AlreadyExists` (exports: FR-EXP-04 never overwrites
    /// silently).
    Refuse,
}

/// Write `path` atomically with the bytes produced by `write`. The writer is
/// buffered and seekable (TIFF encoding seeks back to patch offsets).
pub fn write_atomic(path: &Path, overwrite: Overwrite, write: impl FnOnce(&mut io::BufWriter<&std::fs::File>) -> io::Result<()>) -> io::Result<()> {
    let dir = match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    if overwrite == Overwrite::Refuse && path.exists() {
        return Err(io::Error::new(io::ErrorKind::AlreadyExists, format!("{} already exists", path.display())));
    }
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let prefix = format!(".{name}.");
    let mut builder = tempfile::Builder::new();
    builder.prefix(&prefix).suffix(".tmp");
    // A temporary file is only for its owner (0600); the file it becomes is
    // made like any new file (0666, less the umask), so an export can be
    // shared, printed or served like any other.
    #[cfg(unix)]
    builder.permissions(std::os::unix::fs::PermissionsExt::from_mode(0o666));
    let tmp = builder.tempfile_in(dir)?;
    {
        let mut buf = io::BufWriter::with_capacity(1 << 20, tmp.as_file());
        write(&mut buf)?;
        buf.flush()?;
    }
    tmp.as_file().sync_all()?;
    match overwrite {
        Overwrite::Replace => {
            tmp.persist(path).map_err(|e| e.error)?;
        }
        Overwrite::Refuse => {
            // Atomic check-and-create: fails if something appeared meanwhile.
            tmp.persist_noclobber(path).map_err(|e| e.error)?;
        }
    }
    sync_dir(dir);
    Ok(())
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
        let names: Vec<_> = std::fs::read_dir(dir.path()).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(names.len(), 1, "{names:?}");
    }

    /// Written atomically, a file gets the permissions a file created in
    /// place would, not the temporary file's owner-only ones.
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
