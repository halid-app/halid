//! Colour science: 3×3 matrices, RGB spaces, transfer functions, CIELAB and
//! CIEDE2000.
//!
//! Matrices are built in `f64` and converted to `f32` for per-pixel use.

use serde::{Deserialize, Serialize};

pub type Mat3 = [[f64; 3]; 3];

pub const IDENTITY: Mat3 = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

pub fn mat_mul(a: &Mat3, b: &Mat3) -> Mat3 {
    let mut out = [[0.0; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            out[i][j] = (0..3).map(|k| a[i][k] * b[k][j]).sum();
        }
    }
    out
}

pub fn mat_vec(m: &Mat3, v: [f64; 3]) -> [f64; 3] {
    [
        m[0][0] * v[0] + m[0][1] * v[1] + m[0][2] * v[2],
        m[1][0] * v[0] + m[1][1] * v[1] + m[1][2] * v[2],
        m[2][0] * v[0] + m[2][1] * v[1] + m[2][2] * v[2],
    ]
}

pub fn mat_diag(d: [f64; 3]) -> Mat3 {
    [[d[0], 0.0, 0.0], [0.0, d[1], 0.0], [0.0, 0.0, d[2]]]
}

pub fn mat_inverse(m: &Mat3) -> Option<Mat3> {
    let det = m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
        - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
        + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]);
    if det.abs() < 1e-12 || !det.is_finite() {
        return None;
    }
    let inv_det = 1.0 / det;
    Some([
        [
            (m[1][1] * m[2][2] - m[1][2] * m[2][1]) * inv_det,
            (m[0][2] * m[2][1] - m[0][1] * m[2][2]) * inv_det,
            (m[0][1] * m[1][2] - m[0][2] * m[1][1]) * inv_det,
        ],
        [
            (m[1][2] * m[2][0] - m[1][0] * m[2][2]) * inv_det,
            (m[0][0] * m[2][2] - m[0][2] * m[2][0]) * inv_det,
            (m[0][2] * m[1][0] - m[0][0] * m[1][2]) * inv_det,
        ],
        [
            (m[1][0] * m[2][1] - m[1][1] * m[2][0]) * inv_det,
            (m[0][1] * m[2][0] - m[0][0] * m[2][1]) * inv_det,
            (m[0][0] * m[1][1] - m[0][1] * m[1][0]) * inv_det,
        ],
    ])
}

pub fn mat_to_f32(m: &Mat3) -> [[f32; 3]; 3] {
    m.map(|row| row.map(|v| v as f32))
}

#[inline]
pub fn apply_mat_f32(m: &[[f32; 3]; 3], p: [f32; 3]) -> [f32; 3] {
    [
        m[0][0] * p[0] + m[0][1] * p[1] + m[0][2] * p[2],
        m[1][0] * p[0] + m[1][1] * p[1] + m[1][2] * p[2],
        m[2][0] * p[0] + m[2][1] * p[1] + m[2][2] * p[2],
    ]
}

/// CIE xy chromaticity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Xy(pub f64, pub f64);

impl Xy {
    /// XYZ with Y = 1.
    pub fn to_xyz(self) -> [f64; 3] {
        let Xy(x, y) = self;
        [x / y, 1.0, (1.0 - x - y) / y]
    }
}

pub const D65: Xy = Xy(0.3127, 0.3290);
pub const D50: Xy = Xy(0.3457, 0.3585);

/// An RGB colour space defined by primaries and a white point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Primaries {
    pub r: Xy,
    pub g: Xy,
    pub b: Xy,
    pub white: Xy,
}

pub const REC2020: Primaries = Primaries {
    r: Xy(0.708, 0.292),
    g: Xy(0.170, 0.797),
    b: Xy(0.131, 0.046),
    white: D65,
};
pub const SRGB: Primaries = Primaries {
    r: Xy(0.64, 0.33),
    g: Xy(0.30, 0.60),
    b: Xy(0.15, 0.06),
    white: D65,
};
/// Adobe RGB (1998) primaries. The space is exported as "Adobe RGB
/// (1998)-compatible" because the name is a trademark.
pub const ADOBE_RGB: Primaries = Primaries {
    r: Xy(0.64, 0.33),
    g: Xy(0.21, 0.71),
    b: Xy(0.15, 0.06),
    white: D65,
};
/// ProPhoto / ROMM RGB (ISO 22028-2), D50 white.
pub const PROPHOTO: Primaries = Primaries {
    r: Xy(0.7347, 0.2653),
    g: Xy(0.1596, 0.8404),
    b: Xy(0.0366, 0.0001),
    white: D50,
};

