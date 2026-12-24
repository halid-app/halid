//! The library (§9.6): its roll metadata wins over a scan's copy; removing never deletes files.

use halid_core::model::{
    FilmType, KeyOverride, Pick, Preferences, Process, RollId, RollMeta, ScanId, ScanSummary,
    SkipBy, Stock, VariantId,
};

use super::{not_found, Core, Result, Tx};
use crate::contract::*;
use crate::controls;

impl Core {
    pub(super) fn snapshot(&mut self, tx: &mut Tx) {
        self.last_setups = self.setup_views();
        tx.events.push(Event::Library {
            rolls: self.rolls.clone(),
            offline: self.offline.keys().cloned().collect(),
            unreadable: self
                .unreadable
                .iter()
                .map(|(scan, problem)| UnreadableScan {
                    scan: scan.clone(),
                    problem: problem.clone(),
                })
                .collect(),
            custom_stocks: self.custom_stocks.clone(),
            setups: self.last_setups.clone(),
            flats: self.flat_checks(),
        });
        tx.events.push(Event::Preferences {
            preferences: self.prefs.clone(),
            controls: controls::values(&self.prefs, &()),
        });
        tx.events.push(Event::KeyMap {
            overrides: self.keymap.clone(),
        });
        tx.events.push(self.recipes_event());
        tx.events.push(self.presets_event());
        tx.events.push(Event::PreviewMode {
            mode: self.preview_mode(),
        });
        self.last_view = None;
        self.roll_variant = None;
        self.last_roll_variant = None;
        tx.view = true;
        if let Some(snapshot) = self.scan_snapshot() {
            tx.events.push(Event::ScanOpened {
                snapshot: Box::new(snapshot),
            });
        }
        tx.events.extend(self.clipboard_event());
        tx.events.push(Event::Exports {
            jobs: self.exports.views(),
        });
        tx.events.extend(self.folder_events());
        self.last_find = self.find_view();
        tx.events.push(Event::FindScans {
            find: self.last_find.clone(),
        });
        tx.events.push(self.elsewhere_event());
        self.last_import = None;
        tx.import = true;
    }

    pub(super) fn update_roll_meta(
        &mut self,
        roll: &RollId,
        patch: RollPatch,
        tx: &mut Tx,
    ) -> Result<Reply> {
        let i = self.roll_index(roll)?;
        let mut meta = self.rolls[i].meta.clone();
        if let Some(name) = patch.name {
            let name = name.trim();
            if name.is_empty() {
                return Err(CommandError::EmptyName);
            }
            meta.name = name.to_owned();
        }
        if let Some(stock) = patch.stock {
            meta.stock = stock;
        }
        if let Some(format) = patch.format {
            meta.format = format;
        }
        if let Some(shot) = patch.shot {
            meta.shot = halid_core::model::ShotDates::new(shot.start, shot.end);
        }
        if let Some(seq) = patch.seq {
            meta.seq = seq;
        }
        for (field, value) in [
            (&mut meta.camera, patch.camera),
            (&mut meta.lens, patch.lens),
            (&mut meta.notes, patch.notes),
        ] {
            if let Some(v) = value {
                *field = v;
            }
        }
        let film_type = film_type_of(&meta);
        let reformatted = meta.format.aspect() != self.rolls[i].meta.format.aspect();
        if meta == self.rolls[i].meta {
            return Ok(Reply::RollUpdated {
                reformatted,
                moved: 0,
                film_type,
            });
        }
        if let Some(stock) = &meta.stock {
            self.remember_stock(stock, tx);
        }
        self.rolls[i].meta = meta;
        tx.roll(roll);
        let scans: Vec<ScanId> = self.rolls[i].scans.iter().map(|s| s.id.clone()).collect();
        let moved = scans.iter().map(|scan| self.sync_roll_copy(scan, tx)).sum();
        Ok(Reply::RollUpdated {
            reformatted,
            moved,
            film_type,
        })
    }

    /// New step sizes change every render (FR-LAB-04); a new convention or key preset changes none.
    pub(super) fn set_preferences(&mut self, preferences: Preferences, tx: &mut Tx) {
        let mut preferences = controls::clamp_preferences(preferences);
        // A preset chosen is one there is (FR-EXP-08).
        if preferences
            .export_preset
            .as_ref()
            .is_some_and(|n| !self.export_presets.iter().any(|p| &p.name == n))
        {
            preferences.export_preset = None;
        }
        if preferences == self.prefs {
            return;
        }
        tx.presets |= preferences.export != self.prefs.export
            || preferences.export_preset != self.prefs.export_preset;
        let renders = preferences.lab != self.prefs.lab;
        let reads = preferences.steps != self.prefs.steps;
        let previews = preferences.preview != self.prefs.preview;
        let blanks = preferences.skip_blanks != self.prefs.skip_blanks;
        tx.dirty.insert(DocRef::Preferences);
        tx.events.push(Event::Preferences {
            preferences: preferences.clone(),
            controls: controls::values(&preferences, &()),
        });
        self.prefs = preferences;
        if previews {
            tx.events.push(Event::PreviewMode {
                mode: self.preview_mode(),
            });
        }
        // The open frames' readouts, in the new convention.
        if reads && !renders {
            if let Some(snapshot) = self.scan_snapshot() {
                tx.events.push(Event::FramesChanged {
                    frames: snapshot.frames,
                });
            }
        }
        if renders {
            for (scan, variants) in self.loaded_variants() {
                for variant in variants {
                    self.render_all(&scan, &variant, tx);
                }
                self.refresh_summary(&scan, tx);
            }
        }
        if blanks {
            self.skip_blanks_changed(tx);
        }
    }

