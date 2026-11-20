//! The app and the CLI convert the same way (#13): on a synthetic roll, the
//! engine's analysis finds the CLI's base and roll levels, a frame rendered
//! with the app's settings has the pixels of one rendered with the CLI's,
//! and the app's export writes the CLI's files (#113, §9.5).

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use halid_cli::convert::{convert, ConvertOptions, OutputSize};
use halid_cli::synthroll::{self, SynthSpec};
use halid_core::geometry::{ScanOptics, Stage3};
use halid_core::model::{ExportFormat, Format, FrameId, VariantId, VariantLook};
use halid_core::{LabConfig, PrepareParams};
use halid_engine::analysis;
use halid_engine::previews::{render_frame, Size, View};
use halid_engine::{Dirs, Engine, Options};
use halid_state::{
    Batch, Command, Event, ImportTarget, Outcome, Reply, ScanSnapshot, SettingsChoice, ShellCommand,
};

#[test]
fn the_app_analyses_and_renders_a_roll_as_the_cli_does() {
    let d = tempfile::tempdir().unwrap();
    let roll = synthroll::write_roll(
        d.path(),
        &SynthSpec {
            vignetting: 0.0,
            ..SynthSpec::c41(4, 600, 400)
        },
    )
    .unwrap();
    // The folder carries its state: frame 1 has its black and white points
    // moved by hand (FR-ADJ-03), which both sides read.
    {
        let names: Vec<String> = roll
            .files
            .iter()
            .map(|f| f.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        let file = halid_core::model::ScanFile::new(
            halid_core::model::Scan::new("s-parity".into(), &names),
            halid_core::model::RollMeta::new("r-parity".into(), "parity"),
        );
        let mut variant = halid_core::model::Variant::new(
            halid_core::model::VariantMeta {
                id: VariantId::first(),
                name: "default".into(),
                film_type: halid_core::FilmType::C41,
                bw_source: Default::default(),
            },
            &file.scan,
        );
        variant.frame_mut(&FrameId::for_index(1)).unwrap().fine_tune =
            halid_core::model::FineTune {
                black: [0.02, 0.0, -0.03],
                white: [-0.05, 0.04, 0.0],
                linked: false,
            };
        let store = halid_io::ScanStore::new(&roll.roll_dir, None);
        store.save_scan(&file).unwrap();
        store.save_variant(&variant).unwrap();
    }

    // The CLI, at proxy size, without a flat-field (an import without a setup has none).
    let mut opts = ConvertOptions::new(&roll.roll_dir, d.path().join("out"));
    opts.size = OutputSize::Proxy;
    opts.format = ExportFormat::Jpeg;
    let report = convert(&opts, &|_| {}).unwrap();
    let cli_base = report.variant.base.rgb.unwrap();
    let cli_levels = report.roll_levels.unwrap();

    // The app: import the same folder, and wait for its analysis.
    let batches = Arc::new(Mutex::new(Vec::<Batch>::new()));
    let sink = batches.clone();
    let engine = Engine::start_with(
        Dirs::under(&d.path().join("app")),
        Options {
            workers: 2,
            ..Options::default()
        },
        move |b| sink.lock().unwrap().push(b),
    )
    .unwrap();
    let send = |c: Command| match engine.dispatch(c).unwrap().outcome {
        Outcome::Ok(r) => r,
        Outcome::Error(e) => panic!("{e:?}"),
    };
    let shell = |c: ShellCommand| match engine.dispatch(c).unwrap().outcome {
        Outcome::Ok(r) => r,
        Outcome::Error(e) => panic!("{e:?}"),
    };
    let target = ImportTarget::NewRoll {
        meta: halid_core::model::RollMeta::new("".into(), ""),
    };
    let Reply::Imported { scan, .. } = shell(ShellCommand::ImportScan {
        settings: Some(SettingsChoice::Keep),
        path: roll.roll_dir.clone(),
        target,
        setup: None,
        recipe: None,
        scan_date: None,
    }) else {
        panic!()
    };
    let analysed = || -> Option<ScanSnapshot> {
        send(Command::OpenScan {
            scan: scan.clone(),
            variant: VariantId::first(),
        });
        let b = batches.lock().unwrap();
        b.iter()
            .rev()
            .flat_map(|b| b.events.iter())
            .find_map(|e| {
                if let Event::ScanOpened { snapshot } = e {
                    Some(snapshot.as_ref().clone())
                } else {
                    None
                }
            })
            .filter(|s| s.variant.base.rgb.is_some())
    };
    let deadline = Instant::now() + Duration::from_secs(60);
    let (app, app_frame) = loop {
        if let Some(s) = analysed() {
            break (s.variant, s.frames[0].edit.clone());
        }
        assert!(Instant::now() < deadline, "the analysis didn't finish");
        std::thread::sleep(Duration::from_millis(100));
    };

    // The same base and levels: the same proxies, the same statistics.
    assert_eq!(app.base.rgb, Some(cli_base));
    assert_eq!(app.levels.roll, Some(cli_levels));

    // The same frame found on its capture (FR-GEO-01), and rendered with
    // each side's settings on the same tile proxy.
    let frame = FrameId::for_index(1);
    assert_eq!(
        app_frame.geometry.corners,
        report.variant.frames[&frame].geometry.corners
    );
    assert!(
        !app_frame.fine_tune.is_zero()
            && app_frame.fine_tune == report.variant.frames[&frame].fine_tune,
        "the frame's own points, on both sides"
    );
    // The chart fills each capture, with no edge, holder or light in view:
    // no crop on either side.
    assert_eq!(app_frame.geometry.corners, None);
    let look = VariantLook {
        film_type: app.meta.film_type,
        bw_source: app.meta.bw_source,
        base: app.base,
        levels: app.levels,
        recipe: app.recipe.clone(),
    };
    // The synthetic roll is 35mm, without a setup.
    let optics = ScanOptics {
        aspect: Format::Mm35.aspect(),
        ..Default::default()
    };
    let app_settings = look
        .conversion_settings(&app_frame, None, LabConfig::default(), optics)
        .unwrap();
    let cli_settings = report
        .variant
        .conversion_settings(&frame, None, LabConfig::default(), optics)
        .unwrap();
    let (proxy, meta) = analysis::decode(&roll.files[0], None).unwrap();
    let tile = analysis::tile(&proxy);
    let render = |s: &halid_core::ConversionSettings| {
        let prepared = tile.prepare(&PrepareParams {
            stage3: Stage3::cropped(&s.geometry, s.optics),
            base: s.base,
            film: s.film,
            bw_source: s.bw_source,
            luma: meta.luma,
        });
        render_frame(&prepared, &meta, s, 1).rgb
    };
    assert_eq!(app_settings, cli_settings);
    assert_eq!(render(&app_settings), render(&cli_settings));

    // And the app served it.
    let tile = engine.previews().frame(
        &(scan.clone(), VariantId::first(), frame),
        Size::Tile,
        0,
        None,
        View::Final,
        Duration::from_secs(30),
    );
    assert!(tile.is_some_and(|png| png.starts_with(b"\x89PNG")));

    // The app's export and the CLI's files: full resolution, 16-bit, in
    // the app's default space, the same samples.
    let mut full = ConvertOptions::new(&roll.roll_dir, d.path().join("cli-full"));
    full.space = halid_core::OutputSpace::AdobeRgb;
    convert(&full, &|_| {}).unwrap();
    let Reply::ExportStarted { job } = send(Command::Export {
        scan,
        variant: VariantId::first(),
        offer: halid_state::export::ExportOffer::All,
    }) else {
        panic!()
    };
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        let done = batches.lock().unwrap().iter().flat_map(|b| &b.events).any(|e| {
            matches!(e, Event::Exports { jobs } if jobs.iter().any(|j| j.job == job && j.state == halid_state::jobs::JobState::Done))
        });
        if done {
            break;
        }
        assert!(Instant::now() < deadline, "the export didn't finish");
        std::thread::sleep(Duration::from_millis(50));
    }
    for name in [
        "dsc_0001.tif",
        "dsc_0002.tif",
        "dsc_0003.tif",
        "dsc_0004.tif",
    ] {
        let app = halid_io::read_tiff16(&roll.roll_dir.join("export").join(name)).unwrap();
        let cli = halid_io::read_tiff16(&d.path().join("cli-full").join(name)).unwrap();
        assert_eq!(app.layout, cli.layout, "{name}");
        assert!(
            app.samples == cli.samples,
            "{name}: the app's export differs from the CLI's"
        );
        assert_eq!(app.icc, cli.icc);
    }
}

