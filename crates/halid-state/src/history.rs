//! Undo and redo (FR-LAB-11): one history per frame and one for the variant's own settings.

use std::collections::HashMap;

use halid_core::model::{FrameEdit, FrameId, FrameState, VariantLook};

use crate::contract::{Change, Only, RunId};

#[derive(Clone, Debug, PartialEq)]
struct Entry<T> {
    batch: u64,
    run: Option<RunId>,
    before: T,
    after: T,
}

#[derive(Clone, Debug)]
struct Stacks<T> {
    undo: Vec<Entry<T>>,
    redo: Vec<Entry<T>>,
}

impl<T> Default for Stacks<T> {
    fn default() -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }
}

impl<T> Stacks<T> {
    fn push(&mut self, entry: Entry<T>) {
        self.undo.push(entry);
        if self.undo.len() > DEPTH {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    fn top(&self, undo: bool) -> Option<&Entry<T>> {
        if undo {
            self.undo.last()
        } else {
            self.redo.last()
        }
    }

    fn shift(&mut self, undo: bool) -> &Entry<T> {
        let (from, to) = if undo {
            (&mut self.undo, &mut self.redo)
        } else {
            (&mut self.redo, &mut self.undo)
        };
        to.push(from.pop().expect("the top entry exists"));
        to.last().expect("just moved")
    }
}

impl<T: PartialEq> Stacks<T> {
    /// A run's later step; the change is gone if it ends where it started.
    fn amend_top(&mut self, after: T) {
        let entry = self.undo.last_mut().expect("a change to amend");
        entry.after = after;
        if entry.before == entry.after {
            self.undo.pop();
        }
    }
}

impl<T> Entry<T> {
    fn restores(&self, undo: bool) -> &T {
        if undo {
            &self.before
        } else {
            &self.after
        }
    }
}

const DEPTH: usize = 500;

#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    /// Stepped from `from`: each frame it changed, with its settings before and after the change.
    Frames {
        from: FrameId,
        changes: Vec<(FrameId, FrameEdit, FrameEdit)>,
    },
    /// With the frames changed along with it.
    Variant {
        look: VariantLook,
        changes: Vec<(FrameId, FrameEdit, FrameEdit)>,
    },
}

/// The newest change, made on `from`, moved the cursor on to `at`.
#[derive(Clone, Debug)]
struct Landed {
    from: FrameId,
    at: FrameId,
}

/// An accept or a skip, or one taken back, when only the frame's state changed (FR-LAB-06, -08).
pub fn decision(before: &FrameEdit, after: &FrameEdit) -> Option<Change> {
    use FrameState::{Accepted, Auto, Corrected, Skipped};
    let change = match (before.state, after.state) {
        (Accepted, Accepted) | (Skipped, Skipped) | (Auto | Corrected, Auto | Corrected) => {
            return None
        }
        (_, Accepted) => Change::Accept,
        (_, Skipped) => Change::Skip,
        (Accepted, Auto | Corrected) => Change::Unaccept,
        (Skipped, Auto | Corrected) => Change::Unskip,
    };
    let only_state = FrameEdit {
        state: after.state,
        skip_by: after.skip_by,
        ..before.clone()
    } == *after;
    only_state.then_some(change)
}

#[derive(Clone, Debug, Default)]
pub struct History {
    frames: HashMap<FrameId, Stacks<FrameEdit>>,
    variant: Stacks<VariantLook>,
    next_batch: u64,
    landed: Option<Landed>,
}

impl History {
    /// `from` gets the change recorded too, so undoing from the frame the user was on undoes it.
    pub fn record(
        &mut self,
        from: Option<(&FrameId, &FrameEdit)>,
        changes: &[(FrameId, FrameEdit, FrameEdit)],
    ) {
        self.push(from, changes, None);
    }

    /// As `record`, the cursor moving on to `to` with it: an undo there takes it back while it is the newest.
    pub fn record_moved(
        &mut self,
        from: (&FrameId, &FrameEdit),
        changes: &[(FrameId, FrameEdit, FrameEdit)],
        to: &FrameId,
    ) {
        if self.push(Some(from), changes, None) {
            self.landed = Some(Landed {
                from: from.0.clone(),
                at: to.clone(),
            });
        }
    }

