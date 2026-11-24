//! The library (§9.6): its rolls and their metadata, the custom stocks,
//! the user's preferences and key map, and removing rolls and scans, which never
//! deletes files. A loaded scan keeps a copy of its roll's metadata, which
//! the library's wins over; the library keeps a summary of each scan, which
//! the library and the roll page show.

use halid_core::model::{
    KeyOverride, Pick, Preferences, Process, RollId, RollMeta, ScanId, ScanSummary, SkipBy, Stock,
    VariantId,
};

use super::{not_found, Core, Result, Tx};
use crate::contract::*;
use crate::controls;

impl Core {
    pub(super) fn snapshot(&mut self, tx: &mut Tx) {
        self.last_setups = self.setup_views();
        tx.events.push(Event::Library {
            rolls: self.rolls.clone(),
            offline: self.offline.iter().cloned().collect(),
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
        if meta == self.rolls[i].meta {
            return Ok(Reply::Done);
        }
        if let Some(stock) = &meta.stock {
            self.remember_stock(stock, tx);
        }
        self.rolls[i].meta = meta;
        tx.roll(roll);
        let scans: Vec<ScanId> = self.rolls[i].scans.iter().map(|s| s.id.clone()).collect();
        for scan in scans {
            self.sync_roll_copy(&scan, tx);
        }
        Ok(Reply::Done)
    }

    /// New preferences (FR-DATA-06). New step sizes change every render
    /// (FR-LAB-04): the loaded scans' frames are rendered again, and their
    /// thumbnails named by their new looks. A new convention or key preset
    /// changes no render.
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
            let loaded: Vec<(ScanId, Vec<VariantId>)> = self
                .docs
                .iter()
                .map(|(s, d)| {
                    (
                        s.clone(),
                        d.variants.iter().map(|v| v.meta.id.clone()).collect(),
                    )
                })
                .collect();
            for (scan, variants) in loaded {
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

    /// Blank frames start skipped, or no longer (FR-LAB-19): turned off,
    /// the frames the app skipped open again. Every loaded variant is
    /// analysed again, its base and levels with or without them.
    fn skip_blanks_changed(&mut self, tx: &mut Tx) {
        let loaded: Vec<(ScanId, Vec<VariantId>)> = self
            .docs
            .iter()
            .map(|(s, d)| {
                (
                    s.clone(),
                    d.variants.iter().map(|v| v.meta.id.clone()).collect(),
                )
            })
            .collect();
        for (scan, variants) in loaded {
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

    /// The user's key map changes (FR-KEY-06), kept as they're sent: what
    /// they mean is the UI's.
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

    /// Custom stocks are saved for reuse (FR-LIB-03): one a roll uses that
    /// isn't saved yet (a folder from another library brings its own).
    pub(super) fn remember_stock(&mut self, stock: &Stock, tx: &mut Tx) {
        if stock.is_custom() && !self.custom_stocks.iter().any(|s| s.id == stock.id) {
            self.save_custom_stock(stock, tx);
        }
    }

    /// A custom stock as entered: new, or a saved one of that name with a
    /// new process or ISO. Rolls already on it keep their own copy.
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

    /// A custom stock entered by hand (FR-LIB-03), saved for reuse.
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

    /// The roll's pick (FR-VER-03): a variant of one of its scans.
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

    /// Bring a loaded scan's copy of its roll's metadata up to the library's,
    /// which wins (§9.6). A new stock moves variants that still had the old
    /// stock's film type to the new one's (FR-IMP-05). A new format gives
    /// every frame a crop at its aspect (FR-GEO-02): every variant is
    /// analysed and rendered again.
    pub(super) fn sync_roll_copy(&mut self, scan: &ScanId, tx: &mut Tx) {
        let Some((roll, _)) = self.scan_entry(scan) else {
            return;
        };
        let meta = roll.meta.clone();
        let Some(docs) = self.docs.get_mut(scan) else {
            return;
        };
        if docs.file.roll == meta {
            return;
        }
        let film = |m: &RollMeta| {
            m.stock
                .as_ref()
                .map(|s| s.process.film_type())
                .unwrap_or_default()
        };
        let (old, new) = (film(&docs.file.roll), film(&meta));
        let reformatted = docs.file.roll.format.aspect() != meta.format.aspect();
        docs.file.roll = meta;
        tx.dirty.insert(DocRef::Scan { scan: scan.clone() });
        if reformatted {
            let variants: Vec<VariantId> =
                docs.variants.iter().map(|v| v.meta.id.clone()).collect();
            for variant in variants {
                tx.analyse(scan, &variant);
                self.render_all(scan, &variant, tx);
            }
            self.refresh_summary(scan, tx);
        }
        let Some(docs) = self.docs.get_mut(scan) else {
            return;
        };
        if old == new {
            return;
        }
        let mut moved = Vec::new();
        for v in docs.variants.iter_mut().filter(|v| v.meta.film_type == old) {
            v.meta.film_type = new;
            moved.push(v.meta.id.clone());
        }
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
    }

    /// Rebuild a scan's cached summary in the library (§9.6).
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
        // The pick, when it's theirs, moves to the first variant of the
        // roll's first other scan that has one (FR-VER-03).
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