impl Primaries {
    /// Linear RGB → XYZ (relative to this space's own white, Y_white = 1).
    pub fn rgb_to_xyz(&self) -> Mat3 {
        let [xr, xg, xb] = [self.r.to_xyz(), self.g.to_xyz(), self.b.to_xyz()];
        let m = [
            [xr[0], xg[0], xb[0]],
            [xr[1], xg[1], xb[1]],
            [xr[2], xg[2], xb[2]],
        ];
        let s = mat_vec(
            &mat_inverse(&m).expect("primaries are independent"),
            self.white.to_xyz(),
        );
        mat_mul(&m, &mat_diag(s))
    }

    pub fn xyz_to_rgb(&self) -> Mat3 {
        mat_inverse(&self.rgb_to_xyz()).expect("primaries are independent")
    }
}

const BRADFORD: Mat3 = [
    [0.8951, 0.2664, -0.1614],
    [-0.7502, 1.7135, 0.0367],
    [0.0389, -0.0685, 1.0296],
];

/// Bradford chromatic adaptation matrix in XYZ from white `from` to `to`.
pub fn bradford(from: Xy, to: Xy) -> Mat3 {
    let src = mat_vec(&BRADFORD, from.to_xyz());
    let dst = mat_vec(&BRADFORD, to.to_xyz());
    let scale = mat_diag([dst[0] / src[0], dst[1] / src[1], dst[2] / src[2]]);
    let inv = mat_inverse(&BRADFORD).expect("Bradford is invertible");
    mat_mul(&inv, &mat_mul(&scale, &BRADFORD))
}

/// Linear RGB in `src` → linear RGB in `dst`, with Bradford adaptation when
/// the white points differ.
pub fn rgb_to_rgb(src: &Primaries, dst: &Primaries) -> Mat3 {
    let to_xyz = src.rgb_to_xyz();
    let adapt = if src.white == dst.white {
        IDENTITY
    } else {
        bradford(src.white, dst.white)
    };
    mat_mul(&dst.xyz_to_rgb(), &mat_mul(&adapt, &to_xyz))
}

/// Export colour spaces (FR-EXP-02).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum OutputSpace {
    #[default]
    Srgb,
    /// Adobe RGB (1998)-compatible.
    AdobeRgb,
    ProPhoto,
}

impl OutputSpace {
    /// Every space, in the order the GPU's look format numbers them
    /// ([`crate::gpu`]).
    pub const ALL: [OutputSpace; 3] = [
        OutputSpace::Srgb,
        OutputSpace::AdobeRgb,
        OutputSpace::ProPhoto,
    ];

    pub fn primaries(self) -> &'static Primaries {
        match self {
            OutputSpace::Srgb => &SRGB,
            OutputSpace::AdobeRgb => &ADOBE_RGB,
            OutputSpace::ProPhoto => &PROPHOTO,
        }
    }

    /// Linear Rec.2020 (working space) → linear export space.
    pub fn from_rec2020(self) -> Mat3 {
        rgb_to_rgb(&REC2020, self.primaries())
    }

    /// Encode linear → non-linear (the space's OETF). Input is clamped to
    /// `[0, 1]`, and its ends stay exactly 0 and 1: a channel at 1 is what
    /// counts as clipped at white ([`crate::render::clips`]).
    #[inline]
    pub fn encode(self, v: f32) -> f32 {
        let v = v.clamp(0.0, 1.0);
        match self {
            OutputSpace::Srgb => {
                if v <= 0.003_130_8 {
                    12.92 * v
                } else {
                    // 1.055·v^(1/2.4) − 0.055, written so that 1 stays 1:
                    // in f32 that form gives 0.99999994.
                    1.0 + 1.055 * (v.powf(1.0 / 2.4) - 1.0)
                }
            }
            OutputSpace::AdobeRgb => v.powf(256.0 / 563.0),
            OutputSpace::ProPhoto => {
                if v < 1.0 / 512.0 {
                    16.0 * v
                } else {
                    v.powf(1.0 / 1.8)
                }
            }
        }
    }

    /// Decode non-linear → linear (inverse of [`Self::encode`]).
    #[inline]
    pub fn decode(self, e: f32) -> f32 {
        let e = e.clamp(0.0, 1.0);
        match self {
            OutputSpace::Srgb => {
                if e <= 0.040_45 {
                    e / 12.92
                } else {
                    ((e + 0.055) / 1.055).powf(2.4)
                }
            }
            OutputSpace::AdobeRgb => e.powf(563.0 / 256.0),
            OutputSpace::ProPhoto => {
                if e < 16.0 / 512.0 {
                    e / 16.0
                } else {
                    e.powf(1.8)
                }
            }
        }
    }

    /// Its name, as the embedded ICC profiles give it.
    pub fn label(self) -> &'static str {
        match self {
            OutputSpace::Srgb => "sRGB",
            OutputSpace::AdobeRgb => "Adobe RGB (1998)-compatible",
            OutputSpace::ProPhoto => "ProPhoto RGB",
        }
    }
}