/// The same on a real roll (#119): the folder `FC_PARITY_ROLL` names, only
/// read (its RAW files are copied), exported whole by the app and by the
/// CLI, gives the same samples. Skipped without it.
///
/// ```text
/// FC_PARITY_ROLL=~/Documents/fotos cargo test --release -p halid-cli --test app_parity real_roll
/// ```
#[test]
fn a_real_roll_exports_from_the_app_as_from_the_cli() {
    let Some(source) = std::env::var_os("FC_PARITY_ROLL") else {
        eprintln!("FC_PARITY_ROLL isn't set: skipped");
        return;
    };
    let d = tempfile::tempdir().unwrap();
    let roll = d.path().join("roll");
    std::fs::create_dir_all(&roll).unwrap();
    for f in halid_io::folder::list_raw_files(std::path::Path::new(&source), None).unwrap() {
        std::fs::copy(&f, roll.join(f.file_name().unwrap())).unwrap();
    }

    // The CLI first: its analysis is its own, it writes nothing into the folder.
    let mut cli = ConvertOptions::new(&roll, d.path().join("cli"));
    cli.space = halid_core::OutputSpace::AdobeRgb;
    convert(&cli, &|_| {}).unwrap();

    // The app: imported, analysed, every frame exported.
    let batches = Arc::new(Mutex::new(Vec::<Batch>::new()));
    let sink = batches.clone();
    let engine = Engine::start_with(
        Dirs::under(&d.path().join("app")),
        Options {
            workers: 2,
            ..Options::default()
        },
        move |b| sink.lock().unwrap().push(b),
    )
    .unwrap();
    let shell = |c: ShellCommand| match engine.dispatch(c).unwrap().outcome {
        Outcome::Ok(r) => r,
        Outcome::Error(e) => panic!("{e:?}"),
    };
    let target = ImportTarget::NewRoll {
        meta: halid_core::model::RollMeta::new("".into(), ""),
    };
    let Reply::Imported { scan, .. } = shell(ShellCommand::ImportScan {
        settings: Some(SettingsChoice::Keep),
        path: roll.clone(),
        target,
        setup: None,
        recipe: None,
        scan_date: None,
    }) else {
        panic!()
    };
    let deadline = Instant::now() + Duration::from_secs(300);
    let job = loop {
        let export = Command::Export {
            scan: scan.clone(),
            variant: VariantId::first(),
            offer: halid_state::export::ExportOffer::All,
        };
        match engine.dispatch(export).unwrap().outcome {
            Outcome::Ok(Reply::ExportStarted { job }) => break job,
            // Not analysed yet: the export waits for it.
            Outcome::Error(halid_state::CommandError::ExportBlocked { .. }) => {}
            other => panic!("{other:?}"),
        }
        assert!(Instant::now() < deadline, "the roll was never analysed");
        std::thread::sleep(Duration::from_millis(200));
    };
    loop {
        let done = batches.lock().unwrap().iter().flat_map(|b| &b.events).any(|e| {
            matches!(e, Event::Exports { jobs } if jobs.iter().any(|j| j.job == job && j.state == halid_state::jobs::JobState::Done))
        });
        if done {
            break;
        }
        assert!(Instant::now() < deadline, "the export didn't finish");
        std::thread::sleep(Duration::from_millis(100));
    }
    let names: Vec<String> = std::fs::read_dir(d.path().join("cli"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert!(!names.is_empty());
    for name in &names {
        let app = halid_io::read_tiff16(&roll.join("export").join(name)).unwrap();
        let cli = halid_io::read_tiff16(&d.path().join("cli").join(name)).unwrap();
        assert_eq!(app.layout, cli.layout, "{name}");
        assert!(
            app.samples == cli.samples,
            "{name}: the app's export differs from the CLI's"
        );
        assert_eq!(app.icc, cli.icc);
    }
    eprintln!("{} frames: the app's files are the CLI's", names.len());
}
