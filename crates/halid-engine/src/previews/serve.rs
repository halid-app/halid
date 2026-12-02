//! What the views ask for (§9.4).

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use halid_core::geometry::{Crop, Stage3};
use halid_core::model::{BeforeShows, FrameId, ScanId};
use halid_core::render::{negative_white, ClipEnd};
use halid_core::{LinearFrame, OutputSpace, RgbImage};

use super::queue::store;
use super::render::{
    density, fitted, negative, region_of, render, render_frame, shown_size, Sized, Target,
};
use super::{FrameKey, PixelSize, PreviewSize, Previews, Proxy, Shared, View};
use crate::analysis::{self, Flat};
use crate::frames::{flat, linear, prepare_params, resolve, Job, RenderError, Resolved};

/// As `fc://` names it (§9.4); a size in pixels is what the view shows it at.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    /// A frame at a size, at revision `rev` or later ([`Previews::frame`]).
    Preview {
        key: FrameKey,
        size: PreviewSize,
        rev: u64,
        before: Option<BeforeShows>,
        view: View,
    },
    /// The next frame's final view at `px`, made before it's shown ([`Previews::ahead`]).
    Ahead {
        key: FrameKey,
        px: PixelSize,
        rev: u64,
    },
    /// Part of a view at `px` pixels, from full resolution ([`Previews::region`]).
    Region {
        key: FrameKey,
        rect: Crop,
        px: PixelSize,
        before: Option<BeforeShows>,
        view: View,
        rev: Option<u64>,
    },
    /// Stage 5 at detail size; with `sharp`, fit's sharp density (`ahead`: the next frame's).
    Density {
        key: FrameKey,
        sharp: Option<(String, PixelSize, bool)>,
    },
    Look {
        key: FrameKey,
        before: Option<BeforeShows>,
    },
    Clip {
        key: FrameKey,
        end: ClipEnd,
    },
    Thumb {
        scan: ScanId,
        frame: FrameId,
        look: String,
    },
    Embedded {
        scan: ScanId,
        frame: FrameId,
    },
    /// A file's embedded thumbnail, in the folder listed for import ([`Previews::listed`]).
    Listed {
        folder: PathBuf,
        file: String,
    },
    /// A flat-field file's picture, as its check made it ([`Previews::flat`]).
    Flat {
        path: PathBuf,
    },
}

impl Ask {
    /// Waits for something being made, or behind the views and renders (§9.4); the rest are now.
    pub fn waits(&self) -> bool {
        match self {
            Ask::Preview {
                size: PreviewSize::Proxy(proxy),
                before,
                view,
                ..
            } => made_ahead(*proxy, *before, *view),
            // A grid's worth at once, each perhaps behind the decode.
            Ask::Preview {
                size: PreviewSize::Pixels(_),
                ..
            } => true,
            Ask::Density { sharp, .. } => sharp.is_some(),
            Ask::Ahead { .. } | Ask::Region { .. } | Ask::Thumb { .. } | Ask::Embedded { .. } => {
                true
            }
            Ask::Look { .. } | Ask::Clip { .. } | Ask::Listed { .. } | Ask::Flat { .. } => false,
        }
    }
}

/// A tile of the final view: the workers render it as frames change, so it's waited for.
fn made_ahead(proxy: Proxy, before: Option<BeforeShows>, view: View) -> bool {
    proxy == Proxy::Tile && before.is_none() && view == View::Final
}

impl Previews {
    /// `None` when it can't be had (yet); what [`Ask::waits`] waits up to `timeout`.
    pub fn answer(&self, ask: Ask, timeout: Duration) -> Option<Vec<u8>> {
        match ask {
            Ask::Preview {
                key,
                size: PreviewSize::Proxy(proxy),
                rev,
                before,
                view,
            } => self
                .frame(&key, proxy, rev, before, view, timeout)
                .map(|p| p.as_ref().clone()),
            Ask::Preview {
                key,
                size: PreviewSize::Pixels(px),
                rev,
                before,
                view,
            } => self.sized(&key, px, rev, before, view),
            Ask::Ahead { key, px, rev } => self.ahead(&key, px, rev),
            Ask::Region {
                key,
                rect,
                px,
                before,
                view,
                rev,
            } => self.region(&key, rect, px, before, view, rev),
            Ask::Density {
                key,
                sharp: Some((digest, px, ahead)),
            } => self.sharp_density(&key, &digest, px, ahead),
            Ask::Density { key, sharp: None } => self.density(&key),
            Ask::Look { key, before } => self.look(&key, before),
            Ask::Clip { key, end } => self.clip_mask(&key, end),
            Ask::Thumb { scan, frame, look } => {
                self.thumb(scan.as_str(), frame.as_str(), &look, timeout)
            }
            Ask::Embedded { scan, frame } => self.embedded(&scan, &frame, timeout),
            Ask::Listed { folder, file } => self.listed(&folder, &file),
            Ask::Flat { path } => self.flat(&path),
        }
    }

