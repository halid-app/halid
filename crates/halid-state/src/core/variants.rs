//! A scan's variants (FR-VER-02) and their own settings (FR-LIB-13).

use std::collections::BTreeSet;

use halid_core::model::{Pick, RollId, ScanId, Variant, VariantId, VariantLook, VariantMeta};

use super::{not_found, Core, Deleted, Result, Tx};
use crate::contract::*;
use crate::controls::{self, Control, Op, Scope};
use crate::names;

impl Core {
    pub(super) fn create_variant(
        &mut self,
        scan: &ScanId,
        from: VariantSource,
        name: Option<String>,
        tx: &mut Tx,
    ) -> Result<Reply> {
        let docs = self.docs(scan)?;
        let template = match &from {
            VariantSource::Duplicate { variant } => docs
                .variant(variant)
                .ok_or_else(|| not_found(Thing::Variant, variant))?,
            VariantSource::Auto => docs.variants.first().expect("a loaded scan has a variant"),
        };
        let taken_name = |n: &str| docs.variants.iter().any(|v| v.meta.name == n);
        let name = match name.map(|n| n.trim().to_owned()) {
            Some(n) if n.is_empty() => return Err(CommandError::EmptyName),
            Some(n) => n,
            None => match &from {
                VariantSource::Auto => format!("variant {}", docs.variants.len() + 1),
                VariantSource::Duplicate { .. } => {
                    let base = format!("{} copy", template.meta.name);
                    names::numbered(&base, taken_name)
                }
            },
        };
        let template = template.clone();
        let taken: BTreeSet<VariantId> = docs.variants.iter().map(|v| v.meta.id.clone()).collect();
        let stock_film = docs.file.roll.stock.as_ref().map(|s| s.process.film_type());
        let scan_frames = docs.file.scan.clone();
        let id = loop {
            let id = VariantId::generate(self.ids.as_mut());
            if !taken.contains(&id) {
                break id;
            }
        };
        let meta = VariantMeta {
            id: id.clone(),
            name,
            ..template.meta.clone()
        };
        let variant = match from {
            VariantSource::Duplicate { .. } => Variant { meta, ..template },
            VariantSource::Auto => {
                // On the scan's film base and levels until the analysis has run for it.
                let mut v = Variant::new(
                    VariantMeta {
                        bw_source: Default::default(),
                        ..meta
                    },
                    &scan_frames,
                );
                v.meta.film_type = stock_film.unwrap_or(template.meta.film_type);
                v.base = template.base;
                v.levels = template.levels;
                tx.analyse(scan, &id);
                v
            }
        };
        self.docs
            .get_mut(scan)
            .expect("loaded")
            .variants
            .push(variant);
        tx.dirty.insert(DocRef::Variant {
            scan: scan.clone(),
            variant: id.clone(),
        });
        self.refresh_summary(scan, tx);
        Ok(Reply::VariantCreated { variant: id })
    }

    pub(super) fn rename_variant(
        &mut self,
        scan: &ScanId,
        variant: &VariantId,
        name: &str,
        tx: &mut Tx,
    ) -> Result<Reply> {
        self.docs(scan)?;
        let name = name.trim();
        if name.is_empty() {
            return Err(CommandError::EmptyName);
        }
        let v = self
            .variant_mut(scan, variant)
            .ok_or_else(|| not_found(Thing::Variant, variant))?;
        if v.meta.name == name {
            return Ok(Reply::Done);
        }
        v.meta.name = name.to_owned();
        tx.dirty.insert(DocRef::Variant {
            scan: scan.clone(),
            variant: variant.clone(),
        });
        self.show_variant(scan, variant, tx);
        self.refresh_summary(scan, tx);
        Ok(Reply::Done)
    }

    pub(super) fn delete_variant(
        &mut self,
        scan: &ScanId,
        variant: &VariantId,
        apply: bool,
        tx: &mut Tx,
    ) -> Result<Reply> {
        let docs = self.docs(scan)?;
        let position = docs
            .variants
            .iter()
            .position(|v| &v.meta.id == variant)
            .ok_or_else(|| not_found(Thing::Variant, variant))?;
        if docs.variants.len() == 1 {
            return Err(CommandError::LastVariant);
        }
        // Its file is out of reach, and would come back (FR-LIB-11).
        self.ensure_online(scan)?;
        let roll = self.roll_of(scan)?;
        let pick = self.pick_without(&roll, scan, position);
        if apply {
            let deleted = self.remove_variant(&roll, scan, position, tx);
            self.deleted.undo.push(deleted);
            self.deleted.redo.clear();
        }
        Ok(Reply::Removal { pick })
    }

