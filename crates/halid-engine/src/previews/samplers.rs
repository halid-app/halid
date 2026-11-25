//! Pick neutral's sampler (FR-LAB-18) and the base eyedropper's (FR-CONV-03).

use halid_core::geometry::{Crop, Stage3};
use halid_core::DensityImage;
use halid_state::{SampleJob, Surface};

use super::render::{capture_of, density};
use super::{Previews, Proxy, SampleError};
use crate::frames::{linear, proxies, resolve, Job, Resolved};

impl Previews {
    /// Mean `N` per channel through the frame's levels, before the Lab steps (§9.4).
    pub fn sample_neutral(&self, job: &SampleJob, region: Crop) -> Result<[f32; 3], SampleError> {
        let s = &self.shared;
        let Resolved {
            key,
            meta,
            settings,
            ..
        } = resolve(&s.frames, &Job::of(job), None)?;
        let stage3 = Stage3::cropped(&settings.geometry, settings.optics);
        let prepared = density(s, &key, Proxy::Detail, &meta, stage3, &settings)?;
        let (w, h) = prepared.density.dims();
        let (x0, y0) = (
            (region.x.clamp(0.0, 1.0) * w as f32) as usize,
            (region.y.clamp(0.0, 1.0) * h as f32) as usize,
        );
        let (x1, y1) = (
            (((region.x + region.w) * w as f32).ceil() as usize).min(w),
            (((region.y + region.h) * h as f32).ceil() as usize).min(h),
        );
        let (mut sum, mut n) = ([0f64; 3], 0usize);
        for y in y0..y1 {
            for x in x0..x1 {
                let i = y * w + x;
                if prepared.excluded.data[i] {
                    continue;
                }
                let d = match &prepared.density {
                    DensityImage::Rgb(img) => img.data[i],
                    DensityImage::Gray(img) => [img.data[i]; 3],
                };
                (0..3).for_each(|c| sum[c] += d[c] as f64);
                n += 1;
            }
        }
        if n == 0 {
            return Err(SampleError::EmptyRegion);
        }
        let l = settings.levels;
        Ok(std::array::from_fn(|c| {
            ((sum[c] / n as f64) as f32 - l.lo[c]) / (l.hi[c] - l.lo[c])
        }))
    }

    /// On the capture's detail proxy: what the region lies on, and its base when it's film.
    pub fn sample_base(
        &self,
        job: &SampleJob,
        region: Crop,
    ) -> Result<(Surface, Option<[f32; 3]>), SampleError> {
        let s = &self.shared;
        let job = Job::of(job);
        let p = proxies(&s.frames, &job.raw, job.flat.as_deref())?;
        let detail = linear(&s.frames, &p.key, Proxy::Detail)?;
        let [w, h] = capture_of(&p.meta.frame).map(|v| v as f32);
        let px = [region.x * w, region.y * h, region.w * w, region.h * h];
        halid_core::detect::sample_region(&detail, job.frame.edit.geometry.quad(), px)
            .ok_or(SampleError::EmptyRegion)
    }
}