    fn loaded_variants(&self) -> Vec<(ScanId, Vec<VariantId>)> {
        self.docs
            .iter()
            .map(|(s, d)| {
                (
                    s.clone(),
                    d.variants.iter().map(|v| v.meta.id.clone()).collect(),
                )
            })
            .collect()
    }

    /// Turned off, the frames the app skipped open again (FR-LAB-19).
    fn skip_blanks_changed(&mut self, tx: &mut Tx) {
        for (scan, variants) in self.loaded_variants() {
            for variant in variants {
                if !self.prefs.skip_blanks {
                    let found: Vec<FoundBlank> = self
                        .docs
                        .get(&scan)
                        .and_then(|d| d.variant(&variant))
                        .map(|v| {
                            v.frames
                                .iter()
                                .filter(|(_, e)| matches!(e.skip_by, SkipBy::App(_)))
                                .map(|(id, _)| FoundBlank {
                                    frame: id.clone(),
                                    blank: None,
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    self.found_blanks(&scan, &variant, found, tx);
                }
                tx.analyse(&scan, &variant);
            }
        }
    }

    /// Kept as they're sent: what they mean is the UI's (FR-KEY-06).
    pub(super) fn set_keymap(&mut self, overrides: Vec<KeyOverride>, tx: &mut Tx) {
        if overrides == self.keymap {
            return;
        }
        tx.dirty.insert(DocRef::KeyMap);
        tx.events.push(Event::KeyMap {
            overrides: overrides.clone(),
        });
        self.keymap = overrides;
    }

    /// A roll's custom stock not saved yet: a folder from another library brings its own.
    pub(super) fn remember_stock(&mut self, stock: &Stock, tx: &mut Tx) {
        if stock.is_custom() && !self.custom_stocks.iter().any(|s| s.id == stock.id) {
            self.save_custom_stock(stock, tx);
        }
    }

    /// New, or a saved one changed; rolls already on it keep their own copy.
    fn save_custom_stock(&mut self, stock: &Stock, tx: &mut Tx) {
        match self.custom_stocks.iter().position(|s| s.id == stock.id) {
            Some(i) if &self.custom_stocks[i] == stock => return,
            Some(i) => self.custom_stocks[i] = stock.clone(),
            None => self.custom_stocks.push(stock.clone()),
        }
        tx.dirty.insert(DocRef::CustomStocks);
        tx.events.push(Event::CustomStocks {
            stocks: self.custom_stocks.clone(),
        });
    }

    pub(super) fn add_custom_stock(
        &mut self,
        name: &str,
        process: Process,
        iso: Option<u32>,
        tx: &mut Tx,
    ) -> Result<Reply> {
        if name.trim().is_empty() {
            return Err(CommandError::EmptyName);
        }
        let stock = Stock::custom(name, process, iso);
        self.save_custom_stock(&stock, tx);
        Ok(Reply::Stock { stock })
    }

    pub(super) fn set_pick(&mut self, roll: &RollId, pick: Pick, tx: &mut Tx) -> Result<Reply> {
        let i = self.roll_index(roll)?;
        let exists = self.rolls[i].scans.iter().any(|s| s.id == pick.scan)
            && match self.docs.get(&pick.scan) {
                Some(d) => d.variants.iter().any(|v| v.meta.id == pick.variant),
                None => self
                    .scan_entry(&pick.scan)
                    .and_then(|(_, e)| e.summary.as_ref())
                    .is_some_and(|s| s.variants.iter().any(|v| v.id == pick.variant)),
            };
        if !exists {
            return Err(not_found(Thing::Variant, &pick.variant));
        }
        self.rolls[i].pick = Some(pick);
        tx.roll(roll);
        Ok(Reply::Done)
    }

    /// Brings a scan's copy of its roll's metadata up to the library's, which wins (§9.6); how many variants moved film type.
    pub(super) fn sync_roll_copy(&mut self, scan: &ScanId, tx: &mut Tx) -> u32 {
        let Some((roll, _)) = self.scan_entry(scan) else {
            return 0;
        };
        let meta = roll.meta.clone();
        let Some(docs) = self.docs.get_mut(scan) else {
            return 0;
        };
        if docs.file.roll == meta {
            return 0;
        }
        let (old, new) = (film_type_of(&docs.file.roll), film_type_of(&meta));
        let reformatted = docs.file.roll.format.aspect() != meta.format.aspect();
        let stock_id = |m: &RollMeta| m.stock.as_ref().map(|s| s.id.clone());
        let restocked = stock_id(&docs.file.roll) != stock_id(&meta);
        docs.file.roll = meta;
        tx.dirty.insert(DocRef::Scan { scan: scan.clone() });
        if reformatted {
            self.render_scan_again(scan, tx);
        }
        // Another stock's axis, for a roll whose own is unclear (FR-LVL-07).
        if restocked {
            for v in self.docs.get(scan).iter().flat_map(|d| &d.variants) {
                tx.analyse(scan, &v.meta.id);
            }
        }
        let Some(docs) = self.docs.get_mut(scan) else {
            return 0;
        };
        if old == new {
            return 0;
        }
        let mut moved = Vec::new();
        for v in docs.variants.iter_mut().filter(|v| v.meta.film_type == old) {
            v.meta.film_type = new;
            moved.push(v.meta.id.clone());
        }
        let count = moved.len() as u32;
        for variant in moved {
            tx.dirty.insert(DocRef::Variant {
                scan: scan.clone(),
                variant: variant.clone(),
            });
            tx.analyse(scan, &variant);
            self.show_variant(scan, &variant, tx);
            self.render_all(scan, &variant, tx);
        }
        self.refresh_summary(scan, tx);
        count
    }

    pub(super) fn refresh_summary(&mut self, scan: &ScanId, tx: &mut Tx) {
        let Some(docs) = self.docs.get(scan) else {
            return;
        };
        let Some(source) = self.source(scan) else {
            return;
        };
        let summary = ScanSummary::of(
            &docs.file.scan,
            &docs.variants,
            &self.prefs.lab,
            source.flat.as_deref(),
            &source.optics,
        );
        let Some((roll, entry)) = self.entry_mut(scan) else {
            return;
        };
        if entry.summary.as_ref() != Some(&summary) {
            entry.summary = Some(summary);
            tx.roll(&roll);
        }
    }

    pub(super) fn remove(
        &mut self,
        target: RemoveTarget,
        apply: bool,
        tx: &mut Tx,
    ) -> Result<Reply> {
        let (roll, scans): (RollId, Vec<ScanId>) = match &target {
            RemoveTarget::Roll { roll } => {
                let i = self.roll_index(roll)?;
                (
                    roll.clone(),
                    self.rolls[i].scans.iter().map(|s| s.id.clone()).collect(),
                )
            }
            RemoveTarget::Scan { scan } => (self.roll_of(scan)?, vec![scan.clone()]),
        };
        // The pick moves to the first variant of the roll's first other scan (FR-VER-03).
        let entry = &self.rolls[self.roll_index(&roll)?];
        let held = entry.pick.as_ref().is_some_and(|p| scans.contains(&p.scan));
        let moved = held
            .then(|| {
                entry.scans.iter().find_map(|s| {
                    let first = s.summary.as_ref()?.variants.first()?;
                    (!scans.contains(&s.id)).then(|| Pick {
                        scan: s.id.clone(),
                        variant: first.id.clone(),
                    })
                })
            })
            .flatten();
        if !apply {
            return Ok(Reply::Removal { pick: moved });
        }
        // Their previews go too, while their folders and files are known (§9.4).
        for scan in &scans {
            let Some(folder) = self.folder(scan) else {
                continue;
            };
            let files = self
                .docs
                .get(scan)
                .map(|d| d.file.scan.frames.iter().map(|f| f.file.clone()).collect())
                .unwrap_or_default();
            tx.effects.push(Effect::DropPreviews {
                scan: scan.clone(),
                folder,
                files,
            });
        }
        let i = self.roll_index(&roll)?;
        self.rolls[i].scans.retain(|s| !scans.contains(&s.id));
        if self.rolls[i].scans.is_empty() {
            self.rolls.remove(i);
            tx.removed.push(roll.clone());
            tx.dirty.insert(DocRef::Library);
        } else {
            if held {
                self.rolls[i].pick = moved.clone();
            }
            tx.roll(&roll);
        }
        for scan in &scans {
            self.docs.remove(scan);
            self.forget_elsewhere(scan, tx);
            self.offline.remove(scan);
            self.readable(scan, tx);
            self.importing.remove(scan);
            self.deleted.undo.retain(|d| &d.scan != scan);
            self.deleted.redo.retain(|d| &d.scan != scan);
            if self.open.as_ref().is_some_and(|(s, _)| s == scan) {
                self.open = None;
                tx.events.push(Event::ScanClosed);
            }
        }
        Ok(Reply::Removal { pick: moved })
    }
}

fn film_type_of(meta: &RollMeta) -> FilmType {
    meta.stock
        .as_ref()
        .map(|s| s.process.film_type())
        .unwrap_or_default()
}
