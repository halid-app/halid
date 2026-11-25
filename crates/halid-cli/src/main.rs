//! `halid`: the project's developer tooling (`halid-cli`), never shipped
//! to users.
//!
//! ```text
//! halid golden synth --out <dir> [--capture]
//! halid golden library --out <dir> [--rolls 500]
//! halid golden check [--synthetic] [--manifest tests/golden/manifest.toml] [--case NAME]
//! halid golden bless --manifest tests/golden/manifest.toml [--case NAME]
//! halid golden detect [--synthetic] [--manifest <file>] [--sheet <dir>]
//! halid golden bless-detect --manifest <file> --case NAME (--frames ... | --placed <scan>)
//! ```

use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::Result;
use clap::{Parser, Subcommand};
use halid_cli::choices::Space;
use halid_cli::{detect_check, golden, synthlib, synthroll};

#[derive(Parser)]
#[command(
    name = "halid",
    version,
    about = "Halid's developer tooling: golden images, detection checks and synthetic data"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Golden-image regression harness.
    Golden {
        #[command(subcommand)]
        command: GoldenCommand,
    },
}

#[derive(Subcommand)]
enum GoldenCommand {
    /// Write synthetic negative rolls (DNG) with flats, for demos, manual
    /// runs and the real-app tests: c41-bayer (12 frames, or `--frames`),
    /// c41-xtrans (4), bw-bayer (4). With `--capture`, rolls of whole
    /// captures instead (FR-GEO-01): each frame in its holder, with the
    /// true corners and base in `truth.json`.
    Synth {
        #[arg(long)]
        out: PathBuf,
        #[arg(long, default_value_t = 3000)]
        width: usize,
        #[arg(long, default_value_t = 2000)]
        height: usize,
        /// Frames of the c41-bayer roll (36 for a whole roll), or of each
        /// capture roll.
        #[arg(long, default_value_t = 12)]
        frames: usize,
        /// Whole captures: the synthetic rolls `golden detect` checks.
        #[arg(long)]
        capture: bool,
    },
    /// Write a library of `--rolls` rolls for trying the app at scale
    /// (NFR-PERF-08): its `library.json`, scan folders and cached
    /// thumbnails. Start the app with `HALID_DIR=<out>/app`.
    Library {
        #[arg(long)]
        out: PathBuf,
        #[arg(long, default_value_t = 500)]
        rolls: usize,
    },
    /// Run golden comparisons. Exits non-zero on any failure.
    Check {
        /// Run the synthetic cases (known expected positive).
        #[arg(long)]
        synthetic: bool,
        /// Manifest of real-negative cases.
        #[arg(long)]
        manifest: Option<PathBuf>,
        /// Only this case: a synthetic roll (`c41-bayer`, `c41-xtrans`,
        /// `bw-bayer`) or a manifest's case.
        #[arg(long)]
        case: Option<String>,
        /// Work folder (default: a temporary folder).
        #[arg(long)]
        work: Option<PathBuf>,
        #[arg(long, default_value_t = 1200)]
        width: usize,
        #[arg(long, default_value_t = 800)]
        height: usize,
        #[arg(long, value_enum, default_value = "srgb")]
        space: Space,
    },
    /// Write current outputs as references. Review them first.
    Bless {
        #[arg(long)]
        manifest: PathBuf,
        #[arg(long)]
        case: Option<String>,
    },
    /// Check frame detection (FR-GEO-01) on the manifest's `[[detect]]`
    /// rolls, against the corners a person checked: how many frames it is
    /// sure of and gets right or wrong, how many it is unsure of, and how
    /// far their corners are off. Exits non-zero when a frame is sure and
    /// wrong.
    Detect {
        #[arg(long)]
        manifest: Option<PathBuf>,
        /// The synthetic capture rolls, whose truth is known.
        #[arg(long)]
        synthetic: bool,
        /// Only this roll.
        #[arg(long)]
        case: Option<String>,
        /// Draw each roll's captures with the truth (blue) and what was found
        /// (green when sure, red when not): whole in DIR/<roll>.jpg, and each
        /// frame's corners close up in DIR/<roll>-corners.jpg.
        #[arg(long, value_name = "DIR")]
        sheet: Option<PathBuf>,
        /// Write every frame's result as JSON, to compare two builds.
        #[arg(long, value_name = "FILE")]
        json: Option<PathBuf>,
        /// The corner error a right frame stays within, as a share of its
        /// short side.
        #[arg(long, default_value_t = detect_check::TOLERANCE)]
        tolerance: f32,
    },
    /// Write checked corners into a `[[detect]]` roll's truth: the frames
    /// found right on its sheet, as found (`--frames`), or the corners
    /// placed by hand in the app on a copy of the roll (`--placed`).
    BlessDetect {
        #[arg(long)]
        manifest: PathBuf,
        #[arg(long)]
        case: String,
        /// Frames whose crop is right, by file name, comma-separated, or
        /// `all`.
        #[arg(
            long,
            value_delimiter = ',',
            required_unless_present = "placed",
            conflicts_with = "placed"
        )]
        frames: Vec<String>,
        /// Frames to leave out of `--frames all`.
        #[arg(long, value_delimiter = ',', requires = "frames")]
        except: Vec<String>,
        /// A copy of the roll whose crops were put right in the app: its
        /// corners placed by hand, read from its saved state.
        #[arg(long, value_name = "SCAN")]
        placed: Option<PathBuf>,
    },
}

