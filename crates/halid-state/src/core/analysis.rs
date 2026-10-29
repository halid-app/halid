//! Analysing and rendering a variant (§9.4): the effects that ask the
//! shell to, what they render from (the scan's folder, flat-field and
//! optics), and what the shell reports back: a variant's base and roll
//! levels, and where detection found each frame (FR-GEO-01). Where previews
//! render follows the preference and the GPU (FR-VIEW-05).

use std::collections::BTreeSet;
use std::path::PathBuf;

use halid_core::geometry::{CornerOrigin, Corners};
use halid_core::model::{BaseMode, FrameId, FrameState, ScanId, VariantId};
use halid_core::Levels;

use super::{not_found, Core, Result, SampleJob, Tx};
use crate::contract::*;
use crate::preview;

impl Core {
    /// What the shell samples a frame of the open scan with (pick neutral,
    /// the base eyedropper, §9.3): its render's inputs.
    pub fn sample_job(&self, frame: &FrameId) -> Result<SampleJob> {
        let (scan, docs, v) = self.opened()?;
        let variant = &v.meta.id;
        if self.offline.contains(scan) {
            return Err(CommandError::Offline { scan: scan.clone() });
        }
        if !docs.file.scan.frame_ids().any(|id| id == frame) {
            return Err(not_found(Thing::Frame, frame));
        }
        let Some(Effect::Render { source, look, lab, mut frames, .. }) = self.render_effect(scan, variant, &BTreeSet::from([frame.clone()])) else {
            return Err(not_found(Thing::Frame, frame));
        };
        Ok(SampleJob { scan: scan.clone(), variant: variant.clone(), source, look, lab, frame: frames.remove(0) })
    }

