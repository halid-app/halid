//! The four sides of a frame, or of the capture, by name.

use std::ops::{Index, IndexMut};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A side of a frame, or of the capture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Side {
    Top,
    Right,
    Bottom,
    Left,
}

impl Side {
    /// Clockwise from the top, as a frame's corners run from its top left.
    pub(super) const ALL: [Side; 4] = [Side::Top, Side::Right, Side::Bottom, Side::Left];

    /// The side across from it.
    pub(super) fn opposite(self) -> Side {
        match self {
            Side::Top => Side::Bottom,
            Side::Right => Side::Left,
            Side::Bottom => Side::Top,
            Side::Left => Side::Right,
        }
    }

    /// The axis it runs along, of a point's across (0) and down (1): the
    /// top and the bottom run across, the right and the left down.
    pub(super) fn along(self) -> usize {
        match self {
            Side::Top | Side::Bottom => 0,
            Side::Right | Side::Left => 1,
        }
    }

    /// The axis its place is on: down for the top and the bottom, across
    /// for the right and the left.
    pub(super) fn normal(self) -> usize {
        1 - self.along()
    }
}

/// A value for each side of a frame, or of the capture. It is kept, as
/// the cache keeps an observation and a roll's setup, as the four in a
/// row, top, right, bottom, left.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Sides<T> {
    pub(super) top: T,
    pub(super) right: T,
    pub(super) bottom: T,
    pub(super) left: T,
}

impl<T> Sides<T> {
    /// Each side's value, made top, right, bottom, left.
    pub(super) fn from_fn(mut f: impl FnMut(Side) -> T) -> Sides<T> {
        Sides {
            top: f(Side::Top),
            right: f(Side::Right),
            bottom: f(Side::Bottom),
            left: f(Side::Left),
        }
    }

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

impl<T> Index<Side> for Sides<T> {
    type Output = T;

    fn index(&self, side: Side) -> &T {
        match side {
            Side::Top => &self.top,
            Side::Right => &self.right,
            Side::Bottom => &self.bottom,
            Side::Left => &self.left,
        }
    }
}

impl<T> IndexMut<Side> for Sides<T> {
    fn index_mut(&mut self, side: Side) -> &mut T {
        match side {
            Side::Top => &mut self.top,
            Side::Right => &mut self.right,
            Side::Bottom => &mut self.bottom,
            Side::Left => &mut self.left,
        }
    }
}

/// Top, right, bottom, left, as [`Edges`](crate::edges::Edges) has them.
impl<T> From<Sides<T>> for [T; 4] {
    fn from(s: Sides<T>) -> Self {
        [s.top, s.right, s.bottom, s.left]
    }
}

impl<T> From<[T; 4]> for Sides<T> {
    fn from([top, right, bottom, left]: [T; 4]) -> Self {
        Sides {
            top,
            right,
            bottom,
            left,
        }
    }
}

impl<T: Serialize> Serialize for Sides<T> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        [&self.top, &self.right, &self.bottom, &self.left].serialize(s)
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Sides<T> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        <[T; 4]>::deserialize(d).map(Sides::from)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kept_as_four_in_a_row() {
        let sides = Sides::from_fn(|side| side as u8);
        let json = serde_json::to_string(&sides).unwrap();
        assert_eq!(json, "[0,1,2,3]");
        assert_eq!(serde_json::from_str::<Sides<u8>>(&json).unwrap(), sides);
    }

    #[test]
    fn named_clockwise() {
        let sides = Sides::from_fn(|side| side);
        assert!(Side::ALL.iter().all(|&side| sides[side] == side));
        assert!(Side::ALL.iter().all(|&side| {
            side.opposite() != side
                && side.opposite().opposite() == side
                && side.opposite().along() == side.along()
        }));
        assert_eq!((Side::Top.normal(), Side::Left.normal()), (1, 0));
    }
}
