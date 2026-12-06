//! The open scan (§5.3): every change to frames goes through `change_frames`.

use std::collections::BTreeSet;

use halid_core::edges::{self, CornersFit, CornersHold};
use halid_core::geometry::{CornerOrigin, Crop, CropHold, ViewTurn};
use halid_core::model::{
    BaseMode, BaseSettings, FilmType, FrameEdit, FrameId, FrameState, ScanId, ScanSetup, SkipBy,
    Variant, VariantId, VariantLook,
};
use halid_core::{LabControl, LabCorrection, StepConvention};

use super::{not_found, Core, Lesson, Record, Result, ScanDocs, Tx};
use crate::actions::{self, Context};
use crate::contract::*;
use crate::controls::{self, PasteGroup, Scope};
use crate::history::{self, Step};
use crate::verdict::Verdict;

/// A change each frame takes on its own, for `Core::onto`.
fn each(
    next: impl Fn(&FrameEdit) -> FrameEdit,
) -> impl FnOnce(&[&FrameEdit]) -> Vec<(usize, FrameEdit)> {
    move |edits| edits.iter().map(|e| next(e)).enumerate().collect()
}

/// Accepted means seen (§5.3): nothing is accepted while a frame it takes is still converting.
fn seen(docs: &ScanDocs, v: &Variant, changes: &[(FrameId, FrameEdit)]) -> Result<()> {
    let mut frames: Vec<u32> = changes
        .iter()
        .filter(|(id, next)| {
            next.state == FrameState::Accepted
                && v.frame(id).is_some_and(|f| f.state != FrameState::Accepted)
                && docs.converting(&v.meta.id, id)
        })
        .filter_map(|(id, _)| docs.file.scan.frame(id).map(|f| f.index))
        .collect();
    frames.sort_unstable();
    if frames.is_empty() {
        Ok(())
    } else {
        Err(CommandError::Converting { frames })
    }
}

/// Two, as one alone is a frame loaded the other way (FR-GEO-03).
const FLIPS_TO_OFFER: usize = 2;

fn flipped_by_hand(v: &Variant) -> usize {
    v.frames.values().filter(|e| e.geometry.flip).count()
}

pub(super) fn flip(e: &mut FrameEdit) {
    e.geometry.flip = !e.geometry.flip;
}

fn half_turn(e: &mut FrameEdit) {
    e.geometry.rotate90 = (e.geometry.rotate90 + 2).rem_euclid(4);
}

impl Core {
    pub(super) fn open_variant(
        &mut self,
        scan: ScanId,
        variant: VariantId,
        tx: &mut Tx,
    ) -> Result<Reply> {
        let docs = self.docs.get(&scan).ok_or_else(|| {
            if self.offline.contains_key(&scan) {
                CommandError::Offline { scan: scan.clone() }
            } else if self.scan_entry(&scan).is_some() {
                self.not_loaded(&scan)
            } else {
                not_found(Thing::Scan, &scan)
            }
        })?;
        if !docs.variants.iter().any(|v| v.meta.id == variant) {
            return Err(not_found(Thing::Variant, &variant));
        }
        self.open = Some((scan.clone(), variant.clone()));
        let snapshot = self.scan_snapshot().expect("just opened");
        tx.render(
            &scan,
            &variant,
            snapshot.frames.iter().map(|f| f.id.clone()),
        );
        // Detection again, from the engine's cache: corners placed by hand can go back to it.
        tx.analyse(&scan, &variant);
        tx.events.push(Event::ScanOpened {
            snapshot: Box::new(snapshot),
        });
        Ok(Reply::Opened {
            newer_setup: self.newer_setup(&scan),
        })
    }

    pub(super) fn scan_snapshot(&mut self) -> Option<ScanSnapshot> {
        let (scan, variant) = self.open.clone()?;
        let ids: Vec<FrameId> = self
            .docs
            .get(&scan)?
            .file
            .scan
            .frame_ids()
            .cloned()
            .collect();
        let frames = ids
            .iter()
            .map(|id| self.frame_view(&scan, &variant, id))
            .collect::<Option<Vec<_>>>()?;
        let docs = self.docs.get(&scan)?;
        let v = docs.variant(&variant)?;
        Some(ScanSnapshot {
            roll: self.roll_of(&scan).ok()?,
            scan: docs.file.scan.clone(),
            variant: VariantView::of(&scan, v, docs.analysis(&variant)),
            frames,
            frames_per_strip: docs.file.roll.format.frames_per_strip(),
            offline: self.offline.contains_key(&scan),
            kept_at: docs.kept_at.clone(),
        })
    }

