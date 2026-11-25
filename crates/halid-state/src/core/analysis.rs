//! Analysing and rendering a variant (§9.4): the effects that ask the
//! shell to, what they render from (the scan's folder, flat-field and
//! optics), and what the shell reports back: a variant's base and roll
//! levels, and where detection found each frame (FR-GEO-01). Where previews
//! render follows the preference and the GPU (FR-VIEW-05).

use std::collections::{BTreeMap, BTreeSet};

use halid_core::edges::Edges;
use halid_core::geometry::{CornerOrigin, Corners};
use halid_core::model::{BaseMode, FrameEdit, FrameId, FrameState, ScanId, SkipBy, VariantId};
use halid_core::Levels;

use super::{not_found, Core, Lesson, Rendering, Result, SampleJob, Stage, Tx};
use crate::contract::*;
use crate::preview;

impl Core {
    /// What the shell samples a frame of the open scan with (pick neutral,
    /// the base eyedropper, §9.3): its render's inputs.
    pub(crate) fn sample_job(&self, frame: &FrameId) -> Result<SampleJob> {
        let (scan, docs, v) = self.editing()?;
        let variant = &v.meta.id;
        docs.frame(frame)?;
        let Some(Rendering {
            source,
            look,
            lab,
            mut frames,
        }) = self.rendering(scan, variant, &BTreeSet::from([frame.clone()]))
        else {
            return Err(not_found(Thing::Frame, frame));
        };
        Ok(SampleJob {
            scan: scan.clone(),
            variant: variant.clone(),
            source,
            look,
            lab,
            frame: frames.remove(0),
        })
    }

    pub(super) fn preview_mode(&self) -> PreviewMode {
        preview::mode(self.prefs.preview, &self.gpu)
    }

    /// What the UI found of the GPU (FR-VIEW-05), and where previews render
    /// with it.
    pub(super) fn report_gpu(&mut self, report: GpuReport, tx: &mut Tx) {
        let was = self.preview_mode();
        self.gpu = preview::status(report);
        let mode = self.preview_mode();
        if mode != was {
            tx.events.push(Event::PreviewMode { mode });
        }
    }

    /// What a scan renders from: its folder, the flat-field of its own copy
    /// of its setup, and its optics. A flat-field file that is missing is
    /// left out until it is found again.
    pub(super) fn source(&self, scan: &ScanId) -> Option<Source> {
        let docs = self.docs.get(scan)?;
        let flat = docs.flat_field().filter(|f| !self.flat_missing(f));
        let optics = docs.file.scan.optics(docs.file.roll.format);
        Some(Source {
            folder: self.folder(scan)?,
            flat,
            optics,
        })
    }

    /// Every frame of a variant changes its look (a new base, levels or film
    /// type): new revisions, and renders of them all. The open variant's
    /// frames go to the UI again.
    pub(super) fn render_all(&mut self, scan: &ScanId, variant: &VariantId, tx: &mut Tx) {
        let ids: Vec<FrameId> = self
            .docs
            .get(scan)
            .map(|d| d.file.scan.frame_ids().cloned().collect())
            .unwrap_or_default();
        for id in &ids {
            self.new_rev(scan, variant, id);
        }
        self.show_frames(scan, variant, &ids, tx);
        tx.render(scan, variant, ids);
    }

    /// An analysis of a variant as it is now, at a new revision: what one
    /// still under way finds from now on is superseded.
    pub(super) fn analyse_effect(&mut self, scan: &ScanId, variant: &VariantId) -> Option<Effect> {
        let docs = self.docs.get(scan)?;
        let v = docs.variant(variant)?;
        let frames = docs
            .edits(v)
            .map(|(f, edit)| AnalyseFrame {
                frame: f.id.clone(),
                file: f.file.clone(),
                geometry: edit.geometry.for_roll(),
                skipped: edit.is_skipped(),
                find_blank: self.prefs.skip_blanks && finds_blank(edit),
            })
            .collect();
        let (source, look) = (self.source(scan)?, v.look());
        let session = self.docs.get_mut(scan)?.session(variant)?;
        self.next_rev += 1;
        session.analysis_rev = self.next_rev;
        Some(Effect::Analyse {
            scan: scan.clone(),
            variant: variant.clone(),
            rev: self.next_rev,
            source,
            look,
            frames,
        })
    }