    /// At `rev` or later; a tile waits for its render up to `timeout`, the rest render now.
    pub fn frame(
        &self,
        key: &FrameKey,
        proxy: Proxy,
        rev: u64,
        before: Option<BeforeShows>,
        view: View,
        timeout: Duration,
    ) -> Option<Arc<Vec<u8>>> {
        let s = &self.shared;
        let _view = s.views.enter();
        if made_ahead(proxy, before, view) {
            return tile(s, key, rev, timeout);
        }
        if before.is_some() || view != View::Final {
            let job = s.job(key)?;
            // Asked for at a revision the frame has moved on from: no longer on show.
            if job.frame.rev > rev {
                return None;
            }
            let _computing = s.computing.enter();
            return render(s, &job, proxy, view, before)
                .ok()
                .map(|r| Arc::new(r.png));
        }
        if let Some(d) = s
            .done
            .lock()
            .unwrap()
            .get(&(key.clone(), PreviewSize::Proxy(proxy)))
            .filter(|d| d.rev >= rev)
        {
            return Some(d.png);
        }
        render_now(s, key, proxy)
    }

    /// From the smallest source with the pixels (§9.4); asked at a stale revision, nothing renders.
    pub fn sized(
        &self,
        key: &FrameKey,
        px: PixelSize,
        rev: u64,
        before: Option<BeforeShows>,
        view: View,
    ) -> Option<Vec<u8>> {
        self.sized_as(key, px, rev, before, view, false)
    }

    /// Made as [`Previews::sized`] keeps it; its decode doesn't replace the frame on show's.
    pub fn ahead(&self, key: &FrameKey, px: PixelSize, rev: u64) -> Option<Vec<u8>> {
        self.sized_as(key, px, rev, None, View::Final, true)
    }

    fn sized_as(
        &self,
        key: &FrameKey,
        px: PixelSize,
        rev: u64,
        before: Option<BeforeShows>,
        view: View,
        ahead: bool,
    ) -> Option<Vec<u8>> {
        let s = &self.shared;
        let kept = (before.is_none() && view == View::Final).then_some(PreviewSize::Pixels(px));
        let made = || {
            kept.and_then(|size| s.done.lock().unwrap().get(&(key.clone(), size)))
                .filter(|d| d.rev >= rev)
                .map(|d| d.png.as_ref().clone())
        };
        if let Some(png) = made() {
            return Some(png);
        }
        let current = || s.job(key).filter(|job| job.frame.rev <= rev);
        let job = current()?;
        let keep = |png: Vec<u8>| {
            if let Some(size) = kept {
                store(s, key, size, job.frame.rev, Arc::new(png.clone()));
            }
            png
        };
        let sized = {
            let _view = s.views.enter();
            let _computing = s.computing.enter();
            let sized = Sized::new(s, &job, view, before, Target::Exactly(px)).ok()?;
            if let Some(rgb) = sized.render_kept(&s.sized_densities) {
                return rgb.png().ok().map(keep);
            }
            let proxies = [Proxy::Tile, Proxy::Detail]
                .into_iter()
                .filter_map(|size| linear(&s.frames, &sized.key, size).ok());
            if let Some(proxy) = proxies
                .into_iter()
                .find(|p| analysis::covers(p.scale, sized.scale))
            {
                return sized.render(&proxy, None).png().ok().map(keep);
            }
            sized
        };
        let _turn = s.region_turn.lock().unwrap();
        s.wait_quiet();
        // Made while this one waited its turn: asked for ahead, and then on show.
        if let Some(png) = made() {
            return Some(png);
        }
        current()?;
        // Read here, not on the pool's threads (frames::flat).
        let flat = flat(&s.frames, job.flat.as_deref()).ok()?;
        s.region_pool
            .install(|| -> Result<Vec<u8>, RenderError> {
                let levels = decoded(s, &sized.key, &job, flat.as_deref(), sized.scale, ahead)?;
                Ok(sized
                    .render(level_for(&levels, sized.scale), Some(&s.sized_densities))
                    .png()?)
            })
            .ok()
            .map(keep)
    }