    pub(super) fn frame_view(
        &mut self,
        scan: &ScanId,
        variant: &VariantId,
        frame: &FrameId,
    ) -> Option<FrameView> {
        let rev = self.rev(scan, variant, frame)?;
        let docs = self.docs.get(scan)?;
        let history = docs.sessions.get(variant).map(|s| &s.history);
        let f = docs.file.scan.frame(frame)?;
        let v = docs.variant(variant)?;
        let edit = v.frame(frame)?.clone();
        let density = self
            .source(scan)
            .map(|s| {
                v.look()
                    .density_digest(frame, &edit, s.flat.as_deref(), &s.optics)
            })
            .unwrap_or_default();
        let edit_geometry = edit.geometry.clone();
        let controls = controls::values(&edit, &docs.rules(v, frame));
        Some(FrameView {
            id: f.id.clone(),
            index: f.index,
            file: f.file.clone(),
            steps: self.prefs.steps.read(edit.lab),
            edit,
            rev,
            can_undo: history.is_some_and(|h| h.can_undo(frame)),
            can_redo: history.is_some_and(|h| h.can_redo(frame)),
            stats: docs.stats(variant, frame).cloned(),
            verdict: docs
                .stats(variant, frame)
                .map(|s| Verdict::of(s, &self.prefs.steps)),
            layout: self.layout(scan, frame, &edit_geometry),
            density,
            controls,
            missing: docs.missing.contains(frame),
            problem: docs.problem(variant, frame),
        })
    }

    pub(super) fn show_frames(
        &mut self,
        scan: &ScanId,
        variant: &VariantId,
        frames: &[FrameId],
        tx: &mut Tx,
    ) {
        if !self.is_open(scan, variant) {
            return;
        }
        let views: Vec<FrameView> = frames
            .iter()
            .filter_map(|id| self.frame_view(scan, variant, id))
            .collect();
        if !views.is_empty() {
            tx.events.push(Event::FramesChanged { frames: views });
        }
    }

    fn layout(
        &self,
        scan: &ScanId,
        frame: &FrameId,
        geometry: &halid_core::Geometry,
    ) -> Option<halid_core::geometry::FrameLayout> {
        let docs = self.docs.get(scan)?;
        let detected = docs.detections.get(frame).copied().flatten();
        Some(
            self.resolve(scan, frame, geometry)?
                .layout(detected.as_ref(), docs.edges.get(frame)),
        )
    }

    fn resolve(
        &self,
        scan: &ScanId,
        frame: &FrameId,
        geometry: &halid_core::Geometry,
    ) -> Option<halid_core::geometry::Resolved> {
        let [w, h] = *self.docs.get(scan)?.captures.get(frame)?;
        Some(geometry.resolve([w as f64, h as f64], self.source(scan)?.optics))
    }

    /// A frame's revision, given the first time it's asked for.
    fn rev(&mut self, scan: &ScanId, variant: &VariantId, frame: &FrameId) -> Option<u64> {
        let next = &mut self.next_rev;
        let revs = &mut self.docs.get_mut(scan)?.session(variant)?.revs;
        Some(*revs.entry(frame.clone()).or_insert_with(|| {
            *next += 1;
            *next
        }))
    }

    pub(super) fn new_rev(&mut self, scan: &ScanId, variant: &VariantId, frame: &FrameId) {
        let Some(session) = self.docs.get_mut(scan).and_then(|d| d.session(variant)) else {
            return;
        };
        self.next_rev += 1;
        session.revs.insert(frame.clone(), self.next_rev);
    }