    fn push(
        &mut self,
        from: Option<(&FrameId, &FrameEdit)>,
        changes: &[(FrameId, FrameEdit, FrameEdit)],
        run: Option<RunId>,
    ) -> bool {
        if changes.is_empty() {
            return false;
        }
        self.landed = None;
        self.next_batch += 1;
        let source = from
            .filter(|(id, _)| changes.iter().all(|(c, _, _)| c != *id))
            .map(|(id, edit)| (id.clone(), edit.clone(), edit.clone()));
        for (id, before, after) in changes.iter().chain(source.as_ref()) {
            self.frames.entry(id.clone()).or_default().push(Entry {
                batch: self.next_batch,
                run,
                before: before.clone(),
                after: after.clone(),
            });
        }
        true
    }

    /// Amends the run's change while that is the latest, on these frames alone: a run is one step.
    pub fn record_run(
        &mut self,
        from: Option<(&FrameId, &FrameEdit)>,
        changes: &[(FrameId, FrameEdit, FrameEdit)],
        run: RunId,
    ) {
        let latest =
            |s: &Stacks<FrameEdit>| s.undo.last().is_some_and(|e| e.batch == self.next_batch);
        let runs = |s: &Stacks<FrameEdit>| s.undo.last().is_some_and(|e| e.run == Some(run));
        let touched = self.frames.values().filter(|s| latest(s)).count();
        if changes.is_empty()
            || touched != changes.len()
            || !changes
                .iter()
                .all(|(id, _, _)| self.frames.get(id).is_some_and(|s| latest(s) && runs(s)))
        {
            self.push(from, changes, Some(run));
            return;
        }
        for (id, _, after) in changes {
            self.frames
                .get_mut(id)
                .expect("checked above")
                .amend_top(after.clone());
        }
    }

    /// Recorded settings in other terms that change no look: a scan's mirror or half turn (FR-GEO-03, -12).
    pub fn rebase(&mut self, which: impl Fn(&FrameId) -> bool, f: impl Fn(&mut FrameEdit)) {
        let stacks = self
            .frames
            .iter_mut()
            .filter(|(id, _)| which(id))
            .map(|(_, s)| s);
        for entry in stacks.flat_map(|s| s.undo.iter_mut().chain(s.redo.iter_mut())) {
            f(&mut entry.before);
            f(&mut entry.after);
        }
    }

    pub fn record_variant(&mut self, before: VariantLook, after: VariantLook) {
        self.push_variant(before, after, None);
    }

    /// Frames the latest change changed too, so one step undoes them all.
    pub fn record_with_latest(&mut self, changes: &[(FrameId, FrameEdit, FrameEdit)]) {
        for (id, before, after) in changes {
            self.frames.entry(id.clone()).or_default().push(Entry {
                batch: self.next_batch,
                run: None,
                before: before.clone(),
                after: after.clone(),
            });
        }
    }

    fn push_variant(&mut self, before: VariantLook, after: VariantLook, run: Option<RunId>) {
        self.landed = None;
        self.next_batch += 1;
        self.variant.push(Entry {
            batch: self.next_batch,
            run,
            before,
            after,
        });
    }

    pub fn record_variant_run(&mut self, before: VariantLook, after: VariantLook, run: RunId) {
        let top = self.variant.top(true);
        if top.is_some_and(|e| e.batch == self.next_batch && e.run == Some(run)) {
            self.variant.amend_top(after);
        } else {
            self.push_variant(before, after, Some(run));
        }
    }

    pub fn can_undo(&self, frame: &FrameId) -> bool {
        self.next(frame, true).is_some()
    }

    pub fn can_redo(&self, frame: &FrameId) -> bool {
        self.next(frame, false).is_some()
    }

