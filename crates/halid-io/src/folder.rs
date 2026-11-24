//! A scan folder's RAW files (FR-IMP-01, -02): what the CLI converts and
//! the app imports.

use std::path::{Path, PathBuf};

use rayon::prelude::*;

pub use halid_core::model::RAW_EXTENSIONS;

pub fn is_raw(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| RAW_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
}

/// RAW files in `dir`, one frame per file, sorted by file name
/// (case-insensitive). `exclude` (e.g. a flat-field frame stored inside the
/// roll folder) is left out.
///
/// SPEC: FR-IMP-01's capture-time fallback, for a camera's file counter
/// that wrapped during the roll, needs the files' metadata: the core
/// applies it (`halid_state::folder`).
pub fn list_raw_files(dir: &Path, exclude: Option<&Path>) -> std::io::Result<Vec<PathBuf>> {
    let exclude = exclude.and_then(|p| p.canonicalize().ok());
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_file() && is_raw(p))
        .filter(|p| {
            !p.file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with('.'))
        })
        .filter(|p| {
            exclude
                .as_ref()
                .is_none_or(|x| p.canonicalize().ok().as_ref() != Some(x))
        })
        .collect();
    files.sort_by_key(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()));
    Ok(files)
}

/// The folders in `dir`, each with how many RAW files it holds, counted
/// as [`list_raw_files`] lists them but from the folders' entries alone:
/// no file is opened, and a symbolic link only when it is one. Hidden
/// folders too: what to show of them is the core's to decide. The folders
/// are listed side by side: on a network share each is a round trip.
pub fn folders_in(dir: &Path) -> std::io::Result<Vec<(PathBuf, usize)>> {
    let is_file = |e: &std::fs::DirEntry| {
        e.file_type()
            .is_ok_and(|t| t.is_file() || (t.is_symlink() && e.path().is_file()))
    };
    let is_dir = |e: &std::fs::DirEntry| {
        e.file_type()
            .is_ok_and(|t| t.is_dir() || (t.is_symlink() && e.path().is_dir()))
    };
    let raws = |folder: &Path| {
        let Ok(entries) = std::fs::read_dir(folder) else {
            return 0;
        };
        entries
            .filter_map(Result::ok)
            .filter(|e| {
                !e.file_name().to_string_lossy().starts_with('.') && is_raw(&e.path()) && is_file(e)
            })
            .count()
    };
    let folders: Vec<PathBuf> = std::fs::read_dir(dir)?
        .filter_map(Result::ok)
        .filter(is_dir)
        .map(|e| e.path())
        .collect();
    Ok(folders
        .into_par_iter()
        .map(|folder| {
            let n = raws(&folder);
            (folder, n)
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_sorted_raws_and_skips_others() {
        let d = tempfile::tempdir().unwrap();
        for name in [
            "DSC_0010.NEF",
            "dsc_0002.nef",
            "notes.txt",
            "flat.NEF",
            "DSC_0001.NEF",
            ".hidden.NEF",
        ] {
            std::fs::write(d.path().join(name), b"x").unwrap();
        }
        std::fs::create_dir(d.path().join("sub.NEF")).unwrap();
        let flat = d.path().join("flat.NEF");
        let files = list_raw_files(d.path(), Some(&flat)).unwrap();
        let names: Vec<_> = files
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["DSC_0001.NEF", "dsc_0002.nef", "DSC_0010.NEF"]);
    }

    #[test]
    fn counts_each_folders_raws_as_they_are_listed() {
        let d = tempfile::tempdir().unwrap();
        for (folder, files) in [
            (
                "roll 12",
                &["DSC_0001.NEF", "dsc_0002.nef", "notes.txt", ".hidden.NEF"][..],
            ),
            ("export", &["a.tif"][..]),
            (".halid", &[][..]),
        ] {
            std::fs::create_dir(d.path().join(folder)).unwrap();
            for f in files {
                std::fs::write(d.path().join(folder).join(f), b"x").unwrap();
            }
        }
        std::fs::create_dir(d.path().join("roll 12/sub.NEF")).unwrap();
        std::fs::write(d.path().join("loose.NEF"), b"x").unwrap();
        let mut found: Vec<(String, usize)> = folders_in(d.path())
            .unwrap()
            .into_iter()
            .map(|(p, n)| (p.file_name().unwrap().to_string_lossy().into_owned(), n))
            .collect();
        found.sort();
        assert_eq!(
            found,
            [
                (".halid".to_owned(), 0),
                ("export".to_owned(), 0),
                (
                    "roll 12".to_owned(),
                    list_raw_files(&d.path().join("roll 12"), None)
                        .unwrap()
                        .len()
                )
            ]
        );
        assert_eq!(found[2].1, 2);
    }
}
