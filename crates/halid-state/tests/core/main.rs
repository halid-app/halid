//! The core end to end, through [`Core::handle`] as a backend drives it.

use std::sync::atomic::{AtomicU32, Ordering};

use halid_core::edges::{CornersFit, CornersHold, Edges};
use halid_core::geometry::{CornerOrigin, Corners, Crop, CropHold};
use halid_core::model::BaseMode;
use halid_core::model::{
    stock::catalog, CountingIds, FilmType, Format, FrameEdit, FrameId, FrameState, LibraryFile,
    Pick, Process, RollEntry, RollId, RollMeta, Scan, ScanEntry, ScanFile, ScanId, ScanSetup,
    ShotDates, SkipBy, Stock, Variant, VariantId, VariantMeta,
};
use halid_core::synth::SplitMix64;
use halid_core::{Geometry, LabControl, LabCorrection, Levels};
use halid_state::template::{TemplateProblem, Token};
use halid_state::*;

mod analysis;
mod edit;
mod elsewhere;
mod export;
mod find;
mod import;
mod ipc;
mod library;
mod presets;
mod recipes;
mod relink;
mod setups;
mod variants;

const ROLL: &str = "r-000000000aaa";
const SCAN: &str = "s-000000000bbb";

fn stock(id: &str) -> Stock {
    catalog().iter().find(|c| c.id == id).unwrap().stock()
}

fn meta() -> RollMeta {
    let mut m = RollMeta::new(ROLL.into(), "Portra 400 · Aug 2026");
    m.stock = Some(stock("kodak-portra-400"));
    m.shot = ShotDates {
        start: Some("2026-08-12".parse().unwrap()),
        end: None,
    };
    m
}

fn scan_file(frames: u32) -> ScanFile {
    let files: Vec<String> = (1..=frames).map(|i| format!("DSC_{i:04}.NEF")).collect();
    ScanFile::new(Scan::new(SCAN.into(), &files), meta())
}

fn variant(id: &str, file: &ScanFile) -> Variant {
    Variant::new(
        VariantMeta {
            id: id.into(),
            name: id.into(),
            film_type: FilmType::C41,
            bw_source: Default::default(),
        },
        &file.scan,
    )
}

/// RAW files a folder holds, by name, each of its own size.
fn raws<S: AsRef<str>>(names: impl IntoIterator<Item = S>) -> Vec<RawFile> {
    names
        .into_iter()
        .enumerate()
        .map(|(i, n)| RawFile {
            name: n.as_ref().into(),
            identity: RawIdentity {
                size: 1000 + i as u64,
                captured: None,
            },
        })
        .collect()
}

/// A folder carrying `existing`, its RAW files there, as the person keeps it (FR-IMP-09).
fn carrying(path: &str, target: ImportTarget, mut existing: ExistingScan) -> Input {
    let files = present(&existing.file);
    for (frame, file) in existing.file.scan.frames.iter_mut().zip(&files) {
        frame.identity = Some(file.identity);
    }
    let Input::Fact(Fact::Import(mut f)) = folder(path, target, 0, Some(existing)) else {
        unreachable!()
    };
    f.files = files;
    Input::Fact(Fact::Import(f))
}

fn present(file: &ScanFile) -> Vec<RawFile> {
    raws(file.scan.frames.iter().map(|f| f.file.as_str()))
}

/// A core with one roll of `frames` frames, loaded, its `default` variant open.
fn opened(frames: u32) -> Core {
    opened_with(frames, |_| {})
}

/// A core with one roll in its library, its scan's files not read yet.
fn unloaded() -> Core {
    unloaded_with(Init::default())
}

/// [`unloaded`], starting from the rest of `init`: its recipes, say.
fn unloaded_with(init: Init) -> Core {
    Core::new(
        Init {
            library: LibraryFile::new(vec![RollEntry {
                meta: meta(),
                scans: vec![ScanEntry {
                    id: SCAN.into(),
                    path: "/scans/portra".into(),
                    summary: None,
                }],
                pick: Some(Pick {
                    scan: SCAN.into(),
                    variant: VariantId::first(),
                }),
            }]),
            ..init
        },
        Box::new(CountingIds::default()),
    )
}