    pub(super) fn apply_action(
        &mut self,
        frame: &FrameId,
        action: Action,
        moves_to: Option<FrameId>,
        tx: &mut Tx,
    ) -> Result<Reply> {
        let (scan, docs, v) = self.editing()?;
        if let Some(to) = &moves_to {
            docs.frame(to)?;
        }
        let (scan, variant) = (scan.clone(), v.meta.id.clone());
        let run = action.run();
        if let Action::Control { control, op, .. } = &action {
            match control.spec().scope {
                Scope::Variant => {
                    docs.frame(frame)?;
                    let look = controls::apply(*control, op, &v.look(), &())?;
                    return Ok(self.change_variant(&scan, &variant, look, run, tx));
                }
                Scope::Preferences => {
                    return Err(CommandError::WrongScope {
                        control: *control,
                        scope: Scope::Preferences,
                    })
                }
                Scope::Frame => {}
            }
        }
        let (order, frames): (Vec<&FrameId>, Vec<&FrameEdit>) =
            docs.edits(v).map(|(f, edit)| (&f.id, edit)).unzip();
        let at = order
            .iter()
            .position(|id| *id == frame)
            .ok_or_else(|| not_found(Thing::Frame, frame))?;
        let ctx = Context {
            rules: docs.rules(v, frame),
            steps: self.prefs.steps,
            capture: docs.captures.get(frame).copied(),
            teach: self.prefs.teach_from_placed,
        };
        let changes: Vec<(FrameId, FrameEdit)> = actions::apply(&frames, at, action, &ctx)?
            .into_iter()
            .map(|(j, edit)| (order[j].clone(), edit))
            .collect();
        seen(docs, v, &changes)?;
        let source = (frame.clone(), frames[at].clone());
        let record = match (run, moves_to) {
            (Some(run), _) => Record::Run(run, source),
            (None, Some(to)) => Record::Moved(source, to),
            (None, None) => Record::From(source),
        };
        let n = self.change_frames(&scan, &variant, changes, record, tx);
        Ok(Reply::Changed { frames: n })
    }

    /// Crop mode's draft, as the frame would keep it (FR-GEO-02).
    pub(super) fn fit_crop(
        &self,
        frame: &FrameId,
        crop: Option<Crop>,
        hold: CropHold,
        drawn_in: Option<ViewTurn>,
    ) -> Result<Reply> {
        let (scan, _, v) = self.opened()?;
        let edit = v
            .frame(frame)
            .ok_or_else(|| not_found(Thing::Frame, frame))?;
        let resolved = self
            .resolve(scan, frame, &edit.geometry)
            .ok_or(CommandError::NoCapture)?;
        let turn = resolved.view_turn();
        Ok(Reply::Crop {
            crop: resolved.fit_view_crop(crop, hold, drawn_in.unwrap_or(turn)),
            turn,
        })
    }

    /// The corners mode's draft fitted to the edges found on the capture (FR-GEO-09).
    pub(super) fn fit_corners(
        &self,
        frame: &FrameId,
        corners: [[f32; 2]; 4],
        hold: CornersHold,
        how: CornersFit,
    ) -> Result<Reply> {
        let (_, docs, _) = self.opened()?;
        docs.frame(frame)?;
        let [w, h] = docs
            .captures
            .get(frame)
            .ok_or(CommandError::NoCapture)?
            .map(|v| v as f32);
        let found = docs.edges.get(frame).cloned().unwrap_or_default();
        let fitted = edges::fit(
            corners.map(|[x, y]| [x * w, y * h]),
            hold,
            how,
            &found,
            [w, h],
        );
        Ok(Reply::Corners {
            corners: fitted.map(|[x, y]| [x / w, y / h]),
        })
    }

    /// "Copy" (FR-ROLL-01): a frame's settings, kept for the session.
    pub(super) fn copy_settings(&mut self, frame: FrameId, tx: &mut Tx) -> Result<Reply> {
        let (_, docs, v) = self.opened()?;
        let edit = v
            .frame(&frame)
            .ok_or_else(|| not_found(Thing::Frame, &frame))?
            .clone();
        let index = docs.file.scan.frame(&frame).map_or(0, |f| f.index);
        let read = controls::values(&edit, &docs.rules(v, &frame));
        self.clipboard = Some((frame, index, edit, read));
        tx.events.extend(self.clipboard_event());
        Ok(Reply::Done)
    }

    pub(super) fn clipboard_event(&self) -> Option<Event> {
        let (frame, index, edit, read) = self.clipboard.as_ref()?;
        Some(Event::Clipboard {
            copied: Box::new(Copied {
                frame: frame.clone(),
                index: *index,
                edit: edit.clone(),
                controls: read.clone(),
                steps: self.prefs.steps.read(edit.lab),
                groups: self.paste_groups.clone(),
            }),
        })
    }

