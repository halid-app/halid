//! Preview proxies (§9.4): `FCPX`, a version, size and scale, half-float samples, then the mask.

use std::io::{self, Write};
use std::path::Path;

use half::f16;
use halid_core::{LinearFrame, Mask, RgbImage};

use crate::atomic::{write_atomic, Overwrite};

const MAGIC: &[u8; 4] = b"FCPX";
const VERSION: u8 = 3;

/// Rounding to nearest even; negatives, −0 and NaN become 0.
pub fn to_half(v: f32) -> u16 {
    if v > 0.0 {
        f16::from_f32(v).to_bits()
    } else {
        0
    }
}

pub fn from_half(h: u16) -> f32 {
    f16::from_bits(h).to_f32()
}

/// So a frame kept in memory renders exactly as one read back from disk.
pub fn quantize(frame: &mut LinearFrame) {
    for p in &mut frame.image.data {
        for v in p.iter_mut() {
            *v = from_half(to_half(*v));
        }
    }
}

pub fn write(path: &Path, frame: &LinearFrame) -> io::Result<()> {
    let (w, h) = (frame.image.width, frame.image.height);
    let mut body = Vec::with_capacity(5 + 12 + w * h * 6 + w * h / 8 + 1);
    body.extend(MAGIC);
    body.push(VERSION);
    body.extend((w as u32).to_le_bytes());
    body.extend((h as u32).to_le_bytes());
    body.extend(frame.scale.to_le_bytes());
    for p in &frame.image.data {
        for v in p {
            body.extend(to_half(*v).to_le_bytes());
        }
    }
    for chunk in frame.clipped.data.chunks(8) {
        body.push(
            chunk
                .iter()
                .enumerate()
                .fold(0u8, |b, (i, &m)| b | ((m as u8) << i)),
        );
    }
    write_atomic(path, Overwrite::Replace, |out| out.write_all(&body))
}

pub fn read(path: &Path) -> io::Result<LinearFrame> {
    let bytes = std::fs::read(path)?;
    let invalid = |what: &str| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("{}: {what}", path.display()),
        )
    };
    if bytes.len() < 5 || &bytes[..4] != MAGIC {
        return Err(invalid("not a proxy"));
    }
    if bytes[4] != VERSION {
        return Err(invalid("a proxy of another version"));
    }
    let body = &bytes[5..];
    let u32_at = |i: usize| {
        body.get(i..i + 4)
            .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
    };
    let (Some(w), Some(h), Some(scale)) = (u32_at(0), u32_at(4), u32_at(8)) else {
        return Err(invalid("truncated"));
    };
    let (w, h, scale) = (w as usize, h as usize, f32::from_bits(scale));
    let samples = &body[12..];
    if samples.len() != w * h * 6 + (w * h).div_ceil(8) {
        return Err(invalid("truncated"));
    }
    let value = |i: usize| from_half(u16::from_le_bytes([samples[2 * i], samples[2 * i + 1]]));
    let data = (0..w * h)
        .map(|p| [value(3 * p), value(3 * p + 1), value(3 * p + 2)])
        .collect();
    let bits = &samples[w * h * 6..];
    let mask = (0..w * h)
        .map(|p| bits[p / 8] >> (p % 8) & 1 == 1)
        .collect();
    Ok(LinearFrame {
        image: RgbImage::from_vec(w, h, data),
        clipped: Mask::from_vec(w, h, mask),
        scale,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn half_floats_round_to_nearest_and_back() {
        for v in [0.0f32, 1.0, 0.5, 0.18, 2.0e-3, 3.5, 6.0e-8, 1.0e-5, 65504.0] {
            let back = from_half(to_half(v));
            assert!(
                (back - v).abs() <= v * 2f32.powi(-11) + 6.0e-8,
                "{v} → {back}"
            );
        }
        assert_eq!(to_half(1.0), 0x3c00);
        assert_eq!(to_half(-1.0), 0, "negatives clamp to 0");
        assert_eq!(to_half(-0.0), 0, "with no sign");
        assert_eq!(to_half(f32::NAN), 0);
        assert_eq!(to_half(1.0e6), 0x7c00, "too large is infinity");
        // Every half survives the trip.
        for h in 0..0x7c00u16 {
            assert_eq!(to_half(from_half(h)), h);
        }
    }

    #[test]
    fn round_trips_with_relative_precision_and_headroom() {
        let data: Vec<[f32; 3]> = (0..15)
            .map(|i| [i as f32 * 0.07, 1.0 - i as f32 * 0.05, 3.5])
            .collect();
        let mask: Vec<bool> = (0..15).map(|i| i % 4 == 0).collect();
        let frame = LinearFrame {
            image: RgbImage::from_vec(5, 3, data),
            clipped: Mask::from_vec(5, 3, mask),
            scale: 0.25,
        };
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("f.fcpx");
        write(&path, &frame).unwrap();
        let back = read(&path).unwrap();
        assert_eq!(
            (back.image.width, back.image.height, back.scale),
            (5, 3, 0.25)
        );
        assert_eq!(back.clipped, frame.clipped);
        for (a, b) in back
            .image
            .data
            .iter()
            .flatten()
            .zip(frame.image.data.iter().flatten())
        {
            assert!((a - b).abs() <= b * 2f32.powi(-11), "{a} vs {b}");
        }
        // Quantising first makes the round trip exact.
        let mut q = frame.clone();
        quantize(&mut q);
        write(&path, &q).unwrap();
        assert_eq!(read(&path).unwrap(), q);
        std::fs::write(&path, b"FCPX\x09").unwrap();
        assert!(read(&path).is_err());
    }
}