    /// As a PNG mask (FR-VIEW-04), from the test the statistics use.
    pub fn clip_mask(&self, key: &FrameKey, end: ClipEnd) -> Option<Vec<u8>> {
        let s = &self.shared;
        let _view = s.views.enter();
        let job = s.job(key)?;
        let r = render(s, &job, Proxy::Detail, View::Final, None).ok()?;
        let mask = halid_core::render::clip_mask(&r.encoded, end);
        halid_io::encode_png_mask(r.encoded.width as u32, r.encoded.height as u32, &mask).ok()
    }

    /// `rect` normalised to the view (§9.4 `region`); `asked` older than the frame's: nothing.
    pub fn region(
        &self,
        key: &FrameKey,
        rect: Crop,
        px: PixelSize,
        before: Option<BeforeShows>,
        view: View,
        asked: Option<u64>,
    ) -> Option<Vec<u8>> {
        let s = &self.shared;
        let current = || {
            s.job(key)
                .filter(|job| !asked.is_some_and(|rev| rev < job.frame.rev))
        };
        current()?;
        let _turn = s.region_turn.lock().unwrap();
        s.wait_quiet();
        let job = current()?;
        let inputs = Inputs::of(s, &job, before).ok()?;
        s.region_pool
            .install(|| region(s, &job, inputs, rect, px, view))
    }

    /// Stage 5 at detail size in the renderer's format (`halid_core::gpu`, §9.4).
    pub fn density(&self, key: &FrameKey) -> Option<Vec<u8>> {
        let s = &self.shared;
        let _view = s.views.enter();
        let _computing = s.computing.enter();
        let Resolved {
            key,
            meta,
            settings,
            ..
        } = resolve(&s.frames, &s.job(key)?, None).ok()?;
        let stage3 = Stage3::cropped(&settings.geometry, settings.optics);
        let prepared = density(s, &key, Proxy::Detail, &meta, stage3, &settings).ok()?;
        Some(halid_core::gpu::encode_density(&prepared.density))
    }

    /// Fit's sharp density (§9.4): waits behind the views; an `ahead` one's decode isn't kept.
    pub fn sharp_density(
        &self,
        key: &FrameKey,
        digest: &str,
        px: PixelSize,
        ahead: bool,
    ) -> Option<Vec<u8>> {
        let s = &self.shared;
        let current = || {
            s.job(key).filter(|job| {
                job.look.density_digest(
                    &job.frame.frame,
                    &job.frame.edit,
                    job.flat.as_deref(),
                    &job.optics,
                ) == digest
            })
        };
        current()?;
        let _turn = s.region_turn.lock().unwrap();
        s.wait_quiet();
        let job = current()?;
        let inputs = Inputs::of(s, &job, None).ok()?;
        s.region_pool
            .install(|| sharp_density(s, &job, inputs, px, ahead))
            .ok()
    }

    /// Stages 6–8 baked and 9–10's transform, in the renderer's format; a before's when asked.
    pub fn look(&self, key: &FrameKey, before: Option<BeforeShows>) -> Option<Vec<u8>> {
        let s = &self.shared;
        let _view = s.views.enter();
        let _computing = s.computing.enter();
        let Resolved { meta, settings, .. } = resolve(&s.frames, &s.job(key)?, before).ok()?;
        Some(halid_core::gpu::encode_look(
            &settings.lut(),
            &settings.output_transform(&meta.cam_to_2020, OutputSpace::Srgb),
        ))
    }

    /// Before quantising: what the GPU parity tests compare with (§12).
    pub fn detail_encoded(&self, key: &FrameKey) -> Option<RgbImage> {
        let s = &self.shared;
        render(s, &s.job(key)?, Proxy::Detail, View::Final, None)
            .ok()
            .map(|r| r.encoded)
    }

    /// How far a renderer's 8-bit RGBA read-back, rows top first, is from the CPU's detail (§12).
    pub fn parity(&self, key: &FrameKey, rgba: &[u8]) -> Option<halid_core::gpu::Parity> {
        halid_core::gpu::parity(rgba, &self.detail_encoded(key)?)
    }
}

/// Read before the regions' threads: proxies and flat-fields are read on plain threads.
pub(super) struct Inputs {
    resolved: Resolved,
    flat: Option<Arc<Flat>>,
}

