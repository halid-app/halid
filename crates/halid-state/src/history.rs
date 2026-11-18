//! Undo and redo (FR-LAB-11, §9.6): one history per frame and one for the
//! variant's own settings, kept in memory for the session.
//!
//! Every change records the settings before and after. A change made to
//! several frames at once (accept strip, apply to remaining) is one batch:
//! undoing it on any of those frames undoes it on every frame where it is
//! still the latest change, and redo works the same way.
//!
//! A variant's change touches every frame: undo on a frame undoes the
//! newest change that touched it, its own or its variant's, and redo
//! redoes the one undone last.

use std::collections::HashMap;

use halid_core::model::{FrameEdit, FrameId, VariantLook};

#[derive(Clone, Debug, PartialEq)]
struct Entry<T> {
    batch: u64,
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

    fn top(&self, undo: bool) -> Option<u64> {
        if undo {
            self.undo.last()
        } else {
            self.redo.last()
        }
        .map(|e| e.batch)
    }

    /// The top entry undone (`undo`) or redone: moved to the other stack.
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
    /// A drag's later step: the latest change ends at `after` now, and is
    /// gone if that's where it started.
    fn amend_top(&mut self, after: T) {
        let entry = self.undo.last_mut().expect("a change to amend");
        entry.after = after;
        if entry.before == entry.after {
            self.undo.pop();
        }
    }
}

impl<T> Entry<T> {
    /// The settings an undo restores, or a redo.
    fn restores(&self, undo: bool) -> &T {
        if undo {
            &self.before
        } else {
            &self.after
        }
    }
}

/// Most entries kept per frame, and for the variant; the oldest go first.
const DEPTH: usize = 500;

/// What an undo or redo restores.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    Frames(Vec<(FrameId, FrameEdit)>),
    Variant(VariantLook),
}

#[derive(Clone, Debug, Default)]
pub struct History {
    frames: HashMap<FrameId, Stacks<FrameEdit>>,
    variant: Stacks<VariantLook>,
    next_batch: u64,
}

impl History {
    /// Record one change: each frame's settings before and after. A new
    /// change clears what could be redone on those frames.
    ///
    /// `from` is the frame the change was made from, with its settings. A
    /// change to other frames (apply to remaining) leaves it alone, but the
    /// change is recorded on it too, so undoing from the frame the user was
    /// on undoes it.
    pub fn record(
        &mut self,
        from: Option<(&FrameId, &FrameEdit)>,
        changes: &[(FrameId, FrameEdit, FrameEdit)],
    ) {
        if changes.is_empty() {
            return;
        }
        self.next_batch += 1;
        let source = from
            .filter(|(id, _)| changes.iter().all(|(c, _, _)| c != *id))
            .map(|(id, edit)| (id.clone(), edit.clone(), edit.clone()));
        for (id, before, after) in changes.iter().chain(source.as_ref()) {
            self.frames.entry(id.clone()).or_default().push(Entry {
                batch: self.next_batch,
                before: before.clone(),
                after: after.clone(),
            });
        }
    }

    /// Record a drag's later step: it amends the change the drag began with
    /// when that is the latest change and made to these frames alone, so a
    /// drag is one step to undo; otherwise it is a change of its own.
    pub fn amend(
        &mut self,
        from: Option<(&FrameId, &FrameEdit)>,
        changes: &[(FrameId, FrameEdit, FrameEdit)],
    ) {
        let latest =
            |s: &Stacks<FrameEdit>| s.undo.last().is_some_and(|e| e.batch == self.next_batch);
        let touched = self.frames.values().filter(|s| latest(s)).count();
        if changes.is_empty()
            || touched != changes.len()
            || !changes
                .iter()
                .all(|(id, _, _)| self.frames.get(id).is_some_and(latest))
        {
            return self.record(from, changes);
        }
        for (id, _, after) in changes {
            self.frames
                .get_mut(id)
                .expect("checked above")
                .amend_top(after.clone());
        }
    }

