//! A variant's analysis (§9.4): its frames read and observed, the roll's
//! setup and each frame placed in it, the base sampled, each frame's scan
//! exposure read, the blank frames found (FR-LAB-19), and the roll's base
//! and levels.

use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};

use halid_core::detect::{Detection, Observation, Setup};
use halid_core::geometry::{CornerOrigin, Stage3};
use halid_core::model::{BaseMode, BaseSettings, FrameId};
use halid_core::{FrameStats, Geometry, LinearFrame};
use halid_state::{AnalyseFrame, AnalysisProblem, Fact, FileProblem, FoundBlank};

use super::thumbs::embedded_first;
use super::{AnalyseJob, Proxy, Shared};
use crate::analysis::{self, FrameMeta, StatsParams};
use crate::budget::{decode_bytes, on_threads, DECODES};
use crate::frames::{frame_stats, linear, proxies, stats_params, RenderError};

/// A frame's detail proxy: `fresh` when it was just made, or read from the
/// cache.
fn with_detail<T>(
    s: &Shared,
    key: &str,
    fresh: Option<&LinearFrame>,
    f: impl FnOnce(&LinearFrame) -> T,
) -> Option<T> {
    match fresh {
        Some(d) => Some(f(d)),
        None => match linear(&s.frames, key, Proxy::Detail) {
            Ok(d) => Some(f(&d)),
            Err(e) => {
                log::warn!("couldn't read a detail proxy to find its frame: {e}");
                None
            }
        },
    }
}

/// A frame's observation: from the cache, or made on its detail proxy and
/// cached, so it runs once per proxy (FR-GEO-01). `None` when the capture
/// shows no film.
fn observation(s: &Shared, key: &str, fresh: Option<&LinearFrame>) -> Option<Observation> {
    if let Some(o) = s.frames.cache.observation(key) {
        return Some(o);
    }
    let o = with_detail(s, key, fresh, halid_core::detect::observe).flatten()?;
    if let Err(e) = s.frames.cache.save_observation(key, &o) {
        log::warn!("couldn't cache a frame's observation: {e}");
    }
    Some(o)
}

/// A frame's detection in its roll's setup: from the cache, or placed on
/// its detail proxy and cached, so it runs once per proxy and setup.
fn detection(s: &Shared, key: &str, observation: &Observation, setup: &Setup) -> Detection {
    if let Some(d) = s.frames.cache.detection(key, setup) {
        return d;
    }
    let d = with_detail(s, key, None, |detail| {
        halid_core::detect::place(detail, observation, setup)
    })
    .unwrap_or_default();
    if let Err(e) = s.frames.cache.save_detection(key, setup, &d) {
        log::warn!("couldn't cache a frame's detection: {e}");
    }
    d
}

/// A frame's base sample (see [`analysis::base_sample`]). One from outside
/// corners placed by hand is kept by them.
fn base_sample(
    s: &Shared,
    key: &str,
    geometry: &Geometry,
    detection: &Detection,
) -> Option<[f32; 3]> {
    let Some(placed) = geometry
        .corners
        .filter(|c| c.origin == CornerOrigin::Placed)
    else {
        return detection.base;
    };
    let k = (key.to_owned(), halid_core::digest::digest(&placed.points));
    if let Some(&b) = s.bases.lock().unwrap().get(&k) {
        return b;
    }
    let b = analysis::base_sample(geometry, detection, || {
        linear(&s.frames, key, Proxy::Detail).ok()
    });
    s.bases.lock().unwrap().insert(k, b);
    b
}

/// A frame the analysis read: its proxies' key, and what rendering needs
/// from its RAW file.
struct Read {
    key: String,
    meta: FrameMeta,
}