    /// The batch to step, and its run.
    fn next(&self, frame: &FrameId, undo: bool) -> Option<(u64, Option<RunId>)> {
        let own = self
            .frames
            .get(frame)
            .and_then(|s| s.top(undo))
            .map(|e| (e.batch, e.run));
        let variant = self.variant.top(undo).map(|e| (e.batch, e.run));
        let pick = |a: (u64, Option<RunId>), b: (u64, Option<RunId>)| {
            if (a.0 > b.0) == undo {
                a
            } else {
                b
            }
        };
        match (own, variant) {
            (Some(a), Some(b)) => Some(pick(a, b)),
            (a, b) => a.or(b),
        }
    }

    /// On every frame of its batch where it's still the latest. On the frame the newest change
    /// moved the cursor on to, that change, from the frame it was made on.
    pub fn undo(&mut self, frame: &FrameId, only: Option<Only>) -> Option<Step> {
        self.step(frame, true, only)
    }

    /// On every frame of its batch where nothing has changed since.
    pub fn redo(&mut self, frame: &FrameId, only: Option<Only>) -> Option<Step> {
        self.step(frame, false, only)
    }

    fn step(&mut self, frame: &FrameId, undo: bool, only: Option<Only>) -> Option<Step> {
        let from = match &self.landed {
            Some(l) if undo && l.at == *frame && !matches!(only, Some(Only::Run(_))) => {
                l.from.clone()
            }
            _ => frame.clone(),
        };
        let (batch, made_by) = self.next(&from, undo)?;
        let variant = self.variant.top(undo).is_some_and(|e| e.batch == batch);
        let in_batch = |s: &Stacks<FrameEdit>| s.top(undo).is_some_and(|e| e.batch == batch);
        let allowed = match only {
            None => true,
            Some(Only::Run(run)) => made_by == Some(run),
            Some(Only::Decision) => {
                !variant
                    && self
                        .frames
                        .values()
                        .filter(|s| in_batch(s))
                        .filter_map(|s| s.top(undo))
                        .all(|e| e.before == e.after || decision(&e.before, &e.after).is_some())
            }
        };
        if !allowed {
            return None;
        }
        self.landed = None;
        let mut changes = Vec::new();
        for (id, stacks) in &mut self.frames {
            if !in_batch(stacks) {
                continue;
            }
            let entry = stacks.shift(undo);
            // The entry on the frame a change was made from may change nothing.
            if entry.before != entry.after {
                changes.push((id.clone(), entry.before.clone(), entry.after.clone()));
            }
        }
        changes.sort_by(|a, b| a.0.cmp(&b.0));
        if variant {
            let look = self.variant.shift(undo).restores(undo).clone();
            return Some(Step::Variant { look, changes });
        }
        Some(Step::Frames { from, changes })
    }
}

#[cfg(test)]
mod tests {
    use halid_core::LabCorrection;

    use super::*;

    fn steps(d: i32) -> FrameEdit {
        let state = if d == 0 {
            FrameState::Auto
        } else {
            FrameState::Corrected
        };
        FrameEdit {
            state,
            lab: LabCorrection {
                d,
                ..Default::default()
            },
            ..Default::default()
        }
    }

    fn id(n: u32) -> FrameId {
        FrameId::for_index(n)
    }

    fn frames(step: Option<Step>, undo: bool) -> Vec<(FrameId, FrameEdit)> {
        match step {
            Some(Step::Frames { changes, .. }) => changes
                .into_iter()
                .map(|(id, before, after)| (id, if undo { before } else { after }))
                .collect(),
            Some(Step::Variant { .. }) => panic!("a variant step"),
            None => Vec::new(),
        }
    }

    fn variant(look: VariantLook) -> Option<Step> {
        Some(Step::Variant {
            look,
            changes: Vec::new(),
        })
    }

    fn undone(step: Option<Step>) -> Vec<(FrameId, FrameEdit)> {
        frames(step, true)
    }

    fn redone(step: Option<Step>) -> Vec<(FrameId, FrameEdit)> {
        frames(step, false)
    }

