//! `halid-cli`: the project's developer tooling, not shipped to users: the
//! golden-image harness (§12), the frame detection checks, the synthetic
//! rolls and libraries the tests and the real-app tests are made from, and
//! the export benchmark. The `halid` binary is a thin clap front end over
//! this.

pub mod choices;
pub mod detect_check;
pub mod golden;
pub mod headless;
pub mod steps;
pub mod synthlib;
pub mod synthroll;