    /// In the groups given, or the last ones (FR-ROLL-02).
    pub(super) fn paste(
        &mut self,
        frames: &[FrameId],
        groups: Option<Vec<PasteGroup>>,
        tx: &mut Tx,
    ) -> Result<Reply> {
        let (_, _, from, _) = self.clipboard.clone().ok_or(CommandError::NothingCopied)?;
        let groups = groups.unwrap_or_else(|| self.paste_groups.clone());
        let n = self.onto(
            frames,
            None,
            None,
            each(|to| controls::paste(&from, to, &groups)),
            tx,
        )?;
        if self.paste_groups != groups {
            self.paste_groups = groups;
            tx.events.extend(self.clipboard_event());
        }
        Ok(Reply::Changed { frames: n })
    }

    /// As a paste takes them (FR-ROLL-03); the clipboard and its groups stay as they are.
    pub(super) fn sync(
        &mut self,
        from: &FrameId,
        frames: &[FrameId],
        groups: Option<Vec<PasteGroup>>,
        tx: &mut Tx,
    ) -> Result<Reply> {
        let (_, _, v) = self.opened()?;
        let source = v
            .frame(from)
            .ok_or_else(|| not_found(Thing::Frame, from))?
            .clone();
        let groups = groups.unwrap_or_else(|| self.paste_groups.clone());
        Ok(Reply::Changed {
            frames: self.onto(
                frames,
                Some(from),
                None,
                each(|to| controls::paste(&source, to, &groups)),
                tx,
            )?,
        })
    }

    /// Crop and rotation only (FR-GEO-08): the frames' corners stay their own.
    pub(super) fn apply_geometry(
        &mut self,
        from: &FrameId,
        frames: &[FrameId],
        tx: &mut Tx,
    ) -> Result<Reply> {
        let (_, _, v) = self.opened()?;
        let g = v
            .frame(from)
            .ok_or_else(|| not_found(Thing::Frame, from))?
            .geometry
            .clone();
        let take = |to: &FrameEdit| {
            to.edited(|next| {
                (
                    next.geometry.crop,
                    next.geometry.straighten,
                    next.geometry.rotate90,
                    next.geometry.flip,
                ) = (g.crop, g.straighten, g.rotate90, g.flip)
            })
        };
        Ok(Reply::Changed {
            frames: self.onto(frames, Some(from), None, each(take), tx)?,
        })
    }

    /// Accept or skip several frames (§5.3), as a paste goes to them.
    pub(super) fn decide(
        &mut self,
        frames: &[FrameId],
        decision: Decision,
        moves_to: Option<FrameId>,
        tx: &mut Tx,
    ) -> Result<Reply> {
        Ok(Reply::Changed {
            frames: self.onto(
                frames,
                None,
                moves_to,
                |edits| actions::decide(edits, decision),
                tx,
            )?,
        })
    }

    /// One change, recorded on the frame it was made from too, so an undo there takes it back.
    fn onto(
        &mut self,
        frames: &[FrameId],
        from: Option<&FrameId>,
        moves_to: Option<FrameId>,
        next: impl FnOnce(&[&FrameEdit]) -> Vec<(usize, FrameEdit)>,
        tx: &mut Tx,
    ) -> Result<u32> {
        let (scan, docs, v) = self.editing()?;
        if let Some(to) = &moves_to {
            v.frame(to).ok_or_else(|| not_found(Thing::Frame, to))?;
        }
        let edits = frames
            .iter()
            .map(|id| v.frame(id).ok_or_else(|| not_found(Thing::Frame, id)))
            .collect::<Result<Vec<_>>>()?;
        let changes: Vec<(FrameId, FrameEdit)> = next(&edits)
            .into_iter()
            .filter(|(j, n)| n != edits[*j])
            .map(|(j, n)| (frames[j].clone(), n))
            .collect();
        seen(docs, v, &changes)?;
        // Moving on with it, it's taken back from the first frame it changed: where the cursor goes back to.
        let first_changed = moves_to.as_ref().and(changes.first()).map(|(id, _)| id);
        let source = match from.or(first_changed).or(frames.first()) {
            Some(id) => Some((
                id.clone(),
                v.frame(id)
                    .ok_or_else(|| not_found(Thing::Frame, id))?
                    .clone(),
            )),
            None => None,
        };
        let record = match (source, moves_to) {
            (Some(source), Some(to)) => Record::Moved(source, to),
            (Some(source), None) => Record::From(source),
            (None, _) => Record::Not,
        };
        let (scan, variant) = (scan.clone(), v.meta.id.clone());
        Ok(self.change_frames(&scan, &variant, changes, record, tx))
    }