    fn pick_without(&self, roll: &RollId, scan: &ScanId, position: usize) -> Option<Pick> {
        let variants = &self.docs.get(scan)?.variants;
        let pick = self.rolls[self.roll_index(roll).ok()?].pick.as_ref()?;
        if &pick.scan != scan || pick.variant != variants.get(position)?.meta.id {
            return None;
        }
        let neighbour = position.checked_sub(1).unwrap_or(1);
        Some(Pick {
            scan: scan.clone(),
            variant: variants.get(neighbour)?.meta.id.clone(),
        })
    }

    fn remove_variant(
        &mut self,
        roll: &RollId,
        scan: &ScanId,
        position: usize,
        tx: &mut Tx,
    ) -> Deleted {
        let moved = self.pick_without(roll, scan, position);
        let docs = self.docs.get_mut(scan).expect("loaded");
        let variant = docs.variants.remove(position);
        let session = docs.sessions.remove(&variant.meta.id).unwrap_or_default();
        docs.stamps.variants.remove(&variant.meta.id);
        let i = self.roll_index(roll).expect("exists");
        let pick = self.rolls[i].pick.clone();
        if moved.is_some() {
            self.rolls[i].pick = moved;
        }
        if self.is_open(scan, &variant.meta.id) {
            self.open = None;
            tx.events.push(Event::ScanClosed);
        }
        if let Some(folder) = self.folder(scan) {
            tx.effects.push(Effect::DeleteVariant {
                folder,
                scan: scan.clone(),
                variant: variant.meta.id.clone(),
            });
        }
        tx.dirty.remove(&DocRef::Variant {
            scan: scan.clone(),
            variant: variant.meta.id.clone(),
        });
        tx.roll(roll);
        self.refresh_summary(scan, tx);
        Deleted {
            scan: scan.clone(),
            position,
            variant,
            session,
            pick,
        }
    }

    pub(super) fn library_undo(&mut self, tx: &mut Tx) -> Result<Reply> {
        let Some(mut d) = self.deleted.undo.pop() else {
            return Ok(Reply::Nothing);
        };
        if !self.put_back(&mut d, tx) {
            return Ok(Reply::Nothing);
        }
        let reply = Reply::VariantRestored {
            scan: d.scan.clone(),
            variant: d.variant.meta.id.clone(),
        };
        self.deleted.redo.push(d);
        Ok(reply)
    }

    /// False when its scan has left the library or isn't loaded.
    fn put_back(&mut self, d: &mut Deleted, tx: &mut Tx) -> bool {
        let (Ok(roll), true) = (self.roll_of(&d.scan), self.docs.contains_key(&d.scan)) else {
            return false;
        };
        let docs = self.docs.get_mut(&d.scan).expect("loaded");
        let id = d.variant.meta.id.clone();
        docs.variants
            .insert(d.position.min(docs.variants.len()), d.variant.clone());
        docs.sessions
            .insert(id.clone(), std::mem::take(&mut d.session));
        let i = self.roll_index(&roll).expect("exists");
        self.rolls[i].pick = d.pick.clone();
        tx.dirty.insert(DocRef::Variant {
            scan: d.scan.clone(),
            variant: id,
        });
        tx.roll(&roll);
        self.refresh_summary(&d.scan, tx);
        true
    }

    /// Its file is still in its folder and would come back on the next read, so it's put back now.
    pub(super) fn variant_not_deleted(
        &mut self,
        scan: ScanId,
        variant: VariantId,
        problem: SaveProblem,
        tx: &mut Tx,
    ) -> Reply {
        let undone = self
            .deleted
            .undo
            .iter()
            .rposition(|d| d.scan == scan && d.variant.meta.id == variant);
        if let Some(i) = undone {
            let mut d = self.deleted.undo.remove(i);
            self.put_back(&mut d, tx);
        }
        if problem == SaveProblem::FolderGone {
            self.set_offline(&scan, None, tx);
        }
        tx.events.push(Event::VariantNotDeleted {
            scan,
            variant,
            problem,
        });
        Reply::Done
    }

