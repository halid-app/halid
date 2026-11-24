//! `halid-cli`: headless film negative conversion (SPEC M0) and the golden
//! harness.
//!
//! ```text
//! halid convert <roll-dir> [--film c41|bw] [--flat flat.NEF] [--steps f012:d=2,m=-1]
//!                --out <dir> [--levels roll|frame] [--space srgb|adobergb|prophoto]
//!                [--format tiff|jpeg]
//! halid probe <raw files...>
//! halid golden synth --out <dir>
//! halid golden check [--synthetic] [--manifest tests/golden/manifest.toml] [--case NAME]
//! halid golden bless --manifest tests/golden/manifest.toml [--case NAME]
//! ```

use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::Result;
use clap::{Args, Parser, Subcommand};
use halid_cli::choices::{
    BwChannel, Compression, Film, Format, IfExistsArg, Levels, PerspectiveArg, Space,
};
use halid_cli::convert::{self, BaseRegion, ConvertOptions, OutputSize};
use halid_cli::steps::{self, StepSpec};
use halid_cli::{detect_check, golden, synthlib, synthroll};
use halid_core::{ClipFractions, LabConfig, PrintCurve, StepConvention};
use halid_engine::Dirs;
use halid_state::template::Token;

#[derive(Parser)]
#[command(
    name = "halid",
    version,
    about = "Convert camera-scanned film negatives into positives"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Convert a scan folder of RAW negatives, as the app would.
    Convert(Box<ConvertArgs>),
    /// Decode RAW files and print what the decoder sees (format coverage).
    Probe { files: Vec<PathBuf> },
    /// Golden-image regression harness.
    Golden {
        #[command(subcommand)]
        command: GoldenCommand,
    },
}

/// `halid convert`: the folder, then what to change, then what to write.
#[derive(Args)]
struct ConvertArgs {
    /// Scan folder: RAW files, one frame per file.
    scan_dir: PathBuf,
    /// The variant to render and save. Default: the roll's pick if the
    /// scan is in the library, else `default`.
    #[arg(long, value_name = "ID")]
    variant: Option<String>,
    /// Save the scan's state to <scan>/.halid/ (scan.json and the variants
    /// that changed). Refused while Halid is open on the same data
    /// directory, which would write over it.
    #[arg(long, alias = "save-roll")]
    save: bool,
    /// The app data directory: the library (for the pick) and the state of
    /// read-only scan folders. Default: the app's own (`$HALID_DIR/data`
    /// when that is set).
    #[arg(long, value_name = "DIR")]
    data_dir: Option<PathBuf>,
    #[command(flatten)]
    look: LookArgs,
    #[command(flatten)]
    frames: FrameArgs,
    #[command(flatten)]
    steps: StepArgs,
    #[command(flatten)]
    export: ExportArgs,
    #[command(flatten)]
    tuning: TuningArgs,
}

/// The scan's setup and the variant's settings.
#[derive(Args)]
#[command(next_help_heading = "The scan and the variant")]
struct LookArgs {
    /// Film type. Default: the variant's (a new variant takes it from the
    /// stock, else c41).
    #[arg(long, value_enum)]
    film: Option<Film>,
    /// B&W source channel. Default: the variant's (luminance for a new
    /// one).
    #[arg(long, value_enum)]
    bw_source: Option<BwChannel>,
    /// Flat-field RAW (recommended, not required): the scan's setup's from
    /// now on.
    #[arg(long)]
    flat: Option<PathBuf>,
    /// The lens's radial distortion k1, in the scan's setup (FR-LENS-05).
    #[arg(long, allow_hyphen_values = true)]
    k1: Option<f32>,
    /// The captures are mirror images of the film (loaded emulsion side to
    /// the camera): the scan's setup says so, and every frame is flipped
    /// back (FR-GEO-03).
    #[arg(long)]
    mirrored: bool,
    /// Auto levels from the whole roll or from each frame. Default: the
    /// variant's.
    #[arg(long, value_enum)]
    levels: Option<Levels>,
    #[arg(long, help = clip_help("Low"))]
    clip_low: Option<f32>,
    #[arg(long, help = clip_help("High"))]
    clip_high: Option<f32>,
    /// Base eyedropper: the film base sampled from a region of one frame's
    /// rebate, `FRAME:x,y,w,h` in full-resolution pixels (FR-CONV-03).
    #[arg(long, value_name = "FRAME:X,Y,W,H")]
    base_region: Option<BaseRegion>,
}

