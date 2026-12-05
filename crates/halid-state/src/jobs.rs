//! The export queue (FR-EXP-05, §9.5): a job is a snapshot taken when Export was pressed.

use std::path::PathBuf;

use halid_core::model::{ExportSettings, FrameId, OutputSpec, RollId, RollMeta, VariantLook};
use halid_core::LabConfig;
use serde::{Deserialize, Serialize};

#[cfg(feature = "ts")]
use ts_rs::TS;

use crate::contract::{FileProblem, RenderFrame, Source};
use halid_core::model::IfExists;

/// Unique for the session.
pub type JobId = u32;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct ExportJob {
    pub job: JobId,
    pub source: Source,
    pub look: VariantLook,
    pub lab: LabConfig,
    /// Made when it isn't there.
    pub destination: PathBuf,
    pub output: OutputSpec,
    pub if_exists: IfExists,
    /// The roll's details for the files (FR-EXP-07); none when the settings leave them out.
    pub roll: Option<RollMeta>,
    pub frames: Vec<ExportFrame>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct ExportFrame {
    pub render: RenderFrame,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum FrameOutcome {
    /// `renamed`: a file was there and both were kept, the new one as the next free `_N`.
    Written {
        path: PathBuf,
        renamed: bool,
    },
    /// A file was there, and was replaced.
    Replaced {
        path: PathBuf,
    },
    /// A file was there, and stays; the frame wasn't written.
    Skipped {
        path: PathBuf,
    },
    /// It couldn't be written: a full disk, a read-only folder, a RAW file gone.
    Failed {
        reason: ExportFailure,
    },
    /// The job was cancelled before it was written.
    Cancelled,
}

/// For the UI to word (NFR-REL-03); what the system said is in the log (FR-HELP-04).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ExportFailure {
    /// Its RAW file isn't there: its drive or folder is gone.
    RawGone {
        file: String,
    },
    /// Its RAW file or the flat-field can't be read.
    Unreadable {
        file: String,
        problem: FileProblem,
    },
    /// A full disk, or a folder that can't be written to.
    NotWritten {
        problem: FileProblem,
    },
    /// Something went wrong in the app.
    Internal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum JobState {
    Running,
    /// Its place among the waiting jobs, from 1.
    Waiting {
        place: u32,
    },
    Done,
    Cancelled,
}

/// The queue's titles, taken when the job starts.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct JobTitle {
    pub roll: RollId,
    pub roll_name: String,
    pub scan_number: u32,
    pub variant_name: String,
    pub destination: PathBuf,
    pub settings: ExportSettings,
    pub greyscale: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct Writing {
    pub number: u32,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct FailedFrame {
    pub number: u32,
    pub name: String,
    pub reason: ExportFailure,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct JobView {
    pub job: JobId,
    pub title: JobTitle,
    pub state: JobState,
    /// False for a job cancelled while it waited.
    pub started: bool,
    pub total: u32,
    /// Frames finished, whatever their outcome.
    pub finished: u32,
    pub writing: Vec<Writing>,
    /// New files, `kept_both` and `replaced` among them.
    pub written: u32,
    pub kept_both: u32,
    pub replaced: u32,
    pub skipped: u32,
    pub cancelled: u32,
    pub failed: Vec<FailedFrame>,
    /// The frames a finished job didn't write, failed or cancelled, that [`Queue::retry`] would export; 0 once it has, and for one that never started.
    pub retry: u32,
}

#[derive(Clone, Debug, PartialEq)]
enum Status {
    Queued,
    Writing,
    Finished(FrameOutcome),
}

#[derive(Clone, Debug)]
struct JobFrame {
    id: FrameId,
    number: u32,
    name: String,
    status: Status,
}

#[derive(Clone, Debug)]
struct Job {
    id: JobId,
    title: JobTitle,
    frames: Vec<JobFrame>,
    effect: ExportJob,
    /// Its effect is still to be handed out: its turn hasn't come.
    pending: bool,
    started: bool,
    cancelled: bool,
    /// Its frames not written went into a job of their own.
    retried: bool,
}

impl Job {
    fn finished(&self) -> bool {
        self.frames
            .iter()
            .all(|f| matches!(f.status, Status::Finished(_)))
    }

    fn unwritten(&self) -> impl Iterator<Item = &FrameId> {
        self.frames
            .iter()
            .filter(|f| {
                matches!(
                    f.status,
                    Status::Finished(FrameOutcome::Failed { .. } | FrameOutcome::Cancelled)
                )
            })
            .map(|f| &f.id)
    }

    /// One removed while it waited wrote nothing: there's nothing to finish.
    fn retry(&self) -> u32 {
        if self.finished() && self.started && !self.retried {
            self.unwritten().count() as u32
        } else {
            0
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Next {
    /// Jobs to stop: the shell finishes the frames it is writing.
    pub cancel: Vec<JobId>,
    pub start: Option<ExportJob>,
}

#[derive(Clone, Debug, Default)]
pub struct Queue {
    jobs: Vec<Job>,
    next_id: JobId,
}

impl Queue {
    /// The first job not finished.
    fn running(&self) -> Option<JobId> {
        self.jobs.iter().find(|j| !j.finished()).map(|j| j.id)
    }

    fn job_mut(&mut self, job: JobId) -> Option<&mut Job> {
        self.jobs.iter_mut().find(|j| j.id == job)
    }

    /// The running job's effect, when it hasn't been handed out yet.
    fn start_next(&mut self) -> Option<ExportJob> {
        let id = self.running()?;
        let job = self.job_mut(id)?;
        if !std::mem::take(&mut job.pending) {
            return None;
        }
        job.started = true;
        Some(job.effect.clone())
    }

    pub fn add(&mut self, title: JobTitle, mut effect: ExportJob) -> (JobId, Next) {
        self.next_id += 1;
        let id = self.next_id;
        effect.job = id;
        let frames = effect
            .frames
            .iter()
            .map(|f| JobFrame {
                id: f.render.frame.clone(),
                number: f.render.index,
                name: f.name.clone(),
                status: Status::Queued,
            })
            .collect();
        self.jobs.push(Job {
            id,
            title,
            frames,
            effect,
            pending: true,
            started: false,
            cancelled: false,
            retried: false,
        });
        (
            id,
            Next {
                cancel: Vec::new(),
                start: self.start_next(),
            },
        )
    }

    /// The shell started writing a frame. False if the job is gone.
    pub fn started(&mut self, job: JobId, frame: &FrameId) -> bool {
        let Some(f) = self
            .job_mut(job)
            .and_then(|j| j.frames.iter_mut().find(|f| &f.id == frame))
        else {
            return false;
        };
        if f.status == Status::Queued {
            f.status = Status::Writing;
        }
        true
    }

    pub fn ended(&mut self, job: JobId, frame: &FrameId, outcome: FrameOutcome) -> Option<Next> {
        let f = self
            .job_mut(job)?
            .frames
            .iter_mut()
            .find(|f| &f.id == frame)?;
        if matches!(f.status, Status::Finished(_)) {
            return None;
        }
        f.status = Status::Finished(outcome);
        Some(Next {
            cancel: Vec::new(),
            start: self.start_next(),
        })
    }

    /// A waiting job ends at once; the running one once the shell has reported each of its frames.
    pub fn cancel(&mut self, job: JobId) -> Option<Next> {
        let j = self.job_mut(job)?;
        if j.finished() {
            return Some(Next::default());
        }
        j.cancelled = true;
        j.pending = false;
        // Handed out, a frame not heard of may be under way already (#669): the shell says which it never started.
        let handed = j.started;
        if !handed {
            for f in &mut j.frames {
                f.status = Status::Finished(FrameOutcome::Cancelled);
            }
        }
        Some(Next {
            cancel: if handed { vec![job] } else { Vec::new() },
            start: self.start_next(),
        })
    }

    pub fn cancel_all(&mut self) -> Next {
        let ids: Vec<JobId> = self
            .jobs
            .iter()
            .filter(|j| !j.finished())
            .map(|j| j.id)
            .collect();
        let mut next = Next::default();
        // The waiting ones first, so none starts as the running one stops.
        for id in ids.into_iter().rev() {
            if let Some(n) = self.cancel(id) {
                next.cancel.extend(n.cancel);
            }
        }
        next.start = self.start_next();
        next
    }

    /// A finished job's frames not written, failed or cancelled, as a new job with its names and settings.
    pub fn retry(&mut self, job: JobId) -> Option<(JobId, Next)> {
        let j = self.jobs.iter_mut().find(|j| j.id == job)?;
        if j.retry() == 0 {
            return None;
        }
        j.retried = true;
        let unwritten: Vec<FrameId> = j.unwritten().cloned().collect();
        let mut effect = j.effect.clone();
        effect
            .frames
            .retain(|f| unwritten.contains(&f.render.frame));
        let title = j.title.clone();
        Some(self.add(title, effect))
    }

    pub fn clear(&mut self) {
        self.jobs.retain(|j| !j.finished());
    }

    /// Whether any job is running or waiting: quitting asks first.
    pub fn busy(&self) -> bool {
        self.running().is_some()
    }

    /// The running job, the waiting ones in order, then the finished ones, newest first.
    pub fn views(&self) -> Vec<JobView> {
        let running = self.running();
        let mut place = 0;
        let (finished, open): (Vec<&Job>, Vec<&Job>) = self.jobs.iter().partition(|j| j.finished());
        open.into_iter()
            .chain(finished.into_iter().rev())
            .map(|j| {
                let state = if j.finished() {
                    if j.cancelled {
                        JobState::Cancelled
                    } else {
                        JobState::Done
                    }
                } else if Some(j.id) == running {
                    JobState::Running
                } else {
                    place += 1;
                    JobState::Waiting { place }
                };
                let count = |want: fn(&FrameOutcome) -> bool| {
                    j.frames
                        .iter()
                        .filter(|f| matches!(&f.status, Status::Finished(o) if want(o)))
                        .count() as u32
                };
                JobView {
                    job: j.id,
                    title: j.title.clone(),
                    state,
                    started: j.started,
                    total: j.frames.len() as u32,
                    finished: count(|_| true),
                    writing: j
                        .frames
                        .iter()
                        .filter(|f| f.status == Status::Writing)
                        .map(|f| Writing {
                            number: f.number,
                            name: f.name.clone(),
                        })
                        .collect(),
                    written: count(|o| {
                        matches!(
                            o,
                            FrameOutcome::Written { .. } | FrameOutcome::Replaced { .. }
                        )
                    }),
                    kept_both: count(|o| matches!(o, FrameOutcome::Written { renamed: true, .. })),
                    replaced: count(|o| matches!(o, FrameOutcome::Replaced { .. })),
                    skipped: count(|o| matches!(o, FrameOutcome::Skipped { .. })),
                    cancelled: count(|o| matches!(o, FrameOutcome::Cancelled)),
                    failed: j
                        .frames
                        .iter()
                        .filter_map(|f| match &f.status {
                            Status::Finished(FrameOutcome::Failed { reason }) => {
                                Some(FailedFrame {
                                    number: f.number,
                                    name: f.name.clone(),
                                    reason: reason.clone(),
                                })
                            }
                            _ => None,
                        })
                        .collect(),
                    retry: j.retry(),
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use halid_core::geometry::ScanOptics;
    use halid_core::model::FrameEdit;

    fn title() -> JobTitle {
        JobTitle {
            roll: "r-000000000aaa".into(),
            roll_name: "Portra".into(),
            scan_number: 1,
            variant_name: "default".into(),
            destination: "/out".into(),
            settings: ExportSettings::default(),
            greyscale: false,
        }
    }

    fn effect(n: u32) -> ExportJob {
        let frame = |i: u32| ExportFrame {
            render: RenderFrame {
                frame: FrameId::for_index(i),
                index: i,
                file: format!("DSC_{i:04}.dng"),
                rev: 1,
                edit: FrameEdit::default(),
                look: String::new(),
            },
            name: format!("dsc_{i:04}.tif"),
        };
        ExportJob {
            job: 0,
            source: Source {
                folder: "/scan".into(),
                flat: None,
                optics: ScanOptics::default(),
            },
            look: VariantLook::default(),
            lab: LabConfig::default(),
            destination: "/out".into(),
            output: ExportSettings::default().output(),
            if_exists: IfExists::KeepBoth,
            roll: None,
            frames: (1..=n).map(frame).collect(),
        }
    }

    fn written() -> FrameOutcome {
        FrameOutcome::Written {
            path: "/out/x.tif".into(),
            renamed: false,
        }
    }

    fn states(q: &Queue) -> Vec<JobState> {
        q.views().iter().map(|v| v.state).collect()
    }

    fn view(q: &Queue, job: JobId) -> JobView {
        q.views().into_iter().find(|v| v.job == job).unwrap()
    }

    #[test]
    fn jobs_run_one_at_a_time_in_order() {
        let mut q = Queue::default();
        let (a, next) = q.add(title(), effect(2));
        assert_eq!(
            next.start.map(|e| e.job),
            Some(a),
            "the first starts at once"
        );
        let (b, next) = q.add(title(), effect(1));
        assert_eq!(next.start, None, "the second waits");
        assert_eq!(
            states(&q),
            [JobState::Running, JobState::Waiting { place: 1 }]
        );
        assert!(q.started(a, &FrameId::for_index(1)));
        assert_eq!(
            view(&q, a).writing,
            [Writing {
                number: 1,
                name: "dsc_0001.tif".into()
            }]
        );
        assert_eq!(
            q.ended(a, &FrameId::for_index(1), written()).unwrap().start,
            None
        );
        let next = q
            .ended(
                a,
                &FrameId::for_index(2),
                FrameOutcome::Failed {
                    reason: ExportFailure::NotWritten {
                        problem: FileProblem::DiskFull,
                    },
                },
            )
            .unwrap();
        assert_eq!(next.start.map(|e| e.job), Some(b), "the next one's turn");
        let v = view(&q, a);
        assert_eq!(
            (v.state, v.finished, v.written, v.failed.len()),
            (JobState::Done, 2, 1, 1)
        );
        assert_eq!(
            states(&q),
            [JobState::Running, JobState::Done],
            "the running one first"
        );
        assert_eq!(
            v.failed[0],
            FailedFrame {
                number: 2,
                name: "dsc_0002.tif".into(),
                reason: ExportFailure::NotWritten {
                    problem: FileProblem::DiskFull
                }
            }
        );
        assert!(q.busy());
        q.ended(b, &FrameId::for_index(1), written());
        assert!(!q.busy());
    }

    #[test]
    fn outcomes_are_counted() {
        let mut q = Queue::default();
        let (a, _) = q.add(title(), effect(4));
        q.ended(
            a,
            &FrameId::for_index(1),
            FrameOutcome::Written {
                path: "/out/a_2.tif".into(),
                renamed: true,
            },
        );
        q.ended(
            a,
            &FrameId::for_index(2),
            FrameOutcome::Replaced {
                path: "/out/b.tif".into(),
            },
        );
        q.ended(
            a,
            &FrameId::for_index(3),
            FrameOutcome::Skipped {
                path: "/out/c.tif".into(),
            },
        );
        q.ended(a, &FrameId::for_index(4), written());
        let v = view(&q, a);
        assert_eq!(
            (v.written, v.kept_both, v.replaced, v.skipped, v.finished),
            (3, 1, 1, 1, 4)
        );
        assert_eq!(
            q.ended(a, &FrameId::for_index(4), written()),
            None,
            "an outcome counts once"
        );
    }

    #[test]
    fn cancelling_keeps_what_is_written_and_starts_the_next() {
        let mut q = Queue::default();
        let (a, _) = q.add(title(), effect(3));
        let (b, _) = q.add(title(), effect(2));
        let (c, _) = q.add(title(), effect(2));
        q.ended(a, &FrameId::for_index(1), written());
        q.started(a, &FrameId::for_index(2));
        // A waiting job is dropped at once.
        let next = q.cancel(c).unwrap();
        assert_eq!((next.cancel, next.start), (Vec::new(), None));
        // The running one stops after the frame in flight.
        let next = q.cancel(a).unwrap();
        assert_eq!(
            (next.cancel, next.start),
            (vec![a], None),
            "frame 2 is still being written"
        );
        assert_eq!(
            states(&q),
            [
                JobState::Running,
                JobState::Waiting { place: 1 },
                JobState::Cancelled
            ]
        );
        assert_eq!(view(&q, c).state, JobState::Cancelled);
        let next = q
            .ended(a, &FrameId::for_index(2), FrameOutcome::Cancelled)
            .unwrap();
        assert_eq!(
            next.start, None,
            "until the shell says frame 3 never started"
        );
        let next = q
            .ended(a, &FrameId::for_index(3), FrameOutcome::Cancelled)
            .unwrap();
        assert_eq!(next.start.map(|e| e.job), Some(b));
        let v = view(&q, a);
        assert_eq!(
            (v.state, v.written, v.cancelled, v.started),
            (JobState::Cancelled, 1, 2, true)
        );
        assert!(!view(&q, c).started, "cancelled while it waited");
        // Finished ones last, the newest first.
        assert_eq!(
            q.views().iter().map(|v| v.job).collect::<Vec<_>>(),
            [b, c, a]
        );
        q.clear();
        assert_eq!(q.views().len(), 1, "only the running job is left");
    }

    #[test]
    fn a_finished_job_offers_its_frames_not_written_as_a_job_of_their_own() {
        let mut q = Queue::default();
        let (a, _) = q.add(title(), effect(4));
        q.ended(a, &FrameId::for_index(1), written());
        let failed = FrameOutcome::Failed {
            reason: ExportFailure::NotWritten {
                problem: FileProblem::DiskFull,
            },
        };
        q.ended(a, &FrameId::for_index(2), failed);
        q.ended(
            a,
            &FrameId::for_index(3),
            FrameOutcome::Skipped {
                path: "/out/c.tif".into(),
            },
        );
        q.started(a, &FrameId::for_index(4));
        assert_eq!(view(&q, a).retry, 0, "not while it runs");
        assert_eq!(q.retry(a), None);
        q.cancel(a);
        q.ended(a, &FrameId::for_index(4), FrameOutcome::Cancelled);
        assert_eq!(
            view(&q, a).retry,
            2,
            "the failed and the cancelled one; a skipped one was left by choice"
        );
        let (b, next) = q.retry(a).unwrap();
        let job = next.start.expect("it starts at once");
        assert_eq!(job.job, b);
        assert_eq!(
            job.frames
                .iter()
                .map(|f| (f.render.index, f.name.as_str()))
                .collect::<Vec<_>>(),
            [(2, "dsc_0002.tif"), (4, "dsc_0004.tif")],
            "its own names"
        );
        assert_eq!(view(&q, b).title, view(&q, a).title);
        assert_eq!(view(&q, a).retry, 0, "offered once");
        assert_eq!(q.retry(a), None);
        let (c, _) = q.add(title(), effect(2));
        q.cancel(c);
        assert_eq!(view(&q, c).retry, 0, "removed while it waited");
    }

    #[test]
    fn cancel_all_stops_the_running_job_and_drops_the_rest() {
        let mut q = Queue::default();
        let (a, _) = q.add(title(), effect(2));
        q.add(title(), effect(2));
        q.started(a, &FrameId::for_index(1));
        let next = q.cancel_all();
        assert_eq!((next.cancel, next.start), (vec![a], None));
        assert!(q.busy(), "until the frame in flight reports");
        q.ended(a, &FrameId::for_index(1), written());
        assert!(q.busy(), "until the shell says frame 2 never started");
        q.ended(a, &FrameId::for_index(2), FrameOutcome::Cancelled);
        assert!(!q.busy());
        assert_eq!(states(&q), [JobState::Cancelled, JobState::Cancelled]);
    }

    #[test]
    fn a_frame_written_as_the_cancel_came_counts_though_its_start_is_heard_after_it() {
        // #669: the shell had frame 2 under way, its start still on its way to the core.
        let mut q = Queue::default();
        let (a, _) = q.add(title(), effect(3));
        q.ended(a, &FrameId::for_index(1), written());
        let next = q.cancel(a).unwrap();
        assert_eq!(next.cancel, vec![a]);
        assert_eq!(view(&q, a).state, JobState::Running);
        q.started(a, &FrameId::for_index(2));
        q.ended(a, &FrameId::for_index(2), written());
        q.ended(a, &FrameId::for_index(3), FrameOutcome::Cancelled);
        let v = view(&q, a);
        assert_eq!(
            (v.state, v.written, v.cancelled),
            (JobState::Cancelled, 2, 1)
        );
    }

    #[test]
    fn unknown_jobs_and_frames_are_ignored() {
        let mut q = Queue::default();
        assert!(!q.started(9, &FrameId::for_index(1)));
        assert_eq!(q.ended(9, &FrameId::for_index(1), written()), None);
        assert_eq!(q.cancel(9), None);
    }
}
