//! What the views ask for (§9.4): a frame's render at a size, a region at
//! full resolution, the clipping masks, and the GPU's density and look.

use std::sync::Arc;
use std::time::{Duration, Instant};

use halid_core::model::BeforeShows;
use halid_core::geometry::{Crop, Extent, Stage3};
use halid_core::render::ClipEnd;
use halid_core::{LinearFrame, OutputSpace, PrepareParams, RgbImage};

use crate::analysis;
use crate::frames::{conversion, flat, proxies, Job, RenderError};
use super::{Busy, Computing, FrameKey, Previews, Shared, Size, View, JPEG_QUALITY};
use super::queue::store;
use super::render::{before_job, conversion_before, density, render, render_frame};

impl Previews {
    /// A frame as a JPEG, at revision `rev` or later. A tile waits for its
    /// render, up to `timeout`; a detail, a before or another view is
    /// rendered now if it hasn't been. `None` when the frame can't be
    /// rendered (yet).
    pub fn frame(&self, key: &FrameKey, size: Size, rev: u64, before: Option<BeforeShows>, view: View, timeout: Duration) -> Option<Arc<Vec<u8>>> {
        let s = &self.shared;
        let _busy = Busy::new(s);
        if before.is_some() || view != View::Final {
            let job = s.jobs.lock().unwrap().get(key).cloned()?;
            // Asked for at a revision the frame has moved on from (crop
            // mode closed by its commit, say): no longer on show (#84).
            if job.frame.rev > rev {
                return None;
            }
            let _computing = Computing::new(s);
            return render(s, &job, size, view, before).ok().map(|r| Arc::new(r.jpeg));
        }
        if size == Size::Detail {
            if let Some(d) = s.done.lock().unwrap().get(&(key.clone(), size)).filter(|d| d.rev >= rev) {
                return Some(d.jpeg);
            }
            return render_now(s, key, size);
        }
        let deadline = Instant::now() + timeout;
        let mut done = s.done.lock().unwrap();
        loop {
            let latest = done.get(&(key.clone(), size));
            if let Some(d) = &latest {
                if d.rev >= rev {
                    return Some(d.jpeg.clone());
                }
            }
            // Let go over the budget (#198), and not on its way again: made
            // now, as a detail is, rather than waited for.
            if latest.is_none() && done.gone(&(key.clone(), size)) {
                drop(done);
                if !s.queue.lock().unwrap().waiting.contains(key) {
                    return render_now(s, key, size);
                }
                done = s.done.lock().unwrap();
            }
            let now = Instant::now();
            if now >= deadline || s.failed.lock().unwrap().get(key).is_some_and(|&r| r >= rev) {
                return latest.map(|d| d.jpeg);
            }
            done = s.finished.wait_timeout(done, deadline - now).unwrap().0;
        }
    }

    /// The pixels of a frame's detail render that clip at one end, as a PNG
    /// mask (FR-VIEW-04): the clipping warnings, from the test the
    /// statistics use.
    pub fn clip_mask(&self, key: &FrameKey, end: ClipEnd) -> Option<Vec<u8>> {
        let s = &self.shared;
        let _busy = Busy::new(s);
        let job = s.jobs.lock().unwrap().get(key).cloned()?;
        let r = render(s, &job, Size::Detail, View::Final, None).ok()?;
        let mask = halid_core::render::clip_mask(&r.encoded, end);
        halid_io::encode_png_mask(r.encoded.width as u32, r.encoded.height as u32, &mask).ok()
    }

    /// Part of a frame's final view at full resolution, as a JPEG
    /// (FR-VIEW-03): `rect` normalised to the view, `scale` output pixels
    /// per full-resolution pixel. The frame is decoded at full resolution
    /// with the export's demosaic once, and kept while it's the one asked
    /// for. Regions render one at a time, behind every render a view is
    /// waiting on. `asked` is the revision the view has, if it names one:
    /// older than the frame's, the tile is out of date and nothing is
    /// rendered (stepping, the view asks again for each revision it gets).
    pub fn region(&self, key: &FrameKey, rect: Crop, scale: f32, before: Option<BeforeShows>, asked: Option<u64>) -> Option<Vec<u8>> {
        let s = &self.shared;
        let current = || {
            let job = s.jobs.lock().unwrap().get(key).cloned()?;
            (!asked.is_some_and(|rev| rev < job.frame.rev)).then_some(job)
        };
        current()?;
        let _turn = s.region_turn.lock().unwrap();
        s.wait_quiet();
        let job = current()?;
        s.region_pool.install(|| region(s, &job, rect, scale, before)).ok()
    }

