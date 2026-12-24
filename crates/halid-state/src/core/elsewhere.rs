//! A scan's files changed on another computer while it's open here (FR-DATA-09).

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use halid_core::model::ScanId;

use super::{Core, Result, ScanDocs, Tx};
use crate::contract::*;

impl ScanDocs {
    fn stamp(&mut self, doc: &DocRef, stamp: Stamp) {
        match doc {
            DocRef::Scan { .. } => self.stamps.scan = Some(stamp),
            DocRef::Variant { variant, .. } => {
                self.stamps.variants.insert(variant.clone(), stamp);
            }
            DocRef::Library
            | DocRef::CustomStocks
            | DocRef::Setups
            | DocRef::Recipes
            | DocRef::ExportPresets
            | DocRef::Preferences
            | DocRef::KeyMap => {}
        }
    }
}

impl Core {
    /// What a save wrote is what the next one expects to find.
    pub(super) fn saved(
        &mut self,
        doc: DocRef,
        stamp: Stamp,
        kept_at: Option<PathBuf>,
        tx: &mut Tx,
    ) {
        let Some(scan) = doc.scan().cloned() else {
            return;
        };
        let Some(docs) = self.docs.get_mut(&scan) else {
            return;
        };
        docs.stamp(&doc, stamp);
        if matches!(doc, DocRef::Scan { .. }) {
            self.kept_in(scan, kept_at, tx);
        }
    }

    /// Not written over: the user is asked, once for each scan.
    pub(super) fn changed_elsewhere(&mut self, doc: DocRef, stamp: Stamp, tx: &mut Tx) {
        let Some(scan) = doc.scan().filter(|s| self.docs.contains_key(*s)).cloned() else {
            return;
        };
        if self.reloading.contains(&scan) {
            return;
        }
        match self.elsewhere.iter_mut().find(|(s, _)| s == &scan) {
            Some((_, found)) => {
                found.insert(doc, stamp);
            }
            None => {
                self.elsewhere.push((scan, BTreeMap::from([(doc, stamp)])));
                tx.events.push(self.elsewhere_event());
            }
        }
    }

    pub(super) fn elsewhere_event(&self) -> Event {
        Event::ChangedElsewhere {
            scans: self.elsewhere.iter().map(|(s, _)| s.clone()).collect(),
        }
    }

    fn asked_about(&self, scan: &ScanId) -> bool {
        self.elsewhere.iter().any(|(s, _)| s == scan)
    }

    pub(super) fn forget_elsewhere(&mut self, scan: &ScanId, tx: &mut Tx) {
        if self.asked_about(scan) {
            self.elsewhere.retain(|(s, _)| s != scan);
            tx.events.push(self.elsewhere_event());
        }
    }

    /// On focus: the open scan's files as they are, once what it has to save is saved.
    pub(super) fn check_saved(&mut self, tx: &mut Tx) {
        let Some((scan, _)) = self.open.clone() else {
            return;
        };
        if self.offline.contains_key(&scan)
            || self.asked_about(&scan)
            || self.reloading.contains(&scan)
        {
            return;
        }
        let Some(folder) = self.folder(&scan) else {
            return;
        };
        self.next_rev += 1;
        let rev = self.next_rev;
        self.looking_saved = Some((scan.clone(), rev));
        tx.effects.push(Effect::CheckSaved { scan, folder, rev });
    }

    /// A change since the look asked makes what it reads stale: the next focus looks again.
    pub(super) fn drop_stale_check(&mut self, dirty: &BTreeSet<DocRef>) {
        if self
            .looking_saved
            .as_ref()
            .is_some_and(|(scan, _)| dirty.iter().any(|d| d.scan() == Some(scan)))
        {
            self.looking_saved = None;
        }
    }

    /// Changed elsewhere, with nothing here to save: read again.
    pub(super) fn saved_checked(
        &mut self,
        scan: ScanId,
        rev: u64,
        stamps: Option<Stamps>,
        tx: &mut Tx,
    ) {
        if self.looking_saved.as_ref() != Some(&(scan.clone(), rev)) {
            return;
        }
        self.looking_saved = None;
        let Some(now) = stamps else {
            return;
        };
        if self.asked_about(&scan) || self.docs.get(&scan).is_none_or(|d| d.stamps == now) {
            return;
        }
        self.reload(scan, tx);
    }

    fn reload(&mut self, scan: ScanId, tx: &mut Tx) {
        let Some(folder) = self.folder(&scan) else {
            return;
        };
        self.reloading.insert(scan.clone());
        tx.effects.push(Effect::ReadScan {
            unreadable: self.unreadable.get(&scan).cloned(),
            scan,
            folder,
        });
    }

    /// The open scan shows what was saved elsewhere, its history starting over.
    pub(super) fn reloaded(&mut self, scan: &ScanId, tx: &mut Tx) {
        if let Some((_, variant)) = self.open.clone().filter(|(s, _)| s == scan) {
            let Some(docs) = self.docs.get(scan) else {
                return;
            };
            let variant = match docs.variant(&variant) {
                Some(_) => variant,
                None => docs.variants[0].meta.id.clone(),
            };
            // Loaded just now, so it opens.
            let _ = self.open_variant(scan.clone(), variant, tx);
        }
        tx.events.push(Event::ScanReloaded { scan: scan.clone() });
    }

    /// Its changes are written over what was saved elsewhere.
    pub(super) fn keep_mine(&mut self, scan: ScanId, tx: &mut Tx) -> Result<Reply> {
        let Some(i) = self.elsewhere.iter().position(|(s, _)| s == &scan) else {
            return Ok(Reply::Done);
        };
        let (_, found) = self.elsewhere.remove(i);
        if let Some(docs) = self.docs.get_mut(&scan) {
            for (doc, stamp) in found {
                docs.stamp(&doc, stamp);
                tx.dirty.insert(doc);
            }
        }
        tx.events.push(self.elsewhere_event());
        Ok(Reply::Done)
    }

    /// What was saved elsewhere is read in place of its changes.
    pub(super) fn take_theirs(&mut self, scan: ScanId, tx: &mut Tx) -> Result<Reply> {
        if !self.asked_about(&scan) {
            return Ok(Reply::Done);
        }
        self.forget_elsewhere(&scan, tx);
        self.reload(scan, tx);
        Ok(Reply::Done)
    }
}
