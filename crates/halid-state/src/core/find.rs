//! Every scan under a folder (FR-LIB-15): the shell walks and reads, the core decides what's added.

use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;

use halid_core::model::{RollId, ScanId};

use super::{Core, Result, Tx};
use crate::contract::*;

pub(super) struct Find {
    root: PathBuf,
    rev: u64,
    stage: Stage,
}

enum Stage {
    Looking {
        looked: u32,
        found: u32,
    },
    Found {
        looked: u32,
        found: Vec<SettingsFound>,
    },
    Adding {
        folders: u32,
    },
    Added {
        added: u32,
        relinked: u32,
        rolls: u32,
        left: u32,
    },
}

impl Core {
    pub(super) fn find_scans(&mut self, root: PathBuf, tx: &mut Tx) {
        self.next_rev += 1;
        let rev = self.next_rev;
        tx.effects.push(Effect::FindScans {
            root: root.clone(),
            rev,
        });
        self.find = Some(Find {
            root,
            rev,
            stage: Stage::Looking {
                looked: 0,
                found: 0,
            },
        });
        tx.find = true;
    }

    /// An add under way goes on: what the person asked for is done, unseen.
    pub(super) fn close_find_scans(&mut self, tx: &mut Tx) {
        if let Some(Find {
            stage: Stage::Looking { .. },
            ..
        }) = self.find.take()
        {
            tx.effects.push(Effect::StopFindingScans);
        }
        tx.find = true;
    }

    pub(super) fn find_progress(&mut self, rev: u64, looked: u32, found: u32, tx: &mut Tx) {
        if let Some(find) = self
            .find
            .as_mut()
            .filter(|f| f.rev == rev && matches!(f.stage, Stage::Looking { .. }))
        {
            find.stage = Stage::Looking { looked, found };
            tx.find = true;
        }
    }

    pub(super) fn scans_found(
        &mut self,
        rev: u64,
        looked: u32,
        mut found: Vec<SettingsFound>,
        tx: &mut Tx,
    ) {
        let Some(find) = self
            .find
            .as_mut()
            .filter(|f| f.rev == rev && matches!(f.stage, Stage::Looking { .. }))
        else {
            return;
        };
        found.sort_by(|a, b| a.path.cmp(&b.path));
        find.stage = Stage::Found { looked, found };
        tx.find = true;
    }

    pub(super) fn add_found_scans(&mut self, tx: &mut Tx) -> Result<Reply> {
        let folders = self.to_add();
        let rev = self.next_rev + 1;
        let Some(find) = self.find.as_mut().filter(|_| !folders.is_empty()) else {
            return Err(CommandError::NothingFound);
        };
        self.next_rev = rev;
        find.rev = rev;
        find.stage = Stage::Adding {
            folders: folders.len() as u32,
        };
        self.adding = Some(rev);
        tx.effects.push(Effect::ReadFound { rev, folders });
        tx.find = true;
        Ok(Reply::Done)
    }

    /// Each decided again from what its folder holds now, as an import or a relink would.
    pub(super) fn found_read(
        &mut self,
        rev: u64,
        folders: Vec<FoundFolder>,
        restored: Vec<PathBuf>,
        tx: &mut Tx,
    ) {
        if self.adding != Some(rev) {
            return;
        }
        self.adding = None;
        let rolls_before: BTreeSet<RollId> = self.rolls.iter().map(|r| r.meta.id.clone()).collect();
        let (mut added, mut relinked, mut left) = (0, 0, 0);
        for FoundFolder { path, files, state } in folders {
            let FolderState::Saved { scan } = state else {
                left += 1;
                continue;
            };
            let id = scan.file.scan.id.clone();
            if self.scan_entry(&id).is_none() {
                match self.take_in(path, *scan, &files, tx) {
                    Ok(_) => added += 1,
                    Err(_) => left += 1,
                }
                continue;
            }
            let folder = FoundFolder {
                path,
                files,
                state: FolderState::Saved { scan },
            };
            if self.offline.contains_key(&id) && self.relink_to(&id, folder, tx).is_ok() {
                relinked += 1;
            } else {
                left += 1;
            }
        }
        let rolls = self
            .rolls
            .iter()
            .filter(|r| !rolls_before.contains(&r.meta.id))
            .count() as u32;
        if !restored.is_empty() {
            tx.events.push(Event::Restored { files: restored });
        }
        self.find_flats(tx);
        self.save_again(tx);
        if let Some(find) = self
            .find
            .as_mut()
            .filter(|f| f.rev == rev && matches!(f.stage, Stage::Adding { .. }))
        {
            find.stage = Stage::Added {
                added,
                relinked,
                rolls,
                left,
            };
        }
        tx.find = true;
    }