/// Rec.2020 luminance coefficients (the Y row of its RGB→XYZ matrix).
pub fn rec2020_luma() -> [f32; 3] {
    let m = REC2020.rgb_to_xyz();
    [m[1][0] as f32, m[1][1] as f32, m[1][2] as f32]
}

/// Build the stage-9 camera matrix `M_cam→2020` from a RAW file's XYZ→camera
/// matrix (DNG `ColorMatrix` convention, D65).
///
/// SPEC: §8 stage 9 says only "the camera matrix". Auto levels (stage 7)
/// already map each channel's black and white points to the same `N`, so a
/// neutral patch reaches stage 9 with P_R ≈ P_G ≈ P_B. The matrix therefore
/// has to map camera (1,1,1) to working-space white. We normalise the rows of
/// `xyz_to_cam · M_2020→XYZ` to sum to 1 before inverting (the dcraw
/// convention), which gives exactly that.
pub fn camera_to_rec2020(xyz_to_cam: &Mat3) -> Option<Mat3> {
    let cam_from_2020 = mat_mul(xyz_to_cam, &REC2020.rgb_to_xyz());
    let mut normalized = cam_from_2020;
    for row in normalized.iter_mut() {
        let sum: f64 = row.iter().sum();
        if sum.abs() < 1e-9 || !sum.is_finite() {
            return None;
        }
        row.iter_mut().for_each(|v| *v /= sum);
    }
    mat_inverse(&normalized)
}

/// Luminance weights for camera-native RGB, derived from `M_cam→2020`.
/// Used to collapse RGB to one channel on the B&W path.
pub fn camera_luma_weights(cam_to_2020: &Mat3) -> [f32; 3] {
    let y = rec2020_luma();
    let mut w = [0.0f32; 3];
    for (j, wj) in w.iter_mut().enumerate() {
        *wj = (0..3).map(|i| y[i] * cam_to_2020[i][j] as f32).sum();
    }
    let sum: f32 = w.iter().sum();
    if sum.abs() > 1e-6 {
        w.iter_mut().for_each(|v| *v /= sum);
    }
    w
}

// --- CIELAB and CIEDE2000 -------------------------------------------------