fn opened_with(frames: u32, edit: impl FnOnce(&mut Variant)) -> Core {
    opening_with(frames, edit).0
}

/// [`opened`], and the revision of the analysis opening it asked for.
fn opening(frames: u32) -> (Core, u64) {
    opening_with(frames, |_| {})
}

fn opening_with(frames: u32, edit: impl FnOnce(&mut Variant)) -> (Core, u64) {
    opening_in(unloaded(), frames, edit)
}

/// [`opening_with`], in `core`.
fn opening_in(mut core: Core, frames: u32, edit: impl FnOnce(&mut Variant)) -> (Core, u64) {
    let file = scan_file(frames);
    let mut v = variant("default", &file);
    edit(&mut v);
    ok(core.handle(Input::Fact(Fact::ScanLoaded {
        kept_at: None,
        scan: SCAN.into(),
        files: present(&file),
        file: Box::new(file),
        variants: vec![v],
        stamps: Stamps::default(),
    })));
    let out = ok(command(
        &mut core,
        Command::OpenScan {
            scan: SCAN.into(),
            variant: VariantId::first(),
        },
    ));
    (core, analysis(&out))
}

fn analysis(out: &Output) -> u64 {
    out.effects
        .iter()
        .find_map(|e| {
            if let Effect::Analyse { rev, .. } = e {
                Some(*rev)
            } else {
                None
            }
        })
        .expect("an analysis")
}

/// As a shell sends it: what it waits for answered, folders there, destinations writable.
fn command(core: &mut Core, c: Command) -> Output {
    let out = core.handle(Input::Command(c));
    answer_first(core, out, true)
}

fn answer_first(core: &mut Core, mut out: Output, writable: bool) -> Output {
    while out.response.outcome == Outcome::Ok(Reply::Pending) {
        let answers: Vec<Fact> = out
            .effects
            .iter()
            .filter_map(|e| match e {
                Effect::LookFor { .. } => Some(Fact::LookedFor { gone: Vec::new() }),
                Effect::CheckDestination { folder, .. } => Some(Fact::DestinationChecked {
                    folder: folder.clone(),
                    writable,
                    existing: Vec::new(),
                }),
                Effect::SaveAll => Some(Fact::SavedAll),
                _ => None,
            })
            .collect();
        if answers.is_empty() {
            break;
        }
        for answer in answers {
            out = core.handle(Input::Fact(answer));
        }
    }
    out
}

fn ok(out: Output) -> Output {
    assert!(
        matches!(out.response.outcome, Outcome::Ok(_)),
        "{:?}",
        out.response.outcome
    );
    out
}

fn err(out: &Output) -> &CommandError {
    match &out.response.outcome {
        Outcome::Error(e) => e,
        other => panic!("expected an error, got {other:?}"),
    }
}

fn act(core: &mut Core, frame: u32, action: Action) -> Output {
    command(
        core,
        Command::ApplyAction {
            frame: FrameId::for_index(frame),
            action,
            moves_to: None,
        },
    )
}

fn step(control: LabControl, up: bool) -> Action {
    Action::Step {
        control,
        direction: if up {
            Direction::Increase
        } else {
            Direction::Decrease
        },
        coarse: false,
        run: None,
    }
}

fn frames(core: &mut Core) -> Vec<FrameEdit> {
    let out = command(core, Command::Snapshot);
    out.batch
        .events
        .into_iter()
        .find_map(|e| match e {
            Event::ScanOpened { snapshot } => {
                Some(snapshot.frames.into_iter().map(|f| f.edit).collect())
            }
            _ => None,
        })
        .expect("a scan is open")
}

fn changed_frames(out: &Output) -> Vec<FrameView> {
    out.batch
        .events
        .iter()
        .filter_map(|e| {
            if let Event::FramesChanged { frames } = e {
                Some(frames.clone())
            } else {
                None
            }
        })
        .flatten()
        .collect()
}

/// What `pick` takes from the first event it takes anything from.
fn event_of<'a, T>(out: &'a Output, pick: impl FnMut(&'a Event) -> Option<T>) -> Option<T> {
    out.batch.events.iter().find_map(pick)
}