/// The frame whose corners, placed by hand, teach its run of the roll
/// (FR-GEO-11): its index, and its corners normalised to its capture.
fn teacher(
    job: &AnalyseJob,
    made: &[Option<(Read, Option<Observation>)>],
) -> Option<(usize, [[f32; 2]; 4])> {
    job.frames.iter().enumerate().find_map(|(i, f)| {
        let c = f
            .geometry
            .corners
            .filter(|c| c.origin == CornerOrigin::Placed && f.geometry.teaches)?;
        let meta = &made[i].as_ref()?.0.meta;
        let [w, h] = [meta.width as f32, meta.height as f32];
        Some((i, c.points.map(|[x, y]| [x / w, y / h])))
    })
}

/// A frame read, and observed. One whose proxies aren't cached yet is
/// decoded under the decodes' memory budget (budget.rs), and only its
/// proxies' key and meta are kept: the images are in the disk cache. A
/// roll's worth of them held in memory, the decodes unbounded, took the
/// import to 3.8 GB on a 24 MP roll and 6.7 GB on a 60 MP one (NFR-MEM-01).
fn read(s: &Shared, job: &AnalyseJob, f: &AnalyseFrame) -> Option<(Read, Option<Observation>)> {
    let flat_path = job.source.flat.as_deref();
    let raw = job.source.folder.join(&f.file);
    let _held = DECODES.take(if s.frames.cache.has_proxies(&raw, flat_path) {
        0
    } else {
        decode_bytes(&raw)
    });
    // Superseded while it waited, or stopped: it reads nothing.
    if s.superseded(job) {
        return None;
    }
    let made = proxies(&s.frames, &raw, flat_path);
    if let Err(e) = &made {
        log::warn!("couldn't analyse {}: {e}", f.file);
    }
    let problem = made.as_ref().err().map(RenderError::problem);
    (s.report)(Fact::FrameRead {
        scan: job.scan.clone(),
        frame: f.frame.clone(),
        problem,
    });
    let p = made.ok()?;
    let o = observation(s, &p.key, p.detail.as_ref());
    Some((
        Read {
            key: p.key,
            meta: p.meta.frame,
        },
        o,
    ))
}

