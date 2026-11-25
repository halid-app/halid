//! The open scan (§5.3): its frames' actions, copy and paste, crop mode's
//! draft, the samplers, undo and redo, and the frames as the UI gets them.
//!
//! Every change to frames goes through `change_frames`, which
//! records it in the variant's history, gives the frames new revisions,
//! and asks for their renders.

use std::collections::BTreeSet;

use halid_core::edges::{self, CornersFit, CornersHold};
use halid_core::geometry::{CornerOrigin, Crop, CropHold, ViewTurn};
use halid_core::model::{
    BaseMode, BaseSettings, FilmType, FrameEdit, FrameId, ScanId, ScanSetup, SkipBy, Variant,
    VariantId, VariantLook,
};
use halid_core::LabControl;

use super::{not_found, Core, Lesson, Record, Result, Tx};
use crate::actions::{self, Context};
use crate::contract::*;
use crate::controls::{self, PasteGroup, Scope};
use crate::history::Step;

/// How many frames of a variant flipped by hand make the core offer to
/// flip the whole scan (FR-GEO-03): two, as one is a frame loaded the
/// other way.
const FLIPS_TO_OFFER: usize = 2;

/// A variant's frames flipped by hand: against their scan's mirror.
fn flipped_by_hand(v: &Variant) -> usize {
    v.frames.values().filter(|e| e.geometry.flip).count()
}