fn writes(out: &Output) -> Vec<DocRef> {
    out.effects
        .iter()
        .filter_map(|e| {
            if let Effect::Write { doc } = e {
                Some(doc.clone())
            } else {
                None
            }
        })
        .collect()
}

/// What `out` saves, as the shell writes it: the core's content now.
fn written(core: &Core, out: &Output) -> Vec<Doc> {
    writes(out)
        .iter()
        .filter_map(|d| core.document(d))
        .collect()
}

fn library(core: &mut Core) -> Vec<RollEntry> {
    let out = command(core, Command::Snapshot);
    out.batch
        .events
        .into_iter()
        .find_map(|e| {
            if let Event::Library { rolls, .. } = e {
                Some(rolls)
            } else {
                None
            }
        })
        .unwrap()
}

fn control(control: Control, op: Op) -> Action {
    Action::Control {
        control,
        op,
        run: None,
    }
}

fn nudge(up: bool) -> Op {
    Op::Nudge {
        direction: if up {
            Direction::Increase
        } else {
            Direction::Decrease
        },
        coarse: false,
    }
}

fn cycle(up: bool) -> Op {
    Op::Cycle {
        direction: if up {
            Direction::Increase
        } else {
            Direction::Decrease
        },
    }
}

fn variant_view(core: &mut Core) -> VariantView {
    let out = command(core, Command::Snapshot);
    out.batch
        .events
        .into_iter()
        .find_map(|e| {
            if let Event::ScanOpened { snapshot } = e {
                Some(snapshot.variant)
            } else {
                None
            }
        })
        .expect("a scan is open")
}

fn created(out: &Output) -> VariantId {
    match &out.response.outcome {
        Outcome::Ok(Reply::VariantCreated { variant }) => variant.clone(),
        other => panic!("{other:?}"),
    }
}

fn folder(path: &str, target: ImportTarget, files: u32, existing: Option<ExistingScan>) -> Input {
    folder_with(path, target, files, saved(existing))
}

/// The flat-field file of the setup the folders to import come with.
const FLAT: &str = "/flats/flat.NEF";

/// Found before being read: the work that waited on them goes out.
fn flats_found(core: &mut Core, flats: &[&str]) -> Output {
    ok(core.handle(Input::Fact(Fact::FlatsChecked {
        flats: flats
            .iter()
            .map(|&f| FlatCheck {
                flat: f.into(),
                state: FlatState::Found,
            })
            .collect(),
    })))
}

/// One carrying its state is kept, as the person would choose when asked (FR-IMP-09).
fn folder_with(path: &str, target: ImportTarget, files: u32, state: FolderState) -> Input {
    let settings = matches!(state, FolderState::Saved { .. }).then_some(SettingsChoice::Keep);
    Input::Fact(Fact::Import(Box::new(FolderImport {
        path: path.into(),
        files: raws((1..=files).map(|i| format!("IMG_{i:04}.CR3"))),
        target,
        setup: Some(draft("Macro 100 · LED panel", Some(FLAT))),
        recipe: None,
        scan_date: Some("2026-09-22".parse().unwrap()),
        state,
        settings,
        aside: None,
        upside_down: false,
    })))
}

fn saved(existing: Option<ExistingScan>) -> FolderState {
    existing.map_or(FolderState::Fresh, |scan| FolderState::Saved {
        scan: Box::new(scan),
    })
}

/// A `scan.json` a newer build wrote.
fn newer() -> StateProblem {
    StateProblem::Newer {
        file: "/old/gold/.halid/scan.json".into(),
        found: 9,
        supported: 4,
    }
}

fn draft(name: &str, flat: Option<&str>) -> SetupDraft {
    SetupDraft {
        name: name.into(),
        flat: flat.map(Into::into),
        mirrored: None,
    }
}

fn import(core: &mut Core, target: ImportTarget, files: u32) -> Output {
    core.handle(folder("/scans/new", target, files, None))
}

/// The scan setups' names, the last used first.
fn setups(core: &mut Core) -> Vec<String> {
    let out = command(core, Command::Snapshot);
    event_of(&out, |e| {
        if let Event::Library { setups, .. } = e {
            Some(setups.iter().map(|s| s.setup.name.clone()).collect())
        } else {
            None
        }
    })
    .unwrap()
}