impl Inputs {
    pub(super) fn of(
        s: &Shared,
        job: &Job,
        before: Option<BeforeShows>,
    ) -> Result<Self, RenderError> {
        Ok(Self {
            resolved: resolve(&s.frames, job, before)?,
            flat: flat(&s.frames, job.flat.as_deref())?,
        })
    }
}

/// `None` for crop mode's, or when it can't be made.
pub(super) fn region(
    s: &Shared,
    job: &Job,
    inputs: Inputs,
    rect: Crop,
    px: PixelSize,
    view: View,
) -> Option<Vec<u8>> {
    let Inputs {
        resolved:
            Resolved {
                key,
                meta,
                settings,
                ..
            },
        flat,
    } = inputs;
    let stage3 = region_of(view, &settings, rect)?;
    let (px, scale) = fitted(Target::Exactly(px), shown_size(&meta, &stage3));
    // From the decoded level just above its pixels; the negative is stage 2 as it is.
    let levels = decoded(s, &key, job, flat.as_deref(), scale, false).ok()?;
    let level = level_for(&levels, scale);
    let rgb = if view == View::CaptureNegative {
        // Balanced on the whole capture's light, as the capture view is, not the part's own.
        let whole = linear(&s.frames, &key, Proxy::Detail).ok()?;
        let white = negative_white(&whole.image, &whole.clipped);
        negative(&stage3, level, px, Some(white), &meta, job.frame.index)
    } else {
        let prepared = level.prepare_sized(&prepare_params(stage3, &settings, &meta), px.into());
        render_frame(&prepared, &meta, &settings, job.frame.index).rgb
    };
    rgb.png().ok()
}

fn sharp_density(
    s: &Shared,
    job: &Job,
    inputs: Inputs,
    px: PixelSize,
    ahead: bool,
) -> Result<Vec<u8>, RenderError> {
    let Inputs {
        resolved:
            Resolved {
                key,
                meta,
                settings,
                ..
            },
        flat,
    } = inputs;
    let stage3 = Stage3::cropped(&settings.geometry, settings.optics);
    let (px, scale) = fitted(Target::Exactly(px), shown_size(&meta, &stage3));
    let levels = decoded(s, &key, job, flat.as_deref(), scale, ahead)?;
    let prepared = level_for(&levels, scale)
        .prepare_sized(&prepare_params(stage3, &settings, &meta), px.into());
    Ok(halid_core::gpu::encode_density(&prepared.density))
}

/// Kept while it's the one asked for, one at a time; one asked `ahead` doesn't replace it.
fn decoded(
    s: &Shared,
    key: &str,
    job: &Job,
    flat: Option<&Flat>,
    scale: f32,
    ahead: bool,
) -> Result<Arc<Vec<LinearFrame>>, RenderError> {
    let mut slot = s.decoded.lock().unwrap();
    if let Some((_, f)) = slot
        .as_ref()
        .filter(|(k, f)| k == key && analysis::covers(f[0].scale, scale))
    {
        return Ok(f.clone());
    }
    if !ahead {
        *slot = None;
    }
    let f = Arc::new(pyramid(analysis::decode_at(&job.raw, flat, scale)?));
    if !ahead {
        *slot = Some((key.to_owned(), f.clone()));
    }
    Ok(f)
}

/// Below it, a level is already about the size of the screen.
const PYRAMID_FLOOR: usize = 1024;

/// Halvings so a region below 100% samples the level above its scale: no aliasing, its own cost.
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

/// The smallest with at least `scale` of its pixels per full-resolution pixel, else the largest.
fn level_for(levels: &[LinearFrame], scale: f32) -> &LinearFrame {
    levels
        .iter()
        .rev()
        .find(|l| analysis::covers(l.scale, scale))
        .unwrap_or(&levels[0])
}

/// Waited for up to `timeout`, then the latest there is.
fn tile(s: &Shared, key: &FrameKey, rev: u64, timeout: Duration) -> Option<Arc<Vec<u8>>> {
    let k = (key.clone(), PreviewSize::Proxy(Proxy::Tile));
    let deadline = Instant::now() + timeout;
    let mut done = s.done.lock().unwrap();
    loop {
        let latest = done.get(&k);
        if let Some(d) = &latest {
            if d.rev >= rev {
                return Some(d.png.clone());
            }
        }
        // Let go over the budget and not coming again: made now, rather than waited for.
        if latest.is_none() && done.gone(&k) {
            drop(done);
            if !s.queue.lock().unwrap().waiting.contains(key) {
                return render_now(s, key, Proxy::Tile);
            }
            done = s.done.lock().unwrap();
        }
        let now = Instant::now();
        if now >= deadline || s.failed.lock().unwrap().get(key).is_some_and(|&r| r >= rev) {
            return latest.map(|d| d.png);
        }
        done = s.finished.wait_timeout(done, deadline - now).unwrap().0;
    }
}

