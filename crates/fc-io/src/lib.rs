//! `fc-io`: file formats and persistence for film-converter.
//!
//! * [`image_io`]: 16-bit TIFF (uncompressed or Deflate) and 8-bit JPEG
//!   writers with embedded ICC profiles (FR-EXP-01/02), and a TIFF reader
//!   for golden comparisons.
//! * [`icc`]: sRGB, Adobe RGB (1998)-compatible and ProPhoto profiles built
//!   with Little CMS.
//! * [`roll_store`]: `roll.json` with `schemaVersion`, migrations and the
//!   read-only fallback (FR-DATA-02/03/05).
//! * [`atomic`]: temp-file-and-rename writes.
//! * [`dng`]: a minimal DNG writer for synthetic test fixtures.
//!
//! EXIF/XMP writing (FR-EXP-07) is P1 and not part of M0.

pub mod atomic;
pub mod dng;
pub mod icc;
pub mod image_io;
pub mod roll_store;

pub use atomic::Overwrite;
pub use image_io::{read_tiff16, write_jpeg, write_tiff16, Tiff16, TiffCompression};
