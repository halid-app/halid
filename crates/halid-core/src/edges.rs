//! The edges detection finds on a capture, which a frame's corners moved
//! by hand may be fitted to (FR-GEO-09).

/// Lines on a capture that could be a frame's sides, per side (top, right,
/// bottom, left as captured): each a segment, its two ends, as far along
/// the side as it was seen.
pub type Edges = [Vec<[[f32; 2]; 2]>; 4];