    /// Placed corners go; `change_frames` gives the frames the detection's (FR-GEO-01).
    pub(super) fn detect_again(&mut self, frames: &[FrameId], tx: &mut Tx) -> Result<Reply> {
        let (scan, _, v) = self.editing()?;
        let mut changes = Vec::new();
        for id in frames {
            let edit = v.frame(id).ok_or_else(|| not_found(Thing::Frame, id))?;
            if edit
                .geometry
                .corners
                .is_some_and(|c| c.origin == CornerOrigin::Placed)
            {
                // Detection's corners teach nothing (FR-GEO-11).
                let mut next = edit.clone();
                (next.geometry.corners, next.geometry.teaches) = (None, false);
                changes.push((id.clone(), next));
            }
        }
        let record = changes.first().map_or(Record::Not, |(id, _)| {
            Record::From((id.clone(), v.frame(id).expect("found above").clone()))
        });
        let (scan, variant) = (scan.clone(), v.meta.id.clone());
        let n = self.change_frames(&scan, &variant, changes, record, tx);
        Ok(Reply::Changed { frames: n })
    }

    /// The library's setup flips too, as the side the next import starts from (FR-GEO-03).
    pub(super) fn flip_scan(&mut self, frame: &FrameId, tx: &mut Tx) -> Result<Reply> {
        let (scan, docs, v) = self.editing()?;
        docs.frame(frame)?;
        let (scan, open) = (scan.clone(), v.meta.id.clone());
        self.turn_frames(&scan, |_| true, flip, tx);
        let docs = self.docs.get_mut(&scan).expect("open");
        let copy = docs.file.scan.setup.get_or_insert_with(ScanSetup::default);
        copy.mirrored = !copy.mirrored;
        let (mirrored, edits) = (copy.mirrored, copy.edits);
        let used = docs.file.scan.scan_setup_id.clone();
        tx.dirty.insert(DocRef::Scan { scan: scan.clone() });
        // A setup edit, which other scans ask about (FR-LENS-02); this one, if current, has it.
        if let Some(setup) = self
            .setups
            .iter_mut()
            .find(|s| Some(&s.id) == used.as_ref() && s.mirrored != mirrored)
        {
            setup.mirrored = mirrored;
            setup.edits += 1;
            if edits + 1 == setup.edits {
                self.docs
                    .get_mut(&scan)
                    .and_then(|d| d.file.scan.setup.as_mut())
                    .expect("given above")
                    .edits = setup.edits;
            }
            self.setups_changed(tx);
        }
        let changed = self.change_every_variant(
            &scan,
            &open,
            frame,
            |e| {
                e.geometry.flip.then(|| {
                    let mut e = e.clone();
                    e.geometry.flip = false;
                    e
                })
            },
            tx,
        );
        // Every frame's look has the scan's optics in it: all render again.
        self.render_scan_again(&scan, tx);
        Ok(Reply::Changed { frames: changed })
    }

    /// The whole scan turned 180° (FR-GEO-12): first in its new terms, then every frame turns.
    pub(super) fn turn_scan(&mut self, frame: &FrameId, tx: &mut Tx) -> Result<Reply> {
        let (scan, docs, v) = self.editing()?;
        docs.frame(frame)?;
        let (scan, open) = (scan.clone(), v.meta.id.clone());
        self.turn_frames(&scan, |_| true, half_turn, tx);
        let docs = self.docs.get_mut(&scan).expect("open");
        docs.file.scan.upside_down = !docs.file.scan.upside_down;
        tx.dirty.insert(DocRef::Scan { scan: scan.clone() });
        let turned = |e: &FrameEdit| {
            let mut e = e.clone();
            half_turn(&mut e);
            Some(e)
        };
        let changed = self.change_every_variant(&scan, &open, frame, turned, tx);
        Ok(Reply::Changed { frames: changed })
    }