    /// GPU previews (§9.4): a frame's stage 5 density at detail size, in
    /// the renderer's format (`halid_core::gpu`): what the CPU's detail
    /// preview renders from.
    pub fn density(&self, key: &FrameKey) -> Option<Vec<u8>> {
        let s = &self.shared;
        let _busy = Busy::new(s);
        let _computing = Computing::new(s);
        let job = s.jobs.lock().unwrap().get(key).cloned()?;
        let p = proxies(&s.frames, &job.raw, job.flat.as_deref()).ok()?;
        let meta = &p.meta.frame;
        let (settings, _) = conversion(&s.frames, &job, &p.key, meta).ok()?;
        let stage3 = Stage3::cropped(&settings.geometry, settings.optics);
        let prepared = density(s, &p.key, Size::Detail, meta, stage3, &settings).ok()?;
        Some(halid_core::gpu::encode_density(&prepared.density))
    }

    /// GPU previews at fit (§9.4): a frame's stage 5 density, the whole of
    /// its final view, at `scale` output pixels per full-resolution pixel,
    /// from the decoded frame's level just above it: what the GPU draws once
    /// the detail has fewer pixels than the screen shows. Like a region, it
    /// waits behind every render a view is waiting on, on the regions'
    /// threads; asked for at a density `digest` the frame has moved on from,
    /// it's out of date and nothing is made. Made `ahead` (the next frame's),
    /// its decode isn't kept: the frame on show keeps its own.
    pub fn sharp_density(&self, key: &FrameKey, digest: &str, scale: f32, ahead: bool) -> Option<Vec<u8>> {
        let s = &self.shared;
        let current = || {
            let job = s.jobs.lock().unwrap().get(key).cloned()?;
            (job.look.density_digest(&job.frame.edit, job.flat.as_deref(), &job.optics) == digest).then_some(job)
        };
        current()?;
        let _turn = s.region_turn.lock().unwrap();
        s.wait_quiet();
        let job = current()?;
        s.region_pool.install(|| sharp_density(s, &job, scale, ahead)).ok()
    }

    /// GPU previews: a frame's look, stages 6–8 baked and stages 9–10's
    /// transform to sRGB, in the renderer's format; a before's when asked.
    pub fn look(&self, key: &FrameKey, before: Option<BeforeShows>) -> Option<Vec<u8>> {
        let s = &self.shared;
        let _busy = Busy::new(s);
        let _computing = Computing::new(s);
        let job = before_job(&s.jobs.lock().unwrap().get(key).cloned()?, before);
        let p = proxies(&s.frames, &job.raw, job.flat.as_deref()).ok()?;
        let meta = &p.meta.frame;
        let (settings, _) = conversion_before(s, &job, &p.key, meta, before).ok()?;
        Some(halid_core::gpu::encode_look(&settings.lut(), &settings.output_transform(&meta.cam_to_2020, OutputSpace::Srgb)))
    }

    /// A frame's detail render before it is quantised and encoded: what the
    /// GPU parity tests compare the renderer with (§12).
    pub fn detail_encoded(&self, key: &FrameKey) -> Option<RgbImage> {
        let s = &self.shared;
        let job = s.jobs.lock().unwrap().get(key).cloned()?;
        render(s, &job, Size::Detail, View::Final, None).ok().map(|r| r.encoded)
    }

    /// The parity tests' judge (§12): how far a renderer's read-back of a
    /// frame (8-bit RGBA, rows top first) is from the CPU's detail render.
    pub fn parity(&self, key: &FrameKey, rgba: &[u8]) -> Option<halid_core::gpu::Parity> {
        halid_core::gpu::parity(rgba, &self.detail_encoded(key)?)
    }
}

/// Part of the final view at full resolution (see [`Previews::region`]).
pub(super) fn region(s: &Shared, job: &Job, rect: Crop, scale: f32, before: Option<BeforeShows>) -> Result<Vec<u8>, RenderError> {
    let job = &before_job(job, before);
    let p = proxies(&s.frames, &job.raw, job.flat.as_deref())?;
    let meta = &p.meta.frame;
    let (settings, _) = conversion_before(s, job, &p.key, meta, before)?;
    let levels = decoded(s, &p.key, job, scale, false)?;
    let level = level_for(&levels, scale);
    let stage3 = Stage3 { geometry: &settings.geometry, optics: settings.optics, extent: Extent::Region(rect) };
    // Stages 3–5 of the region at the zoom's scale, from the level of the
    // decoded frame just above it.
    let params = PrepareParams { stage3, base: settings.base, film: job.look.film_type, bw_source: settings.bw_source, luma: meta.luma };
    let prepared = level.prepare_at(&params, scale.clamp(0.01, level.scale));
    let r = render_frame(&prepared, meta, &settings, job.frame.index);
    Ok(halid_io::encode_jpeg(halid_io::Layout::rgb(r.rgb.width as u32, r.rgb.height as u32), &r.rgb.data, JPEG_QUALITY, &halid_io::Embedded::NONE)?)
}

