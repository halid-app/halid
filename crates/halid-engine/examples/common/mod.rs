//! What the examples that time the engine on real files share: a roll of
//! copies of RAW files, the events seen, and the times they took.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use halid_core::model::FrameId;
use halid_state::Event;

/// Every event so far, with when it came.
pub type Seen = Vec<(Instant, Event)>;

/// A roll of `n` frames in `dir`: copies of one RAW file, or of a folder's
/// RAW files in turn, named as a camera names them. The source is only
/// read.
pub fn roll(source: &Path, dir: &Path, n: u32) -> PathBuf {
    std::fs::create_dir_all(dir).unwrap();
    let files: Vec<PathBuf> = if source.is_dir() {
        let mut v: Vec<PathBuf> = std::fs::read_dir(source)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| halid_io::folder::is_raw(p))
            .collect();
        v.sort();
        v
    } else {
        vec![source.to_owned()]
    };
    assert!(!files.is_empty(), "no RAW files in {}", source.display());
    for i in 1..=n {
        let from = &files[(i as usize - 1) % files.len()];
        let ext = from.extension().and_then(|e| e.to_str()).unwrap_or("raw");
        // Kept from a run before (`--dir`), a copy keeps its cached proxies.
        let to = dir.join(format!("DSC_{i:04}.{ext}"));
        if !to.exists() {
            std::fs::copy(from, to).unwrap();
        }
    }
    dir.to_owned()
}

/// How many of these frames have been rendered since the analysis.
pub fn rendered(events: &Seen, frames: &[FrameId]) -> usize {
    frames
        .iter()
        .filter(|f| {
            events
                .iter()
                .any(|(_, e)| matches!(e, Event::FrameRendered { frame, .. } if frame == *f))
        })
        .count()
}

pub fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

/// The `p`th percentile of `values`: NaN when there are none.
pub fn pct(values: &[f64], p: f64) -> f64 {
    if values.is_empty() {
        return f64::NAN;
    }
    let mut v = values.to_vec();
    v.sort_by(f64::total_cmp);
    v[((p / 100.0) * (v.len() - 1) as f64).round() as usize]
}
