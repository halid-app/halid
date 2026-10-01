//! A scan folder's RAW files (FR-IMP-01, -02): what the CLI converts and
//! the app imports.

use std::path::{Path, PathBuf};

/// RAW extensions from FR-IMP-02 (plus NRW, Nikon's compact-camera NEF).
pub const RAW_EXTENSIONS: &[&str] = &["cr2", "cr3", "nef", "nrw", "arw", "raf", "orf", "rw2", "pef", "dng"];

pub fn is_raw(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| RAW_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
}

/// RAW files in `dir`, one frame per file, sorted by file name
/// (case-insensitive). `exclude` (e.g. a flat-field frame stored inside the
/// roll folder) is left out.
///
/// SPEC: FR-IMP-01 uses capture time as a fallback sort key. File names in
/// one folder are unique, so M0 sorts by name only; capture-time ordering
/// arrives with the import UI (M1).
pub fn list_raw_files(dir: &Path, exclude: Option<&Path>) -> std::io::Result<Vec<PathBuf>> {
    let exclude = exclude.and_then(|p| p.canonicalize().ok());
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_file() && is_raw(p))
        .filter(|p| !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.')))
        .filter(|p| exclude.as_ref().is_none_or(|x| p.canonicalize().ok().as_ref() != Some(x)))
        .collect();
    files.sort_by_key(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()));
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_sorted_raws_and_skips_others() {
        let d = tempfile::tempdir().unwrap();
        for name in ["DSC_0010.NEF", "dsc_0002.nef", "notes.txt", "flat.NEF", "DSC_0001.NEF", ".hidden.NEF"] {
            std::fs::write(d.path().join(name), b"x").unwrap();
        }
        std::fs::create_dir(d.path().join("sub.NEF")).unwrap();
        let flat = d.path().join("flat.NEF");
        let files = list_raw_files(d.path(), Some(&flat)).unwrap();
        let names: Vec<_> = files.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(names, ["DSC_0001.NEF", "dsc_0002.nef", "DSC_0010.NEF"]);
    }
}
