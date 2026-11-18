//! Where previews render (FR-VIEW-05, §9.4): the GPU's status, from what the
//! UI reports, and the rule that picks the GPU or the CPU from it and the
//! *Preview rendering* preference.

use halid_core::gpu::{self, Fixture, Parity};
use halid_core::model::{FilmType, PreviewRendering};

use crate::contract::{GpuPatch, GpuReport, GpuStatus, PreviewMode};

/// The self-test's patches, C-41 and B&W, as the renderer takes them.
pub fn fixtures() -> [GpuPatch; 2] {
    [FilmType::C41, FilmType::Bw].map(|film| {
        let f = Fixture::new(film);
        GpuPatch {
            density: gpu::encode_density(&f.density),
            look: gpu::encode_look(&f.lut, &f.xf),
        }
    })
}

/// What a report says of the GPU. A self-test is judged here, by the
/// parity tests' comparison (§12): each patch against the CPU's render of
/// it, the worse of the two counting.
pub fn status(report: GpuReport) -> GpuStatus {
    match report {
        GpuReport::Unavailable { reason } => GpuStatus::Unavailable { reason },
        GpuReport::Lost => GpuStatus::Lost,
        GpuReport::SelfTest {
            renderer,
            ms,
            c41,
            bw,
        } => {
            let judge = |film, pixels: &[u8]| gpu::parity(pixels, &Fixture::new(film).render());
            match (judge(FilmType::C41, &c41), judge(FilmType::Bw, &bw)) {
                (Some(a), Some(b)) => {
                    let worse = Parity {
                        mean: a.mean.max(b.mean),
                        max: a.max.max(b.max),
                    };
                    GpuStatus::Tested {
                        renderer,
                        ms,
                        mean: worse.mean,
                        max: worse.max,
                        passed: worse.passes(),
                    }
                }
                _ => GpuStatus::Unavailable {
                    reason: "the self-test read back the wrong number of pixels".into(),
                },
            }
        }
    }
}

/// Auto uses the GPU once its self-test has passed; GPU uses it whenever it
/// works, passed or not; CPU never does. Previews that end up on the CPU
/// though the setting isn't CPU have fallen back, once the GPU is known.
pub fn mode(setting: PreviewRendering, status: &GpuStatus) -> PreviewMode {
    let works = match status {
        GpuStatus::Tested { passed, .. } => *passed || setting == PreviewRendering::Gpu,
        GpuStatus::Untested | GpuStatus::Unavailable { .. } | GpuStatus::Lost => false,
    };
    let wanted = setting != PreviewRendering::Cpu;
    let gpu = wanted && works;
    PreviewMode {
        gpu,
        fallback: wanted && !gpu && *status != GpuStatus::Untested,
        status: status.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use halid_core::image::RgbImage;
    use PreviewRendering::{Auto, Cpu, Gpu};

    /// A renderer's read-back: the CPU's render at 8 bits, `off` levels out in red.
    fn read_back(img: &RgbImage, off: u8) -> Vec<u8> {
        let byte = |v: f32| (v * 255.0).round() as u8;
        img.data
            .iter()
            .flat_map(|p| [byte(p[0]).saturating_add(off), byte(p[1]), byte(p[2]), 255])
            .collect()
    }

    fn self_test(off: u8) -> GpuReport {
        let [c41, bw] =
            [FilmType::C41, FilmType::Bw].map(|film| read_back(&Fixture::new(film).render(), off));
        GpuReport::SelfTest {
            renderer: "test GPU".into(),
            ms: 4.0,
            c41,
            bw,
        }
    }

    #[test]
    fn a_self_test_is_judged_against_the_cpu() {
        // A renderer that matches exactly still rounds to 8 bits: up to about
        // 0.8 ΔE2000 (halid-core's gpu tests).
        let GpuStatus::Tested { passed, max, .. } = status(self_test(0)) else {
            panic!()
        };
        assert!(passed && max < 1.0);
        let GpuStatus::Tested { passed, .. } = status(self_test(8)) else {
            panic!()
        };
        assert!(!passed);
        let short = GpuReport::SelfTest {
            renderer: "x".into(),
            ms: 1.0,
            c41: vec![0; 16],
            bw: vec![0; 16],
        };
        assert!(matches!(status(short), GpuStatus::Unavailable { .. }));
    }

    #[test]
    fn auto_uses_the_gpu_once_its_self_test_has_passed() {
        assert_eq!(
            mode(Auto, &GpuStatus::Untested),
            PreviewMode {
                gpu: false,
                fallback: false,
                status: GpuStatus::Untested
            }
        );
        let passed = status(self_test(0));
        assert!(mode(Auto, &passed).gpu);
        let failed = status(self_test(8));
        let m = mode(Auto, &failed);
        assert!(
            !m.gpu && m.fallback,
            "a failed self-test falls back, with the badge"
        );
    }

    #[test]
    fn gpu_forces_it_while_it_works_and_cpu_never_uses_it() {
        let failed = status(self_test(8));
        assert!(mode(Gpu, &failed).gpu);
        let unavailable = GpuStatus::Unavailable {
            reason: "no WebGL2".into(),
        };
        assert!(mode(Gpu, &unavailable).fallback);
        for s in [status(self_test(0)), failed, unavailable, GpuStatus::Lost] {
            let m = mode(Cpu, &s);
            assert!(!m.gpu && !m.fallback, "{s:?}");
        }
    }

    #[test]
    fn a_lost_context_falls_back_with_the_badge() {
        for setting in [Auto, Gpu] {
            let m = mode(setting, &status(GpuReport::Lost));
            assert!(!m.gpu && m.fallback);
        }
    }

    #[test]
    fn the_fixtures_are_the_renderers_formats() {
        let [c41, bw] = fixtures();
        assert_eq!(&c41.density[..4], b"FCDN");
        assert_eq!(&bw.look[..4], b"FCLK");
    }
}