    /// The settings of the frames `which` picks, before and after each
    /// change, put in other terms that change no frame's look: when a
    /// scan's captures are mirrored the other way, so is each frame's flip
    /// (FR-GEO-03).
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
        self.next_batch += 1;
        self.variant.push(Entry {
            batch: self.next_batch,
            before,
            after,
        });
    }

    /// A drag's later step on the variant's settings, as [`Self::amend`].
    pub fn amend_variant(&mut self, before: VariantLook, after: VariantLook) {
        if self.variant.top(true) == Some(self.next_batch) {
            self.variant.amend_top(after);
        } else {
            self.record_variant(before, after);
        }
    }

    pub fn can_undo(&self, frame: &FrameId) -> bool {
        self.next(frame, true).is_some()
    }

    pub fn can_redo(&self, frame: &FrameId) -> bool {
        self.next(frame, false).is_some()
    }

    /// The batch an undo (or redo) on `frame` would step, and whether it is
    /// the variant's: the newest change touching it, or the one undone last.
    fn next(&self, frame: &FrameId, undo: bool) -> Option<(u64, bool)> {
        let own = self
            .frames
            .get(frame)
            .and_then(|s| s.top(undo))
            .map(|b| (b, false));
        let variant = self.variant.top(undo).map(|b| (b, true));
        let pick = |a: (u64, bool), b: (u64, bool)| if (a.0 > b.0) == undo { a } else { b };
        match (own, variant) {
            (Some(a), Some(b)) => Some(pick(a, b)),
            (a, b) => a.or(b),
        }
    }

    /// Undo the latest change touching `frame`: the frames' settings to
    /// restore, for every frame of its batch where it is still the latest
    /// change; or the variant's.
    pub fn undo(&mut self, frame: &FrameId) -> Option<Step> {
        self.step(frame, true)
    }

    /// Redo the change last undone on `frame`, on every frame of its batch
    /// where it was undone and nothing has changed since; or the variant's.
    pub fn redo(&mut self, frame: &FrameId) -> Option<Step> {
        self.step(frame, false)
    }

    fn step(&mut self, frame: &FrameId, undo: bool) -> Option<Step> {
        let (batch, variant) = self.next(frame, undo)?;
        if variant {
            return Some(Step::Variant(
                self.variant.shift(undo).restores(undo).clone(),
            ));
        }
        let mut out = Vec::new();
        for (id, stacks) in &mut self.frames {
            if stacks.top(undo) != Some(batch) {
                continue;
            }
            let entry = stacks.shift(undo);
            // The entry on the frame a change was made from may change nothing.
            if entry.before != entry.after {
                out.push((id.clone(), entry.restores(undo).clone()));
            }
        }
        out.sort_by(|a, b| a.0.cmp(&b.0));
        Some(Step::Frames(out))
    }
}

#[cfg(test)]
mod tests {
    use halid_core::model::FrameState;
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

    /// The frames an undo or redo restores.
    fn frames(step: Option<Step>) -> Vec<(FrameId, FrameEdit)> {
        match step {
            Some(Step::Frames(f)) => f,
            Some(Step::Variant(_)) => panic!("a variant step"),
            None => Vec::new(),
        }
    }

    #[test]
    fn undo_and_redo_one_frame() {
        let mut h = History::default();
        assert!(!h.can_undo(&id(1)) && h.undo(&id(1)).is_none());
        h.record(None, &[(id(1), steps(0), steps(1))]);
        h.record(None, &[(id(1), steps(1), steps(2))]);
        assert_eq!(frames(h.undo(&id(1))), [(id(1), steps(1))]);
        assert_eq!(frames(h.undo(&id(1))), [(id(1), steps(0))]);
        assert!(!h.can_undo(&id(1)) && h.can_redo(&id(1)));
        assert_eq!(frames(h.redo(&id(1))), [(id(1), steps(1))]);
        // A new change clears the redo.
        h.record(None, &[(id(1), steps(1), steps(5))]);
        assert!(!h.can_redo(&id(1)));
    }

    #[test]
    fn a_drag_is_one_step() {
        let mut h = History::default();
        h.record(None, &[(id(1), steps(0), steps(1))]);
        // A drag on frame 1: its first step, then the rest amending it.
        h.record(None, &[(id(1), steps(1), steps(2))]);
        h.amend(None, &[(id(1), steps(2), steps(3))]);
        h.amend(None, &[(id(1), steps(3), steps(4))]);
        assert_eq!(frames(h.undo(&id(1))), [(id(1), steps(1))]);
        assert_eq!(frames(h.redo(&id(1))), [(id(1), steps(4))]);
        // After another frame's change, a drag step is a change of its own.
        h.record(None, &[(id(2), steps(0), steps(1))]);
        h.amend(None, &[(id(1), steps(4), steps(5))]);
        assert_eq!(frames(h.undo(&id(1))), [(id(1), steps(4))]);
        // Dragged back to where it started, there is nothing to undo.
        h.record(None, &[(id(3), steps(0), steps(1))]);
        h.amend(None, &[(id(3), steps(1), steps(0))]);
        assert!(!h.can_undo(&id(3)));
    }