pub(super) fn analyse(s: &Shared, job: &AnalyseJob) -> Option<Fact> {
    use rayon::prelude::*;
    embedded_first(s, job);
    let flat_path = job.source.flat.as_deref();
    // Each frame read, and observed.
    let made: Vec<Option<(Read, Option<Observation>)>> = on_threads(&job.frames, |f| {
        if s.superseded(job) {
            return None;
        }
        // A panic fails that frame, not the roll (NFR-REL-03).
        catch_unwind(AssertUnwindSafe(|| read(s, job, f))).unwrap_or_else(|_| {
            (s.report)(Fact::FrameRead {
                scan: job.scan.clone(),
                frame: f.frame.clone(),
                problem: Some(FileProblem::Other),
            });
            None
        })
    });
    // The roll's setup, from every frame it read, and each frame placed in
    // it. A frame read with no film in view has nothing to place.
    let observations: Vec<Option<Observation>> = made
        .iter()
        .map(|m| m.as_ref().and_then(|(_, o)| o.clone()))
        .collect();
    let mut detections = analysis::place_roll(
        &observations,
        job.source.optics.aspect,
        teacher(job, &made),
        |i, setup| {
            let (p, o) = made[i].as_ref()?;
            Some(detection(s, &p.key, o.as_ref()?, setup))
        },
    );
    // A frame read whose capture shows no film is still detected: no frame.
    for (d, m) in detections.iter_mut().zip(&made) {
        if d.is_none() && m.is_some() {
            *d = Some(Detection::default());
        }
    }
    // Superseded while it read: it says nothing, and leaves the statistics.
    if s.superseded(job) {
        return None;
    }
    // Each frame's detection goes to the core once, placed in the roll's
    // setup.
    for (f, d) in job.frames.iter().zip(&detections) {
        if let Some(d) = d {
            (s.report)(Fact::FrameDetected {
                scan: job.scan.clone(),
                variant: job.variant.clone(),
                rev: job.rev,
                frame: f.frame.clone(),
                corners: d.corners,
                edges: d.edges.clone(),
            });
        }
    }
    // The statistics are taken inside each frame where the core now has it
    // on its capture (FR-LVL-05).
    let geometries: Vec<Geometry> = job
        .frames
        .iter()
        .zip(&detections)
        .map(|(f, d)| analysis::detected_geometry(&f.geometry, d.as_ref()))
        .collect();
    // A frame the analysis decides the skip of counts until it's found blank.
    let mut skipped: Vec<bool> = job
        .frames
        .iter()
        .zip(&made)
        .map(|(f, p)| (f.skipped && !f.find_blank) || p.is_none())
        .collect();
    let samples: Vec<Option<[f32; 3]>> = made
        .iter()
        .zip(&detections)
        .zip(&geometries)
        .map(|((p, d), g)| {
            let (p, _) = p.as_ref()?;
            base_sample(s, &p.key, g, d.as_ref()?)
        })
        .collect();
    // Each frame's scan exposure, from its EXIF: its base follows it
    // (FR-CONV-02). A roll scanned at one exposure has none.
    let stops = halid_core::base::exposure_stops(
        &made
            .iter()
            .map(|m| m.as_ref().and_then(|(p, _)| p.meta.exposure))
            .collect::<Vec<_>>(),
    );
    let exposure: BTreeMap<FrameId, f32> = job
        .frames
        .iter()
        .zip(&stops)
        .filter(|(_, &stops)| stops != 0.0)
        .map(|(f, &stops)| (f.frame.clone(), stops))
        .collect();
    let auto = job.look.base.mode == BaseMode::Auto || job.look.base.rgb.is_none();
    let base_of = |skipped: &[bool]| {
        if auto {
            analysis::roll_base(&samples, &stops, skipped)
        } else {
            job.look.base.rgb
        }
    };
    // The roll's base, and each frame's from it.
    let settings_for = |rgb| BaseSettings {
        rgb: Some(rgb),
        exposure: exposure.clone(),
        ..job.look.base.clone()
    };
    let Some(mut base) = base_of(&skipped) else {
        log::warn!(
            "no film base could be sampled in {}",
            job.source.folder.display()
        );
        return Some(Fact::AnalysisFailed {
            scan: job.scan.clone(),
            variant: job.variant.clone(),
            rev: job.rev,
            problem: AnalysisProblem::NoBase,
        });
    };
    let flat = flat_path.is_some();
    let params_for = |base| {
        let mut params = stats_params(&job.look, base, flat);
        if !s.tuning.outlier_rejection {
            params.rejection = None;
        }
        params
    };
    // Each frame's statistics, against its own base.
    let stats_for = |params: &StatsParams| -> Vec<Option<FrameStats>> {
        let bases = settings_for(params.base);
        made.par_iter()
            .zip(&geometries)
            .zip(&job.frames)
            .map(|((p, g), f)| {
                let (p, _) = p.as_ref()?;
                let params = StatsParams {
                    base: bases.of(&f.frame)?,
                    ..*params
                };
                frame_stats(
                    &s.frames,
                    &p.key,
                    &p.meta,
                    Stage3::cropped(g, job.source.optics),
                    &params,
                )
                .ok()
            })
            .collect()
    };
    let mut params = params_for(base);
    let mut stats = stats_for(&params);
    // Blank frames and fogged leader start skipped (FR-LAB-19), and leave
    // the base and the levels as if skipped by hand: the base again without
    // them, and the statistics again from it.
    let blanks: Vec<FoundBlank> = job
        .frames
        .iter()
        .zip(&stats)
        .filter(|(f, _)| f.find_blank)
        .map(|(f, st)| FoundBlank {
            frame: f.frame.clone(),
            blank: st.as_ref().and_then(halid_core::blank::blank),
        })
        .collect();
    for (i, f) in job.frames.iter().enumerate() {
        if blanks
            .iter()
            .any(|b| b.frame == f.frame && b.blank.is_some())
        {
            skipped[i] = true;
        }
    }
    if let Some(again) = base_of(&skipped).filter(|b| *b != base) {
        base = again;
        params = params_for(base);
        stats = stats_for(&params);
    }
    let detailed = analysis::roll_levels(&stats, &skipped, &params);
    if let Some(d) = &detailed {
        let frames = |of: &[usize]| {
            of.iter()
                .map(|&i| job.frames[i].frame.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        };
        for (point, left_out) in [("black", &d.excluded_low), ("white", &d.excluded_high)] {
            if !left_out.is_empty() {
                log::info!("roll levels: {point} point ignores outlier frame(s) {} (still rendered with the roll levels)", frames(left_out));
            }
        }
        if let Some(n) = &d.neutral {
            let (a, used) = (
                n.axis,
                if n.is_clear() {
                    "red's and blue's points are on it"
                } else {
                    "unclear, so each channel's own percentiles"
                },
            );
            log::info!(
                "roll levels: neutral axis red = {:.3} + {:.3}·green, blue = {:.3} + {:.3}·green ({:.0}% of pixels near it, {} bands of tone): {used}",
                a.offset[0], a.slope[0], a.offset[2], a.slope[2], n.near * 100.0, n.bands
            );
        }
    }
    let roll = detailed.map(|r| r.levels);
    Some(Fact::Analysed {
        scan: job.scan.clone(),
        variant: job.variant.clone(),
        rev: job.rev,
        base: auto.then_some(base),
        exposure,
        roll,
        blanks,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Previews;
    use halid_core::model::{FrameId, VariantLook};
    use halid_io::dng::{Cfa, Synthetic};
    use halid_state::{AnalyseFrame, Source};

    #[test]
    fn an_analysis_a_newer_one_superseded_reads_and_reports_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("roll");
        std::fs::create_dir_all(&folder).unwrap();
        let grey = halid_core::RgbImage::from_vec(48, 32, vec![[0.2198; 3]; 48 * 32]);
        for name in ["A.dng", "B.dng"] {
            halid_io::dng::write_linear(
                &folder.join(name),
                &grey,
                &Synthetic {
                    cfa: Cfa::Bayer,
                    make: "Halid",
                    model: "synthetic",
                    captured: None,
                    exposure: None,
                },
            )
            .unwrap();
        }
        let (tx, facts) = std::sync::mpsc::channel();
        let previews = Previews::start(dir.path().join("cache"), 1, move |f| {
            let _ = tx.send(f);
        });
        let frames: Vec<AnalyseFrame> = ["A.dng", "B.dng"]
            .iter()
            .enumerate()
            .map(|(i, file)| AnalyseFrame {
                frame: FrameId::for_index(i as u32 + 1),
                file: (*file).into(),
                geometry: Default::default(),
                skipped: false,
                find_blank: false,
            })
            .collect();
        let job = |rev| AnalyseJob {
            scan: "s-1".into(),
            variant: "default".into(),
            rev,
            source: Source {
                folder: folder.clone(),
                flat: None,
                optics: Default::default(),
            },
            look: VariantLook::default(),
            frames: frames.clone(),
        };
        // Revision 2 asked for: a change made while revision 1 ran.
        previews
            .shared
            .analyses
            .lock()
            .unwrap()
            .insert(("s-1".into(), "default".into()), 2);
        assert_eq!(
            analyse(&previews.shared, &job(1)),
            None,
            "superseded: nothing found"
        );
        assert_eq!(facts.try_iter().count(), 0, "no frame read or detected");
        let latest = analyse(&previews.shared, &job(2));
        assert!(
            matches!(
                latest,
                Some(Fact::Analysed { rev: 2, .. } | Fact::AnalysisFailed { rev: 2, .. })
            ),
            "the latest goes on: {latest:?}"
        );
        assert!(facts
            .try_iter()
            .any(|f| matches!(f, Fact::FrameRead { .. })));
    }
}