    /// Where previews render, from the preference and the GPU.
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
        let flat = docs.file.scan.setup.as_ref().and_then(|s| s.flat_field.clone()).map(PathBuf::from).filter(|f| !self.flat_missing(f));
        let optics = docs.file.scan.optics(docs.file.roll.format);
        Some(Source { folder: self.folder(scan)?, flat, optics })
    }

    /// Every frame of a variant changes its look (a new base, levels or film
    /// type): new revisions, and renders of them all. The open variant's
    /// frames go to the UI again.
    pub(super) fn render_all(&mut self, scan: &ScanId, variant: &VariantId, tx: &mut Tx) {
        let ids: Vec<FrameId> = self.docs.get(scan).map(|d| d.file.scan.frame_ids().cloned().collect()).unwrap_or_default();
        for id in &ids {
            self.new_rev(scan, variant, id);
        }
        if self.open.as_ref() == Some(&(scan.clone(), variant.clone())) {
            let views = ids.iter().filter_map(|id| self.frame_view(scan, variant, id)).collect();
            tx.events.push(Event::FramesChanged { frames: views });
        }
        tx.render(scan, variant, ids);
    }

    pub(super) fn analyse_effect(&self, scan: &ScanId, variant: &VariantId) -> Option<Effect> {
        let docs = self.docs.get(scan)?;
        let v = docs.variant(variant)?;
        let frames = docs
            .edits(v)
            .map(|(f, edit)| AnalyseFrame { frame: f.id.clone(), file: f.file.clone(), geometry: edit.geometry.clone(), skipped: edit.is_skipped() })
            .collect();
        Some(Effect::Analyse { scan: scan.clone(), variant: variant.clone(), source: self.source(scan)?, look: v.look(), frames })
    }

    pub(super) fn render_effect(&self, scan: &ScanId, variant: &VariantId, ids: &BTreeSet<FrameId>) -> Option<Effect> {
        let docs = self.docs.get(scan)?;
        let v = docs.variant(variant)?;
        let source = self.source(scan)?;
        let (look, lab) = (v.look(), self.prefs.lab);
        let frames = docs
            .edits(v)
            .filter(|(f, _)| ids.contains(&f.id))
            .map(|(f, edit)| {
                let edit = edit.clone();
                let rev = docs.sessions.get(variant).and_then(|s| s.revs.get(&f.id)).copied().unwrap_or_default();
                let digest = look.digest(&edit, &lab, source.flat.as_deref(), &source.optics);
                RenderFrame { frame: f.id.clone(), index: f.index, file: f.file.clone(), rev, edit, look: digest }
            })
            .collect();
        Some(Effect::Render { scan: scan.clone(), variant: variant.clone(), source, look, lab, frames })
    }

    /// A variant's film base and roll levels, worked out from its frames
    /// (FR-CONV-02, FR-LVL-06): when they changed, every frame renders again.
    pub(super) fn analysed(&mut self, scan: &ScanId, variant: &VariantId, base: Option<[f32; 3]>, roll: Option<Levels>, tx: &mut Tx) -> Reply {
        let cleared = self.docs.get_mut(scan).and_then(|d| d.session(variant)).is_some_and(|s| s.analysis.take().is_some());
        let Some(v) = self.variant_mut(scan, variant) else { return Reply::Nothing };
        let mut changed = false;
        if v.base.mode == BaseMode::Auto && base.is_some() && v.base.rgb != base {
            v.base.rgb = base;
            changed = true;
        }
        if v.levels.roll != roll {
            v.levels.roll = roll;
            changed = true;
        }
        if !changed {
            if cleared && self.open.as_ref() == Some(&(scan.clone(), variant.clone())) {
                self.variant_changed(tx);
            }
            return Reply::Done;
        }
        tx.dirty.insert(DocRef::Variant { scan: scan.clone(), variant: variant.clone() });
        if self.open.as_ref() == Some(&(scan.clone(), variant.clone())) {
            self.variant_changed(tx);
        }
        self.render_all(scan, variant, tx);
        self.refresh_summary(scan, tx);
        Reply::Done
    }

    /// A variant's analysis that found no base and levels: it says why
    /// until one does.
    pub(super) fn analysis_failed(&mut self, scan: &ScanId, variant: &VariantId, problem: AnalysisProblem, tx: &mut Tx) {
        let Some(session) = self.docs.get_mut(scan).and_then(|d| d.session(variant)) else { return };
        if session.analysis.replace(problem) != Some(problem) && self.open.as_ref() == Some(&(scan.clone(), variant.clone())) {
            self.variant_changed(tx);
        }
    }

    /// A frame that couldn't be rendered at `rev`: it says why until a
    /// render of it succeeds. An older revision's report is superseded.
    pub(super) fn render_failed(&mut self, scan: &ScanId, variant: &VariantId, frame: FrameId, rev: u64, problem: FileProblem, tx: &mut Tx) {
        let Some(session) = self.docs.get_mut(scan).and_then(|d| d.session(variant)) else { return };
        if session.revs.get(&frame).is_some_and(|&current| rev < current) {
            return;
        }
        if session.failed.insert(frame.clone(), problem) != Some(problem) && self.open.as_ref() == Some(&(scan.clone(), variant.clone())) {
            self.frame_changed(scan, &frame, tx);
        }
        if self.import_failed(scan, &frame) {
            self.import_progress(scan, tx);
        }
    }

    /// The open variant's frame, to the UI again.
    pub(super) fn frame_changed(&mut self, scan: &ScanId, frame: &FrameId, tx: &mut Tx) {
        let Some((open, variant)) = self.open.clone() else { return };
        if &open != scan {
            return;
        }
        if let Some(view) = self.frame_view(scan, &variant, frame) {
            tx.events.push(Event::FramesChanged { frames: vec![view] });
        }
    }

    /// A frame found on its capture (FR-GEO-01): remembered, and written
    /// into the frame in every variant, except over corners placed by hand.
    /// Like the roll levels, it is not a change to undo.
    pub(super) fn detected(&mut self, scan: ScanId, frame: FrameId, corners: Option<Corners>, tx: &mut Tx) {
        let Some(docs) = self.docs.get_mut(&scan) else { return };
        docs.detections.insert(frame.clone(), corners);
        let mut changed = Vec::new();
        for v in &mut docs.variants {
            // An accepted frame keeps the geometry it was accepted with: a
            // detection that comes later waits until the frame is changed
            // again, when `change_frames` takes it (§5.3).
            if v.frame_mut(&frame).is_some_and(|edit| edit.state != FrameState::Accepted && edit.geometry.take_detected(corners)) {
                changed.push(v.meta.id.clone());
            }
        }
        for variant in changed {
            self.new_rev(&scan, &variant, &frame);
            if self.open.as_ref() == Some(&(scan.clone(), variant.clone())) {
                let view = self.frame_view(&scan, &variant, &frame).expect("exists");
                tx.events.push(Event::FramesChanged { frames: vec![view] });
            }
            tx.render(&scan, &variant, [frame.clone()]);
            tx.dirty.insert(DocRef::Variant { scan: scan.clone(), variant });
            self.refresh_summary(&scan, tx);
        }
        if let Some(imp) = self.importing.get_mut(&scan).filter(|imp| imp.frames.contains(&frame)) {
            imp.detected.insert(frame.clone());
            if corners.is_some_and(|c| c.origin == CornerOrigin::Unsure) {
                imp.check.insert(frame);
            } else {
                imp.check.remove(&frame);
            }
            self.import_progress(&scan, tx);
        }
    }
}