    /// The folders Add reads: those to add or relink.
    fn to_add(&self) -> Vec<PathBuf> {
        let Some(Find {
            stage: Stage::Found { found, .. },
            ..
        }) = &self.find
        else {
            return Vec::new();
        };
        found
            .iter()
            .zip(self.verdicts(found))
            .filter(|(_, v)| matches!(v, Some(FoundVerdict::Add | FoundVerdict::Relink { .. })))
            .map(|(f, _)| f.path.clone())
            .collect()
    }

    /// What each folder found is to the library now; none for one that can't be read.
    fn verdicts(&self, found: &[SettingsFound]) -> Vec<Option<FoundVerdict>> {
        let library: HashMap<&ScanId, &PathBuf> = self
            .rolls
            .iter()
            .flat_map(|r| &r.scans)
            .map(|e| (&e.id, &e.path))
            .collect();
        let mut taken: HashMap<&ScanId, &PathBuf> = HashMap::new();
        let mut take = |scan, path, first: FoundVerdict| match taken.get(scan) {
            Some(&of) => FoundVerdict::Copy { of: of.clone() },
            None => {
                taken.insert(scan, path);
                first
            }
        };
        found
            .iter()
            .map(|f| {
                if matches!(f.settings, FolderSettings::Unreadable { .. }) {
                    return None;
                }
                // An M0 folder's IDs are made when it's read: it's no scan the library has.
                let Some(SavedIds { scan, .. }) = &f.ids else {
                    return Some(FoundVerdict::Add);
                };
                Some(match library.get(scan) {
                    Some(&at) if at == &f.path => FoundVerdict::InLibrary,
                    Some(&at) if self.offline.contains_key(scan) => {
                        take(scan, &f.path, FoundVerdict::Relink { from: at.clone() })
                    }
                    Some(&at) => FoundVerdict::ElsewhereInLibrary { at: at.clone() },
                    None => take(scan, &f.path, FoundVerdict::Add),
                })
            })
            .collect()
    }

    fn found_stage(&self, looked: u32, found: &[SettingsFound]) -> FindStage {
        let (mut rolls, mut unreadable) = (Vec::<FoundRoll>::new(), Vec::new());
        let (mut adds, mut relinks) = (0, 0);
        for (f, verdict) in found.iter().zip(self.verdicts(found)) {
            let (brief, saved, verdict) = match (&f.settings, verdict) {
                (FolderSettings::Saved { scan, saved }, Some(verdict)) => (scan, *saved, verdict),
                (FolderSettings::Unreadable { problem }, _) => {
                    unreadable.push(UnreadableFound {
                        path: f.path.clone(),
                        problem: problem.clone(),
                    });
                    continue;
                }
                // Only what can't be read has none.
                (FolderSettings::Saved { .. }, None) => continue,
            };
            match verdict {
                FoundVerdict::Add => adds += 1,
                FoundVerdict::Relink { .. } => relinks += 1,
                _ => {}
            }
            let scan = FoundScanView {
                path: f.path.clone(),
                frames: brief.files,
                scanned: brief.scanned,
                saved,
                verdict,
            };
            let roll = f.ids.as_ref().map(|i| i.roll.clone());
            if let Some(group) = rolls.iter_mut().find(|g| roll.is_some() && g.roll == roll) {
                group.scans.push(scan);
                continue;
            }
            let library = roll
                .as_ref()
                .and_then(|id| self.rolls.iter().find(|r| &r.meta.id == id));
            rolls.push(FoundRoll {
                name: library
                    .map(|r| r.meta.name.clone())
                    .or_else(|| brief.roll.clone())
                    .unwrap_or_default(),
                in_library: library.is_some(),
                roll,
                scans: vec![scan],
            });
        }
        FindStage::Found {
            looked,
            rolls,
            unreadable,
            adds,
            relinks,
        }
    }

    pub(super) fn find_view(&self) -> Option<FindView> {
        let find = self.find.as_ref()?;
        let stage = match &find.stage {
            &Stage::Looking { looked, found } => FindStage::Looking { looked, found },
            Stage::Found { looked, found } => self.found_stage(*looked, found),
            &Stage::Adding { folders } => FindStage::Adding { folders },
            &Stage::Added {
                added,
                relinked,
                rolls,
                left,
            } => FindStage::Added {
                added,
                relinked,
                rolls,
                left,
            },
        };
        Some(FindView {
            root: find.root.clone(),
            stage,
        })
    }

    /// While what was found is on show, the library changing changes what Add would do.
    pub(super) fn find_shown(&self) -> bool {
        matches!(
            self.find,
            Some(Find {
                stage: Stage::Found { .. },
                ..
            })
        )
    }
}