    /// Each variant's frames as `change` gives them, one change made from `frame`; the open one's count.
    fn change_every_variant(
        &mut self,
        scan: &ScanId,
        open: &VariantId,
        frame: &FrameId,
        change: impl Fn(&FrameEdit) -> Option<FrameEdit>,
        tx: &mut Tx,
    ) -> u32 {
        let variants: Vec<VariantId> = self.docs[scan]
            .variants
            .iter()
            .map(|v| v.meta.id.clone())
            .collect();
        let mut changed = 0;
        for variant in &variants {
            let v = self
                .docs
                .get(scan)
                .and_then(|d| d.variant(variant))
                .expect("listed above");
            let changes: Vec<(FrameId, FrameEdit)> = v
                .frames
                .iter()
                .filter_map(|(id, e)| Some((id.clone(), change(e)?)))
                .collect();
            let record = v
                .frame(frame)
                .map_or(Record::Not, |e| Record::From((frame.clone(), e.clone())));
            let n = self.change_frames(scan, variant, changes, record, tx);
            if variant == open {
                changed = n;
            }
        }
        changed
    }

    /// The frames `keep` picks, in every variant and its history, put in the scan's new terms.
    pub(super) fn turn_frames(
        &mut self,
        scan: &ScanId,
        keep: impl Fn(&FrameEdit) -> bool,
        turn: impl Fn(&mut FrameEdit),
        tx: &mut Tx,
    ) {
        let Some(docs) = self.docs.get_mut(scan) else {
            return;
        };
        for v in &mut docs.variants {
            let kept: BTreeSet<FrameId> = v
                .frames
                .iter()
                .filter(|(_, e)| keep(e))
                .map(|(id, _)| id.clone())
                .collect();
            if kept.is_empty() {
                continue;
            }
            v.frames
                .iter_mut()
                .filter(|(id, _)| kept.contains(*id))
                .for_each(|(_, e)| turn(e));
            if let Some(session) = docs.sessions.get_mut(&v.meta.id) {
                session.history.rebase(|id| kept.contains(id), &turn);
            }
            tx.dirty.insert(DocRef::Variant {
                scan: scan.clone(),
                variant: v.meta.id.clone(),
            });
        }
    }

    /// Pick neutral's whole C, M and Y steps (FR-LAB-18), set or only said.
    pub(super) fn neutral_sampled(
        &mut self,
        scan: &ScanId,
        variant: &VariantId,
        frame: FrameId,
        n: [f32; 3],
        apply: bool,
        tx: &mut Tx,
    ) -> Result<Reply> {
        let v = self
            .variant_mut(scan, variant)
            .ok_or_else(|| not_found(Thing::Variant, variant))?;
        if v.meta.film_type == FilmType::Bw {
            return Err(CommandError::Inactive {
                control: LabControl::C,
            });
        }
        let edit = v
            .frame(&frame)
            .ok_or_else(|| not_found(Thing::Frame, &frame))?
            .clone();
        let under = v.recipe.as_ref().map(|r| r.steps).unwrap_or_default();
        let lab = actions::neutral(edit.lab, under, n, &self.prefs.lab);
        if !apply {
            return Ok(Reply::NeutralPicked {
                steps: self.prefs.steps.read(lab),
            });
        }
        let mut next = edit.clone();
        next.set_lab(lab);
        let changes = if next == edit {
            Vec::new()
        } else {
            vec![(frame.clone(), next)]
        };
        Ok(Reply::Changed {
            frames: self.change_frames(scan, variant, changes, Record::From((frame, edit)), tx),
        })
    }

    /// Only on the rebate; the base is then manual, from that frame, for every frame (FR-CONV-03).
    pub(super) fn base_sampled(
        &mut self,
        scan: &ScanId,
        variant: &VariantId,
        frame: &FrameId,
        on: Surface,
        base: Option<[f32; 3]>,
        tx: &mut Tx,
    ) -> Result<Reply> {
        let (Surface::Rebate, Some(base)) = (on, base) else {
            return Err(CommandError::NotOnRebate { on });
        };
        let docs = self
            .docs
            .get(scan)
            .ok_or_else(|| not_found(Thing::Scan, scan))?;
        let index = docs.frame(frame)?.index;
        let v = docs
            .variant(variant)
            .ok_or_else(|| not_found(Thing::Variant, variant))?;
        let look = VariantLook {
            base: BaseSettings {
                mode: BaseMode::Manual,
                rgb: Some(base),
                frame: Some(index),
                ..v.base.clone()
            },
            ..v.look()
        };
        Ok(self.change_variant(scan, variant, look, None, tx))
    }