impl Core {
    /// Open a variant of a loaded scan: its frames render, and are found
    /// on their captures again.
    pub(super) fn open_variant(
        &mut self,
        scan: ScanId,
        variant: VariantId,
        tx: &mut Tx,
    ) -> Result<Reply> {
        let docs = self.docs.get(&scan).ok_or_else(|| {
            if self.offline.contains(&scan) {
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
        // Detection again, from the engine's cache: where each frame
        // was found, which corners placed by hand can go back to.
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
            offline: self.offline.contains(&scan),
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
            layout: self.layout(scan, frame, &edit_geometry),
            density,
            controls,
            missing: docs.missing.contains(frame),
            problem: docs.problem(variant, frame),
        })
    }

    /// Frames of a variant to the UI again, if it is the one open.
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

    /// A frame's layout, once its capture's size is known.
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

    /// A frame's geometry resolved against its capture, once its size is known.
    fn resolve(
        &self,
        scan: &ScanId,
        frame: &FrameId,
        geometry: &halid_core::Geometry,
    ) -> Option<halid_core::geometry::Resolved> {
        let [w, h] = *self.docs.get(scan)?.captures.get(frame)?;
        Some(geometry.resolve([w as f64, h as f64], self.source(scan)?.optics))
    }

    /// A frame's revision in a variant, given it the first time it's asked
    /// for.
    fn rev(&mut self, scan: &ScanId, variant: &VariantId, frame: &FrameId) -> Option<u64> {
        let next = &mut self.next_rev;
        let revs = &mut self.docs.get_mut(scan)?.session(variant)?.revs;
        Some(*revs.entry(frame.clone()).or_insert_with(|| {
            *next += 1;
            *next
        }))
    }

    /// A new revision of a frame in a variant: its settings or its look
    /// changed, and its next render carries it.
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
        tx: &mut Tx,
    ) -> Result<Reply> {
        let (scan, docs, v) = self.editing()?;
        let (scan, variant) = (scan.clone(), v.meta.id.clone());
        // A variant's setting changes the variant; a preference isn't an action.
        // A run's steps amend the change it made.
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
            frames_per_strip: docs.file.roll.format.frames_per_strip(),
            capture: docs.captures.get(frame).copied(),
            teach: self.prefs.teach_from_placed,
        };
        let changes: Vec<(FrameId, FrameEdit)> = actions::apply(&frames, at, action, &ctx)?
            .into_iter()
            .map(|(j, edit)| (order[j].clone(), edit))
            .collect();
        let source = (frame.clone(), frames[at].clone());
        let record = match run {
            Some(run) => Record::Run(run, source),
            None => Record::From(source),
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

    /// The corners mode's draft fitted to the edges detection found on the
    /// frame's capture (FR-GEO-09).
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

    /// What "Copy" kept, as the UI shows it.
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

    /// The copied settings pasted onto frames of the open variant
    /// (FR-ROLL-02), in the groups given or the last ones.
    pub(super) fn paste(
        &mut self,
        frames: &[FrameId],
        groups: Option<Vec<PasteGroup>>,
        tx: &mut Tx,
    ) -> Result<Reply> {
        let (_, _, from, _) = self.clipboard.clone().ok_or(CommandError::NothingCopied)?;
        let groups = groups.unwrap_or_else(|| self.paste_groups.clone());
        let n = self.onto(frames, None, |to| controls::paste(&from, to, &groups), tx)?;
        if self.paste_groups != groups {
            self.paste_groups = groups;
            tx.events.extend(self.clipboard_event());
        }
        Ok(Reply::Changed { frames: n })
    }

    /// Sync selection (FR-ROLL-03): `from`'s settings, as a paste takes
    /// them, onto `frames`; the clipboard and its groups stay as they are.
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
                |to| controls::paste(&source, to, &groups),
                tx,
            )?,
        })
    }

    /// `from`'s crop and rotation onto `frames` (FR-GEO-08); their corners
    /// stay their own.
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
            frames: self.onto(frames, Some(from), take, tx)?,
        })
    }

    /// Each of `frames` of the open variant made `next` of what it is, as
    /// one change (FR-LAB-11): how many changed. It is recorded on the frame
    /// it was made from too (the first of them, unless said), so an undo
    /// there takes it back.
    fn onto(
        &mut self,
        frames: &[FrameId],
        from: Option<&FrameId>,
        next: impl Fn(&FrameEdit) -> FrameEdit,
        tx: &mut Tx,
    ) -> Result<u32> {
        let (scan, _, v) = self.editing()?;
        let mut changes = Vec::new();
        for id in frames {
            let to = v.frame(id).ok_or_else(|| not_found(Thing::Frame, id))?;
            let n = next(to);
            if n != *to {
                changes.push((id.clone(), n));
            }
        }
        let record = match from.or(frames.first()) {
            Some(id) => Record::From((
                id.clone(),
                v.frame(id)
                    .ok_or_else(|| not_found(Thing::Frame, id))?
                    .clone(),
            )),
            None => Record::Not,
        };
        let (scan, variant) = (scan.clone(), v.meta.id.clone());
        Ok(self.change_frames(&scan, &variant, changes, record, tx))
    }

    /// Frames of the open variant back on their detected corners (FR-GEO-01):
    /// placed corners go, and `change_frames` gives them the detection's.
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

    /// "Flip the whole scan" (FR-GEO-03): the scan's copy of its setup
    /// mirrored the other way, and the library's setup it was made with
    /// too, as the side the next import starts from. Every frame's flip, in
    /// every variant and in their histories, is first put in terms of the
    /// new mirror, which changes no frame's look; then the frames that
    /// aren't flipped by hand flip, each variant's in one change made from
    /// `frame`, which an undo takes back. A frame keeps its state, as with
    /// "Change setup…".
    pub(super) fn flip_scan(&mut self, frame: &FrameId, tx: &mut Tx) -> Result<Reply> {
        let (scan, docs, v) = self.editing()?;
        docs.frame(frame)?;
        let (scan, open) = (scan.clone(), v.meta.id.clone());
        self.turn_frames(&scan, |_| true, tx);
        let docs = self.docs.get_mut(&scan).expect("open");
        let copy = docs.file.scan.setup.get_or_insert_with(ScanSetup::default);
        copy.mirrored = !copy.mirrored;
        let (mirrored, edits) = (copy.mirrored, copy.edits);
        let used = docs.file.scan.scan_setup_id.clone();
        let variants: Vec<VariantId> = docs.variants.iter().map(|v| v.meta.id.clone()).collect();
        tx.dirty.insert(DocRef::Scan { scan: scan.clone() });
        // An edit of the setup: the other scans made with it ask about it
        // when they're opened (FR-LENS-02). This one has it, unless it
        // hadn't the edit before.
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
        let mut changed = 0;
        for variant in &variants {
            let v = self
                .docs
                .get(&scan)
                .and_then(|d| d.variant(variant))
                .expect("listed above");
            let changes: Vec<(FrameId, FrameEdit)> = v
                .frames
                .iter()
                .filter(|(_, e)| e.geometry.flip)
                .map(|(id, e)| {
                    let mut e = e.clone();
                    e.geometry.flip = false;
                    (id.clone(), e)
                })
                .collect();
            let record = v
                .frame(frame)
                .map_or(Record::Not, |e| Record::From((frame.clone(), e.clone())));
            let n = self.change_frames(&scan, variant, changes, record, tx);
            if *variant == open {
                changed = n;
            }
        }
        // Every frame's look has the scan's optics in it: all render again.
        self.render_scan_again(&scan, tx);
        Ok(Reply::Changed { frames: changed })
    }

    /// Every variant's frames put in the terms of the scan's mirror turned
    /// the other way (FR-GEO-03): a frame `keep` picks looks as it did, its
    /// flip and its history turned too; the others turn with the mirror.
    /// The scan's copy of its setup is the caller's to change.
    pub(super) fn turn_frames(
        &mut self,
        scan: &ScanId,
        keep: impl Fn(&FrameEdit) -> bool,
        tx: &mut Tx,
    ) {
        let Some(docs) = self.docs.get_mut(scan) else {
            return;
        };
        let flip = |e: &mut FrameEdit| e.geometry.flip = !e.geometry.flip;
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
                .for_each(|(_, e)| flip(e));
            if let Some(session) = docs.sessions.get_mut(&v.meta.id) {
                session.history.rebase(|id| kept.contains(id), flip);
            }
            tx.dirty.insert(DocRef::Variant {
                scan: scan.clone(),
                variant: v.meta.id.clone(),
            });
        }
    }

    /// Pick neutral's sample (FR-LAB-18): whole C, M and Y steps that make
    /// it neutral, set or only said.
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

    /// The base eyedropper's sample set (FR-CONV-03): only on the rebate,
    /// and then the base is manual, sampled from that frame, for every frame.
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

    /// Undo or redo on `frame`; with `run`, only the change that run made.
    pub(super) fn undo(
        &mut self,
        frame: &FrameId,
        undo: bool,
        run: Option<RunId>,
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
        match if undo {
            history.undo(frame, run)
        } else {
            history.redo(frame, run)
        } {
            None => Ok(Reply::Nothing),
            Some(Step::Frames(changes)) => Ok(Reply::Changed {
                frames: self.change_frames(&key.0, &key.1, changes, Record::Not, tx),
            }),
            Some(Step::Variant(look)) => {
                self.set_look(&key.0, &key.1, look, tx);
                Ok(Reply::Changed {
                    frames: self
                        .docs
                        .get(&key.0)
                        .map_or(0, |d| d.file.scan.frames.len() as u32),
                })
            }
        }
    }

    /// Write new settings for frames of the open variant, and everything that
    /// follows: the history, revisions, events, saving, rendering, and the
    /// roll levels when skips changed. `record` says how the history takes
    /// the change.
    fn change_frames(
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
        // Corners not placed by hand are the detection's, whatever an undo
        // brings back (FR-GEO-01).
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
        // Skipping, and where a frame lies on its capture, change the base
        // and the roll levels; how it's framed doesn't (FR-LVL-05).
        let mut reanalyse = false;
        for (id, mut edit) in changes {
            let slot = v.frame_mut(&id).expect("conformed");
            let skip = slot.is_skipped() != edit.is_skipped();
            // The operator's skip, or unskip, is theirs from then on: the
            // analysis never changes it again (FR-LAB-19). An undo puts back
            // whoever decided before.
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
        // A frame that begins teaching its run, or is placed again while it
        // does: the analysis that follows says what it placed (FR-GEO-11).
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
            Record::From((from, edit)) => session.history.record(Some((from, edit)), &recorded),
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
        for id in &ids {
            self.new_rev(scan, variant, id);
        }
        if offer && self.is_open(scan, variant) {
            tx.events.push(Event::Suggested {
                suggestion: Suggestion::FlipScan { scan: scan.clone() },
            });
        }
        // The UI shows the open variant's frames only: a pick neutral on
        // another one changes it without a word to the view.
        self.show_frames(scan, variant, &ids, tx);
        tx.render(scan, variant, ids);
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

    /// The UI's cursor, written through so reopening restores it
    /// (FR-DATA-04).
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