/// The engine's log lines, on stderr: what it migrated, which frames the
/// roll's levels left out, what went wrong.
struct Stderr;

impl log::Log for Stderr {
    fn enabled(&self, m: &log::Metadata) -> bool {
        m.level() <= log::Level::Info && m.target().starts_with("halid")
    }

    fn log(&self, r: &log::Record) {
        if self.enabled(r.metadata()) {
            match r.level() {
                log::Level::Error | log::Level::Warn => eprintln!("warning: {}", r.args()),
                _ => eprintln!("{}", r.args()),
            }
        }
    }

    fn flush(&self) {}
}

fn run() -> Result<bool> {
    let cli = Cli::parse();
    match cli.command {
        Command::Golden { command } => match command {
            GoldenCommand::Synth {
                out,
                width,
                height,
                frames,
                capture: false,
            } => {
                let rolls = synthroll::write_fixture_set(&out, width, height, frames)?;
                for (name, r) in rolls {
                    println!(
                        "{name}: {} frames in {}, flat {}",
                        r.files.len(),
                        r.roll_dir.display(),
                        r.flat.display()
                    );
                }
                Ok(true)
            }
            GoldenCommand::Synth {
                out,
                width,
                height,
                frames,
                capture: true,
            } => {
                for (name, r) in synthroll::write_capture_set(&out, width, height, frames)? {
                    println!(
                        "{name}: {} captures in {}, truth in truth.json",
                        r.frames.len(),
                        r.roll_dir.display()
                    );
                }
                Ok(true)
            }
            GoldenCommand::Library { out, rolls } => {
                let lib = synthlib::write_library(&out, rolls)?;
                println!(
                    "{} rolls, {} offline, {} frames with their thumbnails: HALID_DIR={}",
                    lib.rolls,
                    lib.offline,
                    lib.frames,
                    lib.app_dir.display()
                );
                Ok(true)
            }
            GoldenCommand::Check {
                synthetic,
                manifest,
                case,
                work,
                width,
                height,
                space,
            } => {
                let tmp;
                let work = match work {
                    Some(w) => w,
                    None => {
                        tmp = tempfile::tempdir()?;
                        tmp.path().to_path_buf()
                    }
                };
                let mut results = Vec::new();
                if synthetic || manifest.is_none() {
                    results.extend(golden::check_synthetic(
                        &work.join("synthetic"),
                        width,
                        height,
                        space.into(),
                        case.as_deref(),
                    )?);
                }
                if let Some(m) = manifest {
                    results.extend(golden::check_manifest(
                        &m,
                        &work.join("manifest"),
                        case.as_deref(),
                    )?);
                }
                if let (Some(name), true) = (&case, results.is_empty()) {
                    anyhow::bail!("--case: no case {name}");
                }
                for r in &results {
                    println!("{r}");
                }
                let failed = results.iter().filter(|r| !r.passed).count();
                println!(
                    "{} passed, {failed} failed (limits: mean ΔE2000 ≤ {}, max ≤ {})",
                    results.len() - failed,
                    golden::MEAN_LIMIT,
                    golden::MAX_LIMIT
                );
                Ok(failed == 0)
            }
            GoldenCommand::Bless { manifest, case } => {
                for p in golden::bless(&manifest, case.as_deref())? {
                    println!("wrote {}", p.display());
                }
                Ok(true)
            }
            GoldenCommand::Detect {
                manifest,
                synthetic,
                case,
                sheet,
                json,
                tolerance,
            } => {
                let tmp = tempfile::tempdir()?;
                let mut rolls = Vec::new();
                if synthetic || manifest.is_none() {
                    rolls.extend(detect_check::synthetic(tmp.path(), 1800, 1200, 3)?);
                }
                if let Some(m) = &manifest {
                    for c in detect_check::cases(m, case.as_deref())? {
                        rolls.push((c.roll, detect_check::Truth::load(&c.truth)?));
                    }
                }
                if let Some(dir) = &sheet {
                    std::fs::create_dir_all(dir)?;
                }
                let mut results = Vec::new();
                for (roll, truth) in &rolls {
                    let found = detect_check::find(roll)?;
                    let result = detect_check::score(&roll.name, &found, truth, tolerance);
                    println!("{}\n", detect_check::report(&result));
                    if let Some(dir) = &sheet {
                        let [overview, corners] = detect_check::sheets(roll, &found, truth)?;
                        std::fs::write(dir.join(format!("{}.jpg", roll.name)), overview)?;
                        std::fs::write(dir.join(format!("{}-corners.jpg", roll.name)), corners)?;
                    }
                    results.push(result);
                }
                if results.len() > 1 {
                    println!(
                        "all: {}",
                        detect_check::Summary::of(results.iter().flat_map(|r| &r.frames))
                    );
                }
                if let Some(path) = &json {
                    std::fs::write(path, serde_json::to_vec_pretty(&results)?)?;
                }
                Ok(results.iter().all(|r| r.sure_and_wrong() == 0))
            }
            GoldenCommand::BlessDetect {
                manifest,
                case,
                frames,
                except,
                placed,
            } => {
                let c = detect_check::cases(&manifest, Some(&case))?.remove(0);
                let mut truth = detect_check::Truth::load(&c.truth)?;
                let blessed: Vec<String> = match placed {
                    Some(scan) => {
                        let placed = detect_check::placed(&c.roll, &scan)?;
                        let names = placed.keys().cloned().collect();
                        truth
                            .frames
                            .extend(placed.into_iter().map(|(file, q)| (file, Some(q))));
                        names
                    }
                    None => detect_check::bless_found(
                        &detect_check::find(&c.roll)?,
                        &mut truth,
                        &frames,
                        &except,
                    )?,
                };
                truth.save(&c.truth)?;
                println!(
                    "{case}: blessed {}; {} now holds {} of its frames",
                    blessed.len(),
                    c.truth.display(),
                    truth.frames.len()
                );
                Ok(true)
            }
        },
    }
}

fn main() -> ExitCode {
    if log::set_logger(&Stderr).is_ok() {
        log::set_max_level(log::LevelFilter::Info);
    }
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("error: {e:#}");
            ExitCode::FAILURE
        }
    }
}