/// What each frame shows.
#[derive(Args)]
#[command(next_help_heading = "Frames")]
struct FrameArgs {
    /// Lab steps, e.g. `f012:d=2,m=-1`. Repeat the flag or separate frames
    /// with `;`. `*:k=1` applies to every frame.
    #[arg(long = "steps", value_name = "FRAME:K=V,...", value_parser = |s: &str| steps::parse(s).map(Steps))]
    steps: Vec<Steps>,
    /// Place every frame's corners at `x0,y0,x1,y1` (full-resolution pixels),
    /// for frames that have none placed by hand.
    #[arg(long, value_name = "X0,Y0,X1,Y1", value_parser = parse_crop)]
    crop: Option<[f32; 4]>,
    /// Rotate a frame by quarter turns clockwise as it shows, flipped or not,
    /// e.g. `f006:-1`.
    #[arg(long, value_name = "FRAME:TURNS", value_parser = parse_turns)]
    rotate: Vec<(String, i32)>,
    /// Straighten a frame by degrees, clockwise positive as it shows, e.g.
    /// `f003:-0.8` (FR-GEO-04, ±10).
    #[arg(long, value_name = "FRAME:DEGREES", value_parser = parse_straighten)]
    straighten: Vec<(String, f32)>,
    /// Rectify every frame from its corners (`auto`) or only turn it
    /// (`off`) (FR-LENS-04). Default: each frame's.
    #[arg(long, value_enum)]
    perspective: Option<PerspectiveArg>,
}

/// One `--steps`: its frames' steps.
#[derive(Clone)]
struct Steps(Vec<StepSpec>);

/// How steps read and what they're worth: preferences in the app.
#[derive(Args)]
#[command(next_help_heading = "Steps")]
struct StepArgs {
    /// Density per D step.
    #[arg(long, default_value_t = LabConfig::default().step_density)]
    step_density: f32,
    /// Density per C/M/Y step.
    #[arg(long, default_value_t = LabConfig::default().step_color)]
    step_color: f32,
    /// Read D steps the other way round: `+D` lightens (FR-LAB-05). Applies
    /// to `--steps` and the readouts; steps are saved in the print-density
    /// convention either way.
    #[arg(long)]
    invert_density: bool,
    /// Read C/M/Y steps the other way round (FR-LAB-05), as for
    /// `--invert-density`.
    #[arg(long)]
    invert_color: bool,
}

/// The files written: the app's export settings (§6.9).
#[derive(Args)]
#[command(next_help_heading = "Export")]
struct ExportArgs {
    /// Output folder.
    #[arg(long)]
    out: PathBuf,
    #[arg(long, value_enum, default_value = "tiff")]
    format: Format,
    #[arg(long, value_enum, default_value = "srgb")]
    space: Space,
    /// JPEG quality (1–100).
    #[arg(long, default_value_t = 92)]
    quality: u8,
    /// TIFF compression.
    #[arg(long, value_enum, default_value = "deflate")]
    compression: Compression,
    /// Output size: full resolution, or a quick draft from the superpixel
    /// decode (½ or ⅓).
    #[arg(long, value_enum, default_value = "full")]
    size: OutputSize,
    /// What to do with a file that's there (FR-EXP-04): keep both (the new
    /// one gets `_2`), skip it, or replace it.
    #[arg(long, value_enum, default_value = "keep-both")]
    if_exists: IfExistsArg,
    #[arg(long, default_value = halid_core::model::DEFAULT_TEMPLATE, help = template_help())]
    template: String,
    /// Leave out the metadata (FR-EXP-07): the scanning camera's EXIF and
    /// the roll's details as XMP.
    #[arg(long)]
    no_metadata: bool,
}