    #[test]
    fn a_variant_drag_is_one_step() {
        let look = |clip: f32| VariantLook {
            levels: halid_core::model::LevelsSettings {
                clip_low: clip,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut h = History::default();
        h.record_variant(look(0.001), look(0.002));
        h.amend_variant(look(0.002), look(0.003));
        assert_eq!(h.undo(&id(1)), Some(Step::Variant(look(0.001))));
        assert!(!h.can_undo(&id(1)));
        // A frame's change in between: the drag step is its own change.
        h.record_variant(look(0.001), look(0.002));
        h.record(None, &[(id(1), steps(0), steps(1))]);
        h.amend_variant(look(0.002), look(0.004));
        assert_eq!(h.undo(&id(1)), Some(Step::Variant(look(0.002))));
    }

    #[test]
    fn frames_have_their_own_histories() {
        let mut h = History::default();
        h.record(None, &[(id(1), steps(0), steps(1))]);
        h.record(None, &[(id(2), steps(0), steps(3))]);
        // Undoing on frame 1 leaves frame 2's later change alone.
        assert_eq!(frames(h.undo(&id(1))), [(id(1), steps(0))]);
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
            frames(h.undo(&id(1))),
            [(id(1), steps(0)), (id(2), steps(0))]
        );
        assert!(h.can_undo(&id(3)), "frame 3's own change is left");
        // Redo brings the batch back on the frames it was undone on.
        assert_eq!(
            frames(h.redo(&id(2))),
            [(id(1), steps(2)), (id(2), steps(2))]
        );
    }

    /// Apply to remaining, run from frame 1: frame 1 itself doesn't change,
    /// but undoing from it undoes the change on the others.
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
            frames(h.undo(&id(1))),
            [(id(2), steps(0)), (id(3), steps(0))],
            "frame 1 itself has nothing to restore"
        );
        assert_eq!(
            frames(h.redo(&id(1))),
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
        assert_eq!(frames(h.undo(&id(2))), [(id(2), steps(0))]);
        assert_eq!(h.undo(&id(1)), Some(Step::Variant(look(0.1))));
        assert_eq!(frames(h.undo(&id(1))), [(id(1), steps(0))]);
        assert!(!h.can_undo(&id(1)) && !h.can_undo(&id(2)));
        // Redo: the one undone last first.
        assert_eq!(frames(h.redo(&id(1))), [(id(1), steps(1))]);
        assert_eq!(h.redo(&id(1)), Some(Step::Variant(look(0.2))));
        assert_eq!(frames(h.redo(&id(2))), [(id(2), steps(2))]);
    }

    #[test]
    fn a_rebase_keeps_what_undo_and_redo_restore_in_the_new_terms() {
        let mut h = History::default();
        let flipped = |e: &FrameEdit| e.edited(|n| n.geometry.flip = !n.geometry.flip);
        let (a, b) = (steps(0), steps(1));
        h.record(None, &[(id(1), a.clone(), flipped(&a))]);
        h.record(None, &[(id(2), b.clone(), flipped(&b))]);
        h.undo(&id(2));
        let flip = |e: &mut FrameEdit| e.geometry.flip = !e.geometry.flip;
        h.rebase(|_| true, flip);
        let rebased = |e: &FrameEdit| {
            let mut e = e.clone();
            flip(&mut e);
            e
        };
        assert_eq!(frames(h.undo(&id(1))), [(id(1), rebased(&a))]);
        assert_eq!(frames(h.redo(&id(2))), [(id(2), rebased(&flipped(&b)))]);
    }

    #[test]
    fn history_is_bounded() {
        let mut h = History::default();
        for d in 0..(DEPTH as i32 + 10) {
            h.record(None, &[(id(1), steps(d), steps(d + 1))]);
        }
        let mut n = 0;
        while h.undo(&id(1)).is_some() {
            n += 1;
        }
        assert_eq!(n, DEPTH);
    }
}