    #[test]
    fn undo_and_redo_one_frame() {
        let mut h = History::default();
        assert!(!h.can_undo(&id(1)) && h.undo(&id(1), None).is_none());
        h.record(None, &[(id(1), steps(0), steps(1))]);
        h.record(None, &[(id(1), steps(1), steps(2))]);
        assert_eq!(undone(h.undo(&id(1), None)), [(id(1), steps(1))]);
        assert_eq!(undone(h.undo(&id(1), None)), [(id(1), steps(0))]);
        assert!(!h.can_undo(&id(1)) && h.can_redo(&id(1)));
        assert_eq!(redone(h.redo(&id(1), None)), [(id(1), steps(1))]);
        // A new change clears the redo.
        h.record(None, &[(id(1), steps(1), steps(5))]);
        assert!(!h.can_redo(&id(1)));
    }

    const RUN: RunId = RunId(1);

    #[test]
    fn a_run_is_one_step() {
        let mut h = History::default();
        h.record(None, &[(id(1), steps(0), steps(1))]);
        // A drag on frame 1: its first step, then the rest amending it.
        h.record_run(None, &[(id(1), steps(1), steps(2))], RUN);
        h.record_run(None, &[(id(1), steps(2), steps(3))], RUN);
        h.record_run(None, &[(id(1), steps(3), steps(4))], RUN);
        assert_eq!(undone(h.undo(&id(1), None)), [(id(1), steps(1))]);
        assert_eq!(redone(h.redo(&id(1), None)), [(id(1), steps(4))]);
        // After another frame's change, a run's step is a change of its own.
        h.record(None, &[(id(2), steps(0), steps(1))]);
        h.record_run(None, &[(id(1), steps(4), steps(5))], RUN);
        assert_eq!(undone(h.undo(&id(1), None)), [(id(1), steps(4))]);
        // Dragged back to where it started, there is nothing to undo.
        h.record_run(None, &[(id(3), steps(0), steps(1))], RunId(2));
        h.record_run(None, &[(id(3), steps(1), steps(0))], RunId(2));
        assert!(!h.can_undo(&id(3)));
    }

    /// #358: a run whose first step changed nothing has no change to amend.
    #[test]
    fn a_run_amends_only_the_change_it_made() {
        let mut h = History::default();
        h.record(None, &[(id(1), steps(0), steps(1))]);
        h.record_run(None, &[], RUN);
        h.record_run(None, &[(id(1), steps(1), steps(2))], RUN);
        assert_eq!(undone(h.undo(&id(1), None)), [(id(1), steps(1))]);
        assert_eq!(undone(h.undo(&id(1), None)), [(id(1), steps(0))]);
        // Nor does another run's step amend it.
        h.record_run(None, &[(id(2), steps(0), steps(1))], RunId(2));
        h.record_run(None, &[(id(2), steps(1), steps(2))], RunId(3));
        assert_eq!(undone(h.undo(&id(2), None)), [(id(2), steps(1))]);
    }

    /// #358: Edit's modes undo their own runs' steps, never a change made outside them since.
    #[test]
    fn an_undo_by_run_takes_only_that_runs_change() {
        let mut h = History::default();
        h.record_run(None, &[(id(1), steps(0), steps(1))], RUN);
        h.record(None, &[(id(1), steps(1), steps(2))]);
        assert_eq!(h.undo(&id(1), Some(Only::Run(RUN))), None);
        assert_eq!(undone(h.undo(&id(1), None)), [(id(1), steps(1))]);
        assert_eq!(
            undone(h.undo(&id(1), Some(Only::Run(RUN)))),
            [(id(1), steps(0))]
        );
        assert_eq!(h.redo(&id(1), Some(Only::Run(RunId(2)))), None);
        assert_eq!(
            redone(h.redo(&id(1), Some(Only::Run(RUN)))),
            [(id(1), steps(1))]
        );
    }

