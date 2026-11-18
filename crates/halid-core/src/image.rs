//! Minimal in-memory image containers used by every pipeline stage.
//!
//! Pixels are stored row-major, interleaved. Coordinates follow the usual
//! image convention: `x` grows to the right, `y` grows down, and pixel
//! `(i, j)` covers the continuous square `[i, i+1) × [j, j+1)`, so its centre
//! is at `(i + 0.5, j + 0.5)`.

/// A dense 2-D image of `T`.
#[derive(Clone, Debug, PartialEq)]
pub struct Image<T> {
    pub width: usize,
    pub height: usize,
    pub data: Vec<T>,
}

/// Linear or density RGB, one `[f32; 3]` per pixel.
pub type RgbImage = Image<[f32; 3]>;
/// One `f32` per pixel (B&W density, or any single channel).
pub type GrayImage = Image<f32>;
/// Per-pixel flag. By convention `true` means *excluded* (clipped, outside
/// the source, masked out of statistics).
pub type Mask = Image<bool>;

/// The samples a written pixel has: one for a B&W frame, which is exported
/// as greyscale (FR-EXP-01), three for colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Channels {
    Grey,
    Rgb,
}

impl Channels {
    /// Samples per pixel.
    pub const fn count(self) -> usize {
        match self {
            Channels::Grey => 1,
            Channels::Rgb => 3,
        }
    }
}

impl<T: Clone> Image<T> {
    pub fn new_filled(width: usize, height: usize, value: T) -> Self {
        Self {
            width,
            height,
            data: vec![value; width * height],
        }
    }
}

impl<T> Image<T> {
    pub fn from_vec(width: usize, height: usize, data: Vec<T>) -> Self {
        assert_eq!(
            data.len(),
            width * height,
            "image data length does not match {width}x{height}"
        );
        Self {
            width,
            height,
            data,
        }
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.data.len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    #[inline]
    pub fn idx(&self, x: usize, y: usize) -> usize {
        y * self.width + x
    }

    #[inline]
    pub fn get(&self, x: usize, y: usize) -> &T {
        &self.data[y * self.width + x]
    }

    #[inline]
    pub fn get_mut(&mut self, x: usize, y: usize) -> &mut T {
        let w = self.width;
        &mut self.data[y * w + x]
    }

    pub fn rows(&self) -> std::slice::ChunksExact<'_, T> {
        self.data.chunks_exact(self.width.max(1))
    }

    pub fn map<U>(&self, f: impl Fn(&T) -> U) -> Image<U> {
        Image {
            width: self.width,
            height: self.height,
            data: self.data.iter().map(f).collect(),
        }
    }
}

impl Mask {
    pub fn none(width: usize, height: usize) -> Self {
        Self::new_filled(width, height, false)
    }

    pub fn count(&self) -> usize {
        self.data.iter().filter(|&&m| m).count()
    }

    /// Square dilation by `r` pixels.
    #[allow(clippy::needless_range_loop)]
    pub fn dilated(&self, r: usize) -> Mask {
        if r == 0 || self.count() == 0 {
            return self.clone();
        }
        let (w, h) = (self.width, self.height);
        // Horizontal then vertical pass.
        let mut tmp = Mask::none(w, h);
        for y in 0..h {
            let row = &self.data[y * w..(y + 1) * w];
            let mut last: Option<usize> = None;
            // Distance to the nearest set pixel on the left and on the right.
            let mut left = vec![usize::MAX; w];
            for x in 0..w {
                if row[x] {
                    last = Some(x);
                }
                if let Some(l) = last {
                    left[x] = x - l;
                }
            }
            last = None;
            for x in (0..w).rev() {
                if row[x] {
                    last = Some(x);
                }
                let right = last.map(|l| l - x).unwrap_or(usize::MAX);
                tmp.data[y * w + x] = left[x].min(right) <= r;
            }
        }
        let mut out = Mask::none(w, h);
        for x in 0..w {
            let mut last: Option<usize> = None;
            let mut up = vec![usize::MAX; h];
            for y in 0..h {
                if tmp.data[y * w + x] {
                    last = Some(y);
                }
                if let Some(l) = last {
                    up[y] = y - l;
                }
            }
            last = None;
            for y in (0..h).rev() {
                if tmp.data[y * w + x] {
                    last = Some(y);
                }
                let down = last.map(|l| l - y).unwrap_or(usize::MAX);
                out.data[y * w + x] = up[y].min(down) <= r;
            }
        }
        out
    }
}

/// An axis-aligned pixel rectangle `[x, x+w) × [y, y+h)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PixelRect {
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
}

impl PixelRect {
    pub fn new(x: usize, y: usize, w: usize, h: usize) -> Self {
        Self { x, y, w, h }
    }

    pub fn clamp_to(self, width: usize, height: usize) -> Self {
        let x = self.x.min(width);
        let y = self.y.min(height);
        let w = self.w.min(width - x);
        let h = self.h.min(height - y);
        Self { x, y, w, h }
    }

    pub fn contains(&self, x: usize, y: usize) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }

    pub fn area(&self) -> usize {
        self.w * self.h
    }
}

/// Per-channel median of a set of RGB samples. Returns `None` when empty.
pub fn median_rgb(samples: &[[f32; 3]]) -> Option<[f32; 3]> {
    if samples.is_empty() {
        return None;
    }
    let mut out = [0.0; 3];
    let mut column: Vec<f32> = Vec::with_capacity(samples.len());
    for (c, slot) in out.iter_mut().enumerate() {
        column.clear();
        column.extend(samples.iter().map(|s| s[c]).filter(|v| v.is_finite()));
        *slot = median_in_place(&mut column)?;
    }
    Some(out)
}

/// Median of a slice, reordering it. Even-length slices average the two
/// middle values. Returns `None` when empty.
pub fn median_in_place(values: &mut [f32]) -> Option<f32> {
    let n = values.len();
    if n == 0 {
        return None;
    }
    let mid = n / 2;
    let (_, &mut upper, _) = values.select_nth_unstable_by(mid, f32::total_cmp);
    if n % 2 == 1 {
        Some(upper)
    } else {
        let lower = values[..mid]
            .iter()
            .copied()
            .fold(f32::NEG_INFINITY, f32::max);
        Some(0.5 * (lower + upper))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn median_odd_even() {
        assert_eq!(median_in_place(&mut [3.0, 1.0, 2.0]), Some(2.0));
        assert_eq!(median_in_place(&mut [4.0, 1.0, 3.0, 2.0]), Some(2.5));
        assert_eq!(median_in_place(&mut []), None);
    }

    #[test]
    fn median_rgb_per_channel() {
        let s = [[1.0, 10.0, 0.3], [2.0, 30.0, 0.1], [3.0, 20.0, 0.2]];
        assert_eq!(median_rgb(&s), Some([2.0, 20.0, 0.2]));
    }

    #[test]
    fn dilation() {
        let mut m = Mask::none(7, 7);
        *m.get_mut(3, 3) = true;
        let d = m.dilated(1);
        assert_eq!(d.count(), 9);
        assert!(d.get(2, 2) & d.get(4, 4) & !d.get(1, 3));
    }

    #[test]
    fn rect_clamp() {
        let r = PixelRect::new(8, 8, 10, 10).clamp_to(12, 20);
        assert_eq!(r, PixelRect::new(8, 8, 4, 10));
    }
}
