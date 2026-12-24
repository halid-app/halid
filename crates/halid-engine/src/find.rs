//! Every scan folder under one (FR-LIB-15), read without changing anything.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use halid_io::scan_store::{OLD_STATE_DIR, STATE_DIR};
use halid_state::SettingsFound;

use crate::budget::on_threads;
use crate::files::{self, Dirs};

/// Often enough to show it moving, seldom enough not to flood the UI with batches.
const PROGRESS_EVERY: Duration = Duration::from_millis(100);

struct Looked {
    folders: Vec<PathBuf>,
    found: Option<SettingsFound>,
}

/// Level by level, each level's folders side by side: on a share each look is a round trip (§9.3).
/// None once `wanted` says it's no longer wanted; `progress` gets the folders looked in and those found.
pub fn walk(
    dirs: &Dirs,
    root: &Path,
    wanted: &(dyn Fn() -> bool + Sync),
    progress: &(dyn Fn(u32, u32) + Sync),
) -> Option<(u32, Vec<SettingsFound>)> {
    let (looked, found_n) = (AtomicU32::new(0), AtomicU32::new(0));
    let last = Mutex::new(Instant::now());
    let mut level = vec![root.to_path_buf()];
    let mut found = Vec::new();
    while !level.is_empty() {
        let results = on_threads(&level, |folder| {
            let here = wanted().then(|| look_in(dirs, folder))?;
            let n = looked.fetch_add(1, Ordering::SeqCst) + 1;
            let f = found_n.fetch_add(u32::from(here.found.is_some()), Ordering::SeqCst)
                + u32::from(here.found.is_some());
            let mut last = last.lock().unwrap();
            if last.elapsed() >= PROGRESS_EVERY {
                *last = Instant::now();
                progress(n, f);
            }
            Some(here)
        });
        let mut next = Vec::new();
        for here in results {
            let here = here?;
            found.extend(here.found);
            next.extend(here.folders);
        }
        level = next;
    }
    Some((looked.into_inner(), found))
}

/// Its folders to look in next, and its settings: one listing, and a read when it has some.
fn look_in(dirs: &Dirs, folder: &Path) -> Looked {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Looked {
            folders: Vec::new(),
            found: None,
        };
    };
    let (mut folders, mut has_state, mut has_raws) = (Vec::new(), false, false);
    for e in entries.filter_map(Result::ok) {
        // A link isn't followed: it may lead out of the tree, or round in a loop.
        let Ok(kind) = e.file_type() else { continue };
        let name = e.file_name();
        if kind.is_dir() {
            if name == STATE_DIR || name == OLD_STATE_DIR {
                has_state = true;
            } else if !name.to_string_lossy().starts_with('.') {
                folders.push(e.path());
            }
        } else if kind.is_file() && halid_io::folder::is_raw(&e.path()) {
            has_raws = true;
        }
    }
    folders.sort();
    // A read-only folder's settings are kept in the data directory (FR-DATA-02).
    let kept_aside = || dirs.scan_fallback(folder).is_some_and(|d| d.is_dir());
    let found = (has_state || (has_raws && kept_aside()))
        .then(|| files::peek_found(dirs, folder))
        .flatten();
    Looked { folders, found }
}

#[cfg(test)]
mod tests {
    use super::*;
    use halid_core::model::{RollMeta, Scan, ScanFile};
    use halid_io::ScanStore;
    use halid_state::{FolderSettings, SavedIds};

    fn scan(folder: &Path, roll: &str, id: &str) {
        std::fs::create_dir_all(folder).unwrap();
        std::fs::write(folder.join("DSC_0001.NEF"), b"raw").unwrap();
        let file = ScanFile::new(
            Scan::new(id.into(), &["DSC_0001.NEF".to_string()]),
            RollMeta::new(roll.into(), "HP5"),
        );
        ScanStore::new(folder, None).save_scan(&file).unwrap();
    }

    fn found(root: &Path, dirs: &Dirs) -> (u32, Vec<SettingsFound>) {
        walk(dirs, root, &|| true, &|_, _| {}).unwrap()
    }

    /// At any depth, links not followed, nothing written (FR-LIB-15, NFR-REL-02).
    #[test]
    fn every_folder_with_settings_is_found_at_any_depth() {
        let tmp = tempfile::tempdir().unwrap();
        let dirs = Dirs::under(&tmp.path().join("app"));
        let root = tmp.path().join("nas");
        scan(&root.join("2026/hp5"), "r-000000000001", "s-000000000001");
        scan(
            &root.join("2026/hp5/rescan"),
            "r-000000000001",
            "s-000000000002",
        );
        scan(
            &root.join("a/b/c/d/portra"),
            "r-000000000003",
            "s-000000000003",
        );
        std::fs::create_dir_all(root.join("raw only")).unwrap();
        std::fs::write(root.join("raw only/DSC_0001.NEF"), b"raw").unwrap();
        scan(&root.join(".hidden/x"), "r-000000000004", "s-000000000004");
        let broken = root.join("broken");
        std::fs::create_dir_all(broken.join(".halid")).unwrap();
        std::fs::write(broken.join(".halid/scan.json"), b"{").unwrap();
        #[cfg(unix)]
        {
            let outside = tmp.path().join("outside");
            scan(&outside.join("linked"), "r-000000000005", "s-000000000005");
            std::os::unix::fs::symlink(&outside, root.join("link")).unwrap();
        }

        let (looked, found) = found(&root, &dirs);
        let paths: Vec<_> = found
            .iter()
            .map(|f| f.path.strip_prefix(&root).unwrap().to_owned())
            .collect();
        let mut sorted = paths.clone();
        sorted.sort();
        assert_eq!(
            sorted,
            [
                PathBuf::from("2026/hp5"),
                "2026/hp5/rescan".into(),
                "a/b/c/d/portra".into(),
                "broken".into(),
            ]
        );
        assert!(looked >= 9, "{looked} folders looked in");
        let portra = found.iter().find(|f| f.path.ends_with("portra")).unwrap();
        assert_eq!(
            portra.ids,
            Some(SavedIds {
                roll: "r-000000000003".into(),
                scan: "s-000000000003".into()
            })
        );
        let broken_found = found.iter().find(|f| f.path.ends_with("broken")).unwrap();
        assert!(matches!(
            broken_found.settings,
            FolderSettings::Unreadable { .. }
        ));
        assert_eq!(broken_found.ids, None);
        assert_eq!(
            std::fs::read(broken.join(".halid/scan.json")).unwrap(),
            b"{",
            "never written to"
        );
    }

    #[test]
    fn a_search_no_longer_wanted_stops() {
        let tmp = tempfile::tempdir().unwrap();
        let dirs = Dirs::under(&tmp.path().join("app"));
        scan(
            &tmp.path().join("nas/hp5"),
            "r-000000000001",
            "s-000000000001",
        );
        assert_eq!(
            walk(&dirs, &tmp.path().join("nas"), &|| false, &|_, _| {}),
            None
        );
    }
}