    /// Undo or redo on `frame`, or from where the change it stepped was made (FR-LAB-11).
    pub(super) fn undo(
        &mut self,
        frame: &FrameId,
        undo: bool,
        only: Option<Only>,
        tx: &mut Tx,
    ) -> Result<Reply> {
        let (scan, docs, v) = self.editing()?;
        docs.frame(frame)?;
        let key = (scan.clone(), v.meta.id.clone());
        let history = &mut self
            .docs
            .get_mut(&key.0)
            .and_then(|d| d.session(&key.1))
            .ok_or(CommandError::NoOpenScan)?
            .history;
        let step = if undo {
            history.undo(frame, only)
        } else {
            history.redo(frame, only)
        };
        match step {
            None => Ok(Reply::Nothing),
            Some(Step::Frames { from, changes }) => {
                let scan = &self.docs.get(&key.0).expect("open").file.scan;
                let frames = changes.iter().filter_map(|(id, ..)| scan.frame(id));
                let frames = frames.map(|f| f.index).collect();
                let change = change_of(&from, &changes, &self.prefs.steps);
                self.change_frames(&key.0, &key.1, restored(changes, undo), Record::Not, tx);
                Ok(Reply::Stepped {
                    frame: from,
                    frames,
                    change,
                })
            }
            Some(Step::Variant { look, changes }) => {
                self.set_look(&key.0, &key.1, look, tx);
                self.change_frames(&key.0, &key.1, restored(changes, undo), Record::Not, tx);
                Ok(Reply::Stepped {
                    frame: frame.clone(),
                    frames: Vec::new(),
                    change: Change::Variant,
                })
            }
        }
    }

    /// The one way frames change: history, revisions, events, saving, renders and roll levels.
    pub(super) fn change_frames(
        &mut self,
        scan: &ScanId,
        variant: &VariantId,
        changes: Vec<(FrameId, FrameEdit)>,
        record: Record,
        tx: &mut Tx,
    ) -> u32 {
        if changes.is_empty() {
            return 0;
        }
        // Corners not placed by hand are the detection's, whatever an undo brings back (FR-GEO-01).
        let changes: Vec<(FrameId, FrameEdit)> = changes
            .into_iter()
            .map(|(id, mut edit)| {
                if let Some(&corners) = self.docs.get(scan).and_then(|d| d.detections.get(&id)) {
                    edit.geometry.take_detected(corners);
                }
                (id, edit)
            })
            .collect();
        let docs = self.docs.get_mut(scan).expect("open");
        let v = docs
            .variants
            .iter_mut()
            .find(|v| &v.meta.id == variant)
            .expect("open");
        let mut recorded = Vec::with_capacity(changes.len());
        // Skips and where a frame lies change the base and levels; framing doesn't (FR-LVL-05).
        let mut reanalyse = false;
        for (id, mut edit) in changes {
            let slot = v.frame_mut(&id).expect("conformed");
            let skip = slot.is_skipped() != edit.is_skipped();
            // The operator's skip is theirs from then on (FR-LAB-19); an undo restores who decided.
            if skip && !matches!(record, Record::Not) {
                edit.skip_by = SkipBy::Operator;
            }
            reanalyse |= skip || slot.geometry.for_roll() != edit.geometry.for_roll();
            recorded.push((id, std::mem::replace(slot, edit.clone()), edit));
        }
        // A second frame flipped by hand: the whole scan may be mirrored.
        let after = flipped_by_hand(v);
        let turned = |on: bool| {
            recorded
                .iter()
                .filter(|(_, b, a)| a.geometry.flip == on && b.geometry.flip != on)
                .count()
        };
        let before = after + turned(false) - turned(true);
        let offer =
            !matches!(record, Record::Not) && before < FLIPS_TO_OFFER && after >= FLIPS_TO_OFFER;
        // A frame teaching its run: the analysis that follows says what it placed (FR-GEO-11).
        let taught = recorded
            .iter()
            .find(|(_, b, a)| {
                a.geometry.teaches
                    && (!b.geometry.teaches || b.geometry.corners != a.geometry.corners)
            })
            .and_then(|(id, _, _)| docs.file.scan.frame(id))
            .map(|f| f.index);
        let session = docs.session(variant).expect("open");
        match &record {
            Record::Not => {}
            Record::WithLatest => session.history.record_with_latest(&recorded),
            Record::From((from, edit)) => session.history.record(Some((from, edit)), &recorded),
            Record::Moved((from, edit), to) => {
                session.history.record_moved((from, edit), &recorded, to)
            }
            Record::Run(run, (from, edit)) => {
                session
                    .history
                    .record_run(Some((from, edit)), &recorded, *run)
            }
        }
        if let Some(frame) = taught.filter(|_| !matches!(record, Record::Not)) {
            session.lesson = Some(Lesson { frame, placed: 0 });
        }
        let ids: Vec<FrameId> = recorded.iter().map(|(id, _, _)| id.clone()).collect();
        // An accept or a skip changes no picture: a new revision would only swap each for the same.
        let redrawn: Vec<FrameId> = recorded
            .iter()
            .filter(|(_, before, after)| before.as_rendered() != after.as_rendered())
            .map(|(id, _, _)| id.clone())
            .collect();
        for id in &redrawn {
            self.new_rev(scan, variant, id);
        }
        if offer && self.is_open(scan, variant) {
            tx.events.push(Event::Suggested {
                suggestion: Suggestion::FlipScan { scan: scan.clone() },
            });
        }
        // Only the open variant's frames are on show; others change without a word to the view.
        self.show_frames(scan, variant, &ids, tx);
        tx.render(scan, variant, redrawn);
        if reanalyse {
            tx.analyse(scan, variant);
        }
        tx.dirty.insert(DocRef::Variant {
            scan: scan.clone(),
            variant: variant.clone(),
        });
        self.refresh_summary(scan, tx);
        recorded.len() as u32
    }