/// A frame's render at `proxy`'s size, made now for a view waiting on it, and kept.
fn render_now(s: &Shared, key: &FrameKey, proxy: Proxy) -> Option<Arc<Vec<u8>>> {
    let _computing = s.computing.enter();
    let job = s.job(key)?;
    let png = Arc::new(render(s, &job, proxy, View::Final, None).ok()?.png);
    store(
        s,
        key,
        PreviewSize::Proxy(proxy),
        job.frame.rev,
        png.clone(),
    );
    Some(png)
}

#[cfg(test)]
mod tests {
    use halid_core::image::{Mask, RgbImage};

    use super::*;

    #[test]
    fn what_waits_is_kept_from_what_works() {
        let key = || -> FrameKey { ("s-1".into(), "default".into(), "f001".into()) };
        let preview = |proxy, before, view| Ask::Preview {
            key: key(),
            size: PreviewSize::Proxy(proxy),
            rev: 1,
            before,
            view,
        };
        assert!(
            preview(Proxy::Tile, None, View::Final).waits(),
            "a tile waits for its render"
        );
        assert!(Ask::Thumb {
            scan: "s-1".into(),
            frame: "f001".into(),
            look: "ab".into()
        }
        .waits());
        assert!(Ask::Embedded {
            scan: "s-1".into(),
            frame: "f001".into()
        }
        .waits());
        assert!(
            Ask::Region {
                key: key(),
                rect: Crop {
                    x: 0.0,
                    y: 0.0,
                    w: 1.0,
                    h: 1.0
                },
                px: PixelSize::new(512, 512),
                before: None,
                view: View::Final,
                rev: None
            }
            .waits(),
            "a region waits for the views first"
        );
        assert!(
            Ask::Density {
                key: key(),
                sharp: Some(("k".into(), PixelSize::new(960, 640), false))
            }
            .waits(),
            "and so does fit's sharp density"
        );
        let sized = Ask::Preview {
            key: key(),
            size: PreviewSize::Pixels(PixelSize::new(888, 592)),
            rev: 1,
            before: None,
            view: View::Final,
        };
        assert!(
            sized.waits(),
            "a view's own size: a grid's worth at once, perhaps behind the decode"
        );
        assert!(
            !preview(Proxy::Detail, None, View::Final).waits(),
            "a detail is rendered now"
        );
        assert!(!preview(Proxy::Tile, Some(BeforeShows::Auto), View::Final).waits());
        assert!(
            !Ask::Density {
                key: key(),
                sharp: None
            }
            .waits(),
            "the detail density, at once"
        );
        assert!(!Ask::Look {
            key: key(),
            before: None
        }
        .waits());
        assert!(
            !Ask::Listed {
                folder: "/Volumes/SCANS/roll 12".into(),
                file: "DSC_0001.NEF".into()
            }
            .waits(),
            "made with the folder's listing"
        );
        assert!(
            !Ask::Flat {
                path: "/Volumes/SCANS/flats/DSC_0100.NEF".into()
            }
            .waits(),
            "made with its check"
        );
    }

    #[test]
    fn a_region_samples_the_halving_just_above_its_scale() {
        let full = LinearFrame::new(
            RgbImage::from_vec(4800, 3200, vec![[0.5; 3]; 4800 * 3200]),
            Some(Mask::none(4800, 3200)),
            1.0,
        );
        let levels = pyramid(full);
        let sizes: Vec<_> = levels.iter().map(|l| (l.image.width, l.scale)).collect();
        assert_eq!(sizes, [(4800, 1.0), (2400, 0.5), (1200, 0.25)]);
        let at = |scale| level_for(&levels, scale).scale;
        assert_eq!(
            [
                at(1.0),
                at(0.6),
                at(0.5),
                at(0.46),
                at(0.3),
                at(0.25),
                at(0.1)
            ],
            [1.0, 1.0, 0.5, 0.5, 0.5, 0.25, 0.25]
        );
    }
}
