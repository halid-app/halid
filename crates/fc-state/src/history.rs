//! Undo and redo for frames (FR-LAB-11, §9.6): one history per frame, kept
//! in memory for the session.
//!
//! Every change records the frame's settings before and after. A change
//! made to several frames at once (accept strip, apply to remaining) is one
//! batch: undoing it on any of those frames undoes it on every frame where
//! it is still the latest change, and redo works the same way.

use std::collections::HashMap;

use fc_core::model::{FrameEdit, FrameId};

#[derive(Clone, Debug, PartialEq)]
struct Entry {
    batch: u64,
    before: FrameEdit,
    after: FrameEdit,
}

#[derive(Clone, Debug, Default)]
struct Stacks {
    undo: Vec<Entry>,
    redo: Vec<Entry>,
}

/// Most entries kept per frame; the oldest go first.
const DEPTH: usize = 500;

#[derive(Clone, Debug, Default)]
pub struct History {
    frames: HashMap<FrameId, Stacks>,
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
    pub fn record(&mut self, from: Option<(&FrameId, &FrameEdit)>, changes: &[(FrameId, FrameEdit, FrameEdit)]) {
        if changes.is_empty() {
            return;
        }
        self.next_batch += 1;
        let source = from.filter(|(id, _)| changes.iter().all(|(c, _, _)| c != *id)).map(|(id, edit)| (id.clone(), edit.clone(), edit.clone()));
        for (id, before, after) in changes.iter().chain(source.as_ref()) {
            let stacks = self.frames.entry(id.clone()).or_default();
            stacks.undo.push(Entry { batch: self.next_batch, before: before.clone(), after: after.clone() });
            if stacks.undo.len() > DEPTH {
                stacks.undo.remove(0);
            }
            stacks.redo.clear();
        }
    }

    pub fn can_undo(&self, frame: &FrameId) -> bool {
        self.frames.get(frame).is_some_and(|s| !s.undo.is_empty())
    }

    pub fn can_redo(&self, frame: &FrameId) -> bool {
        self.frames.get(frame).is_some_and(|s| !s.redo.is_empty())
    }

    /// Undo the latest change to `frame`: the settings to restore, for every
    /// frame of its batch where it is still the latest change.
    pub fn undo(&mut self, frame: &FrameId) -> Vec<(FrameId, FrameEdit)> {
        self.step(frame, true)
    }

    /// Redo the change last undone on `frame`, on every frame of its batch
    /// where it was undone and nothing has changed since.
    pub fn redo(&mut self, frame: &FrameId) -> Vec<(FrameId, FrameEdit)> {
        self.step(frame, false)
    }

    fn step(&mut self, frame: &FrameId, undo: bool) -> Vec<(FrameId, FrameEdit)> {
        let top = |s: &Stacks| if undo { s.undo.last() } else { s.redo.last() }.map(|e| e.batch);
        let Some(batch) = self.frames.get(frame).and_then(top) else { return Vec::new() };
        let mut out = Vec::new();
        for (id, stacks) in &mut self.frames {
            if top(stacks) != Some(batch) {
                continue;
            }
            let (from, to) = if undo { (&mut stacks.undo, &mut stacks.redo) } else { (&mut stacks.redo, &mut stacks.undo) };
            let entry = from.pop().expect("the top entry exists");
            // The entry on the frame a change was made from may change nothing.
            if entry.before != entry.after {
                out.push((id.clone(), if undo { entry.before.clone() } else { entry.after.clone() }));
            }
            to.push(entry);
        }
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    }
}

#[cfg(test)]
mod tests {
    use fc_core::model::FrameState;
    use fc_core::LabCorrection;

    use super::*;

    fn steps(d: i32) -> FrameEdit {
        let state = if d == 0 { FrameState::Auto } else { FrameState::Corrected };
        FrameEdit { state, lab: LabCorrection { d, ..Default::default() }, ..Default::default() }
    }

    fn id(n: u32) -> FrameId {
        FrameId::for_index(n)
    }

    #[test]
    fn undo_and_redo_one_frame() {
        let mut h = History::default();
        assert!(!h.can_undo(&id(1)) && h.undo(&id(1)).is_empty());
        h.record(None, &[(id(1), steps(0), steps(1))]);
        h.record(None, &[(id(1), steps(1), steps(2))]);
        assert_eq!(h.undo(&id(1)), [(id(1), steps(1))]);
        assert_eq!(h.undo(&id(1)), [(id(1), steps(0))]);
        assert!(!h.can_undo(&id(1)) && h.can_redo(&id(1)));
        assert_eq!(h.redo(&id(1)), [(id(1), steps(1))]);
        // A new change clears the redo.
        h.record(None, &[(id(1), steps(1), steps(5))]);
        assert!(!h.can_redo(&id(1)));
    }

    #[test]
    fn frames_have_their_own_histories() {
        let mut h = History::default();
        h.record(None, &[(id(1), steps(0), steps(1))]);
        h.record(None, &[(id(2), steps(0), steps(3))]);
        // Undoing on frame 1 leaves frame 2's later change alone.
        assert_eq!(h.undo(&id(1)), [(id(1), steps(0))]);
        assert!(h.can_undo(&id(2)));
    }

    #[test]
    fn a_batch_undoes_where_it_is_still_the_latest_change() {
        let mut h = History::default();
        h.record(None, &[(id(1), steps(0), steps(2)), (id(2), steps(0), steps(2)), (id(3), steps(0), steps(2))]);
        // Frame 3 changed again since.
        h.record(None, &[(id(3), steps(2), steps(4))]);
        assert_eq!(h.undo(&id(1)), [(id(1), steps(0)), (id(2), steps(0))]);
        assert!(h.can_undo(&id(3)), "frame 3's own change is left");
        // Redo brings the batch back on the frames it was undone on.
        assert_eq!(h.redo(&id(2)), [(id(1), steps(2)), (id(2), steps(2))]);
    }

    /// Apply to remaining, run from frame 1: frame 1 itself doesn't change,
    /// but undoing from it undoes the change on the others.
    #[test]
    fn a_change_undoes_from_the_frame_it_was_made_from() {
        let mut h = History::default();
        let source = steps(3);
        h.record(Some((&id(1), &source)), &[(id(2), steps(0), steps(3)), (id(3), steps(0), steps(3))]);
        assert!(h.can_undo(&id(1)));
        assert_eq!(h.undo(&id(1)), [(id(2), steps(0)), (id(3), steps(0))], "frame 1 itself has nothing to restore");
        assert_eq!(h.redo(&id(1)), [(id(2), steps(3)), (id(3), steps(3))]);
    }

    #[test]
    fn history_is_bounded() {
        let mut h = History::default();
        for d in 0..(DEPTH as i32 + 10) {
            h.record(None, &[(id(1), steps(d), steps(d + 1))]);
        }
        let mut n = 0;
        while !h.undo(&id(1)).is_empty() {
            n += 1;
        }
        assert_eq!(n, DEPTH);
    }
}