    /// Whether what a variant's analysis at `rev` found is superseded: a
    /// newer analysis has been asked for since, a change made while it ran,
    /// and what that one finds is coming. Like an older revision's render,
    /// it is dropped, whichever finishes first: its base, levels and blank
    /// frames are those of settings the variant no longer has.
    fn superseded(&self, scan: &ScanId, variant: &VariantId, rev: u64) -> bool {
        self.docs
            .get(scan)
            .and_then(|d| d.sessions.get(variant))
            .is_some_and(|s| rev < s.analysis_rev)
    }

    /// Where a scan's frames' files are, for their embedded previews.
    pub(super) fn frame_files_effect(&self, scan: &ScanId) -> Option<Effect> {
        let frames = self.docs.get(scan)?.file.scan.frames.clone();
        Some(Effect::FrameFiles {
            scan: scan.clone(),
            folder: self.folder(scan)?,
            frames,
        })
    }

    pub(super) fn render_effect(
        &self,
        scan: &ScanId,
        variant: &VariantId,
        ids: &BTreeSet<FrameId>,
    ) -> Option<Effect> {
        let Rendering {
            source,
            look,
            lab,
            frames,
        } = self.rendering(scan, variant, ids)?;
        Some(Effect::Render {
            scan: scan.clone(),
            variant: variant.clone(),
            source,
            look,
            lab,
            frames,
        })
    }

    pub(super) fn rendering(
        &self,
        scan: &ScanId,
        variant: &VariantId,
        ids: &BTreeSet<FrameId>,
    ) -> Option<Rendering> {
        let docs = self.docs.get(scan)?;
        let v = docs.variant(variant)?;
        let source = self.source(scan)?;
        let (look, lab) = (v.look(), self.prefs.lab);
        let frames = docs
            .edits(v)
            .filter(|(f, _)| ids.contains(&f.id))
            .map(|(f, edit)| {
                let edit = edit.clone();
                let rev = docs
                    .sessions
                    .get(variant)
                    .and_then(|s| s.revs.get(&f.id))
                    .copied()
                    .unwrap_or_default();
                let digest = look.digest(&edit, &lab, source.flat.as_deref(), &source.optics);
                RenderFrame {
                    frame: f.id.clone(),
                    index: f.index,
                    file: f.file.clone(),
                    rev,
                    edit,
                    look: digest,
                }
            })
            .collect();
        Some(Rendering {
            source,
            look,
            lab,
            frames,
        })
    }

    /// A variant's film base, its frames' scan exposures and its roll
    /// levels, worked out from its frames (FR-CONV-02, FR-LVL-06): when they
    /// changed, every frame renders again. The exposures are kept in either
    /// base mode, as a manual base follows them too (FR-CONV-03); like the
    /// base, they aren't a change to undo. The blank frames it found start
    /// skipped (FR-LAB-19). A superseded analysis's are dropped.
    #[allow(clippy::too_many_arguments)] // `Fact::Analysed`'s seven fields, as each fact's handler takes its own
    pub(super) fn analysed(
        &mut self,
        scan: &ScanId,
        variant: &VariantId,
        rev: u64,
        base: Option<[f32; 3]>,
        exposure: BTreeMap<FrameId, f32>,
        roll: Option<Levels>,
        blanks: Vec<FoundBlank>,
        tx: &mut Tx,
    ) -> Reply {
        if self.superseded(scan, variant, rev) {
            return Reply::Done;
        }
        self.lesson_learned(scan, variant, tx);
        let cleared = self
            .docs
            .get_mut(scan)
            .and_then(|d| d.session(variant))
            .is_some_and(|s| s.analysis.take().is_some());
        self.found_blanks(scan, variant, blanks, tx);
        let Some(v) = self.variant_mut(scan, variant) else {
            return Reply::Nothing;
        };
        let mut changed = false;
        if v.base.mode == BaseMode::Auto && base.is_some() && v.base.rgb != base {
            v.base.rgb = base;
            changed = true;
        }
        if v.base.exposure != exposure {
            v.base.exposure = exposure;
            changed = true;
        }
        if v.levels.roll != roll {
            v.levels.roll = roll;
            changed = true;
        }
        if !changed {
            if cleared {
                self.show_variant(scan, variant, tx);
            }
            return Reply::Done;
        }
        tx.dirty.insert(DocRef::Variant {
            scan: scan.clone(),
            variant: variant.clone(),
        });
        self.show_variant(scan, variant, tx);
        self.render_all(scan, variant, tx);
        self.refresh_summary(scan, tx);
        Reply::Done
    }

