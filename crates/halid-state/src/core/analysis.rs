//! Analysing and rendering a variant (§9.4): the effects that ask the shell, and what it reports.

use std::collections::{BTreeMap, BTreeSet};

use halid_core::edges::Edges;
use halid_core::geometry::{CornerOrigin, Corners};
use halid_core::model::{
    BaseMode, FilmType, FrameEdit, FrameId, FrameState, ScanId, SkipBy, StockAxis, VariantId,
};
use halid_core::neutral::NeutralAxis;
use halid_core::Levels;

use super::{not_found, Core, Lesson, Rendering, Result, SampleJob, Stage, Tx};
use crate::contract::*;
use crate::preview;
use crate::verdict::Verdict;

impl Core {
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

    pub(super) fn report_gpu(&mut self, report: GpuReport, tx: &mut Tx) {
        let was = self.preview_mode();
        self.gpu = preview::status(report);
        let mode = self.preview_mode();
        if mode != was {
            tx.events.push(Event::PreviewMode { mode });
        }
    }

    /// A missing flat-field file is left out until it is found again.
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

    /// At a new revision, so what one still under way finds is superseded.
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
        let stock_axis = self.stock_axis(scan, variant);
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
            stock_axis,
        })
    }

    /// FR-LVL-07: the variant's own copy while its stock and setup are still those, else the library's.
    fn stock_axis(&self, scan: &ScanId, variant: &VariantId) -> Option<StockAxis> {
        let (roll, _) = self.scan_entry(scan)?;
        let docs = self.docs.get(scan)?;
        let v = docs.variant(variant)?;
        if v.meta.film_type != FilmType::C41 {
            return None;
        }
        let stock = roll.meta.stock.as_ref()?.id.clone();
        let setup = docs.file.scan.scan_setup_id.clone()?;
        if let Some(kept) = v
            .stock_axis
            .as_ref()
            .filter(|k| k.stock == stock && k.setup == setup)
        {
            return Some(kept.clone());
        }
        // One axis a scan: its variants share its pixels.
        let axes: Vec<NeutralAxis> = self
            .rolls
            .iter()
            .filter(|r| r.meta.stock.as_ref().is_some_and(|s| s.id == stock))
            .flat_map(|r| &r.scans)
            .filter_map(|e| {
                let summary = e.summary.as_ref()?;
                (summary.scan_setup_id.as_ref() == Some(&setup)).then_some(())?;
                summary
                    .variants
                    .iter()
                    .filter(|s| &e.id != scan || &s.id != variant)
                    .find_map(|s| s.neutral_axis)
            })
            .collect();
        Some(StockAxis {
            stock,
            setup,
            axis: NeutralAxis::median(&axes)?,
        })
    }

    /// A newer analysis was asked for since: what this one found is of settings no longer there.
    fn superseded(&self, scan: &ScanId, variant: &VariantId, rev: u64) -> bool {
        self.docs
            .get(scan)
            .and_then(|d| d.sessions.get(variant))
            .is_some_and(|s| rev < s.analysis_rev)
    }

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

    /// Exposures are kept in either base mode, as a manual base follows them too (FR-CONV-03).
    #[allow(clippy::too_many_arguments)] // `Fact::Analysed`'s nine fields, as each fact's handler takes its own
    pub(super) fn analysed(
        &mut self,
        scan: &ScanId,
        variant: &VariantId,
        rev: u64,
        base: Option<[f32; 3]>,
        exposure: BTreeMap<FrameId, f32>,
        roll: Option<Levels>,
        neutral_axis: Option<NeutralAxis>,
        stock_axis: Option<StockAxis>,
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
        // Kept once taken, so the scan doesn't follow the library's later rolls (FR-LVL-07).
        let stock_axis = stock_axis.or_else(|| v.stock_axis.clone());
        let recorded = v.neutral_axis != neutral_axis || v.stock_axis != stock_axis;
        v.neutral_axis = neutral_axis;
        v.stock_axis = stock_axis;
        if changed || recorded {
            tx.dirty.insert(DocRef::Variant {
                scan: scan.clone(),
                variant: variant.clone(),
            });
            self.refresh_summary(scan, tx);
        }
        if !changed {
            if cleared {
                self.show_variant(scan, variant, tx);
            }
            return Reply::Done;
        }
        self.show_variant(scan, variant, tx);
        self.render_all(scan, variant, tx);
        Reply::Done
    }

    /// A frame whose skip someone else has decided since is left be (FR-LAB-19).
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
            let verdict = Verdict::of(&stats, &self.prefs.steps);
            tx.events.push(Event::FrameRendered {
                frame,
                rev,
                stats,
                verdict,
            });
        }
    }

    /// After a frame's teaching (FR-GEO-11): how many frames to check it placed again.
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

    pub(super) fn frame_changed(&mut self, scan: &ScanId, frame: &FrameId, tx: &mut Tx) {
        let Some((_, variant)) = self.open.clone() else {
            return;
        };
        self.show_frames(scan, &variant, std::slice::from_ref(frame), tx);
    }

    /// Written into the frame in every variant, except over corners placed by hand (FR-GEO-01).
    #[allow(clippy::too_many_arguments)] // `Fact::FrameDetected`'s seven fields, as each fact's handler takes its own
    pub(super) fn detected(
        &mut self,
        scan: ScanId,
        variant: &VariantId,
        rev: u64,
        frame: FrameId,
        corners: Option<Corners>,
        edges: Edges,
        base_clips: bool,
        tx: &mut Tx,
    ) {
        if self.superseded(&scan, variant, rev) {
            return;
        }
        let Some(docs) = self.docs.get_mut(&scan) else {
            return;
        };
        docs.detections.insert(frame.clone(), corners);
        let clips_changed = if base_clips {
            docs.base_clips.insert(frame.clone())
        } else {
            docs.base_clips.remove(&frame)
        };
        // The edges lay the frame out, once its capture's size is known.
        let found = docs
            .edges
            .insert(frame.clone(), edges.clone())
            .unwrap_or_default()
            != edges
            && docs.captures.contains_key(&frame);
        let mut changed = Vec::new();
        for v in &mut docs.variants {
            // An accepted frame keeps its geometry until it is changed again (§5.3).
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
        if let Some((_, open)) = self
            .open
            .clone()
            .filter(|(s, _)| clips_changed && *s == scan)
        {
            self.show_variant(&scan, &open, tx);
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

/// Only at auto or skipped by the analysis: a corrected or accepted frame is the operator's.
pub(super) fn finds_blank(edit: &FrameEdit) -> bool {
    match edit.skip_by {
        SkipBy::App(_) => edit.state == FrameState::Skipped,
        SkipBy::Nobody => edit.state == FrameState::Auto,
        SkipBy::Operator => false,
    }
}
