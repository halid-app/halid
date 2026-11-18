//! `halid-io`: file formats and persistence for Halid.
//!
//! * [`image_io`]: 16-bit TIFF (uncompressed or Deflate) and 8-bit JPEG
//!   writers, RGB or greyscale, with what [`metadata`] embeds (FR-EXP-01,
//!   -02, -07), and a TIFF reader for golden comparisons.
//! * [`metadata`]: what an exported file embeds: its ICC profile, the
//!   scanning camera's EXIF and the roll's details as XMP.
//! * [`icc`]: sRGB, Adobe RGB (1998)-compatible and ProPhoto profiles, and
//!   grey profiles on their tone curves, built with Little CMS.
//! * [`scan_store`]: a scan folder's `scan.json` and variant files, the
//!   read-only fallback, and the migration of M0 folders (FR-DATA-02/03/05).
//! * [`library_store`]: `library.json`, custom stocks and scan setups.
//! * [`proxy`]: preview proxies in the cache directory (§9.4).
//! * [`versioned`]: `schemaVersion`, migrations and atomic writes for every
//!   one of those files.
//! * [`folder`]: a scan folder's RAW files, in frame order.
//! * [`dirs`]: the app's data, config, cache and log directories.
//! * [`log`]: the log file (FR-HELP-04).
//! * [`atomic`]: temp-file-and-rename writes.
//! * [`dng`]: a minimal DNG writer for synthetic test fixtures.

pub mod atomic;
pub mod dirs;
pub mod dng;
pub mod folder;
pub mod icc;
mod ids;
pub mod image_io;
pub mod library_store;
pub mod log;
pub mod metadata;
mod migrate_v1;
mod migrate_v2;
mod migrate_v3;
pub mod proxy;
pub mod scan_store;
pub mod versioned;

pub use atomic::{write_new, Overwrite, Placed};
pub use ids::RandomIds;
pub use image_io::{
    encode_jpeg, encode_png_mask, encode_png_rgb, read_tiff16, Channels, Layout, Tiff16,
    TiffCompression,
};
pub use metadata::Embedded;
pub use scan_store::{LoadedScan, SavedScan, ScanStore};
pub use versioned::{Loaded, StoreError};