    /// Written through, so reopening restores it (FR-DATA-04).
    pub(super) fn set_active_frame(&mut self, frame: &FrameId, tx: &mut Tx) -> Result<Reply> {
        let (scan, docs, v) = self.opened()?;
        let index = docs.frame(frame)?.index;
        let (scan, variant) = (scan.clone(), v.meta.id.clone());
        let v = self
            .variant_mut(&scan, &variant)
            .ok_or(CommandError::NoOpenScan)?;
        if v.strip.active_frame != index {
            v.strip.active_frame = index;
            tx.dirty.insert(DocRef::Variant { scan, variant });
        }
        Ok(Reply::Done)
    }
}

fn restored(
    changes: Vec<(FrameId, FrameEdit, FrameEdit)>,
    undo: bool,
) -> Vec<(FrameId, FrameEdit)> {
    changes
        .into_iter()
        .map(|(id, before, after)| (id, if undo { before } else { after }))
        .collect()
}

/// Described from the frame it was stepped from when that changed, or the first that did.
fn change_of(
    from: &FrameId,
    changes: &[(FrameId, FrameEdit, FrameEdit)],
    steps: &StepConvention,
) -> Change {
    let Some((_, before, after)) = changes
        .iter()
        .find(|(id, ..)| id == from)
        .or(changes.first())
    else {
        return Change::Frames;
    };
    let decided = changes
        .iter()
        .all(|(_, b, a)| history::decision(b, a).is_some());
    if let Some(change) = history::decision(before, after).filter(|_| decided) {
        return change;
    }
    let by = |b: &FrameEdit, a: &FrameEdit| {
        let by = |c| (a.lab.get(c) - b.lab.get(c)) * steps.sign(c);
        LabCorrection {
            d: by(LabControl::D),
            c: by(LabControl::C),
            m: by(LabControl::M),
            y: by(LabControl::Y),
            k: by(LabControl::K),
            s: by(LabControl::S),
        }
    };
    let lab_only = |b: &FrameEdit, a: &FrameEdit| {
        FrameEdit {
            state: a.state,
            skip_by: a.skip_by,
            lab: a.lab,
            ..b.clone()
        } == *a
    };
    let delta = by(before, after);
    if changes
        .iter()
        .all(|(_, b, a)| lab_only(b, a) && by(b, a) == delta)
    {
        Change::Steps { by: delta }
    } else {
        Change::Frames
    }
}
