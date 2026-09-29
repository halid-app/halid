//! `fc-cli` library: headless batch conversion and the golden-image
//! harness. The `fc-cli` binary is a thin clap front end over this.

pub mod convert;
pub mod golden;
pub mod rolldir;
pub mod steps;
pub mod synthroll;