/// The whole of a frame's final view at `scale`, stage 5, in the GPU's
/// format: from the decoded frame's level just above it.
fn sharp_density(s: &Shared, job: &Job, scale: f32, ahead: bool) -> Result<Vec<u8>, RenderError> {
    let p = proxies(&s.frames, &job.raw, job.flat.as_deref())?;
    let meta = &p.meta.frame;
    let (settings, _) = conversion(&s.frames, job, &p.key, meta)?;
    let levels = decoded(s, &p.key, job, scale, ahead)?;
    let level = level_for(&levels, scale);
    let stage3 = Stage3::cropped(&settings.geometry, settings.optics);
    let params = PrepareParams { stage3, base: settings.base, film: job.look.film_type, bw_source: settings.bw_source, luma: meta.luma };
    let prepared = level.prepare_at(&params, scale.clamp(0.01, level.scale));
    Ok(halid_core::gpu::encode_density(&prepared.density))
}

/// The frame decoded with the pixels `scale` needs, and its halvings: the
/// superpixel decode (the proxies', a fraction of the time) when it has
/// them, as at fit, else full resolution with the export's demosaic. Kept
/// while it's the one asked for, at most that scale; the one before is
/// dropped first, so only one is ever in memory. Asked for `ahead`, it's
/// decoded without taking the place of the one kept.
fn decoded(s: &Shared, key: &str, job: &Job, scale: f32, ahead: bool) -> Result<Arc<Vec<LinearFrame>>, RenderError> {
    let mut slot = s.decoded.lock().unwrap();
    if let Some((_, f)) = slot.as_ref().filter(|(k, f)| k == key && f[0].scale >= scale * 0.999) {
        return Ok(f.clone());
    }
    if !ahead {
        *slot = None;
    }
    let flat = flat(&s.frames, job.flat.as_deref())?;
    // A superpixel is 2 × 2 photosites (3 × 3 for X-Trans): at most half.
    let proxy = if scale <= 0.5 { Some(analysis::decode(&job.raw, flat.as_deref())?.0) } else { None };
    let frame = match proxy.filter(|p| p.scale >= scale * 0.999) {
        Some(p) => p,
        None => analysis::decode_full(&job.raw, flat.as_deref())?,
    };
    let f = Arc::new(pyramid(frame));
    if !ahead {
        *slot = Some((key.to_owned(), f.clone()));
    }
    Ok(f)
}

/// The smallest a halving gets: below it, a region samples a level that is
/// already about the size of the screen.
const PYRAMID_FLOOR: usize = 1024;

/// A decoded frame and its halvings (box averages) down to about
/// [`PYRAMID_FLOOR`] across: a region below 100% samples the level just
/// above its scale, not every few pixels of the whole (which aliases), and
/// costs its own pixels, not the frame's.
fn pyramid(decoded: LinearFrame) -> Vec<LinearFrame> {
    let mut levels = vec![decoded];
    loop {
        let last = levels.last().expect("one level");
        let long = last.image.width.max(last.image.height);
        if long / 2 < PYRAMID_FLOOR {
            return levels;
        }
        let half = last.downsample(long.div_ceil(2));
        levels.push(half);
    }
}

/// The smallest level with at least `scale` of its pixels per
/// full-resolution pixel, else the largest.
fn level_for(levels: &[LinearFrame], scale: f32) -> &LinearFrame {
    levels.iter().rev().find(|l| l.scale >= scale * 0.999).unwrap_or(&levels[0])
}

/// A frame's render at `size`, made now for a view waiting on it, and kept.
fn render_now(s: &Shared, key: &FrameKey, size: Size) -> Option<Arc<Vec<u8>>> {
    let _computing = Computing::new(s);
    let job = s.jobs.lock().unwrap().get(key).cloned()?;
    let jpeg = Arc::new(render(s, &job, size, View::Final, None).ok()?.jpeg);
    store(s, key, size, job.frame.rev, jpeg.clone());
    Some(jpeg)
}

#[cfg(test)]
mod tests {
    use halid_core::image::{Mask, RgbImage};

    use super::*;

    #[test]
    fn a_region_samples_the_halving_just_above_its_scale() {
        let full = LinearFrame::new(RgbImage::from_vec(4800, 3200, vec![[0.5; 3]; 4800 * 3200]), Some(Mask::none(4800, 3200)), 1.0);
        let levels = pyramid(full);
        let sizes: Vec<_> = levels.iter().map(|l| (l.image.width, l.scale)).collect();
        assert_eq!(sizes, [(4800, 1.0), (2400, 0.5), (1200, 0.25)]);
        let at = |scale| level_for(&levels, scale).scale;
        assert_eq!([at(1.0), at(0.6), at(0.5), at(0.46), at(0.3), at(0.25), at(0.1)], [1.0, 1.0, 0.5, 0.5, 0.5, 0.25, 0.25]);
    }
}