    #[test]
    fn a_variant_run_is_one_step() {
        let look = |clip: f32| VariantLook {
            levels: halid_core::model::LevelsSettings {
                clip_low: clip,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut h = History::default();
        h.record_variant_run(look(0.001), look(0.002), RUN);
        h.record_variant_run(look(0.002), look(0.003), RUN);
        assert_eq!(h.undo(&id(1), None), variant(look(0.001)));
        assert!(!h.can_undo(&id(1)));
        // A frame's change in between: the drag step is its own change.
        h.record_variant_run(look(0.001), look(0.002), RunId(2));
        h.record(None, &[(id(1), steps(0), steps(1))]);
        h.record_variant_run(look(0.002), look(0.004), RunId(2));
        assert_eq!(h.undo(&id(1), None), variant(look(0.002)));
        // Nor does another run's step amend it.
        h.record_variant_run(look(0.004), look(0.005), RunId(3));
        assert_eq!(h.undo(&id(1), None), variant(look(0.004)));
    }

    #[test]
    fn frames_have_their_own_histories() {
        let mut h = History::default();
        h.record(None, &[(id(1), steps(0), steps(1))]);
        h.record(None, &[(id(2), steps(0), steps(3))]);
        // Undoing on frame 1 leaves frame 2's later change alone.
        assert_eq!(undone(h.undo(&id(1), None)), [(id(1), steps(0))]);
        assert!(h.can_undo(&id(2)));
    }

    #[test]
    fn a_batch_undoes_where_it_is_still_the_latest_change() {
        let mut h = History::default();
        h.record(
            None,
            &[
                (id(1), steps(0), steps(2)),
                (id(2), steps(0), steps(2)),
                (id(3), steps(0), steps(2)),
            ],
        );
        // Frame 3 changed again since.
        h.record(None, &[(id(3), steps(2), steps(4))]);
        assert_eq!(
            undone(h.undo(&id(1), None)),
            [(id(1), steps(0)), (id(2), steps(0))]
        );
        assert!(h.can_undo(&id(3)), "frame 3's own change is left");
        // Redo brings the batch back on the frames it was undone on.
        assert_eq!(
            redone(h.redo(&id(2), None)),
            [(id(1), steps(2)), (id(2), steps(2))]
        );
    }

    /// Apply to remaining from frame 1: undoing from frame 1 undoes it on the others.
    #[test]
    fn a_change_undoes_from_the_frame_it_was_made_from() {
        let mut h = History::default();
        let source = steps(3);
        h.record(
            Some((&id(1), &source)),
            &[(id(2), steps(0), steps(3)), (id(3), steps(0), steps(3))],
        );
        assert!(h.can_undo(&id(1)));
        assert_eq!(
            undone(h.undo(&id(1), None)),
            [(id(2), steps(0)), (id(3), steps(0))],
            "frame 1 itself has nothing to restore"
        );
        assert_eq!(
            redone(h.redo(&id(1), None)),
            [(id(2), steps(3)), (id(3), steps(3))]
        );
    }

    #[test]
    fn a_frame_undoes_the_newest_change_that_touched_it_its_own_or_its_variants() {
        let mut h = History::default();
        let look = |d: f32| VariantLook {
            levels: halid_core::model::LevelsSettings {
                clip_low: d,
                ..Default::default()
            },
            ..Default::default()
        };
        h.record(None, &[(id(1), steps(0), steps(1))]);
        h.record_variant(look(0.1), look(0.2));
        h.record(None, &[(id(2), steps(0), steps(2))]);
        // Frame 2's own change is its newest; frame 1's is the variant's.
        assert_eq!(undone(h.undo(&id(2), None)), [(id(2), steps(0))]);
        assert_eq!(h.undo(&id(1), None), variant(look(0.1)));
        assert_eq!(undone(h.undo(&id(1), None)), [(id(1), steps(0))]);
        assert!(!h.can_undo(&id(1)) && !h.can_undo(&id(2)));
        // Redo: the one undone last first.
        assert_eq!(redone(h.redo(&id(1), None)), [(id(1), steps(1))]);
        assert_eq!(h.redo(&id(1), None), variant(look(0.2)));
        assert_eq!(redone(h.redo(&id(2), None)), [(id(2), steps(2))]);
    }

    #[test]
    fn a_rebase_keeps_what_undo_and_redo_restore_in_the_new_terms() {
        let mut h = History::default();
        let flipped = |e: &FrameEdit| e.edited(|n| n.geometry.flip = !n.geometry.flip);
        let (a, b) = (steps(0), steps(1));
        h.record(None, &[(id(1), a.clone(), flipped(&a))]);
        h.record(None, &[(id(2), b.clone(), flipped(&b))]);
        h.undo(&id(2), None);
        let flip = |e: &mut FrameEdit| e.geometry.flip = !e.geometry.flip;
        h.rebase(|_| true, flip);
        let rebased = |e: &FrameEdit| {
            let mut e = e.clone();
            flip(&mut e);
            e
        };
        assert_eq!(undone(h.undo(&id(1), None)), [(id(1), rebased(&a))]);
        assert_eq!(
            redone(h.redo(&id(2), None)),
            [(id(2), rebased(&flipped(&b)))]
        );
    }

    fn accepted(d: i32) -> FrameEdit {
        FrameEdit {
            state: FrameState::Accepted,
            ..steps(d)
        }
    }

    #[test]
    fn an_undo_where_the_newest_change_left_the_cursor_takes_it_back_from_where_it_was_made() {
        let mut h = History::default();
        h.record(None, &[(id(2), steps(0), steps(1))]);
        h.record_moved(
            (&id(1), &steps(0)),
            &[(id(1), steps(0), accepted(0))],
            &id(2),
        );
        // A mode's undo is its run's alone.
        assert_eq!(h.undo(&id(2), Some(Only::Run(RUN))), None);
        assert_eq!(
            h.undo(&id(2), Some(Only::Decision)),
            Some(Step::Frames {
                from: id(1),
                changes: vec![(id(1), steps(0), accepted(0))]
            })
        );
        // Taken back, frame 2's undo is its own again; redone, it moved no cursor.
        assert_eq!(redone(h.redo(&id(1), None)), [(id(1), accepted(0))]);
        assert_eq!(undone(h.undo(&id(2), None)), [(id(2), steps(0))]);
        // Any change after it, the frame's own included, ends it.
        h.record_moved(
            (&id(1), &accepted(0)),
            &[(id(1), accepted(0), steps(0))],
            &id(3),
        );
        h.record_variant(VariantLook::default(), VariantLook::default());
        assert!(matches!(h.undo(&id(3), None), Some(Step::Variant { .. })));
        assert_eq!(h.undo(&id(3), None), None);
        // A decision that changed nothing leaves the one before standing.
        h.record_moved(
            (&id(3), &steps(0)),
            &[(id(3), steps(0), accepted(0))],
            &id(4),
        );
        h.record_moved((&id(4), &steps(0)), &[], &id(5));
        assert_eq!(h.undo(&id(5), None), None);
        assert_eq!(undone(h.undo(&id(4), None)), [(id(3), steps(0))]);
    }

    #[test]
    fn a_decision_changes_the_state_alone() {
        let skipped = FrameEdit {
            state: FrameState::Skipped,
            skip_by: halid_core::model::SkipBy::Operator,
            ..steps(1)
        };
        assert_eq!(decision(&steps(1), &accepted(1)), Some(Change::Accept));
        assert_eq!(decision(&accepted(1), &skipped), Some(Change::Skip));
        assert_eq!(decision(&accepted(1), &steps(1)), Some(Change::Unaccept));
        assert_eq!(decision(&skipped, &steps(1)), Some(Change::Unskip));
        assert_eq!(
            decision(&accepted(1), &steps(2)),
            None,
            "a step opens the frame too"
        );
        assert_eq!(decision(&steps(0), &steps(1)), None);
        assert_eq!(decision(&steps(1), &steps(1)), None);
    }

    #[test]
    fn history_is_bounded() {
        let mut h = History::default();
        for d in 0..(DEPTH as i32 + 10) {
            h.record(None, &[(id(1), steps(d), steps(d + 1))]);
        }
        let mut n = 0;
        while h.undo(&id(1), None).is_some() {
            n += 1;
        }
        assert_eq!(n, DEPTH);
    }
}