fn import_with(core: &mut Core, setup: Option<SetupDraft>) -> Output {
    let Input::Fact(Fact::Import(mut f)) = folder(
        "/scans/new",
        ImportTarget::ExistingRoll { roll: ROLL.into() },
        2,
        None,
    ) else {
        unreachable!()
    };
    f.setup = setup;
    static IMPORTS: AtomicU32 = AtomicU32::new(0);
    f.path = format!("/scans/{}", IMPORTS.fetch_add(1, Ordering::Relaxed)).into();
    ok(core.handle(Input::Fact(Fact::Import(f))))
}

fn corners(x: f32, origin: CornerOrigin) -> Corners {
    Corners {
        points: [[x, 10.0], [500.0, 10.0], [500.0, 300.0], [x, 300.0]],
        origin,
    }
}

/// Where the `default` variant's analysis at `rev` found a frame.
fn detected(core: &mut Core, rev: u64, frame: u32, corners: Corners) -> Output {
    detected_with(core, rev, frame, corners, Default::default())
}

fn detected_with(core: &mut Core, rev: u64, frame: u32, corners: Corners, edges: Edges) -> Output {
    ok(core.handle(Input::Fact(Fact::FrameDetected {
        scan: SCAN.into(),
        variant: VariantId::first(),
        rev,
        frame: FrameId::for_index(frame),
        corners: Some(corners),
        edges,
        base_clips: false,
    })))
}

fn frame_views(core: &mut Core) -> Vec<FrameView> {
    let out = command(core, Command::Snapshot);
    out.batch
        .events
        .into_iter()
        .find_map(|e| {
            if let Event::ScanOpened { snapshot } = e {
                Some(snapshot.frames)
            } else {
                None
            }
        })
        .expect("a scan is open")
}

fn stats(ev: f32) -> RenderStats {
    RenderStats {
        histogram: vec![vec![1.0, 2.0], vec![1.0, 2.0], vec![1.0, 2.0]],
        clip_low: 0.0,
        clip_high: 0.01,
        ev,
        levels: None,
        points: None,
        density: Vec::new(),
    }
}

/// [`opened`], every frame converted, as accepting one waits for (§5.3).
fn converted(frames: u32) -> Core {
    let mut core = opened(frames);
    convert(&mut core);
    core
}

/// The open scan's frames rendered at their revisions, as the shell answers the open.
fn convert(core: &mut Core) {
    for f in frame_views(core) {
        ok(core.handle(Input::Fact(Fact::Rendered {
            scan: SCAN.into(),
            variant: VariantId::first(),
            frame: f.id,
            rev: f.rev,
            stats: stats(0.0),
            capture: [6000, 4000],
        })));
    }
}

/// What `stats` says near middle grey: nothing to try.
fn balanced() -> verdict::Verdict {
    verdict::Verdict {
        tone: verdict::Tone::Balanced,
        clips_low: false,
        clips_high: false,
        remedies: Vec::new(),
    }
}

/// Each frame's own flip on top of the scan's mirror (FR-GEO-03).
fn shown_flipped(core: &mut Core) -> Vec<bool> {
    let out = command(core, Command::Snapshot);
    let snapshot = event_of(&out, |e| {
        if let Event::ScanOpened { snapshot } = e {
            Some(snapshot.clone())
        } else {
            None
        }
    })
    .expect("a scan is open");
    let mirrored = snapshot.scan.setup.as_ref().is_some_and(|s| s.mirrored);
    snapshot
        .frames
        .iter()
        .map(|f| f.edit.geometry.flipped(mirrored))
        .collect()
}

fn renders(out: &Output) -> Vec<&RenderFrame> {
    out.effects
        .iter()
        .filter_map(|e| {
            if let Effect::Render { frames, .. } = e {
                Some(frames)
            } else {
                None
            }
        })
        .flatten()
        .collect()
}

/// A roll whose variant has been analysed: its base and roll levels known.
fn analysed(frames: u32) -> Core {
    opened_with(frames, |v| {
        v.base.rgb = Some([0.8, 0.5, 0.3]);
        v.levels.roll = Some(Levels {
            lo: [0.0; 3],
            hi: [1.2; 3],
        });
    })
}