    /// What an analysis found of the frames it was to decide the skip of
    /// (FR-LAB-19): a blank one starts skipped, the app's to say why; one
    /// the app skipped that isn't blank any more opens again. A frame whose
    /// skip someone else has decided since is left be. Like the roll levels,
    /// it is not a change to undo.
    pub(super) fn found_blanks(
        &mut self,
        scan: &ScanId,
        variant: &VariantId,
        blanks: Vec<FoundBlank>,
        tx: &mut Tx,
    ) {
        let Some(v) = self.variant_mut(scan, variant) else {
            return;
        };
        let mut changed = Vec::new();
        for found in blanks {
            let Some(edit) = v.frame_mut(&found.frame).filter(|e| finds_blank(e)) else {
                continue;
            };
            let next = match found.blank {
                Some(blank) => FrameEdit {
                    state: FrameState::Skipped,
                    skip_by: SkipBy::App(blank),
                    ..edit.clone()
                },
                None if matches!(edit.skip_by, SkipBy::App(_)) => FrameEdit {
                    skip_by: SkipBy::Nobody,
                    ..edit.clone()
                }
                .reopen(),
                None => continue,
            };
            if next != *edit {
                *edit = next;
                changed.push(found.frame);
            }
        }
        if changed.is_empty() {
            return;
        }
        tx.dirty.insert(DocRef::Variant {
            scan: scan.clone(),
            variant: variant.clone(),
        });
        self.show_frames(scan, variant, &changed, tx);
        self.refresh_summary(scan, tx);
    }

    /// A variant's analysis that found no base and levels: it says why
    /// until one does.
    pub(super) fn analysis_failed(
        &mut self,
        scan: &ScanId,
        variant: &VariantId,
        rev: u64,
        problem: AnalysisProblem,
        tx: &mut Tx,
    ) {
        if self.superseded(scan, variant, rev) {
            return;
        }
        self.lesson_learned(scan, variant, tx);
        let Some(session) = self.docs.get_mut(scan).and_then(|d| d.session(variant)) else {
            return;
        };
        if session.analysis.replace(problem) != Some(problem) {
            self.show_variant(scan, variant, tx);
        }
    }

    /// A frame rendered at `rev`: its stats, and its capture's size, which
    /// lays it out. An older revision's render is superseded.
    #[allow(clippy::too_many_arguments)] // `Fact::Rendered`'s six fields, as each fact's handler takes its own
    pub(super) fn rendered(
        &mut self,
        scan: &ScanId,
        variant: &VariantId,
        frame: FrameId,
        rev: u64,
        stats: RenderStats,
        capture: [u32; 2],
        tx: &mut Tx,
    ) {
        if self
            .importing
            .get_mut(scan)
            .is_some_and(|imp| imp.reached(Stage::Rendered, &frame))
        {
            self.import_progress(scan, tx);
        }
        let Some(docs) = self.docs.get_mut(scan) else {
            return;
        };
        let new_capture = docs.captures.insert(frame.clone(), capture) != Some(capture);
        let Some(session) = docs.session(variant) else {
            return;
        };
        if session
            .revs
            .get(&frame)
            .is_some_and(|&current| rev < current)
        {
            return;
        }
        session.stats.insert(frame.clone(), stats.clone());
        let recovered = session.failed.remove(&frame).is_some();
        if self.is_open(scan, variant) {
            // The first render tells the frame's size: its layout follows.
            if new_capture || recovered {
                self.show_frames(scan, variant, std::slice::from_ref(&frame), tx);
            }
            tx.events.push(Event::FrameRendered { frame, rev, stats });
        }
    }

    /// The analysis that followed a frame's teaching is in (FR-GEO-11): the
    /// open variant's says how many frames to check it placed again.
    fn lesson_learned(&mut self, scan: &ScanId, variant: &VariantId, tx: &mut Tx) {
        let Some(Lesson { frame, placed }) = self
            .docs
            .get_mut(scan)
            .and_then(|d| d.session(variant))
            .and_then(|s| s.lesson.take())
        else {
            return;
        };
        if self.is_open(scan, variant) {
            tx.events.push(Event::Taught {
                frame,
                frames: placed,
            });
        }
    }

