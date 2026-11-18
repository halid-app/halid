//! The export queue (FR-EXP-05, §9.5): jobs, one running at a time, in the
//! order they were started. A job is a snapshot: its frames, their names,
//! the settings and what renders each frame were taken when Export was
//! pressed, and a later change never alters it.
//!
//! The queue decides; the shell writes. When a job's turn comes the queue
//! hands back its effect ([`ExportJob`]); the shell reports each frame as it
//! starts and ends; cancelling keeps the frames already written.

use std::path::PathBuf;

use halid_core::model::{ExportSettings, FrameId, OutputSpec, RollId, RollMeta, VariantLook};
use halid_core::LabConfig;
use serde::{Deserialize, Serialize};

#[cfg(feature = "ts")]
use ts_rs::TS;

use crate::contract::{FileProblem, RenderFrame, Source};
use halid_core::model::IfExists;

/// An export job's number, unique for the session.
pub type JobId = u32;

/// What the shell writes for a job (§9.5): what renders each frame, its
/// name, where it goes and how.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct ExportJob {
    pub job: JobId,
    pub source: Source,
    pub look: VariantLook,
    pub lab: LabConfig,
    /// The folder the files go in; made when it isn't there.
    pub destination: PathBuf,
    pub output: OutputSpec,
    pub if_exists: IfExists,
    /// The roll's details, which the files carry with the scanning camera's
    /// (FR-EXP-07); none when the settings leave the metadata out.
    pub roll: Option<RollMeta>,
    pub frames: Vec<ExportFrame>,
}

/// A frame to export: what renders it, and its file name (folders and
/// extension included) in the destination.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct ExportFrame {
    pub render: RenderFrame,
    pub name: String,
}

/// How a frame's export ended, as the shell reports it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum FrameOutcome {
    /// Written. `renamed`: a file was there, and both were kept, the new
    /// one under the next free `_N`.
    Written { path: PathBuf, renamed: bool },
    /// A file was there, and was replaced.
    Replaced { path: PathBuf },
    /// A file was there, and stays; the frame wasn't written.
    Skipped { path: PathBuf },
    /// It couldn't be written: a full disk, a folder that can't be written
    /// to, a RAW file gone.
    Failed { reason: ExportFailure },
    /// The job was cancelled before it was written.
    Cancelled,
}

/// Why a frame couldn't be exported (NFR-REL-03), for the UI to word. What
/// the system said, if anything, is in the log (FR-HELP-04).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ExportFailure {
    /// Its RAW file isn't there: its drive or folder is gone.
    RawGone { file: String },
    /// A file it's made from (its RAW file, or the flat-field) can't be read.
    Unreadable { file: String, problem: FileProblem },
    /// Its file couldn't be written: a full disk, a folder that can't be
    /// written to.
    NotWritten { problem: FileProblem },
    /// Something went wrong in the app.
    Internal,
}

/// A job as the queue shows it.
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

/// What a job is of, taken when it starts: the queue's titles.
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

/// The frame a job is writing.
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

/// A job in the `exports` event (FR-EXP-05).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS))]
#[serde(rename_all = "camelCase")]
pub struct JobView {
    pub job: JobId,
    pub title: JobTitle,
    pub state: JobState,
    /// Whether its turn came: a job cancelled while it waited never started.
    pub started: bool,
    pub total: u32,
    /// Frames finished, whatever their outcome.
    pub finished: u32,
    /// The frames being written now, in order.
    pub writing: Vec<Writing>,
    /// Files written: new ones, and of them, those numbered beside one
    /// that was there (kept both) and those put in its place (replaced).
    pub written: u32,
    pub kept_both: u32,
    pub replaced: u32,
    pub skipped: u32,
    pub cancelled: u32,
    pub failed: Vec<FailedFrame>,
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
    /// Its effect, until its turn comes.
    pending: Option<ExportJob>,
    started: bool,
    cancelled: bool,
}

impl Job {
    fn finished(&self) -> bool {
        self.frames
            .iter()
            .all(|f| matches!(f.status, Status::Finished(_)))
    }
}

/// What the shell is to do after a change to the queue.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Next {
    /// Jobs to stop: the shell finishes the frames it is writing.
    pub cancel: Vec<JobId>,
    /// The job whose turn has come.
    pub start: Option<ExportJob>,
}

#[derive(Clone, Debug, Default)]
pub struct Queue {
    jobs: Vec<Job>,
    next_id: JobId,
}

impl Queue {
    /// The running job: the first one not finished.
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
        let effect = job.pending.take()?;
        job.started = true;
        Some(effect)
    }

    /// Queue a job, with what the shell is to write: its frames, each its
    /// number and name, in order. It starts at once if nothing runs.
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
            pending: Some(effect),
            started: false,
            cancelled: false,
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

    /// A frame ended. When its job is then finished, the next one starts.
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

    /// Cancel a job. A waiting one is dropped; the running one stops after
    /// the frames being written, which the shell still reports. The frames
    /// already written stay.
    pub fn cancel(&mut self, job: JobId) -> Option<Next> {
        let running = self.running() == Some(job);
        let j = self.job_mut(job)?;
        if j.finished() {
            return Some(Next::default());
        }
        j.cancelled = true;
        j.pending = None;
        for f in &mut j.frames {
            if f.status == Status::Queued {
                f.status = Status::Finished(FrameOutcome::Cancelled);
            }
        }
        let cancel = if running { vec![job] } else { Vec::new() };
        Some(Next {
            cancel,
            start: self.start_next(),
        })
    }

    /// Cancel every job not finished (before quitting).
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

    /// Finished jobs leave the list.
    pub fn clear(&mut self) {
        self.jobs.retain(|j| !j.finished());
    }

    /// Whether any job is running or waiting: quitting asks first.
    pub fn busy(&self) -> bool {
        self.running().is_some()
    }

    /// Every job: the running one, the waiting ones in order, then the
    /// finished ones, newest first.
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

    /// A job of `n` frames.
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
    fn cancel_all_stops_the_running_job_and_drops_the_rest() {
        let mut q = Queue::default();
        let (a, _) = q.add(title(), effect(2));
        q.add(title(), effect(2));
        q.started(a, &FrameId::for_index(1));
        let next = q.cancel_all();
        assert_eq!((next.cancel, next.start), (vec![a], None));
        assert!(q.busy(), "until the frame in flight reports");
        q.ended(a, &FrameId::for_index(1), written());
        assert!(!q.busy());
        assert_eq!(states(&q), [JobState::Cancelled, JobState::Cancelled]);
    }

    #[test]
    fn unknown_jobs_and_frames_are_ignored() {
        let mut q = Queue::default();
        assert!(!q.started(9, &FrameId::for_index(1)));
        assert_eq!(q.ended(9, &FrameId::for_index(1), written()), None);
        assert_eq!(q.cancel(9), None);
    }
}
