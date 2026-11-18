//! The four sides of a frame, or of the capture, by name.

/// A value for each side of a frame, or of the capture.
#[derive(Clone, Copy, Debug)]
pub(super) struct Sides<T> {
    pub(super) top: T,
    pub(super) right: T,
    pub(super) bottom: T,
    pub(super) left: T,
}

impl<T> Sides<T> {
    pub(super) fn map<U>(self, mut f: impl FnMut(T) -> U) -> Sides<U> {
        Sides {
            top: f(self.top),
            right: f(self.right),
            bottom: f(self.bottom),
            left: f(self.left),
        }
    }

    pub(super) fn zip<U>(self, other: Sides<U>) -> Sides<(T, U)> {
        Sides {
            top: (self.top, other.top),
            right: (self.right, other.right),
            bottom: (self.bottom, other.bottom),
            left: (self.left, other.left),
        }
    }

    /// Top, right, bottom, left: clockwise, as a frame's corners run from
    /// its top left.
    pub(super) fn iter(&self) -> impl Iterator<Item = &T> {
        [&self.top, &self.right, &self.bottom, &self.left].into_iter()
    }
}