    /// A frame that couldn't be rendered at `rev`: it says why until a
    /// render of it succeeds. An older revision's report is superseded.
    pub(super) fn render_failed(
        &mut self,
        scan: &ScanId,
        variant: &VariantId,
        frame: FrameId,
        rev: u64,
        problem: FileProblem,
        tx: &mut Tx,
    ) {
        let Some(session) = self.docs.get_mut(scan).and_then(|d| d.session(variant)) else {
            return;
        };
        if session
            .revs
            .get(&frame)
            .is_some_and(|&current| rev < current)
        {
            return;
        }
        if session.failed.insert(frame.clone(), problem) != Some(problem) {
            self.show_frames(scan, variant, std::slice::from_ref(&frame), tx);
        }
        if self.import_failed(scan, &frame) {
            self.import_progress(scan, tx);
        }
    }

    /// A frame of a scan to the UI again, in the variant open, if it is
    /// one of the scan's.
    pub(super) fn frame_changed(&mut self, scan: &ScanId, frame: &FrameId, tx: &mut Tx) {
        let Some((_, variant)) = self.open.clone() else {
            return;
        };
        self.show_frames(scan, &variant, std::slice::from_ref(frame), tx);
    }

    /// A frame found on its capture (FR-GEO-01): remembered, with the edges
    /// found there (FR-GEO-09), and written into the frame in every variant,
    /// except over corners placed by hand. Like the roll levels, it is not a
    /// change to undo. A superseded analysis's is dropped: the newer one
    /// finds every frame again.
    #[allow(clippy::too_many_arguments)] // `Fact::FrameDetected`'s six fields, as each fact's handler takes its own
    pub(super) fn detected(
        &mut self,
        scan: ScanId,
        variant: &VariantId,
        rev: u64,
        frame: FrameId,
        corners: Option<Corners>,
        edges: Edges,
        tx: &mut Tx,
    ) {
        if self.superseded(&scan, variant, rev) {
            return;
        }
        let Some(docs) = self.docs.get_mut(&scan) else {
            return;
        };
        docs.detections.insert(frame.clone(), corners);
        // The edges lay the frame out, once its capture's size is known.
        let found = docs
            .edges
            .insert(frame.clone(), edges.clone())
            .unwrap_or_default()
            != edges
            && docs.captures.contains_key(&frame);
        let mut changed = Vec::new();
        for v in &mut docs.variants {
            // An accepted frame keeps the geometry it was accepted with: a
            // detection that comes later waits until the frame is changed
            // again, when `change_frames` takes it (§5.3).
            if v.frame_mut(&frame).is_some_and(|edit| {
                edit.state != FrameState::Accepted && edit.geometry.take_detected(corners)
            }) {
                changed.push(v.meta.id.clone());
            }
        }
        // New edges alone change only the frame's layout.
        if found && !changed.iter().any(|v| self.is_open(&scan, v)) {
            self.frame_changed(&scan, &frame, tx);
        }
        // A frame to check the analysed variant's teacher placed again (FR-GEO-11).
        if corners.is_some_and(|c| c.origin == CornerOrigin::Unsure) && changed.contains(variant) {
            if let Some(lesson) = self
                .docs
                .get_mut(&scan)
                .and_then(|d| d.session(variant))
                .and_then(|s| s.lesson.as_mut())
            {
                lesson.placed += 1;
            }
        }
        for variant in changed {
            self.new_rev(&scan, &variant, &frame);
            self.show_frames(&scan, &variant, std::slice::from_ref(&frame), tx);
            tx.render(&scan, &variant, [frame.clone()]);
            tx.dirty.insert(DocRef::Variant {
                scan: scan.clone(),
                variant,
            });
            self.refresh_summary(&scan, tx);
        }
        if let Some(imp) = self
            .importing
            .get_mut(&scan)
            .filter(|imp| imp.frames.contains(&frame))
        {
            imp.reached(Stage::Detected, &frame);
            if corners.is_some_and(|c| c.origin == CornerOrigin::Unsure) {
                imp.check.insert(frame);
            } else {
                imp.check.remove(&frame);
            }
            self.import_progress(&scan, tx);
        }
    }
}

/// Whether the analysis decides a frame's skip (FR-LAB-19): nobody else
/// has, and it is as the analysis left it, at auto or skipped by it. A
/// corrected or accepted frame is the operator's.
pub(super) fn finds_blank(edit: &FrameEdit) -> bool {
    match edit.skip_by {
        SkipBy::App(_) => edit.state == FrameState::Skipped,
        SkipBy::Nobody => edit.state == FrameState::Auto,
        SkipBy::Operator => false,
    }
}
