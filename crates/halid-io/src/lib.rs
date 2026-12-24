//! Halid's files: exports, scan and app state, proxies and the log.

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
mod migrate;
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
pub use scan_store::{Fingerprints, LoadedScan, SavedScan, ScanStore, Written};
pub use versioned::{fingerprint, Fingerprint, Loaded, StoreError};
