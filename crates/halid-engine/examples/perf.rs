//! M1's performance targets (§11), measured on the engine with real
//! RAW files: a roll of copies of one RAW file, 36 unless `frames` says
//! otherwise (3 or more).
//!
//! ```text
//! cargo run --release -p halid-engine --example perf -- <RAW file> [frames]
//! ```
//!
//! It times, from a cold preview cache:
//! - the folder summary (each file's metadata and embedded thumbnail, the
//!   thumbnails the folder step shows);
//! - the 36 embedded previews the import shows at once (NFR-PERF-04);
//! - the import: every frame read, the roll analysed and every tile
//!   rendered (NFR-PERF-04);
//! - 300 correction keypresses: from the command to the new tile's JPEG,
//!   and to the detail's (NFR-PERF-01, -02);
//! - every other kind of change in Edit, 40 of each, to the detail's JPEG
//!   (NFR-PERF-02): a level lock, the fine-tune, a crop commit, straighten,
//!   perspective and a paste;
//! - the next strip's tiles (NFR-PERF-03).
//!
//! The webview's decode and paint come on top: the app's probe measures
//! those end to end.

mod common;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::{ms, pct, rendered, roll, Seen};
use halid_core::model::{FrameId, RollMeta, VariantId};
use halid_core::LabControl;
use halid_engine::{Dirs, Engine, Size, View};
use halid_state::controls::{Control, Op};
use halid_state::*;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let raw = PathBuf::from(args.get(1).expect("usage: perf <RAW file> [frames]"));
    let n: u32 = args
        .get(2)
        .map_or(36, |a| a.parse().expect("a number of frames"));
    assert!(
        n >= 3,
        "at least 3 frames: Edit's frame and one on each side to paste from"
    );
    let tmp = tempfile::tempdir().unwrap();
    let folder = roll(&raw, &tmp.path().join("roll"), n);

    let events: Arc<Mutex<Seen>> = Arc::default();
    let sink = events.clone();
    let engine = Engine::start(Dirs::under(&tmp.path().join("app")), move |b| {
        let now = Instant::now();
        sink.lock()
            .unwrap()
            .extend(b.events.into_iter().map(|e| (now, e)));
    })
    .unwrap();
    let send = |c: Command| match engine.dispatch(c).unwrap().outcome {
        Outcome::Ok(r) => r,
        Outcome::Error(e) => panic!("{e:?}"),
    };
    let shell = |c: ShellCommand| match engine.dispatch(c).unwrap().outcome {
        Outcome::Ok(r) => r,
        Outcome::Error(e) => panic!("{e:?}"),
    };
    let wait = |what: &str, done: &dyn Fn(&Seen) -> bool| {
        let until = Instant::now() + Duration::from_secs(120);
        while !done(&events.lock().unwrap()) {
            assert!(Instant::now() < until, "timed out waiting for {what}");
            std::thread::sleep(Duration::from_millis(1));
        }
    };

    println!(
        "{} frames of {} ({} MB each)",
        n,
        raw.display(),
        std::fs::metadata(&raw).unwrap().len() / 1_000_000
    );

    // Its files are read in the background: timed to its listing.
    let t = Instant::now();
    shell(ShellCommand::ScanFolder {
        path: folder.clone(),
    });
    let listed = |seen: &Seen| {
        seen.iter().find_map(|(at, e)| {
            matches!(e, Event::FolderListed { listing: Some(_) }).then_some(*at)
        })
    };
    wait("the folder's listing", &|seen| listed(seen).is_some());
    let elapsed = listed(&events.lock().unwrap()).unwrap() - t;
    let Some(Event::FolderListed {
        listing: Some(listing),
    }) = events
        .lock()
        .unwrap()
        .iter()
        .map(|(_, e)| e)
        .find(|e| matches!(e, Event::FolderListed { listing: Some(_) }))
        .cloned()
    else {
        unreachable!()
    };
    let thumbnails = listing
        .files
        .iter()
        .filter(|f| engine.previews().listed(&folder, f).is_some())
        .count();
    println!(
        "folder summary              {:>8.0} ms  ({} files, {thumbnails} thumbnails, camera {:?})",
        ms(elapsed),
        listing.files.len(),
        listing.camera
    );

    let t0 = Instant::now();
    let target = ImportTarget::NewRoll {
        meta: RollMeta::new("".into(), ""),
    };
    let Reply::Imported { scan, .. } = shell(ShellCommand::ImportScan {
        settings: None,
        path: folder.clone(),
        target,
        setup: None,
        recipe: None,
        scan_date: None,
    }) else {
        panic!()
    };
    let frames: Vec<FrameId> = (1..=n).map(FrameId::for_index).collect();
    // The import's grid asks for every embedded preview at once, a thread each.
    let previews = engine.previews();
    let skip = std::env::var_os("FC_PERF_NO_EMBEDDED").is_some();
    let embedded: Vec<_> = frames
        .iter()
        .filter(|_| !skip)
        .map(|f| {
            let (p, s, f) = (previews.clone(), scan.clone(), f.clone());
            std::thread::spawn(move || p.embedded(&s, &f, Duration::from_secs(5)).is_some())
        })
        .collect();
    let shown = embedded
        .into_iter()
        .map(|h| h.join().unwrap_or(false))
        .filter(|&ok| ok)
        .count();
    println!(
        "embedded previews           {:>8.0} ms  ({shown} of {n} have one)",
        ms(t0.elapsed())
    );
    wait("the frames read", &|ev| {
        ev.iter()
            .any(|(_, e)| matches!(e, Event::ImportProgress { read, total, .. } if read == total))
    });
    println!("frames read                 {:>8.0} ms", ms(t0.elapsed()));
    wait("the frames found", &|ev| {
        ev.iter().any(|(_, e)| matches!(e, Event::ImportProgress { detected, total, .. } if detected == total))
    });
    println!("frames found on captures    {:>8.0} ms", ms(t0.elapsed()));
    send(Command::OpenScan {
        scan: scan.clone(),
        variant: VariantId::first(),
    });
    wait("every tile", &|ev| rendered(ev, &frames) == frames.len());
    println!("import, analysis and tiles  {:>8.0} ms", ms(t0.elapsed()));

    // Edit's frame: frame 7, the next strip's first, or the last but one on a
    // shorter roll, so it has a frame on each side to paste from.
    let edited = 7.min(n - 1);
    let frame = FrameId::for_index(edited);
    // Keypresses on it, alternating up and down so the steps stay in range.
    let key = (scan.clone(), VariantId::first(), frame.clone());
    let mut tile = Vec::new();
    let mut detail = Vec::new();
    for i in 0..300 {
        let direction = if i % 2 == 0 {
            Direction::Increase
        } else {
            Direction::Decrease
        };
        let t = Instant::now();
        events.lock().unwrap().clear();
        send(Command::ApplyAction {
            frame: frame.clone(),
            action: Action::Step {
                control: LabControl::D,
                direction,
                coarse: false,
                run: false,
            },
        });
        let rev = events
            .lock()
            .unwrap()
            .iter()
            .find_map(|(_, e)| {
                if let Event::FramesChanged { frames } = e {
                    frames.first().map(|f| f.rev)
                } else {
                    None
                }
            })
            .expect("the step changed the frame");
        previews
            .frame(
                &key,
                Size::Tile,
                rev,
                None,
                View::Final,
                Duration::from_secs(5),
            )
            .expect("its tile");
        tile.push(ms(t.elapsed()));
        previews
            .frame(
                &key,
                Size::Detail,
                rev,
                None,
                View::Final,
                Duration::from_secs(5),
            )
            .expect("its detail");
        detail.push(ms(t.elapsed()));
    }
    println!(
        "keypress → tile JPEG        p50 {:>5.1} ms  p95 {:>5.1} ms  max {:>5.1} ms",
        pct(&tile, 50.0),
        pct(&tile, 95.0),
        pct(&tile, 100.0)
    );
    println!(
        "keypress → detail JPEG      p50 {:>5.1} ms  p95 {:>5.1} ms  max {:>5.1} ms",
        pct(&detail, 50.0),
        pct(&detail, 95.0),
        pct(&detail, 100.0)
    );

    // Every other kind of change in Edit, each to its frame's detail (NFR-PERF-02).
    let to_detail = |command: Command| {
        let t = Instant::now();
        events.lock().unwrap().clear();
        send(command);
        let rev = events
            .lock()
            .unwrap()
            .iter()
            .find_map(|(_, e)| {
                if let Event::FramesChanged { frames } = e {
                    frames.iter().find(|f| f.id == frame).map(|f| f.rev)
                } else {
                    None
                }
            })
            .expect("the change reached Edit's frame");
        previews
            .frame(
                &key,
                Size::Detail,
                rev,
                None,
                View::Final,
                Duration::from_secs(10),
            )
            .expect("its detail");
        ms(t.elapsed())
    };
    let act = |action: Action| Command::ApplyAction {
        frame: frame.clone(),
        action,
    };
    let control = |control: Control, up: bool| {
        act(Action::Control {
            control,
            op: Op::Nudge {
                direction: if up {
                    Direction::Increase
                } else {
                    Direction::Decrease
                },
                coarse: false,
            },
            drag: false,
        })
    };
    // Its neighbours to paste from: one lighter, one darker.
    let (lighter, darker) = (
        FrameId::for_index(edited - 1),
        FrameId::for_index(edited + 1),
    );
    for (f, direction) in [
        (&lighter, Direction::Increase),
        (&darker, Direction::Decrease),
    ] {
        send(Command::ApplyAction {
            frame: f.clone(),
            action: Action::Step {
                control: LabControl::D,
                direction,
                coarse: true,
                run: false,
            },
        });
    }
    let crop = |i: usize| halid_core::geometry::Crop {
        x: 0.05 + 0.002 * (i % 2) as f32,
        y: 0.05,
        w: 0.8,
        h: 0.8,
    };
    let kinds: [(&str, Change); 6] = [
        ("level lock", &|_| vec![control(Control::Levels, true)]),
        ("fine-tune", &|i| vec![control(Control::BlackR, i % 2 == 0)]),
        ("crop commit", &|i| {
            vec![act(Action::SetCrop { crop: crop(i) })]
        }),
        ("straighten", &|i| {
            vec![control(Control::Straighten, i % 2 == 0)]
        }),
        ("perspective", &|i| {
            vec![control(Control::Perspective, i % 2 == 0)]
        }),
        ("paste", &|i| {
            vec![
                Command::CopySettings {
                    frame: if i % 2 == 0 {
                        lighter.clone()
                    } else {
                        darker.clone()
                    },
                },
                Command::Paste {
                    frames: vec![frame.clone()],
                    groups: None,
                },
            ]
        }),
    ];
    for (name, commands) in kinds {
        let times: Vec<f64> = (0..40)
            .map(|i| {
                let mut cs = commands(i);
                let last = cs.pop().expect("a change");
                for c in cs {
                    send(c);
                }
                to_detail(last)
            })
            .collect();
        println!(
            "{:<27} p50 {:>5.1} ms  p95 {:>5.1} ms  max {:>5.1} ms",
            format!("{name} → detail JPEG"),
            pct(&times, 50.0),
            pct(&times, 95.0),
            pct(&times, 100.0)
        );
    }

    // The next strip's tiles, rendered at open: served from memory. A roll
    // of 6 frames or fewer has no next strip.
    let next: Vec<&FrameId> = frames.iter().skip(6).take(6).collect();
    let t = Instant::now();
    for f in &next {
        let k = (scan.clone(), VariantId::first(), (*f).clone());
        previews
            .frame(&k, Size::Tile, 0, None, View::Final, Duration::from_secs(5))
            .expect("a tile");
    }
    let tiles = if next.len() == 1 { "tile" } else { "tiles" };
    println!(
        "{:<28}{:>8.1} ms",
        format!("next strip's {} {tiles}", next.len()),
        ms(t.elapsed())
    );
    engine.shutdown();
}

/// A kind of change in Edit: the commands for its `i`th time, the last one the change.
type Change<'a> = &'a dyn Fn(usize) -> Vec<Command>;