/// Knobs for tuning experiments: never saved, and not in the app.
#[derive(Args)]
#[command(next_help_heading = "Tuning")]
struct TuningArgs {
    #[arg(long, help = format!("Print-curve slope γ (default {})", PrintCurve::default().gamma))]
    print_gamma: Option<f32>,
    #[arg(long, help = format!("Print-curve midpoint N₀ (default {})", PrintCurve::default().n0))]
    print_n0: Option<f32>,
    #[arg(long, help = format!("Print density range Dp_range (default {})", PrintCurve::default().dp_range))]
    print_range: Option<f32>,
    /// Pool every frame into the roll levels, outlier frames included
    /// (plain FR-LVL-01; by default outliers are left out).
    #[arg(long)]
    no_outlier_rejection: bool,
}

/// The file name template's help, its tokens the core's.
fn template_help() -> String {
    // clap reads `{n}` as a line break: a word joiner keeps it a token.
    let tokens: Vec<String> = Token::ALL
        .iter()
        .map(|t| format!("{{{}}}", t.name()).replace("{n}", "{n\u{2060}}"))
        .collect();
    format!(
        "File name template (FR-EXP-04), e.g. `{{roll}}_{{frame:02}}`: tokens {}; a width on a number, `{{frame:02}}`; `/` makes a folder. Names are lowercase with underscores",
        tokens.join(" ")
    )
}

fn clip_help(end: &str) -> String {
    let d = ClipFractions::default();
    let fraction = if end == "Low" {
        d.clip_low
    } else {
        d.clip_high
    };
    format!("{end} clip fraction for auto levels (FR-LVL-04). Default: the variant's ({fraction} = {}% for a new one)", fraction * 100.0)
}

impl From<ConvertArgs> for ConvertOptions {
    fn from(a: ConvertArgs) -> Self {
        let ConvertArgs {
            scan_dir,
            variant,
            save,
            data_dir,
            look,
            frames,
            steps,
            export,
            tuning,
        } = a;
        let mut opts = ConvertOptions::new(scan_dir, export.out);
        opts.variant = variant.as_deref().map(halid_core::model::VariantId::from);
        opts.save = save;
        opts.data_dir = data_dir.or_else(|| Dirs::user().map(|d| d.data));

        opts.film = look.film.map(Into::into);
        opts.bw_source = look.bw_source.map(Into::into);
        opts.flat = look.flat;
        opts.k1 = look.k1;
        opts.mirrored = look.mirrored;
        opts.levels = look.levels.map(Into::into);
        if look.clip_low.is_some() || look.clip_high.is_some() {
            let d = ClipFractions::default();
            opts.clip = Some(ClipFractions {
                clip_low: look.clip_low.unwrap_or(d.clip_low),
                clip_high: look.clip_high.unwrap_or(d.clip_high),
            });
        }
        opts.base_region = look.base_region;

        opts.steps = frames.steps.into_iter().flat_map(|s| s.0).collect();
        opts.crop = frames.crop;
        opts.rotate = frames.rotate;
        opts.straighten = frames.straighten;
        opts.perspective = frames.perspective.map(Into::into);

        opts.lab_config = LabConfig {
            step_density: steps.step_density,
            step_color: steps.step_color,
            ..LabConfig::default()
        };
        opts.convention = StepConvention {
            invert_density: steps.invert_density,
            invert_color: steps.invert_color,
            ..StepConvention::default()
        };

        opts.format = export.format.into();
        opts.space = export.space.into();
        opts.jpeg_quality = export.quality;
        opts.compression = export.compression.into();
        opts.size = export.size;
        opts.if_exists = export.if_exists.into();
        opts.template = export.template;
        opts.metadata = !export.no_metadata;

        if tuning.print_gamma.is_some() || tuning.print_n0.is_some() || tuning.print_range.is_some()
        {
            let d = PrintCurve::default();
            opts.print = Some(PrintCurve {
                gamma: tuning.print_gamma.unwrap_or(d.gamma),
                n0: tuning.print_n0.unwrap_or(d.n0),
                dp_range: tuning.print_range.unwrap_or(d.dp_range),
            });
        }
        opts.outlier_rejection = !tuning.no_outlier_rejection;
        opts
    }
}