    pub(super) fn library_redo(&mut self, tx: &mut Tx) -> Result<Reply> {
        if let Some(d) = self.deleted.redo.last() {
            self.ensure_online(&d.scan)?;
        }
        let Some(d) = self.deleted.redo.pop() else {
            return Ok(Reply::Nothing);
        };
        let Ok(roll) = self.roll_of(&d.scan) else {
            return Ok(Reply::Nothing);
        };
        let Some(position) = self.docs.get(&d.scan).and_then(|docs| {
            docs.variants
                .iter()
                .position(|v| v.meta.id == d.variant.meta.id)
        }) else {
            return Ok(Reply::Nothing);
        };
        let deleted = self.remove_variant(&roll, &d.scan, position, tx);
        let reply = Reply::VariantDeleted {
            scan: deleted.scan.clone(),
            variant: deleted.variant.meta.id.clone(),
        };
        self.deleted.undo.push(deleted);
        Ok(reply)
    }

    pub(super) fn variant_view(&self, scan: &ScanId, variant: &VariantId) -> Result<VariantView> {
        let docs = self.docs(scan)?;
        let v = docs
            .variant(variant)
            .ok_or_else(|| not_found(Thing::Variant, variant))?;
        Ok(docs.variant_view(scan, v))
    }

    /// Offline it isn't read: its settings are in its folder (FR-LIB-11).
    pub(super) fn roll_variant_view(&self) -> Option<VariantView> {
        let Pick { scan, variant } = self.roll_variant.as_ref()?;
        if self.offline.contains_key(scan) {
            return None;
        }
        self.variant_view(scan, variant).ok()
    }

    pub(super) fn variant_control(
        &mut self,
        scan: &ScanId,
        variant: &VariantId,
        control: Control,
        op: &Op,
        tx: &mut Tx,
    ) -> Result<Reply> {
        if control.spec().scope != Scope::Variant {
            return Err(CommandError::WrongScope {
                control,
                scope: control.spec().scope,
            });
        }
        self.ensure_online(scan)?;
        let v = self
            .docs(scan)?
            .variant(variant)
            .ok_or_else(|| not_found(Thing::Variant, variant))?;
        let look = controls::apply(control, op, &v.look(), &())?;
        self.change_variant(scan, variant, look, None, tx);
        self.variant_view(scan, variant)
            .map(|variant| Reply::Variant {
                variant: Box::new(variant),
            })
    }

    pub(super) fn change_variant(
        &mut self,
        scan: &ScanId,
        variant: &VariantId,
        look: VariantLook,
        run: Option<RunId>,
        tx: &mut Tx,
    ) -> Reply {
        let Some(before) = self.variant_mut(scan, variant).map(|v| v.look()) else {
            return Reply::Nothing;
        };
        if look == before {
            return Reply::Changed { frames: 0 };
        }
        let Some(history) = self
            .docs
            .get_mut(scan)
            .and_then(|d| d.session(variant))
            .map(|s| &mut s.history)
        else {
            return Reply::Nothing;
        };
        match run {
            Some(run) => history.record_variant_run(before, look.clone(), run),
            None => history.record_variant(before, look.clone()),
        }
        self.set_look(scan, variant, look, tx);
        Reply::Changed {
            frames: self
                .docs
                .get(scan)
                .map_or(0, |d| d.file.scan.frames.len() as u32),
        }
    }

    pub(super) fn set_look(
        &mut self,
        scan: &ScanId,
        variant: &VariantId,
        look: VariantLook,
        tx: &mut Tx,
    ) {
        let Some(v) = self.variant_mut(scan, variant) else {
            return;
        };
        v.set_look(look);
        tx.dirty.insert(DocRef::Variant {
            scan: scan.clone(),
            variant: variant.clone(),
        });
        self.show_variant(scan, variant, tx);
        tx.analyse(scan, variant);
        self.render_all(scan, variant, tx);
        self.refresh_summary(scan, tx);
    }

    pub(super) fn show_variant(&self, scan: &ScanId, variant: &VariantId, tx: &mut Tx) {
        if !self.is_open(scan, variant) {
            return;
        }
        let Some(docs) = self.docs.get(scan) else {
            return;
        };
        if let Some(v) = docs.variant(variant) {
            tx.events.push(Event::VariantChanged {
                variant: docs.variant_view(scan, v),
            });
        }
    }
}