/// XYZ → CIELAB relative to `white` (XYZ, Y = 1).
pub fn xyz_to_lab(xyz: [f64; 3], white: [f64; 3]) -> [f64; 3] {
    fn f(t: f64) -> f64 {
        const D: f64 = 6.0 / 29.0;
        if t > D * D * D {
            t.cbrt()
        } else {
            t / (3.0 * D * D) + 4.0 / 29.0
        }
    }
    let fx = f(xyz[0] / white[0]);
    let fy = f(xyz[1] / white[1]);
    let fz = f(xyz[2] / white[2]);
    [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
}

/// Encoded export-space RGB (0..1) → CIELAB, relative to the space's white.
pub fn encoded_to_lab(space: OutputSpace, rgb: [f32; 3]) -> [f64; 3] {
    let lin = rgb.map(|v| space.decode(v) as f64);
    let prim = space.primaries();
    let xyz = mat_vec(&prim.rgb_to_xyz(), lin);
    xyz_to_lab(xyz, prim.white.to_xyz())
}

/// CIEDE2000 colour difference (Sharma, Wu & Dalal 2005), kL = kC = kH = 1.
pub fn delta_e_2000(lab1: [f64; 3], lab2: [f64; 3]) -> f64 {
    use std::f64::consts::PI;
    let [l1, a1, b1] = lab1;
    let [l2, a2, b2] = lab2;
    let c1 = (a1 * a1 + b1 * b1).sqrt();
    let c2 = (a2 * a2 + b2 * b2).sqrt();
    let c_bar = 0.5 * (c1 + c2);
    let c_bar7 = c_bar.powi(7);
    let g = 0.5 * (1.0 - (c_bar7 / (c_bar7 + 25f64.powi(7))).sqrt());
    let a1p = (1.0 + g) * a1;
    let a2p = (1.0 + g) * a2;
    let c1p = (a1p * a1p + b1 * b1).sqrt();
    let c2p = (a2p * a2p + b2 * b2).sqrt();
    let hue = |b: f64, a: f64| {
        if a == 0.0 && b == 0.0 {
            0.0
        } else {
            let h = b.atan2(a).to_degrees();
            if h < 0.0 {
                h + 360.0
            } else {
                h
            }
        }
    };
    let h1p = hue(b1, a1p);
    let h2p = hue(b2, a2p);

    let dlp = l2 - l1;
    let dcp = c2p - c1p;
    let dhp = if c1p * c2p == 0.0 {
        0.0
    } else {
        let d = h2p - h1p;
        if d > 180.0 {
            d - 360.0
        } else if d < -180.0 {
            d + 360.0
        } else {
            d
        }
    };
    let d_hp = 2.0 * (c1p * c2p).sqrt() * (dhp.to_radians() / 2.0).sin();

    let lbp = 0.5 * (l1 + l2);
    let cbp = 0.5 * (c1p + c2p);
    let hbp = if c1p * c2p == 0.0 {
        h1p + h2p
    } else if (h1p - h2p).abs() <= 180.0 {
        0.5 * (h1p + h2p)
    } else if h1p + h2p < 360.0 {
        0.5 * (h1p + h2p + 360.0)
    } else {
        0.5 * (h1p + h2p - 360.0)
    };
    let t = 1.0 - 0.17 * (hbp - 30.0).to_radians().cos()
        + 0.24 * (2.0 * hbp).to_radians().cos()
        + 0.32 * (3.0 * hbp + 6.0).to_radians().cos()
        - 0.20 * (4.0 * hbp - 63.0).to_radians().cos();
    let d_theta = 30.0 * (-((hbp - 275.0) / 25.0).powi(2)).exp();
    let cbp7 = cbp.powi(7);
    let rc = 2.0 * (cbp7 / (cbp7 + 25f64.powi(7))).sqrt();
    let lb50 = (lbp - 50.0).powi(2);
    let sl = 1.0 + 0.015 * lb50 / (20.0 + lb50).sqrt();
    let sc = 1.0 + 0.045 * cbp;
    let sh = 1.0 + 0.015 * cbp * t;
    let rt = -(2.0 * d_theta * PI / 180.0).sin() * rc;
    let (x, y, z) = (dlp / sl, dcp / sc, d_hp / sh);
    (x * x + y * y + z * z + rt * y * z).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, tol: f64) -> bool {
        (a - b).abs() <= tol
    }

    #[test]
    fn srgb_matrix_matches_iec_61966() {
        let m = SRGB.rgb_to_xyz();
        let expect = [
            [0.4124, 0.3576, 0.1805],
            [0.2126, 0.7152, 0.0722],
            [0.0193, 0.1192, 0.9505],
        ];
        for i in 0..3 {
            for j in 0..3 {
                assert!(
                    close(m[i][j], expect[i][j], 2e-4),
                    "{i}{j}: {} vs {}",
                    m[i][j],
                    expect[i][j]
                );
            }
        }
    }

    #[test]
    fn rec2020_luma_matches_bt2020() {
        let y = rec2020_luma();
        assert!(
            (y[0] - 0.2627).abs() < 1e-4
                && (y[1] - 0.6780).abs() < 1e-4
                && (y[2] - 0.0593).abs() < 1e-4
        );
    }

    #[test]
    fn export_matrices_preserve_white() {
        for space in OutputSpace::ALL {
            let w = mat_vec(&space.from_rec2020(), [1.0, 1.0, 1.0]);
            for c in w {
                assert!(close(c, 1.0, 1e-4), "{space:?}: {w:?}");
            }
        }
    }

    #[test]
    fn transfer_functions_round_trip_and_anchor() {
        for space in OutputSpace::ALL {
            // Exactly: clipping counts a channel at 0 or at 1 (FR-VIEW-04).
            assert_eq!(space.encode(0.0), 0.0);
            assert_eq!(space.encode(1.0), 1.0, "{space:?}");
            for i in 0..=1000 {
                let v = i as f32 / 1000.0;
                let back = space.decode(space.encode(v));
                assert!((back - v).abs() < 2e-6, "{space:?} {v} -> {back}");
            }
        }
        // sRGB mid-grey 18% encodes to ~0.4613.
        assert!((OutputSpace::Srgb.encode(0.18) - 0.4613).abs() < 1e-3);
        // Adobe RGB uses gamma 563/256.
        assert!((OutputSpace::AdobeRgb.encode(0.5) - 0.5f32.powf(256.0 / 563.0)).abs() < 1e-7);
        // ProPhoto linear segment below 1/512.
        assert!((OutputSpace::ProPhoto.encode(0.001) - 0.016).abs() < 1e-7);
    }

    #[test]
    fn camera_matrix_identity_when_camera_is_rec2020() {
        let xyz_to_cam = REC2020.xyz_to_rgb();
        let m = camera_to_rec2020(&xyz_to_cam).unwrap();
        for i in 0..3 {
            for j in 0..3 {
                assert!(close(m[i][j], IDENTITY[i][j], 1e-9));
            }
        }
    }

    #[test]
    fn camera_matrix_maps_neutral_to_white() {
        // A real-looking Adobe ColorMatrix2 (Nikon D850, D65).
        let cm: Mat3 = [
            [0.9376, -0.3276, -0.0386],
            [-0.4407, 1.2227, 0.2455],
            [-0.0654, 0.1343, 0.6548],
        ];
        let m = camera_to_rec2020(&cm).unwrap();
        let w = mat_vec(&m, [1.0, 1.0, 1.0]);
        for c in w {
            assert!(close(c, 1.0, 1e-9), "{w:?}");
        }
        let luma = camera_luma_weights(&m);
        assert!((luma.iter().sum::<f32>() - 1.0).abs() < 1e-5);
    }

    /// Reference pairs from Sharma, Wu & Dalal (2005), Table 1.
    #[test]
    fn ciede2000_reference_pairs() {
        let pairs: [([f64; 3], [f64; 3], f64); 11] = [
            ([50.0, 2.6772, -79.7751], [50.0, 0.0, -82.7485], 2.0425),
            ([50.0, 3.1571, -77.2803], [50.0, 0.0, -82.7485], 2.8615),
            ([50.0, 2.8361, -74.0200], [50.0, 0.0, -82.7485], 3.4412),
            ([50.0, -1.3802, -84.2814], [50.0, 0.0, -82.7485], 1.0000),
            ([50.0, 0.0, 0.0], [50.0, -1.0, 2.0], 2.3669),
            ([50.0, 2.4900, -0.0010], [50.0, -2.4900, 0.0009], 7.1792),
            ([50.0, 2.5, 0.0], [73.0, 25.0, -18.0], 27.1492),
            ([50.0, 2.5, 0.0], [61.0, -5.0, 29.0], 22.8977),
            ([50.0, 2.5, 0.0], [56.0, -27.0, -3.0], 31.9030),
            ([50.0, 2.5, 0.0], [58.0, 24.0, 15.0], 19.4535),
            (
                [60.2574, -34.0099, 36.2677],
                [60.4626, -34.1751, 39.4387],
                1.2644,
            ),
        ];
        for (a, b, expect) in pairs {
            let d = delta_e_2000(a, b);
            assert!(close(d, expect, 1e-4), "{a:?} {b:?}: {d} vs {expect}");
            assert!(close(delta_e_2000(b, a), expect, 1e-4));
        }
    }

    #[test]
    fn lab_of_white_and_black() {
        for space in OutputSpace::ALL {
            let w = encoded_to_lab(space, [1.0, 1.0, 1.0]);
            assert!(
                close(w[0], 100.0, 1e-3) && w[1].abs() < 1e-2 && w[2].abs() < 1e-2,
                "{space:?} {w:?}"
            );
            let k = encoded_to_lab(space, [0.0, 0.0, 0.0]);
            assert!(k[0].abs() < 1e-9);
        }
    }
}