/// `x0,y0,x1,y1`, with `x1 > x0` and `y1 > y0`.
fn parse_crop(s: &str) -> Result<[f32; 4], String> {
    let v: Vec<f32> = s
        .split(',')
        .map(|t| t.trim().parse::<f32>())
        .collect::<Result<_, _>>()
        .map_err(|_| "expected x0,y0,x1,y1".to_string())?;
    match v[..] {
        [x0, y0, x1, y1] if x1 > x0 && y1 > y0 => Ok([x0, y0, x1, y1]),
        _ => Err("expected x0,y0,x1,y1 with x1 > x0 and y1 > y0".into()),
    }
}

/// `FRAME:TURNS`.
fn parse_turns(s: &str) -> Result<(String, i32), String> {
    let (frame, turns) = s.split_once(':').ok_or("expected FRAME:TURNS")?;
    Ok((
        frame.to_string(),
        turns
            .trim()
            .parse()
            .map_err(|_| "TURNS must be an integer")?,
    ))
}

/// `FRAME:DEGREES`, at most 10 either way.
fn parse_straighten(s: &str) -> Result<(String, f32), String> {
    let (frame, degrees) = s.split_once(':').ok_or("expected FRAME:DEGREES")?;
    let degrees: f32 = degrees
        .trim()
        .parse()
        .map_err(|_| "DEGREES must be a number")?;
    if degrees.abs() > 10.0 {
        return Err("at most 10° either way".into());
    }
    Ok((frame.to_string(), degrees))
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

fn log(line: &str) {
    eprintln!("{line}");
}

/// The engine's log lines, on stderr with the CLI's own: what it migrated,
/// which frames the roll's levels left out, what went wrong.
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
        Command::Convert(args) => {
            let report = convert::convert(&ConvertOptions::from(*args), &log)?;
            let exported = report.frames.iter().filter(|f| f.output.is_some()).count();
            eprintln!(
                "done: {exported} of {} frames exported in {:.1}s",
                report.frames.len(),
                report.seconds
            );
            if !report.warnings.is_empty() {
                eprintln!("{} warning(s):", report.warnings.len());
                for w in &report.warnings {
                    eprintln!("  - {w}");
                }
            }
            Ok(true)
        }
        Command::Probe { files } => {
            let mut all_ok = true;
            for f in files {
                match halid_raw::probe_file(&f) {
                    Ok(i) => println!(
                        "OK   {}  {} {}  {:?} {}  {}x{}  black {:?} white {:?}  matrix {}{}",
                        f.display(),
                        i.make,
                        i.model,
                        i.sensor,
                        if i.cfa.len() > 8 { "6x6" } else { &i.cfa },
                        i.width,
                        i.height,
                        i.black_levels
                            .iter()
                            .map(|v| v.round() as i64)
                            .collect::<Vec<_>>(),
                        i.white_levels
                            .iter()
                            .map(|v| v.round() as i64)
                            .collect::<Vec<_>>(),
                        i.matrix_illuminant.as_deref().unwrap_or("none"),
                        if i.notes.is_empty() {
                            String::new()
                        } else {
                            format!("  ({})", i.notes.join("; "))
                        },
                    ),
                    Err(e) => {
                        all_ok = false;
                        println!("FAIL {}  {e}", f.display());
                    }
                }
            }
            Ok(all_ok)
        }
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
                        &|_| {},
                    )?);
                }
                if let Some(m) = manifest {
                    results.extend(golden::check_manifest(
                        &m,
                        &work.join("manifest"),
                        case.as_deref(),
                        &log,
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
                for p in golden::bless(&manifest, case.as_deref(), &log)? {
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
