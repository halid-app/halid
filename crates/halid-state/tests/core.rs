//! The core end to end, through [`Core::handle`] as a backend drives it:
//! the rules, and the events and effects that come out of them.

use halid_core::model::{
    stock::catalog, CountingIds, FilmType, FrameEdit, FrameId, FrameState, LibraryFile, Pick, Process, RollEntry, RollId, RollMeta, Scan, ScanEntry,
    ScanFile, ScanId, ScanSetup, ShotDates, Stock, Variant, VariantId, VariantMeta,
};
use halid_core::geometry::{CornerOrigin, Corners, Crop, CropHold};
use halid_core::model::BaseMode;
use halid_core::synth::SplitMix64;
use halid_core::{Geometry, LabControl, LabCorrection, Levels};
use halid_state::template::{TemplateProblem, Token};
use halid_state::*;

// ---- fixtures ----------------------------------------------------------------

const ROLL: &str = "r-000000000aaa";
const SCAN: &str = "s-000000000bbb";

fn stock(id: &str) -> Stock {
    catalog().iter().find(|c| c.id == id).unwrap().stock()
}

fn meta() -> RollMeta {
    let mut m = RollMeta::new(ROLL.into(), "Portra 400 · Aug 2026");
    m.stock = Some(stock("kodak-portra-400"));
    m.shot = ShotDates { start: Some("2026-08-12".parse().unwrap()), end: None };
    m
}

fn scan_file(frames: u32) -> ScanFile {
    let files: Vec<String> = (1..=frames).map(|i| format!("DSC_{i:04}.NEF")).collect();
    ScanFile::new(Scan::new(SCAN.into(), &files), meta())
}

fn variant(id: &str, file: &ScanFile) -> Variant {
    Variant::new(VariantMeta { id: id.into(), name: id.into(), film_type: FilmType::C41, bw_source: Default::default() }, &file.scan)
}

/// RAW files a folder holds, by name, each of its own size.
fn raws<S: AsRef<str>>(names: impl IntoIterator<Item = S>) -> Vec<RawFile> {
    names.into_iter().enumerate().map(|(i, n)| RawFile { name: n.as_ref().into(), identity: RawIdentity { size: 1000 + i as u64, captured: None } }).collect()
}

/// A scan's folder with all of its RAW files there.
fn present(file: &ScanFile) -> Vec<RawFile> {
    raws(file.scan.frames.iter().map(|f| f.file.as_str()))
}

/// A core with one roll of `frames` frames, loaded, its `default` variant open.
fn opened(frames: u32) -> Core {
    opened_with(frames, |_| {})
}

/// A core with one roll in its library, its scan's files not read yet.
fn unloaded() -> Core {
    Core::new(
        Init {
            library: LibraryFile::new(vec![RollEntry {
                meta: meta(),
                scans: vec![ScanEntry { id: SCAN.into(), path: "/scans/portra".into(), summary: None }],
                pick: Some(Pick { scan: SCAN.into(), variant: VariantId::first() }),
            }]),
            ..Default::default()
        },
        Box::new(CountingIds::default()),
    )
}

/// The same, with `edit` made to the variant first.
fn opened_with(frames: u32, edit: impl FnOnce(&mut Variant)) -> Core {
    let mut core = unloaded();
    let file = scan_file(frames);
    let mut v = variant("default", &file);
    edit(&mut v);
    ok(core.handle(Input::Fact(Fact::ScanLoaded { scan: SCAN.into(), files: present(&file), file: Box::new(file), variants: vec![v] })));
    ok(command(&mut core, Command::OpenScan { scan: SCAN.into(), variant: VariantId::first() }));
    core
}

fn command(core: &mut Core, c: Command) -> Output {
    core.handle(Input::Command(c))
}

fn ok(out: Output) -> Output {
    assert!(matches!(out.response.outcome, Outcome::Ok(_)), "{:?}", out.response.outcome);
    out
}

fn err(out: &Output) -> &CommandError {
    match &out.response.outcome {
        Outcome::Error(e) => e,
        other => panic!("expected an error, got {other:?}"),
    }
}

fn act(core: &mut Core, frame: u32, action: Action) -> Output {
    command(core, Command::ApplyAction { frame: FrameId::for_index(frame), action })
}

fn step(control: LabControl, up: bool) -> Action {
    Action::Step { control, direction: if up { Direction::Increase } else { Direction::Decrease }, coarse: false, run: false }
}

/// Every frame's settings, from a full snapshot.
fn frames(core: &mut Core) -> Vec<FrameEdit> {
    let out = command(core, Command::Snapshot);
    out.batch
        .events
        .into_iter()
        .find_map(|e| match e {
            Event::ScanOpened { snapshot } => Some(snapshot.frames.into_iter().map(|f| f.edit).collect()),
            _ => None,
        })
        .expect("a scan is open")
}

fn changed_frames(out: &Output) -> Vec<FrameView> {
    out.batch.events.iter().filter_map(|e| if let Event::FramesChanged { frames } = e { Some(frames.clone()) } else { None }).flatten().collect()
}

fn writes(out: &Output) -> Vec<DocRef> {
    out.effects.iter().filter_map(|e| if let Effect::Write { doc } = e { Some(doc.clone()) } else { None }).collect()
}

/// What `out` saves, as the shell writes it: the core's content now.
fn written(core: &Core, out: &Output) -> Vec<Doc> {
    writes(out).iter().filter_map(|d| core.document(d)).collect()
}

/// The scan files `out` saves.
fn scan_files(core: &Core, out: &Output) -> Vec<ScanFile> {
    written(core, out).into_iter().filter_map(|d| if let Doc::Scan { file, .. } = d { Some(*file) } else { None }).collect()
}

fn library(core: &mut Core) -> Vec<RollEntry> {
    let out = command(core, Command::Snapshot);
    out.batch.events.into_iter().find_map(|e| if let Event::Library { rolls, .. } = e { Some(rolls) } else { None }).unwrap()
}

// ---- the open scan ---------------------------------------------------------------

#[test]
fn an_action_changes_the_frame_and_says_so() {
    let mut core = opened(6);
    let out = ok(act(&mut core, 2, Action::Accept));
    assert_eq!(out.response.seq, out.batch.seq);
    assert_eq!(out.response.outcome, Outcome::Ok(Reply::Changed { frames: 1 }));
    let changed = changed_frames(&out);
    assert_eq!(changed.len(), 1);
    assert_eq!((changed[0].id.as_str(), changed[0].edit.state, changed[0].can_undo), ("f002", FrameState::Accepted, true));
    // Saved (the variant, and the library's summary counts), and re-rendered.
    assert_eq!(writes(&out), [DocRef::Library, DocRef::Variant { scan: SCAN.into(), variant: VariantId::first() }]);
    assert!(out.effects.iter().any(|e| matches!(e, Effect::Render { frames, .. } if frames.len() == 1 && frames[0].rev == changed[0].rev)));
    assert!(out.batch.events.iter().any(|e| matches!(e, Event::RollsChanged { .. })), "the accepted count changed");
    // Accepting doesn't change which frames are skipped: no new analysis.
    assert!(!out.effects.iter().any(|e| matches!(e, Effect::Analyse { .. })));
}

#[test]
fn an_action_that_changes_nothing_has_no_effects() {
    let mut core = opened(3);
    ok(act(&mut core, 1, Action::Accept));
    let out = ok(act(&mut core, 1, Action::Accept));
    assert_eq!(out.response.outcome, Outcome::Ok(Reply::Changed { frames: 0 }));
    assert!(out.batch.events.is_empty() && out.effects.is_empty());
}

#[test]
fn shift_uses_the_preferred_multiplier() {
    let mut core = opened(1);
    ok(act(&mut core, 1, Action::Step { control: LabControl::Y, direction: Direction::Increase, coarse: true, run: false }));
    assert_eq!(frames(&mut core)[0].lab.y, 4);
}

#[test]
fn skipping_reanalyses_the_roll_levels() {
    let mut core = opened(3);
    let out = ok(act(&mut core, 3, Action::ToggleSkip));
    assert!(out.effects.iter().any(|e| matches!(e, Effect::Analyse { .. })), "FR-LVL-06");
}

#[test]
fn colour_steps_are_refused_on_bw_and_change_nothing() {
    let mut core = opened(2);
    ok(command(&mut core, Command::UpdateRollMeta { roll: ROLL.into(), patch: RollPatch { stock: Some(Some(stock("ilford-hp5-plus"))), ..Default::default() } }));
    let before = frames(&mut core);
    let out = act(&mut core, 1, step(LabControl::C, true));
    assert_eq!(err(&out), &CommandError::Inactive { control: LabControl::C });
    assert!(out.effects.is_empty());
    assert_eq!(frames(&mut core), before);
    ok(act(&mut core, 1, step(LabControl::D, true)));
}

#[test]
fn undo_and_redo_per_frame() {
    let mut core = opened(3);
    ok(act(&mut core, 1, step(LabControl::D, true)));
    ok(act(&mut core, 2, step(LabControl::M, false)));
    ok(act(&mut core, 1, step(LabControl::D, true)));
    // Undo on frame 1 undoes frame 1's last change, not the roll's.
    ok(command(&mut core, Command::Undo { frame: FrameId::for_index(1) }));
    let f = frames(&mut core);
    assert_eq!((f[0].lab.d, f[1].lab.m), (1, -1));
    let out = ok(command(&mut core, Command::Redo { frame: FrameId::for_index(1) }));
    assert_eq!(out.response.outcome, Outcome::Ok(Reply::Changed { frames: 1 }));
    assert_eq!(frames(&mut core)[0].lab.d, 2);
    let out = ok(command(&mut core, Command::Redo { frame: FrameId::for_index(1) }));
    assert_eq!(out.response.outcome, Outcome::Ok(Reply::Nothing));
}

#[test]
fn a_strip_accept_undoes_as_one() {
    let mut core = opened(12);
    ok(act(&mut core, 2, Action::ToggleSkip));
    ok(act(&mut core, 1, Action::AcceptStrip));
    let states = |f: &[FrameEdit]| f.iter().take(7).map(|e| e.state).collect::<Vec<_>>();
    use FrameState::{Accepted as A, Auto as O, Skipped as S};
    assert_eq!(states(&frames(&mut core)), [A, S, A, A, A, A, O], "35mm: six frames a strip, the skipped one left");
    // Undo on any frame of the strip reverts the whole strip.
    ok(command(&mut core, Command::Undo { frame: FrameId::for_index(4) }));
    assert_eq!(states(&frames(&mut core)), [O, S, O, O, O, O, O]);
}

fn control(control: Control, op: Op) -> Action {
    Action::Control { control, op, drag: false }
}

fn nudge(up: bool) -> Op {
    Op::Nudge { direction: if up { Direction::Increase } else { Direction::Decrease }, coarse: false }
}

/// The open variant's own settings, from a full snapshot.
fn variant_view(core: &mut Core) -> VariantView {
    let out = command(core, Command::Snapshot);
    out.batch.events.into_iter().find_map(|e| if let Event::ScanOpened { snapshot } = e { Some(snapshot.variant) } else { None }).expect("a scan is open")
}

/// §12: steps add up and undo each other; undo then redo gives back the same
/// state; a batch undo restores every frame. Over random action sequences,
/// the variant's settings among them: undoing every change in reverse
/// order, each from a frame it touched, returns to the start, and redoing
/// them in order returns to the end.
#[test]
fn random_sessions_undo_to_where_they_started() {
    let actions = [
        control(Control::Flip, nudge(true)),
        control(Control::Straighten, nudge(false)),
        control(Control::BlackG, Op::Set { value: ControlValue::Number(0.04) }),
        control(Control::ClipLow, nudge(true)),
        control(Control::LevelsFrom, nudge(true)),
        Action::ResetCorrections,
        step(LabControl::D, true),
        step(LabControl::D, false),
        step(LabControl::C, true),
        step(LabControl::K, false),
        Action::Accept,
        Action::ToggleAccept,
        Action::ToggleSkip,
        Action::CopyPrevious,
        Action::Reset,
        Action::AcceptStrip,
        Action::ApplyToRemaining,
    ];
    let changed = |out: &Output| match out.response.outcome {
        Outcome::Ok(Reply::Changed { frames }) => frames,
        ref other => panic!("{other:?}"),
    };
    for seed in 0..20 {
        let mut rng = SplitMix64(seed);
        let mut core = opened(9);
        let start = (frames(&mut core), variant_view(&mut core));
        // The frame each change was made from, when it changed anything.
        let mut done: Vec<u32> = Vec::new();
        for _ in 0..60 {
            let frame = (rng.next_u64() % 9) as u32 + 1;
            let action = actions[(rng.next_u64() % actions.len() as u64) as usize].clone();
            if changed(&act(&mut core, frame, action)) > 0 {
                done.push(frame);
            }
        }
        let end = (frames(&mut core), variant_view(&mut core));
        for &frame in done.iter().rev() {
            let out = command(&mut core, Command::Undo { frame: FrameId::for_index(frame) });
            assert!(changed(&out) > 0, "seed {seed}: every undo undoes something");
        }
        assert_eq!((frames(&mut core), variant_view(&mut core)), start, "seed {seed}: everything undone");
        for &frame in &done {
            let out = command(&mut core, Command::Redo { frame: FrameId::for_index(frame) });
            assert!(changed(&out) > 0, "seed {seed}: every redo redoes something");
        }
        assert_eq!((frames(&mut core), variant_view(&mut core)), end, "seed {seed}: everything redone");
    }
}

#[test]
fn apply_to_remaining_undoes_from_the_frame_it_was_run_from() {
    let mut core = opened(4);
    ok(act(&mut core, 1, step(LabControl::D, true)));
    let out = ok(act(&mut core, 1, Action::ApplyToRemaining));
    assert_eq!(out.response.outcome, Outcome::Ok(Reply::Changed { frames: 3 }));
    let out = ok(command(&mut core, Command::Undo { frame: FrameId::for_index(1) }));
    assert_eq!(out.response.outcome, Outcome::Ok(Reply::Changed { frames: 3 }), "the batch, not frame 1's own step");
    assert_eq!(frames(&mut core).iter().map(|f| f.lab.d).collect::<Vec<_>>(), [1, 0, 0, 0]);
}

#[test]
fn the_active_frame_is_saved() {
    let mut core = opened(5);
    let out = ok(command(&mut core, Command::SetActiveFrame { frame: FrameId::for_index(4) }));
    let saved = written(&core, &out).into_iter().find_map(|d| match d {
        Doc::Variant { variant, .. } => Some(variant.strip.active_frame),
        _ => None,
    });
    assert_eq!(saved, Some(4));
    assert!(out.batch.events.is_empty(), "the UI owns the cursor");
}

// ---- offline scans and loading ---------------------------------------------------

#[test]
fn offline_scans_refuse_edits() {
    let mut core = opened(3);
    let out = ok(core.handle(Input::Fact(Fact::ScanUnavailable { scan: SCAN.into() })));
    assert!(out.batch.events.contains(&Event::ScanStatus { scan: SCAN.into(), offline: true }));
    assert_eq!(err(&act(&mut core, 1, Action::Accept)), &CommandError::Offline { scan: SCAN.into() });
    assert_eq!(err(&command(&mut core, Command::Undo { frame: FrameId::for_index(1) })), &CommandError::Offline { scan: SCAN.into() });
    // Its metadata can still be edited (FR-LIB-11).
    ok(command(&mut core, Command::UpdateRollMeta { roll: ROLL.into(), patch: RollPatch { notes: Some("drive B".into()), ..Default::default() } }));
}

#[test]
fn commands_say_which_scans_they_need_loaded() {
    let mut core = Core::new(
        Init {
            library: LibraryFile::new(vec![RollEntry {
                meta: meta(),
                scans: vec![ScanEntry { id: SCAN.into(), path: "/scans/portra".into(), summary: None }],
                pick: None,
            }]),
            ..Default::default()
        },
        Box::new(CountingIds::default()),
    );
    let open = Command::OpenScan { scan: SCAN.into(), variant: VariantId::first() };
    assert_eq!(core.needs(&open), Needs { scans: vec![ScanToLoad { scan: SCAN.into(), folder: "/scans/portra".into() }], writable: None });
    assert_eq!(err(&command(&mut core, open.clone())), &CommandError::NotLoaded { scan: SCAN.into() });
    let file = scan_file(2);
    let v = variant("default", &file);
    ok(core.handle(Input::Fact(Fact::ScanLoaded { scan: SCAN.into(), files: present(&file), file: Box::new(file), variants: vec![v] })));
    assert_eq!(core.needs(&open), Needs::default());
    let out = ok(command(&mut core, open));
    assert!(matches!(&out.batch.events[0], Event::ScanOpened { snapshot } if snapshot.frames.len() == 2 && snapshot.frames_per_strip == 6));
}

#[test]
fn loading_brings_the_scans_copy_of_the_roll_up_to_date() {
    let mut core = Core::new(
        Init {
            library: LibraryFile::new(vec![RollEntry {
                meta: meta(),
                scans: vec![ScanEntry { id: SCAN.into(), path: "/scans/portra".into(), summary: None }],
                pick: None,
            }]),
            ..Default::default()
        },
        Box::new(CountingIds::default()),
    );
    // The folder's copy is older: edited while the scan was offline (§9.6).
    let mut file = scan_file(2);
    file.roll.name = "old name".into();
    let v = variant("default", &file);
    let out = ok(core.handle(Input::Fact(Fact::ScanLoaded { scan: SCAN.into(), files: present(&file), file: Box::new(file), variants: vec![v] })));
    let scan_doc = written(&core, &out).into_iter().find_map(|d| match d {
        Doc::Scan { file, folder } => Some((file.roll.name.clone(), folder.clone())),
        _ => None,
    });
    assert_eq!(scan_doc, Some(("Portra 400 · Aug 2026".into(), "/scans/portra".into())), "the library's copy wins");
    // And the library caches the scan's summary.
    let summary = library(&mut core)[0].scans[0].summary.clone().unwrap();
    assert_eq!((summary.frames.len(), summary.variants.len()), (2, 1));
}

// ---- variants ----------------------------------------------------------------------

fn created(out: &Output) -> VariantId {
    match &out.response.outcome {
        Outcome::Ok(Reply::VariantCreated { variant }) => variant.clone(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn variants_are_created_renamed_and_deleted() {
    let mut core = opened(3);
    ok(act(&mut core, 1, step(LabControl::D, true)));
    let dup = created(&ok(command(&mut core, Command::CreateVariant { scan: SCAN.into(), from: VariantSource::Duplicate { variant: VariantId::first() }, name: Some("warm".into()) })));
    let auto = created(&ok(command(&mut core, Command::CreateVariant { scan: SCAN.into(), from: VariantSource::Auto, name: None })));
    let summary = library(&mut core)[0].scans[0].summary.clone().unwrap();
    assert_eq!(summary.variants.iter().map(|v| v.name.as_str()).collect::<Vec<_>>(), ["default", "warm", "variant 3"]);
    assert_eq!(summary.variants[1].counts().corrected, 1, "the duplicate keeps the steps");
    assert_eq!(summary.variants[2].counts().auto, 3, "from auto starts over");
    ok(command(&mut core, Command::RenameVariant { scan: SCAN.into(), variant: auto.clone(), name: "  neutral ".into() }));
    assert_eq!(err(&command(&mut core, Command::RenameVariant { scan: SCAN.into(), variant: auto.clone(), name: " ".into() })), &CommandError::EmptyName);

    // Delete the pick: the pick moves to its neighbour, and the file goes.
    ok(command(&mut core, Command::SetPick { roll: ROLL.into(), pick: Pick { scan: SCAN.into(), variant: dup.clone() } }));
    let out = ok(command(&mut core, Command::DeleteVariant { scan: SCAN.into(), variant: dup.clone() }));
    assert!(out.effects.iter().any(|e| matches!(e, Effect::DeleteVariant { variant, .. } if variant == &dup)));
    assert_eq!(library(&mut core)[0].pick, Some(Pick { scan: SCAN.into(), variant: VariantId::first() }));

    // The roll page's undo brings it back, and the pick with it.
    let out = ok(command(&mut core, Command::LibraryUndo));
    assert_eq!(out.response.outcome, Outcome::Ok(Reply::VariantRestored { scan: SCAN.into(), variant: dup.clone() }));
    assert!(writes(&out).contains(&DocRef::Variant { scan: SCAN.into(), variant: dup.clone() }));
    assert_eq!(library(&mut core)[0].pick, Some(Pick { scan: SCAN.into(), variant: dup.clone() }));
    let names: Vec<String> = library(&mut core)[0].scans[0].summary.clone().unwrap().variants.iter().map(|v| v.name.clone()).collect();
    assert_eq!(names, ["default", "warm", "neutral"], "back in its place");
    let out = ok(command(&mut core, Command::LibraryRedo));
    assert_eq!(out.response.outcome, Outcome::Ok(Reply::VariantDeleted { scan: SCAN.into(), variant: dup }));
    assert_eq!(ok(command(&mut core, Command::LibraryRedo)).response.outcome, Outcome::Ok(Reply::Nothing));
}

#[test]
fn a_scan_keeps_its_last_variant() {
    let mut core = opened(2);
    let out = command(&mut core, Command::DeleteVariant { scan: SCAN.into(), variant: VariantId::first() });
    assert_eq!(err(&out), &CommandError::LastVariant);
    assert!(out.effects.is_empty() && out.batch.events.is_empty());
}

#[test]
fn deleting_the_open_variant_closes_it() {
    let mut core = opened(2);
    let other = created(&ok(command(&mut core, Command::CreateVariant { scan: SCAN.into(), from: VariantSource::Auto, name: None })));
    ok(command(&mut core, Command::OpenScan { scan: SCAN.into(), variant: other.clone() }));
    let out = ok(command(&mut core, Command::DeleteVariant { scan: SCAN.into(), variant: other }));
    assert!(out.batch.events.contains(&Event::ScanClosed));
    assert_eq!(err(&act(&mut core, 1, Action::Accept)), &CommandError::NoOpenScan);
}

#[test]
fn a_deleted_variant_comes_back_with_its_frames_undo() {
    let mut core = opened(2);
    let other = created(&ok(command(&mut core, Command::CreateVariant { scan: SCAN.into(), from: VariantSource::Auto, name: None })));
    ok(command(&mut core, Command::OpenScan { scan: SCAN.into(), variant: other.clone() }));
    ok(act(&mut core, 1, step(LabControl::D, true)));
    ok(command(&mut core, Command::DeleteVariant { scan: SCAN.into(), variant: other.clone() }));
    ok(command(&mut core, Command::LibraryUndo));
    ok(command(&mut core, Command::OpenScan { scan: SCAN.into(), variant: other }));
    assert!(frame_views(&mut core)[0].can_undo);
    let out = ok(command(&mut core, Command::Undo { frame: FrameId::for_index(1) }));
    assert_eq!(out.response.outcome, Outcome::Ok(Reply::Changed { frames: 1 }));
}

#[test]
fn the_pick_must_exist() {
    let mut core = opened(2);
    let out = command(&mut core, Command::SetPick { roll: ROLL.into(), pick: Pick { scan: SCAN.into(), variant: "v-nope".into() } });
    assert!(matches!(err(&out), CommandError::NotFound { what: Thing::Variant, .. }));
}

// ---- roll metadata ------------------------------------------------------------------------

#[test]
fn a_new_stock_moves_variants_on_its_old_film_type() {
    let mut core = opened(2);
    let warm = created(&ok(command(&mut core, Command::CreateVariant { scan: SCAN.into(), from: VariantSource::Auto, name: None })));
    let out = ok(command(&mut core, Command::UpdateRollMeta { roll: ROLL.into(), patch: RollPatch { stock: Some(Some(stock("ilford-hp5-plus"))), ..Default::default() } }));
    // Both variants were C-41, the old stock's film type: both become B&W.
    let films: Vec<(String, FilmType)> = written(&core, &out)
        .into_iter()
        .filter_map(|d| match d {
            Doc::Variant { variant, .. } => Some((variant.meta.id.to_string(), variant.meta.film_type)),
            _ => None,
        })
        .collect();
    assert_eq!(films, [("default".into(), FilmType::Bw), (warm.to_string(), FilmType::Bw)]);
    assert!(out.effects.iter().filter(|e| matches!(e, Effect::Analyse { .. })).count() == 2);
    assert!(out.batch.events.iter().any(|e| matches!(e, Event::VariantChanged { variant } if variant.meta.film_type == FilmType::Bw)), "the open one");
    assert!(writes(&out).contains(&DocRef::Scan { scan: SCAN.into() }), "the scan's copy follows");
}

#[test]
fn custom_stocks_are_remembered() {
    let mut core = opened(1);
    let custom = Stock::custom("Rollei Retro 80S", Process::Bw, Some(80));
    let out = ok(command(&mut core, Command::UpdateRollMeta { roll: ROLL.into(), patch: RollPatch { stock: Some(Some(custom.clone())), ..Default::default() } }));
    assert!(out.batch.events.contains(&Event::CustomStocks { stocks: vec![custom.clone()] }));
    assert!(writes(&out).contains(&DocRef::CustomStocks));
    // Once.
    let out = ok(command(&mut core, Command::UpdateRollMeta { roll: ROLL.into(), patch: RollPatch { notes: Some("x".into()), ..Default::default() } }));
    assert!(!writes(&out).contains(&DocRef::CustomStocks));
}

#[test]
fn adding_a_custom_stock_names_and_saves_it() {
    let mut core = opened(1);
    let add = |name: &str| Command::AddCustomStock { name: name.into(), process: Process::Bw, iso: Some(80) };
    let out = ok(command(&mut core, add("  Rollei  Retro 80S ")));
    let stock = Stock::custom("Rollei Retro 80S", Process::Bw, Some(80));
    assert_eq!(out.response.outcome, Outcome::Ok(Reply::Stock { stock: stock.clone() }));
    assert!(out.batch.events.contains(&Event::CustomStocks { stocks: vec![stock.clone()] }));
    assert_eq!(writes(&out), vec![DocRef::CustomStocks]);
    // The same name is the same stock: nothing new to save.
    let out = ok(command(&mut core, add("Rollei Retro 80S")));
    assert_eq!(out.response.outcome, Outcome::Ok(Reply::Stock { stock }));
    assert!(out.effects.is_empty());
    assert_eq!(err(&command(&mut core, add(" "))), &CommandError::EmptyName);
    // Entered again with another speed, the saved one is replaced.
    let out = ok(command(&mut core, Command::AddCustomStock { name: "Rollei Retro 80S".into(), process: Process::Bw, iso: Some(100) }));
    let pushed = Stock::custom("Rollei Retro 80S", Process::Bw, Some(100));
    assert!(out.batch.events.contains(&Event::CustomStocks { stocks: vec![pushed] }));
    assert_eq!(writes(&out), vec![DocRef::CustomStocks]);
}

/// One union on the wire; the compiler routes them: the shell's commands
/// never reach the core (§9.3).
#[test]
fn a_request_is_the_cores_command_or_the_shells() {
    let read = |json: &str| serde_json::from_str::<Request>(json).unwrap();
    assert_eq!(read(r#"{"type":"checkScans"}"#), Request::Shell(ShellCommand::CheckScans));
    assert_eq!(read(r#"{"type":"snapshot"}"#), Request::Core(Command::Snapshot));
    assert_eq!(read(r#"{"type":"scanFolder","path":"/x"}"#), Request::Shell(ShellCommand::ScanFolder { path: "/x".into() }));
    assert!(serde_json::from_str::<Request>(r#"{"type":"noSuchThing"}"#).is_err());
    assert_eq!(serde_json::to_string(&Request::from(Command::CloseScan)).unwrap(), r#"{"type":"closeScan"}"#);
}

/// The shell says which folders are there; the core decides (FR-LIB-11).
#[test]
fn folders_looked_for_again_go_offline_come_back_or_are_read_again() {
    let mut core = unloaded();
    let gone = ok(core.handle(Input::Fact(Fact::FoldersChecked { folders: vec![FolderCheck { scan: SCAN.into(), there: false }] })));
    assert!(gone.batch.events.contains(&Event::ScanStatus { scan: SCAN.into(), offline: true }));
    let back = ok(core.handle(Input::Fact(Fact::FoldersChecked { folders: vec![FolderCheck { scan: SCAN.into(), there: true }] })));
    assert!(
        back.effects.contains(&Effect::ReadScan { scan: SCAN.into(), folder: "/scans/portra".into() }),
        "its files aren't the core's: read again"
    );
    // Read, it is online: another look changes nothing.
    let file = scan_file(2);
    ok(core.handle(Input::Fact(Fact::ScanLoaded { scan: SCAN.into(), files: present(&file), variants: vec![variant("default", &file)], file: Box::new(file) })));
    let again = ok(core.handle(Input::Fact(Fact::FoldersChecked { folders: vec![FolderCheck { scan: SCAN.into(), there: true }] })));
    assert!(again.effects.is_empty() && again.batch.events.is_empty());
}

/// The setup's flat-field is not a frame, when it is in the folder
/// (FR-IMP-06): the core leaves it out, not the shell.
#[test]
fn an_imports_flat_field_in_the_folder_is_not_a_frame() {
    let mut core = opened(1);
    let Input::Fact(Fact::Import(mut f)) = folder("/scans/new", ImportTarget::ExistingRoll { roll: ROLL.into() }, 3, None) else { unreachable!() };
    f.setup = Some(draft("Copy stand", Some("/scans/new/IMG_0002.CR3")));
    let out = ok(core.handle(Input::Fact(Fact::Import(f))));
    let saved = scan_files(&core, &out).into_iter().next().unwrap();
    assert_eq!(saved.scan.frames.iter().map(|f| f.file.as_str()).collect::<Vec<_>>(), ["IMG_0001.CR3", "IMG_0003.CR3"]);
}

#[test]
fn metadata_edits_are_validated() {
    let mut core = opened(1);
    let out = command(&mut core, Command::UpdateRollMeta { roll: ROLL.into(), patch: RollPatch { name: Some("  ".into()), ..Default::default() } });
    assert_eq!(err(&out), &CommandError::EmptyName);
    let out = command(&mut core, Command::UpdateRollMeta { roll: "r-nope".into(), patch: RollPatch::default() });
    assert!(matches!(err(&out), CommandError::NotFound { what: Thing::Roll, .. }));
    // Shot dates are put in order.
    let (a, b) = ("2026-08-19".parse().unwrap(), "2026-08-12".parse().unwrap());
    ok(command(&mut core, Command::UpdateRollMeta { roll: ROLL.into(), patch: RollPatch { shot: Some(ShotDates { start: Some(a), end: Some(b) }), ..Default::default() } }));
    assert_eq!(library(&mut core)[0].meta.shot, ShotDates { start: Some(b), end: Some(a) });
}

// ---- import and removal ---------------------------------------------------------------------

fn folder(path: &str, target: ImportTarget, files: u32, existing: Option<ExistingScan>) -> Input {
    folder_with(path, target, files, saved(existing))
}

fn folder_with(path: &str, target: ImportTarget, files: u32, state: FolderState) -> Input {
    Input::Fact(Fact::Import(Box::new(FolderImport {
        path: path.into(),
        files: raws((1..=files).map(|i| format!("IMG_{i:04}.CR3"))),
        target,
        setup: Some(draft("Macro 100 · LED panel", Some("/flats/flat.NEF"))),
        scan_date: Some("2026-09-22".parse().unwrap()),
        state,
    })))
}

/// A folder's state: its scan's, or none.
fn saved(existing: Option<ExistingScan>) -> FolderState {
    existing.map_or(FolderState::Fresh, |scan| FolderState::Saved { scan: Box::new(scan) })
}

/// A `scan.json` a newer build wrote.
fn newer() -> StateProblem {
    StateProblem::Newer { file: "/old/gold/.halid/scan.json".into(), found: 9, supported: 4 }
}

fn draft(name: &str, flat: Option<&str>) -> SetupDraft {
    SetupDraft { name: name.into(), flat: flat.map(Into::into) }
}

fn import(core: &mut Core, target: ImportTarget, files: u32) -> Output {
    core.handle(folder("/scans/new", target, files, None))
}

#[test]
fn importing_a_new_roll() {
    let mut core = opened(1);
    let mut m = RollMeta::new("ignored".into(), "");
    m.stock = Some(stock("kodak-ektar-100"));
    m.shot = ShotDates { start: Some("2026-08-12".parse().unwrap()), end: None };
    let out = ok(import(&mut core, ImportTarget::NewRoll { meta: m }, 36));
    let Outcome::Ok(Reply::Imported { roll, scan }) = out.response.outcome.clone() else { panic!() };
    let rolls = library(&mut core);
    assert_eq!(rolls[0].meta.id, roll, "new rolls come first");
    assert_eq!(rolls[0].meta.name, "Ektar 100 · 12 Aug 2026 · 2", "shot the same day as the Portra roll");
    assert_eq!(rolls[0].meta.seq, Some(2));
    assert_eq!(rolls[0].pick, Some(Pick { scan: scan.clone(), variant: VariantId::first() }));
    assert_eq!(rolls[0].scans[0].summary.as_ref().unwrap().frames.len(), 36);
    let w = writes(&out);
    for doc in [DocRef::Library, DocRef::Scan { scan: scan.clone() }, DocRef::Variant { scan: scan.clone(), variant: VariantId::first() }] {
        assert!(w.contains(&doc), "{doc:?} in {w:?}");
    }
    assert!(out.effects.iter().any(|e| matches!(e, Effect::Analyse { scan: s, variant, frames, .. } if s == &scan && variant == &VariantId::first() && frames.len() == 36)));
    assert!(out.batch.events.iter().any(|e| matches!(e, Event::LibraryView { view } if view.rolls.len() == 2)));
}

/// The scan setups' IDs, the last used first.
fn setups(core: &mut Core) -> Vec<String> {
    let out = command(core, Command::Snapshot);
    out.batch.events.iter().find_map(|e| if let Event::Library { setups, .. } = e { Some(setups.iter().map(|s| s.setup.id.clone()).collect()) } else { None }).unwrap()
}

fn import_with(core: &mut Core, setup: Option<SetupDraft>) -> Output {
    let Input::Fact(Fact::Import(mut f)) = folder("/scans/new", ImportTarget::ExistingRoll { roll: ROLL.into() }, 2, None) else { unreachable!() };
    f.setup = setup;
    f.path = format!("/scans/{}", core.seq()).into();
    ok(core.handle(Input::Fact(Fact::Import(f))))
}

fn setup_of(core: &Core, out: &Output) -> Option<String> {
    scan_files(core, out).first().expect("the scan is saved").scan.scan_setup_id.clone()
}

#[test]
fn an_import_saves_its_setup_and_the_next_one_reuses_it() {
    let mut core = opened(1);
    let led = || Some(draft("Copy stand · LED panel", Some("/flats/a.NEF")));
    let out = import_with(&mut core, led());
    assert_eq!(setup_of(&core, &out).as_deref(), Some("copy-stand-led-panel"));
    assert!(writes(&out).contains(&DocRef::Setups), "saved for reuse (FR-LENS-02)");
    let source = out.effects.iter().find_map(|e| if let Effect::Analyse { source, .. } = e { Some(source.clone()) } else { None }).unwrap();
    assert_eq!(source.flat.as_deref(), Some(std::path::Path::new("/flats/a.NEF")), "its frames are flat-fielded");
    // The same name and flat: the same setup, nothing new to save.
    let out = import_with(&mut core, led());
    assert_eq!(setup_of(&core, &out).as_deref(), Some("copy-stand-led-panel"));
    assert!(!writes(&out).contains(&DocRef::Setups));
    // A new flat for the same stand: the newest of its rig, the setup's
    // flat from now on. The scans made before keep theirs.
    let out = import_with(&mut core, Some(draft("Copy stand · LED panel", Some("/flats/b.NEF"))));
    assert_eq!(setup_of(&core, &out).as_deref(), Some("copy-stand-led-panel"));
    assert_eq!(setups(&mut core), ["copy-stand-led-panel"]);
    let flat = |core: &mut Core| {
        let out = command(core, Command::Snapshot);
        out.batch.events.iter().find_map(|e| if let Event::Library { setups, .. } = e { setups[0].setup.flat_field.clone() } else { None })
    };
    assert_eq!(flat(&mut core).as_deref(), Some("/flats/b.NEF"));
    // Another setup is first once it is used, and the stand again after it.
    import_with(&mut core, Some(draft("Valoi", None)));
    assert_eq!(setups(&mut core), ["valoi", "copy-stand-led-panel"]);
    import_with(&mut core, led());
    assert_eq!(setups(&mut core), ["copy-stand-led-panel", "valoi"]);
    // No name and no flat is no setup; a flat alone is named for it.
    let out = import_with(&mut core, Some(draft(" ", None)));
    assert_eq!(setup_of(&core, &out), None);
    let out = import_with(&mut core, None);
    assert_eq!(setup_of(&core, &out), None);
    let out = import_with(&mut core, Some(draft("", Some("/flats/c.NEF"))));
    assert_eq!(setup_of(&core, &out).as_deref(), Some("scan-setup"));
}

#[test]
fn a_scan_keeps_a_copy_of_its_setup() {
    let mut core = opened(1);
    let out = import_with(&mut core, Some(draft("Copy stand · LED panel", Some("/flats/a.NEF"))));
    let copy = scan_files(&core, &out)
        .into_iter()
        .find_map(|f| f.scan.setup)
        .expect("the scan's copy of its setup, saved with it (FR-LENS-02)");
    assert_eq!((copy.id.as_str(), copy.flat_field.as_deref()), ("copy-stand-led-panel", Some("/flats/a.NEF")));
}

#[test]
fn a_scan_from_before_schema_v3_takes_a_copy_of_its_setup_and_renders_with_it() {
    let setup = halid_core::model::ScanSetup { flat_field: Some("/flats/m1.NEF".into()), k1: 0.002, ..halid_core::model::ScanSetup::new("M1 stand", None, &[]) };
    let mut core = Core::new(
        Init {
            library: LibraryFile::new(vec![RollEntry {
                meta: meta(),
                scans: vec![ScanEntry { id: SCAN.into(), path: "/scans/portra".into(), summary: None }],
                pick: Some(Pick { scan: SCAN.into(), variant: VariantId::first() }),
            }]),
            setups: vec![setup.clone()],
            ..Default::default()
        },
        Box::new(CountingIds::default()),
    );
    let mut file = scan_file(2);
    file.scan.scan_setup_id = Some(setup.id.clone());
    let v = variant("default", &file);
    let out = ok(core.handle(Input::Fact(Fact::ScanLoaded { scan: SCAN.into(), files: present(&file), file: Box::new(file), variants: vec![v] })));
    let saved = scan_files(&core, &out).into_iter().map(|f| f.scan.setup).next().expect("scan.json is written again with its copy");
    assert_eq!(saved, Some(setup));
    let out = ok(command(&mut core, Command::OpenScan { scan: SCAN.into(), variant: VariantId::first() }));
    let source = out.effects.iter().find_map(|e| if let Effect::Render { source, .. } = e { Some(source.clone()) } else { None }).unwrap();
    assert_eq!(source.flat.as_deref(), Some(std::path::Path::new("/flats/m1.NEF")), "the copy's flat-field");
}

#[test]
fn an_imports_progress_moves_through_its_stages() {
    let mut core = opened(1);
    let out = ok(import(&mut core, ImportTarget::ExistingRoll { roll: ROLL.into() }, 3));
    let Outcome::Ok(Reply::Imported { scan, .. }) = out.response.outcome.clone() else { panic!() };
    type Progress = (u32, u32, u32, Vec<String>, Vec<FrameId>);
    let progress = |out: Output| -> Option<Progress> {
        out.batch.events.into_iter().find_map(|e| match e {
            Event::ImportProgress { total: 3, read, detected, rendered, failed, check, .. } => Some((read, detected, rendered, failed, check)),
            _ => None,
        })
    };
    let f = FrameId::for_index;
    assert_eq!(progress(out), Some((0, 0, 0, vec![], vec![])));
    let read = |core: &mut Core, i: u32, error: Option<&str>| progress(core.handle(Input::Fact(Fact::FrameRead { scan: scan.clone(), frame: f(i), error: error.map(Into::into) })));
    assert_eq!(read(&mut core, 1, None), Some((1, 0, 0, vec![], vec![])));
    assert_eq!(read(&mut core, 1, None), None, "each frame counts once, whichever variant's analysis read it");
    // A file that can't be read is done with in every stage.
    let unreadable = vec!["IMG_0002.CR3".to_owned()];
    assert_eq!(read(&mut core, 2, Some("not a RAW file")), Some((2, 1, 1, unreadable.clone(), vec![])));
    assert_eq!(read(&mut core, 3, None), Some((3, 1, 1, unreadable.clone(), vec![])));
    // Detected: the frames detection was unsure of are to be checked, until
    // the roll's second look finds them.
    let corners = |origin| Some(Corners { points: [[10.0, 10.0], [500.0, 10.0], [500.0, 300.0], [10.0, 300.0]], origin });
    let detected = |core: &mut Core, i: u32, origin| progress(core.handle(Input::Fact(Fact::FrameDetected { scan: scan.clone(), frame: f(i), corners: corners(origin) })));
    assert_eq!(detected(&mut core, 1, CornerOrigin::Detected), Some((3, 2, 1, unreadable.clone(), vec![])));
    assert_eq!(detected(&mut core, 3, CornerOrigin::Unsure), Some((3, 3, 1, unreadable.clone(), vec![f(3)])));
    assert_eq!(detected(&mut core, 3, CornerOrigin::Detected), Some((3, 3, 1, unreadable.clone(), vec![])));
    // Rendered: done when every frame is.
    let rendered = |core: &mut Core, i: u32| {
        progress(core.handle(Input::Fact(Fact::Rendered { scan: scan.clone(), variant: VariantId::first(), frame: f(i), rev: 1, stats: stats(0.0), capture: [600, 400] })))
    };
    assert_eq!(rendered(&mut core, 1), Some((3, 3, 2, unreadable.clone(), vec![])));
    assert_eq!(rendered(&mut core, 3), Some((3, 3, 3, unreadable, vec![])));
    assert_eq!(rendered(&mut core, 3), None, "done");
}

// ---- frame detection ----------------------------------------------------------------------

fn corners(x: f32, origin: CornerOrigin) -> Corners {
    Corners { points: [[x, 10.0], [500.0, 10.0], [500.0, 300.0], [x, 300.0]], origin }
}

fn detected(core: &mut Core, frame: u32, corners: Corners) -> Output {
    ok(core.handle(Input::Fact(Fact::FrameDetected { scan: SCAN.into(), frame: FrameId::for_index(frame), corners: Some(corners) })))
}

#[test]
fn a_detection_is_written_into_the_frame_and_is_not_a_change_to_undo() {
    let mut core = opened(2);
    let out = detected(&mut core, 1, corners(20.0, CornerOrigin::Unsure));
    assert_eq!(frames(&mut core)[0].geometry.corners, Some(corners(20.0, CornerOrigin::Unsure)));
    assert_eq!(changed_frames(&out).len(), 1, "the open frame's overlays move");
    assert_eq!(renders(&out).len(), 1, "and it renders again");
    assert!(writes(&out).contains(&DocRef::Variant { scan: SCAN.into(), variant: VariantId::first() }));
    assert_eq!(command(&mut core, Command::Undo { frame: FrameId::for_index(1) }).response.outcome, Outcome::Ok(Reply::Nothing));
    let out = detected(&mut core, 1, corners(20.0, CornerOrigin::Unsure));
    assert!(out.effects.is_empty() && out.batch.events.is_empty(), "the same again changes nothing");
}

#[test]
fn an_undo_never_brings_back_an_older_detection() {
    let mut core = opened(2);
    detected(&mut core, 1, corners(20.0, CornerOrigin::Unsure));
    ok(act(&mut core, 1, step(LabControl::D, true)));
    // The roll's second look finds it again.
    detected(&mut core, 1, corners(30.0, CornerOrigin::Detected));
    ok(command(&mut core, Command::Undo { frame: FrameId::for_index(1) }));
    let f = &frames(&mut core)[0];
    assert_eq!((f.lab.d, f.geometry.corners), (0, Some(corners(30.0, CornerOrigin::Detected))));
}

#[test]
fn a_late_detection_leaves_an_accepted_frame_alone_until_it_changes_again() {
    let mut core = opened(2);
    ok(act(&mut core, 1, Action::Accept));
    // Detection comes in after frame 1 was accepted: its crop stays as it
    // was accepted (§5.3); frame 2, not accepted, takes its detection.
    let out = detected(&mut core, 1, corners(20.0, CornerOrigin::Detected));
    assert!(out.effects.is_empty() && out.batch.events.is_empty(), "nothing moves");
    detected(&mut core, 2, corners(20.0, CornerOrigin::Detected));
    let f = frames(&mut core);
    assert_eq!((f[0].state, f[0].geometry.corners), (FrameState::Accepted, None));
    assert_eq!(f[1].geometry.corners, Some(corners(20.0, CornerOrigin::Detected)));
    // Changed again, it opens and takes the detection with the change.
    ok(act(&mut core, 1, step(LabControl::D, true)));
    let f = &frames(&mut core)[0];
    assert_eq!((f.state, f.geometry.corners), (FrameState::Corrected, Some(corners(20.0, CornerOrigin::Detected))));
}

#[test]
fn placed_corners_stay_until_the_frame_is_detected_again() {
    let placed = Geometry::placed_rect(40.0, 40.0, 480.0, 280.0);
    let mut core = opened_with(2, |v| v.frame_mut(&FrameId::for_index(1)).unwrap().geometry.corners = Some(placed));
    detected(&mut core, 1, corners(20.0, CornerOrigin::Detected));
    assert_eq!(frames(&mut core)[0].geometry.corners, Some(placed));
    // "Detect frame again": back on the detection, which changes the frame's
    // base and levels; one change, undone like any other.
    let out = ok(command(&mut core, Command::DetectAgain { frames: vec![FrameId::for_index(1), FrameId::for_index(2)] }));
    assert_eq!(out.response.outcome, Outcome::Ok(Reply::Changed { frames: 1 }), "frame 2 had no placed corners");
    assert_eq!(frames(&mut core)[0].geometry.corners, Some(corners(20.0, CornerOrigin::Detected)));
    assert!(out.effects.iter().any(|e| matches!(e, Effect::Analyse { .. })));
    ok(command(&mut core, Command::Undo { frame: FrameId::for_index(1) }));
    assert_eq!(frames(&mut core)[0].geometry.corners, Some(placed));
}

#[test]
fn importing_a_new_scan_of_a_roll_keeps_its_pick() {
    let mut core = opened(1);
    let out = ok(import(&mut core, ImportTarget::ExistingRoll { roll: ROLL.into() }, 3));
    let Outcome::Ok(Reply::Imported { roll, .. }) = out.response.outcome else { panic!() };
    assert_eq!(roll, RollId::from(ROLL));
    let rolls = library(&mut core);
    assert_eq!(rolls[0].scans.len(), 2);
    assert_eq!(rolls[0].pick, Some(Pick { scan: SCAN.into(), variant: VariantId::first() }));
    assert_eq!(err(&import(&mut core, ImportTarget::ExistingRoll { roll: ROLL.into() }, 0)), &CommandError::EmptyFolder);
}

/// A folder another library made: a roll of its own, with a corrected variant.
fn carried() -> ExistingScan {
    let mut meta = RollMeta::new("r-00000000ccc1".into(), "Gold 200 · May 2026");
    meta.stock = Some(Stock::custom("Gold 200 (expired)", Process::C41, Some(200)));
    let file = ScanFile::new(Scan::new("s-00000000ccc2".into(), &["A.NEF".into(), "B.NEF".into()]), meta);
    let mut v = Variant::new(VariantMeta { id: "v-0000ccc3".into(), name: "warm".into(), film_type: FilmType::C41, bw_source: Default::default() }, &file.scan);
    v.frame_mut(&FrameId::for_index(2)).unwrap().state = FrameState::Accepted;
    ExistingScan { file, variants: vec![v] }
}

#[test]
fn a_folder_that_carries_its_roll_brings_it_back() {
    let mut core = opened(1);
    let existing = carried();
    // The target doesn't apply: the folder knows its roll (FR-LIB-12).
    let out = ok(core.handle(folder("/old/gold", ImportTarget::ExistingRoll { roll: ROLL.into() }, 0, Some(existing.clone()))));
    assert_eq!(out.response.outcome, Outcome::Ok(Reply::Imported { roll: "r-00000000ccc1".into(), scan: "s-00000000ccc2".into() }));
    let roll = library(&mut core).into_iter().find(|r| r.meta.id.as_str() == "r-00000000ccc1").unwrap();
    assert_eq!(roll.meta, existing.file.roll);
    assert_eq!(roll.pick, Some(Pick { scan: "s-00000000ccc2".into(), variant: "v-0000ccc3".into() }));
    let summary = roll.scans[0].summary.as_ref().unwrap();
    assert_eq!(summary.variants[0].states, [FrameState::Auto, FrameState::Accepted]);
    assert!(out.batch.events.iter().any(|e| matches!(e, Event::CustomStocks { .. })), "its custom stock is remembered");
    assert!(!writes(&out).iter().any(|d| matches!(d, DocRef::Scan { .. } | DocRef::Variant { .. })), "its files are as they were");
    assert_eq!(renders(&out).len(), 2, "its previews are made");
    assert!(out.effects.iter().any(|e| matches!(e, Effect::Analyse { .. })), "it is analysed, which reads its frames");
    assert!(out.batch.events.iter().any(|e| matches!(e, Event::ImportProgress { total: 2, read: 0, .. })));
    // Twice is refused.
    let again = core.handle(folder("/old/gold", ImportTarget::ExistingRoll { roll: ROLL.into() }, 0, Some(existing)));
    assert_eq!(err(&again), &CommandError::AlreadyInLibrary { scan: "s-00000000ccc2".into() });
}

#[test]
fn a_folder_of_a_roll_in_the_library_joins_it() {
    let mut core = opened(1);
    let mut existing = carried();
    existing.file.roll = meta();
    existing.file.roll.notes = "the folder's older copy".into();
    let out = ok(core.handle(folder("/old/portra-2", ImportTarget::NewRoll { meta: RollMeta::new("x".into(), "") }, 0, Some(existing))));
    let Outcome::Ok(Reply::Imported { roll, .. }) = out.response.outcome.clone() else { panic!() };
    assert_eq!(roll, RollId::from(ROLL));
    let rolls = library(&mut core);
    assert_eq!((rolls.len(), rolls[0].scans.len()), (1, 2));
    assert_eq!(rolls[0].meta.notes, "", "the library's metadata wins");
    assert!(writes(&out).contains(&DocRef::Scan { scan: "s-00000000ccc2".into() }), "and is written back to the folder");
}

/// A folder whose saved state can't be read is never imported as new
/// over it (NFR-REL-02).
#[test]
fn a_folder_whose_state_cant_be_read_isnt_imported() {
    let mut core = opened(1);
    let before = library(&mut core);
    for problem in [newer(), StateProblem::Damaged { file: "/old/gold/.halid/variants/default.json".into(), error: "EOF".into() }] {
        let out = core.handle(folder_with("/old/gold", ImportTarget::ExistingRoll { roll: ROLL.into() }, 3, FolderState::Unreadable { problem: problem.clone() }));
        assert_eq!(err(&out), &CommandError::UnreadableState { problem });
        assert!(out.effects.is_empty(), "nothing written, nothing analysed: {:?}", out.effects);
    }
    assert_eq!(library(&mut core), before);
}

/// A library scan whose saved state can't be read doesn't open, and says
/// why; it isn't offline (NFR-REL-02). Once it reads, it opens.
#[test]
fn a_scan_whose_state_cant_be_read_doesnt_open() {
    let mut core = unloaded();
    ok(core.handle(Input::Fact(Fact::ScanUnavailable { scan: SCAN.into() })));
    let out = ok(core.handle(Input::Fact(Fact::ScanUnreadable { scan: SCAN.into(), problem: newer() })));
    assert!(out.batch.events.contains(&Event::ScanStatus { scan: SCAN.into(), offline: false }), "its folder is there");
    assert!(out.effects.is_empty());
    let open = command(&mut core, Command::OpenScan { scan: SCAN.into(), variant: VariantId::first() });
    assert_eq!(err(&open), &CommandError::UnreadableState { problem: newer() });
    let get = command(&mut core, Command::GetVariant { scan: SCAN.into(), variant: VariantId::first() });
    assert_eq!(err(&get), &CommandError::UnreadableState { problem: newer() });
    let file = scan_file(2);
    ok(core.handle(Input::Fact(Fact::ScanLoaded { scan: SCAN.into(), files: present(&file), variants: vec![variant("default", &file)], file: Box::new(file) })));
    ok(command(&mut core, Command::OpenScan { scan: SCAN.into(), variant: VariantId::first() }));
}

#[test]
fn files_restored_from_their_bak_are_told() {
    let mut core = opened(1);
    let files = vec![std::path::PathBuf::from("/scans/portra/.halid/scan.json")];
    let out = ok(core.handle(Input::Fact(Fact::Restored { files: files.clone() })));
    assert!(out.batch.events.contains(&Event::Restored { files }));
}

#[test]
fn removing_a_roll_never_deletes_files() {
    let mut core = opened(2);
    let out = ok(command(&mut core, Command::RemoveFromLibrary { target: RemoveTarget::Roll { roll: ROLL.into() } }));
    assert!(out.batch.events.contains(&Event::RollsRemoved { rolls: vec![ROLL.into()] }));
    assert!(out.batch.events.contains(&Event::ScanClosed));
    assert!(!out.effects.iter().any(|e| matches!(e, Effect::DeleteVariant { .. })));
    assert_eq!(writes(&out), [DocRef::Library]);
    assert!(library(&mut core).is_empty());
}

#[test]
fn a_scan_removed_and_added_back_starts_afresh() {
    // What the core learned of its frames goes with the scan: their undo
    // histories, their renders and their captures' sizes.
    let mut core = opened(2);
    let out = ok(act(&mut core, 1, step(LabControl::D, true)));
    let rev = changed_frames(&out)[0].rev;
    ok(core.handle(Input::Fact(Fact::Rendered { scan: SCAN.into(), variant: VariantId::first(), frame: FrameId::for_index(1), rev, stats: stats(0.5), capture: [6000, 4000] })));
    let before = frame_views(&mut core).remove(0);
    assert!(before.can_undo && before.stats.is_some() && before.layout.is_some());
    let Some(Doc::Scan { file, .. }) = core.document(&DocRef::Scan { scan: SCAN.into() }) else { panic!("loaded") };
    let Some(Doc::Variant { variant, .. }) = core.document(&DocRef::Variant { scan: SCAN.into(), variant: VariantId::first() }) else { panic!("loaded") };
    ok(command(&mut core, Command::RemoveFromLibrary { target: RemoveTarget::Roll { roll: ROLL.into() } }));
    // Its folder, imported again: the same scan, as it was saved.
    let state = FolderState::Saved { scan: Box::new(ExistingScan { file: (*file).clone(), variants: vec![variant] }) };
    let import = FolderImport { path: "/scans/portra".into(), files: present(&file), target: ImportTarget::NewRoll { meta: meta() }, setup: None, scan_date: None, state };
    ok(core.handle(Input::Fact(Fact::Import(Box::new(import)))));
    ok(command(&mut core, Command::OpenScan { scan: SCAN.into(), variant: VariantId::first() }));
    let after = frame_views(&mut core).remove(0);
    assert_eq!(after.edit, before.edit, "its settings, as saved");
    assert!(!after.can_undo, "no history");
    assert_eq!(after.stats, None, "no render yet");
    assert!(after.layout.is_none(), "nor its capture's size");
}

// ---- the library query -----------------------------------------------------------------------

#[test]
fn the_query_result_follows_the_query_and_the_library() {
    let mut core = opened(1);
    let view = |out: &Output| out.batch.events.iter().find_map(|e| if let Event::LibraryView { view } = e { Some(view.clone()) } else { None });
    let q = query::LibraryQuery { search: "portra".into(), ..Default::default() };
    let out = ok(command(&mut core, Command::SetLibraryQuery { query: q.clone() }));
    assert_eq!(view(&out).unwrap().rolls, [RollId::from(ROLL)]);
    // The same query again: nothing new to say.
    assert!(view(&ok(command(&mut core, Command::SetLibraryQuery { query: q }))).is_none());
    // A change to the library that changes the result is sent.
    let out = ok(command(&mut core, Command::UpdateRollMeta { roll: ROLL.into(), patch: RollPatch { name: Some("HP5 test".into()), stock: Some(None), ..Default::default() } }));
    assert_eq!(view(&out).unwrap().rolls, Vec::<RollId>::new());
}

#[test]
fn a_snapshot_has_everything() {
    let mut core = opened(2);
    let out = ok(command(&mut core, Command::Snapshot));
    let kinds: Vec<&str> = out
        .batch
        .events
        .iter()
        .map(|e| match e {
            Event::Library { .. } => "library",
            Event::Preferences { .. } => "preferences",
            Event::PreviewMode { .. } => "previews",
            Event::LibraryView { .. } => "view",
            Event::ScanOpened { .. } => "scan",
            Event::Exports { .. } => "exports",
            _ => "other",
        })
        .collect();
    assert_eq!(kinds, ["library", "preferences", "previews", "scan", "exports", "view"]);
}

#[test]
fn the_preview_mode_follows_the_gpu_reports_and_the_preference() {
    let mut core = opened(1);
    let modes = |out: &Output| -> Vec<PreviewMode> {
        out.batch.events.iter().filter_map(|e| if let Event::PreviewMode { mode } = e { Some(mode.clone()) } else { None }).collect()
    };
    // Untested: the CPU, without the badge.
    let snap = ok(command(&mut core, Command::Snapshot));
    assert_eq!(modes(&snap), [PreviewMode { gpu: false, fallback: false, status: GpuStatus::Untested }]);
    // The fixtures, read back exactly as the CPU renders them: passed.
    let Outcome::Ok(Reply::GpuFixtures { c41, bw }) = command(&mut core, Command::GpuFixtures).response.outcome else { panic!() };
    assert_eq!((&c41.density[..4], &bw.look[..4]), (&b"FCDN"[..], &b"FCLK"[..]));
    let read_back = |film| {
        let cpu = halid_core::gpu::Fixture::new(film).render();
        cpu.data.iter().flat_map(|p| [p[0], p[1], p[2]].map(|v| (v * 255.0).round() as u8).into_iter().chain([255])).collect::<Vec<u8>>()
    };
    let report = GpuReport::SelfTest { renderer: "test".into(), ms: 3.0, c41: read_back(FilmType::C41), bw: read_back(FilmType::Bw) };
    let out = ok(command(&mut core, Command::ReportGpu { report }));
    assert!(modes(&out)[0].gpu);
    // Forced to the CPU, then back to Auto.
    let cpu = ok(command(&mut core, Command::SetPreference { control: Control::PreviewRendering, op: Op::Set { value: ControlValue::Text("cpu".into()) } }));
    assert_eq!(modes(&cpu).iter().map(|m| (m.gpu, m.fallback)).collect::<Vec<_>>(), [(false, false)]);
    ok(command(&mut core, Command::SetPreference { control: Control::PreviewRendering, op: Op::Reset }));
    // A lost context: the CPU, with the badge.
    let lost = ok(command(&mut core, Command::ReportGpu { report: GpuReport::Lost }));
    assert_eq!(modes(&lost).iter().map(|m| (m.gpu, m.fallback)).collect::<Vec<_>>(), [(false, true)]);
}

#[test]
fn sequence_numbers_count_inputs() {
    let mut core = opened(1);
    let a = command(&mut core, Command::GetCatalog).response.seq;
    let b = act(&mut core, 1, Action::Accept).response.seq;
    let c = command(&mut core, Command::DeleteVariant { scan: SCAN.into(), variant: VariantId::first() }).response.seq;
    assert_eq!((b, c), (a + 1, a + 2), "refused commands count too");
}

// ---- the settings registry ----------------------------------------------------------

#[test]
fn the_catalog_declares_every_control() {
    let out = ok(command(&mut opened(1), Command::GetCatalog));
    let Outcome::Ok(Reply::Catalog { controls, .. }) = out.response.outcome else { panic!() };
    assert_eq!(controls.iter().map(|c| c.control).collect::<Vec<_>>(), Control::ALL);
}

#[test]
fn a_frames_setting_changes_it_and_opens_it_again() {
    let mut core = opened(2);
    ok(act(&mut core, 1, Action::Accept));
    let out = ok(act(&mut core, 1, control(Control::Rotate, nudge(true))));
    assert_eq!(out.response.outcome, Outcome::Ok(Reply::Changed { frames: 1 }));
    let f = &frames(&mut core)[0];
    assert_eq!((f.geometry.rotate90, f.state), (1, FrameState::Corrected), "turned, and no longer accepted (FR-LAB-07)");
    assert_eq!(renders(&out).len(), 1);
    // Back at every default: auto again.
    ok(act(&mut core, 1, control(Control::Rotate, Op::Reset)));
    assert_eq!(frames(&mut core)[0].state, FrameState::Auto);
}

#[test]
fn a_variants_setting_renders_every_frame_and_keeps_their_states() {
    let mut core = opened(3);
    ok(act(&mut core, 2, Action::Accept));
    let out = ok(act(&mut core, 1, control(Control::ClipHigh, Op::Set { value: ControlValue::Number(0.5) })));
    assert_eq!(out.response.outcome, Outcome::Ok(Reply::Changed { frames: 3 }));
    assert!((variant_view(&mut core).levels.clip_high - 0.005).abs() < 1e-7, "0.5%");
    assert_eq!(renders(&out).len(), 3, "every frame renders again");
    assert!(out.effects.iter().any(|e| matches!(e, Effect::Analyse { .. })), "with the roll's levels");
    assert_eq!(frames(&mut core)[1].state, FrameState::Accepted);
    // Any frame undoes it: it touched them all.
    ok(command(&mut core, Command::Undo { frame: FrameId::for_index(3) }));
    assert!((variant_view(&mut core).levels.clip_high - 0.001).abs() < 1e-7);
}

#[test]
fn a_drag_is_one_step_to_undo() {
    let mut core = opened(2);
    let set = |x: f32| Op::Set { value: ControlValue::Number(x) };
    let drag = |control: Control, op: Op| Action::Control { control, op, drag: true };
    // A frame's black point dragged: its first step, then the rest.
    ok(act(&mut core, 1, control(Control::BlackR, set(0.02))));
    for x in [0.04, 0.06, 0.08] {
        ok(act(&mut core, 1, drag(Control::BlackR, set(x))));
    }
    assert!((frames(&mut core)[0].fine_tune.black[0] - 0.08).abs() < 1e-6);
    ok(command(&mut core, Command::Undo { frame: FrameId::for_index(1) }));
    assert_eq!(frames(&mut core)[0].fine_tune.black, [0.0; 3], "the whole drag undone");
    // The variant's clip point dragged.
    ok(act(&mut core, 1, control(Control::ClipLow, set(0.5))));
    ok(act(&mut core, 2, drag(Control::ClipLow, set(1.0))));
    ok(command(&mut core, Command::Undo { frame: FrameId::for_index(1) }));
    assert!((variant_view(&mut core).levels.clip_low - 0.001).abs() < 1e-7);
}

#[test]
fn a_run_of_steps_is_one_step_to_undo() {
    let mut core = opened(2);
    let run = |up: bool| Action::Step { control: LabControl::D, direction: if up { Direction::Increase } else { Direction::Decrease }, coarse: false, run: true };
    // W held: its first step, then the rest of the run, S among them.
    ok(act(&mut core, 1, step(LabControl::D, true)));
    for up in [true, true, false, true] {
        ok(act(&mut core, 1, run(up)));
    }
    assert_eq!(frames(&mut core)[0].lab.d, 3);
    let undo = |core: &mut Core| ok(command(core, Command::Undo { frame: FrameId::for_index(1) }));
    undo(&mut core);
    assert_eq!(frames(&mut core)[0].lab.d, 0, "the whole run undone");
    ok(command(&mut core, Command::Redo { frame: FrameId::for_index(1) }));
    assert_eq!(frames(&mut core)[0].lab.d, 3, "and redone");
    // A run after another change is its own: undoing it leaves that change.
    ok(act(&mut core, 1, step(LabControl::C, true)));
    ok(act(&mut core, 1, step(LabControl::D, true)));
    ok(act(&mut core, 1, run(true)));
    undo(&mut core);
    assert_eq!((frames(&mut core)[0].lab.d, frames(&mut core)[0].lab.c), (3, 1));
}

#[test]
fn preferences_are_set_whole_and_clamped() {
    let mut core = opened(1);
    let out = act(&mut core, 1, control(Control::StepDensity, nudge(true)));
    assert_eq!(err(&out), &CommandError::WrongScope { control: Control::StepDensity, scope: Scope::Preferences });
    let mut p = Preferences::default();
    p.lab.step_density = 9.0;
    let out = ok(command(&mut core, Command::SetPreferences { preferences: p }));
    let saved = out.batch.events.iter().find_map(|e| if let Event::Preferences { preferences, .. } = e { Some(preferences.clone()) } else { None }).unwrap();
    assert_eq!(saved.lab.step_density, 0.2);
}

#[test]
fn levels_lock_at_the_last_render() {
    let mut core = opened(1);
    let lock = control(Control::Levels, Op::Set { value: ControlValue::Text("locked".into()) });
    assert_eq!(err(&act(&mut core, 1, lock.clone())), &CommandError::NotRendered);
    let levels = Levels { lo: [0.1, 0.2, 0.3], hi: [1.1, 1.2, 1.3] };
    let rev = changed_frames(&ok(act(&mut core, 1, step(LabControl::D, true))))[0].rev;
    let stats = RenderStats { levels: Some(levels), ..stats(0.0) };
    ok(core.handle(Input::Fact(Fact::Rendered { scan: SCAN.into(), variant: VariantId::first(), frame: FrameId::for_index(1), rev, stats, capture: [6000, 4000] })));
    ok(act(&mut core, 1, lock));
    assert_eq!(frames(&mut core)[0].levels, Some(levels));
}

#[test]
fn colour_and_the_fine_tune_reset_on_their_own() {
    let mut core = opened(1);
    ok(act(&mut core, 1, step(LabControl::D, true)));
    ok(act(&mut core, 1, step(LabControl::C, true)));
    ok(act(&mut core, 1, step(LabControl::Y, false)));
    ok(act(&mut core, 1, control(Control::WhiteG, Op::Set { value: ControlValue::Number(0.2) })));
    ok(act(&mut core, 1, Action::ResetColour));
    let f = &frames(&mut core)[0];
    assert_eq!((f.lab.d, f.lab.c, f.lab.y), (1, 0, 0), "D stays");
    ok(act(&mut core, 1, Action::ResetFineTune));
    assert!(frames(&mut core)[0].fine_tune.is_zero());
    ok(command(&mut core, Command::Undo { frame: FrameId::for_index(1) }));
    assert_eq!(frames(&mut core)[0].fine_tune.white, [0.2; 3], "one undo brings the points back");
}

#[test]
fn ctrl_backspace_resets_the_corrections_and_keeps_the_geometry() {
    let mut core = opened(1);
    ok(act(&mut core, 1, step(LabControl::M, true)));
    ok(act(&mut core, 1, control(Control::WhiteR, Op::Set { value: ControlValue::Number(-0.05) })));
    ok(act(&mut core, 1, control(Control::Flip, nudge(true))));
    ok(act(&mut core, 1, Action::ResetCorrections));
    let f = &frames(&mut core)[0];
    assert_eq!((f.lab.m, f.fine_tune.is_zero(), f.geometry.flip), (0, true, true));
}

#[test]
fn the_crop_and_the_corners_are_set_in_their_views() {
    let mut core = opened(1);
    let crop = Crop { x: 0.1, y: 0.1, w: 0.5, h: 0.5 };
    assert_eq!(err(&act(&mut core, 1, Action::SetCrop { crop })), &CommandError::NoCapture);
    let rev = changed_frames(&ok(act(&mut core, 1, step(LabControl::D, true))))[0].rev;
    ok(core.handle(Input::Fact(Fact::Rendered { scan: SCAN.into(), variant: VariantId::first(), frame: FrameId::for_index(1), rev, stats: stats(0.0), capture: [6000, 4000] })));
    let out = ok(act(&mut core, 1, Action::SetCrop { crop }));
    assert!(out.effects.iter().any(|e| matches!(e, Effect::Analyse { .. })), "the levels follow the crop (FR-LVL-06)");
    let c = frames(&mut core)[0].geometry.crop.expect("a crop");
    assert!((c.w / c.h - 1.0).abs() < 1e-3 && c.w <= 0.5 + 1e-6, "kept at 3:2 in pixels: {c:?}");
    ok(act(&mut core, 1, Action::PlaceCorners { corners: [[0.1, 0.1], [0.9, 0.1], [0.9, 0.9], [0.1, 0.9]] }));
    let g = frames(&mut core)[0].geometry.clone();
    assert_eq!(g.corners.map(|c| (c.origin, c.points[2])), Some((CornerOrigin::Placed, [5400.0, 3600.0])));
    assert_eq!(g.crop, None, "a new frame: its largest crop");
}

/// The open scan's frames as the UI gets them.
fn frame_views(core: &mut Core) -> Vec<FrameView> {
    let out = command(core, Command::Snapshot);
    out.batch.events.into_iter().find_map(|e| if let Event::ScanOpened { snapshot } = e { Some(snapshot.frames) } else { None }).expect("a scan is open")
}

#[test]
fn opening_a_scan_finds_its_frames_again() {
    let mut core = opened(2);
    ok(command(&mut core, Command::CloseScan));
    let out = ok(command(&mut core, Command::OpenScan { scan: SCAN.into(), variant: VariantId::first() }));
    assert!(out.effects.iter().any(|e| matches!(e, Effect::Analyse { .. })), "detection again, from the cache");
}

#[test]
fn a_crop_and_corners_drawn_on_screen_land_where_they_were_drawn() {
    let mut core = opened(1);
    let fit_holding = |core: &mut Core, crop, hold| match command(core, Command::FitCrop { frame: FrameId::for_index(1), crop, hold, drawn_in: None }).response.outcome {
        Outcome::Ok(Reply::Crop { crop, .. }) => crop,
        other => panic!("{other:?}"),
    };
    let fit = |core: &mut Core, crop| fit_holding(core, crop, CropHold::Centre);
    assert_eq!(err(&command(&mut core, Command::FitCrop { frame: FrameId::for_index(1), crop: None, hold: CropHold::Centre, drawn_in: None })), &CommandError::NoCapture);
    let rev = changed_frames(&ok(act(&mut core, 1, step(LabControl::D, true))))[0].rev;
    ok(core.handle(Input::Fact(Fact::Rendered { scan: SCAN.into(), variant: VariantId::first(), frame: FrameId::for_index(1), rev, stats: stats(0.0), capture: [6000, 4000] })));
    // Detection: the layout says where it found the frame.
    let found = Corners { points: [[300.0, 200.0], [5700.0, 200.0], [5700.0, 3800.0], [300.0, 3800.0]], origin: CornerOrigin::Detected };
    ok(core.handle(Input::Fact(Fact::FrameDetected { scan: SCAN.into(), frame: FrameId::for_index(1), corners: Some(found) })));
    let layout = frame_views(&mut core)[0].layout.clone().expect("rendered");
    assert_eq!(layout.detected, Some([[0.05, 0.05], [0.95, 0.05], [0.95, 0.95], [0.05, 0.95]]));
    assert_eq!(fit(&mut core, None), layout.crop, "none: the largest, as the frame has it");
    // A draft drawn in the frame view, fitted and set, is where the view shows the crop.
    let draft = fit(&mut core, Some(Crop { x: 0.3, y: 0.2, w: 0.45, h: 0.3 }));
    // Moved past the picture's edge, it keeps its size (#68).
    let moved = fit_holding(&mut core, Some(Crop { x: draft.x + 0.5, ..draft }), CropHold::Size);
    assert!((moved.w - draft.w).abs() < 1e-5 && (moved.x + moved.w - 1.0).abs() < 1e-5, "{draft:?} → {moved:?}");
    ok(act(&mut core, 1, Action::SetCrop { crop: draft }));
    let shown = frame_views(&mut core)[0].layout.clone().expect("rendered").crop;
    for (a, b) in [(draft.x, shown.x), (draft.y, shown.y), (draft.w, shown.w), (draft.h, shown.h)] {
        assert!((a - b).abs() < 1e-5, "{draft:?} vs {shown:?}");
    }
    // Corners placed in the capture view are where it shows them; detection is still known.
    let placed = [[0.1, 0.12], [0.88, 0.1], [0.9, 0.9], [0.11, 0.87]];
    ok(act(&mut core, 1, Action::PlaceCorners { corners: placed }));
    let layout = frame_views(&mut core)[0].layout.clone().expect("rendered");
    for (a, b) in layout.corners.iter().flatten().zip(placed.iter().flatten()) {
        assert!((a - b).abs() < 1e-6, "{:?} vs {placed:?}", layout.corners);
    }
    assert!(layout.detected.is_some());
}

#[test]
fn copy_and_paste_by_group() {
    let mut core = opened(3);
    assert_eq!(err(&command(&mut core, Command::Paste { frames: vec![FrameId::for_index(2)], groups: None })), &CommandError::NothingCopied);
    ok(act(&mut core, 1, step(LabControl::Y, true)));
    ok(act(&mut core, 1, control(Control::Straighten, nudge(true))));
    let copied = |out: &Output| {
        out.batch.events.iter().find_map(|e| if let Event::Clipboard { copied } = e { Some((copied.index, copied.steps.y, copied.groups.clone())) } else { None })
    };
    let out = ok(command(&mut core, Command::CopySettings { frame: FrameId::for_index(1) }));
    assert_eq!(copied(&out), Some((1, 1, PasteGroup::ALL.to_vec())), "what the paste dialog shows");
    let two_three = vec![FrameId::for_index(2), FrameId::for_index(3)];
    let out = ok(command(&mut core, Command::Paste { frames: two_three.clone(), groups: Some(vec![PasteGroup::Lab]) }));
    assert_eq!(out.response.outcome, Outcome::Ok(Reply::Changed { frames: 2 }));
    assert_eq!(copied(&out), Some((1, 1, vec![PasteGroup::Lab])), "the groups a plain paste takes now");
    let f = frames(&mut core);
    assert_eq!((f[1].lab.y, f[1].geometry.straighten), (1, 0.0), "the Lab steps only");
    // The next paste takes the last choice of groups; undo takes it back from both.
    ok(command(&mut core, Command::Undo { frame: FrameId::for_index(3) }));
    assert!(frames(&mut core)[1..].iter().all(|f| f.lab.y == 0));
    ok(command(&mut core, Command::Paste { frames: two_three, groups: None }));
    assert!(frames(&mut core)[1..].iter().all(|f| f.lab.y == 1 && f.geometry.straighten == 0.0));
}

#[test]
fn pick_neutral_sets_whole_colour_steps_and_keeps_the_density() {
    let mut core = opened(1);
    // Red reads 0.1 above the others: +C to bring it down.
    let sampled = |core: &mut Core| {
        core.handle(Input::Fact(Fact::NeutralSampled { scan: SCAN.into(), variant: VariantId::first(), frame: FrameId::for_index(1), n: [0.6, 0.5, 0.5], apply: true }))
    };
    ok(sampled(&mut core));
    let lab = frames(&mut core)[0].lab;
    // n − mean: +0.067 on red, −0.033 on green and blue; a step moves N by 0.02/g = 0.0064.
    assert_eq!((lab.c, lab.m, lab.y, lab.d), (10, -5, -5, 0));
    ok(command(&mut core, Command::Undo { frame: FrameId::for_index(1) }));
    assert_eq!(frames(&mut core)[0].lab, LabCorrection::default(), "one undo");
    ok(command(&mut core, Command::UpdateRollMeta { roll: ROLL.into(), patch: RollPatch { stock: Some(Some(stock("ilford-hp5-plus"))), ..Default::default() } }));
    assert_eq!(err(&sampled(&mut core)), &CommandError::Inactive { control: LabControl::C }, "not on B&W");
}

#[test]
fn the_base_eyedropper_takes_the_rebate_only() {
    let mut core = opened(3);
    let sampled = |core: &mut Core, on| {
        core.handle(Input::Fact(Fact::BaseSampled { scan: SCAN.into(), variant: VariantId::first(), frame: FrameId::for_index(2), on, base: Some([0.8, 0.45, 0.25]), apply: true }))
    };
    assert_eq!(err(&sampled(&mut core, Surface::Image)), &CommandError::NotOnRebate { on: Surface::Image });
    let out = ok(sampled(&mut core, Surface::Rebate));
    assert_eq!(renders(&out).len(), 3, "every frame's base");
    let base = variant_view(&mut core).base;
    assert_eq!((base.mode, base.rgb, base.frame), (BaseMode::Manual, Some([0.8, 0.45, 0.25]), Some(2)));
    ok(command(&mut core, Command::Undo { frame: FrameId::for_index(1) }));
    assert_eq!(variant_view(&mut core).base.mode, BaseMode::Auto);
}

#[test]
fn the_views_carry_each_controls_value() {
    let mut core = opened(1);
    let out = ok(act(&mut core, 1, control(Control::Flip, nudge(true))));
    assert_eq!(changed_frames(&out)[0].controls.get(&Control::Flip), Some(&ControlValue::Toggle(true)));
    assert_eq!(variant_view(&mut core).controls.get(&Control::LevelsFrom), Some(&ControlValue::Text("roll".into())));
    // A preference, changed by its control.
    let out = ok(command(&mut core, Command::SetPreference { control: Control::CoarseMultiplier, op: nudge(true) }));
    let controls = out.batch.events.iter().find_map(|e| if let Event::Preferences { controls, .. } = e { Some(controls.clone()) } else { None }).unwrap();
    assert_eq!(controls.get(&Control::CoarseMultiplier), Some(&ControlValue::Text("8".into())));
    assert_eq!(err(&command(&mut core, Command::SetPreference { control: Control::Flip, op: Op::Reset })), &CommandError::WrongScope { control: Control::Flip, scope: Scope::Frame });
}

#[test]
fn the_samplers_can_look_without_changing_anything() {
    let mut core = opened(1);
    let before = frames(&mut core);
    let out = ok(core.handle(Input::Fact(Fact::NeutralSampled { scan: SCAN.into(), variant: VariantId::first(), frame: FrameId::for_index(1), n: [0.6, 0.5, 0.5], apply: false })));
    assert_eq!(out.response.outcome, Outcome::Ok(Reply::NeutralPicked { steps: LabCorrection { c: 10, m: -5, y: -5, ..Default::default() } }));
    let out = ok(core.handle(Input::Fact(Fact::BaseSampled { scan: SCAN.into(), variant: VariantId::first(), frame: FrameId::for_index(1), on: Surface::Image, base: Some([0.5; 3]), apply: false })));
    assert_eq!(out.response.outcome, Outcome::Ok(Reply::BaseProbed { on: Surface::Image, base: Some([0.5; 3]) }), "not used: no refusal");
    assert!(out.effects.is_empty());
    assert_eq!(frames(&mut core), before);
    assert_eq!(variant_view(&mut core).base.mode, BaseMode::Auto);
}

// ---- renders ----------------------------------------------------------------------------------

fn stats(ev: f32) -> RenderStats {
    RenderStats { histogram: vec![vec![1.0, 2.0], vec![1.0, 2.0], vec![1.0, 2.0]], clip_low: 0.0, clip_high: 0.01, ev, levels: None, points: None, density: Vec::new() }
}

#[test]
fn renders_of_the_open_scan_reach_the_ui_and_stale_ones_are_dropped() {
    let mut core = opened(2);
    let out = ok(act(&mut core, 1, Action::Accept));
    let rev = changed_frames(&out)[0].rev;
    let rendered = |rev| Input::Fact(Fact::Rendered { scan: SCAN.into(), variant: VariantId::first(), frame: FrameId::for_index(1), rev, stats: stats(0.5), capture: [6000, 4000] });
    let out = ok(core.handle(rendered(rev)));
    // The first render says how big the capture is: the frame comes again,
    // with where its overlays sit (a 6000 × 4000 capture, 35mm: 3:2).
    let [Event::FramesChanged { frames }, last] = out.batch.events.as_slice() else { panic!("{:?}", out.batch.events) };
    assert_eq!(frames[0].layout.as_ref().map(|l| l.output_size), Some([6000.0, 4000.0]));
    assert_eq!(last, &Event::FrameRendered { frame: FrameId::for_index(1), rev, stats: stats(0.5) });
    let out = ok(core.handle(rendered(rev)));
    assert_eq!(out.batch.events, [Event::FrameRendered { frame: FrameId::for_index(1), rev, stats: stats(0.5) }], "the size is known now");
    // A render of an older revision arrives late: dropped.
    let out = ok(core.handle(rendered(rev - 1)));
    assert!(out.batch.events.is_empty());
    // The latest stats come with the frame from then on.
    let out = ok(command(&mut core, Command::Snapshot));
    let snapshot = out.batch.events.iter().find_map(|e| if let Event::ScanOpened { snapshot } = e { Some(snapshot.clone()) } else { None }).unwrap();
    assert_eq!(snapshot.frames[0].stats, Some(stats(0.5)));
}

// ---- analysis and rendering ---------------------------------------------------------------

fn renders(out: &Output) -> Vec<&RenderFrame> {
    out.effects.iter().filter_map(|e| if let Effect::Render { frames, .. } = e { Some(frames) } else { None }).flatten().collect()
}

#[test]
fn a_render_carries_each_frames_settings_and_look() {
    let mut core = opened(3);
    let out = ok(act(&mut core, 2, step(LabControl::D, true)));
    let Some(Effect::Render { source, look, frames, .. }) = out.effects.iter().find(|e| matches!(e, Effect::Render { .. })) else { panic!() };
    assert_eq!(source.folder, std::path::PathBuf::from("/scans/portra"));
    assert_eq!(look.film_type, FilmType::C41);
    assert_eq!(frames.len(), 1);
    assert_eq!((frames[0].index, frames[0].edit.lab.d), (2, 1));
    // The look follows the settings, and names the frame's thumbnail in the library.
    let before = frames[0].look.clone();
    let out = ok(act(&mut core, 2, step(LabControl::D, false)));
    let after = &renders(&out)[0].look;
    assert_ne!(&before, after);
    let roll = library(&mut core).remove(0);
    let summary = roll.scans[0].summary.clone().unwrap();
    assert_eq!(&summary.variants[0].looks[1], after);
}

#[test]
fn an_analysis_sets_the_base_and_levels_and_renders_every_frame_again() {
    let mut core = opened(3);
    let levels = halid_core::Levels { lo: [0.1; 3], hi: [1.2; 3] };
    let analysed = |base| Input::Fact(Fact::Analysed { scan: SCAN.into(), variant: VariantId::first(), base, roll: Some(levels) });
    let out = ok(core.handle(analysed(Some([0.8, 0.5, 0.3]))));
    assert_eq!(renders(&out).len(), 3, "a new look for every frame");
    assert_eq!(changed_frames(&out).len(), 3, "the open variant's frames, with new revisions");
    assert!(out.batch.events.iter().any(|e| matches!(e, Event::VariantChanged { variant } if variant.base.rgb == Some([0.8, 0.5, 0.3]) && variant.levels.roll == Some(levels))));
    assert!(writes(&out).contains(&DocRef::Variant { scan: SCAN.into(), variant: VariantId::first() }));
    // The same analysis again changes nothing.
    let out = ok(core.handle(analysed(Some([0.8, 0.5, 0.3]))));
    assert!(out.effects.is_empty() && out.batch.events.is_empty());
}

#[test]
fn skipping_asks_for_new_roll_levels_and_keeps_every_frames_steps() {
    let mut core = opened(3);
    ok(act(&mut core, 1, step(LabControl::D, true)));
    let out = ok(act(&mut core, 2, Action::ToggleSkip));
    let Some(Effect::Analyse { frames: analysed, .. }) = out.effects.iter().find(|e| matches!(e, Effect::Analyse { .. })) else { panic!("FR-LVL-06") };
    assert_eq!(analysed.iter().map(|f| f.skipped).collect::<Vec<_>>(), [false, true, false]);
    let roll = Some(halid_core::Levels { lo: [0.2; 3], hi: [1.1; 3] });
    ok(core.handle(Input::Fact(Fact::Analysed { scan: SCAN.into(), variant: VariantId::first(), base: None, roll })));
    let edits = frames(&mut core);
    assert_eq!(edits.iter().map(|e| e.lab.d).collect::<Vec<_>>(), [1, 0, 0], "the steps stay (FR-LVL-06)");
}

// ---- preferences ------------------------------------------------------------------------------

fn set_prefs(core: &mut Core, f: impl FnOnce(&mut Preferences)) -> Output {
    let mut p = Preferences::default();
    f(&mut p);
    ok(command(core, Command::SetPreferences { preferences: p }))
}

#[test]
fn preferences_are_saved_and_sent_with_the_snapshot() {
    let mut core = opened(2);
    let out = set_prefs(&mut core, |p| p.keys = KeyPreset::Numpad);
    assert!(writes(&out).contains(&DocRef::Preferences));
    assert!(renders(&out).is_empty(), "a key preset changes no render");
    let snap = command(&mut core, Command::Snapshot);
    assert!(snap.batch.events.iter().any(|e| matches!(e, Event::Preferences { preferences, .. } if preferences.keys == KeyPreset::Numpad)));
    // The same again: nothing to save.
    assert!(set_prefs(&mut core, |p| p.keys = KeyPreset::Numpad).effects.is_empty());
}

#[test]
fn an_inverted_convention_turns_the_keys_round_but_not_the_steps() {
    let mut core = opened(2);
    ok(act(&mut core, 2, step(LabControl::D, true)));
    let out = set_prefs(&mut core, |p| p.steps.invert_density = true);
    assert!(renders(&out).is_empty(), "the stored steps render as they did");
    // Frame 2's D+1 reads D−1 now.
    let f2 = changed_frames(&out).into_iter().find(|f| f.index == 2).unwrap();
    assert_eq!((f2.edit.lab.d, f2.steps.d), (1, -1));
    // +D now lightens: stored as −1 in print density, read as +1 (FR-LAB-05).
    let out = ok(act(&mut core, 1, step(LabControl::D, true)));
    assert_eq!((changed_frames(&out)[0].edit.lab.d, changed_frames(&out)[0].steps.d), (-1, 1));
    let out = ok(act(&mut core, 1, step(LabControl::C, true)));
    assert_eq!(changed_frames(&out)[0].edit.lab.c, 1, "colour keeps its convention");
}

#[test]
fn new_step_sizes_render_every_loaded_frame_again_under_new_looks() {
    let mut core = opened(3);
    let looks = |core: &mut Core| library(core)[0].scans[0].summary.as_ref().unwrap().variants[0].looks.clone();
    let before = looks(&mut core);
    let out = set_prefs(&mut core, |p| p.lab.step_density = 0.04);
    assert_eq!(renders(&out).len(), 3);
    assert_eq!(changed_frames(&out).len(), 3, "the open frames' new revisions");
    let after = looks(&mut core);
    assert!(before.iter().zip(&after).all(|(a, b)| a != b), "new thumbnails");
}

// ---- the scan-setup library (FR-LENS-02) and flat-field files (FR-LENS-03) ----

/// A scan imported with the LED stand's setup and flat: its ID.
fn led_scan(core: &mut Core) -> ScanId {
    let out = import_with(core, Some(draft("Copy stand · LED panel", Some("/flats/a.NEF"))));
    let Outcome::Ok(Reply::Imported { scan, .. }) = out.response.outcome else { panic!() };
    scan
}

/// What a scan's frames were analysed with, by the effects of an input.
fn sources(out: &Output, scan: &ScanId) -> Vec<Source> {
    out.effects.iter().filter_map(|e| if let Effect::Analyse { scan: s, source, .. } = e { (s == scan).then(|| source.clone()) } else { None }).collect()
}

fn setup_views(core: &mut Core) -> Vec<SetupView> {
    let out = command(core, Command::Snapshot);
    out.batch.events.into_iter().find_map(|e| if let Event::Library { setups, .. } = e { Some(setups) } else { None }).unwrap()
}

fn new_setup(core: &mut Core, name: &str) -> ScanSetup {
    let Outcome::Ok(Reply::Setup { setup }) = command(core, Command::CreateSetup { name: name.into() }).response.outcome else { panic!() };
    setup
}

#[test]
fn editing_or_deleting_a_setup_leaves_every_scan_as_it_was() {
    let mut core = opened(1);
    let scan = led_scan(&mut core);
    let id = setup_views(&mut core)[0].setup.id.clone();
    for c in [
        Command::UpdateSetup { setup: id.clone(), patch: SetupPatch { k1: Some(0.02), lens: Some("Nikkor 60mm".into()), ..Default::default() } },
        Command::SetSetupFlat { setup: id.clone(), flat: Some("/flats/z.NEF".into()) },
        Command::DeleteSetup { setup: id.clone() },
    ] {
        let out = ok(command(&mut core, c));
        assert!(sources(&out, &scan).is_empty(), "nothing renders again");
        assert!(!writes(&out).iter().any(|d| matches!(d, DocRef::Scan { .. })), "no scan is saved");
    }
    // The scan still renders with its own copy: the flat it was made with, k1 0.
    let spare = new_setup(&mut core, "Spare").id;
    let out = ok(command(&mut core, Command::SetScanSetup { scan: scan.clone(), setup: spare }));
    assert_eq!(sources(&out, &scan)[0].flat, None, "Spare has no flat");
    assert!(setup_views(&mut core).iter().all(|s| s.setup.id != id), "deleted");
}

#[test]
fn change_setup_renders_every_variant_with_the_new_flat_k1_and_mirror() {
    let mut core = opened(1);
    let scan = led_scan(&mut core);
    ok(command(&mut core, Command::CreateVariant { scan: scan.clone(), from: VariantSource::Duplicate { variant: VariantId::first() }, name: None }));
    let b = new_setup(&mut core, "Old light box");
    ok(command(&mut core, Command::UpdateSetup { setup: b.id.clone(), patch: SetupPatch { k1: Some(0.011), mirrored: Some(true), ..Default::default() } }));
    ok(command(&mut core, Command::SetSetupFlat { setup: b.id.clone(), flat: Some("/flats/old.NEF".into()) }));
    let out = ok(command(&mut core, Command::SetScanSetup { scan: scan.clone(), setup: b.id.clone() }));
    let s = sources(&out, &scan);
    assert_eq!(s.len(), 2, "both variants");
    assert!(s.iter().all(|s| s.flat.as_deref() == Some(std::path::Path::new("/flats/old.NEF")) && s.optics.k1 == 0.011 && s.optics.mirrored));
    let copy = written(&core, &out).into_iter().find_map(|d| if let Doc::Scan { file, .. } = d { file.scan.setup.clone() } else { None }).unwrap();
    assert_eq!((copy.id.as_str(), copy.k1, copy.mirrored), (b.id.as_str(), 0.011, true), "the scan's own copy");
    let views = setup_views(&mut core);
    assert_eq!(views[0].setup.id, b.id, "now the last used");
    assert_eq!((views[0].scans, views[1].scans), (1, 0), "the scan counts as Old light box's now");
    // The same setup again changes nothing.
    let out = ok(command(&mut core, Command::SetScanSetup { scan: scan.clone(), setup: b.id }));
    assert!(sources(&out, &scan).is_empty());
}

#[test]
fn a_mirrored_setup_renders_the_open_scan_again_and_its_view_shows_the_flip() {
    let mut core = opened(2);
    // The first render tells the capture's size: the frame has a layout.
    let rev = changed_frames(&ok(act(&mut core, 1, Action::Accept)))[0].rev;
    ok(core.handle(Input::Fact(Fact::Rendered { scan: SCAN.into(), variant: VariantId::first(), frame: FrameId::for_index(1), rev, stats: stats(0.0), capture: [6000, 4000] })));
    let mirror = new_setup(&mut core, "Base side");
    ok(command(&mut core, Command::UpdateSetup { setup: mirror.id.clone(), patch: SetupPatch { mirrored: Some(true), ..Default::default() } }));
    let out = ok(command(&mut core, Command::SetScanSetup { scan: SCAN.into(), setup: mirror.id }));
    // A mirror leaves the base and levels as they were, so the analysis
    // won't render the frames again: they render now.
    assert_eq!(renders(&out).len(), 2);
    let frames = out.batch.events.iter().find_map(|e| if let Event::FramesChanged { frames } = e { Some(frames) } else { None }).expect("the frames, again");
    assert_eq!(frames[0].layout.as_ref().map(|l| l.turn.flip), Some(true), "the view shows the frame flipped back");
    // `]` and `.` turn it clockwise as shown, and Copy reads it as shown.
    ok(act(&mut core, 1, control(Control::Rotate, nudge(true))));
    let out = ok(act(&mut core, 1, control(Control::Straighten, nudge(true))));
    let view = &changed_frames(&out)[0];
    assert_eq!((view.edit.geometry.rotate90, view.edit.geometry.straighten), (3, -0.1), "kept before the flip");
    assert_eq!((&view.controls[&Control::Rotate], &view.controls[&Control::Straighten]), (&ControlValue::Text("90".into()), &ControlValue::Number(0.1)));
    let out = ok(command(&mut core, Command::CopySettings { frame: FrameId::for_index(1) }));
    let copied = out.batch.events.iter().find_map(|e| if let Event::Clipboard { copied } = e { Some(copied.controls.clone()) } else { None }).unwrap();
    assert_eq!(copied[&Control::Rotate], ControlValue::Text("90".into()));
}

#[test]
fn a_missing_flat_renders_without_it_until_it_is_located() {
    let mut core = opened(1);
    let out = import_with(&mut core, Some(draft("Copy stand · LED panel", Some("/flats/a.NEF"))));
    assert!(
        out.effects.iter().any(|e| matches!(e, Effect::CheckFlats { flats } if flats.iter().any(|f| f == std::path::Path::new("/flats/a.NEF")))),
        "the shell checks a new flat-field file"
    );
    let Outcome::Ok(Reply::Imported { scan, .. }) = out.response.outcome else { panic!() };
    let missing = FlatCheck { flat: "/flats/a.NEF".into(), state: FlatState::Missing };
    let out = ok(core.handle(Input::Fact(Fact::FlatsChecked { flats: vec![missing.clone()] })));
    assert_eq!(sources(&out, &scan)[0].flat, None, "it renders without it");
    assert!(out.batch.events.iter().any(|e| matches!(e, Event::Flats { flats } if flats == std::slice::from_ref(&missing))));
    // The same news again: nothing renders again.
    let out = ok(core.handle(Input::Fact(Fact::FlatsChecked { flats: vec![missing] })));
    assert!(sources(&out, &scan).is_empty());
    // Located: the scan's copy points to it, and it renders with it.
    let out = ok(command(&mut core, Command::RelinkFlat { scan: scan.clone(), flat: "/flats/moved/a.NEF".into() }));
    assert_eq!(sources(&out, &scan)[0].flat.as_deref(), Some(std::path::Path::new("/flats/moved/a.NEF")));
    assert!(out.effects.iter().any(|e| matches!(e, Effect::CheckFlats { flats } if flats == &[std::path::PathBuf::from("/flats/moved/a.NEF")])));
    // The library's setup that used the same file follows it.
    let stand = setup_views(&mut core).into_iter().find(|v| v.setup.name == "Copy stand · LED panel").unwrap();
    assert_eq!(stand.setup.flat_field.as_deref(), Some("/flats/moved/a.NEF"));
}

#[test]
fn setup_names_stay_unique_and_new_setups_come_last() {
    let mut core = opened(1);
    led_scan(&mut core);
    let a = new_setup(&mut core, " New   setup ");
    let b = new_setup(&mut core, "New setup");
    assert_eq!((a.name.as_str(), b.name.as_str()), ("New setup", "New setup 2"));
    let rename = |core: &mut Core, name: &str| command(core, Command::UpdateSetup { setup: b.id.clone(), patch: SetupPatch { name: Some(name.into()), ..Default::default() } });
    assert_eq!(err(&rename(&mut core, "New setup")), &CommandError::NameTaken { name: "New setup".into() });
    assert_eq!(err(&command(&mut core, Command::CreateSetup { name: " ".into() })), &CommandError::EmptyName);
    ok(rename(&mut core, "Valoi"));
    let views = setup_views(&mut core);
    let names: Vec<&str> = views.iter().map(|s| s.setup.name.as_str()).collect();
    assert_eq!(names, ["Copy stand · LED panel", "New setup", "Valoi"]);
    // How each is used: the stand's one scan, its folder what flats are checked against.
    assert_eq!((views[0].scans, views[1].scans), (1, 0));
    assert!(views[0].folder.is_some() && views[1].folder.is_none() && views[1].last_used.is_none());
    // A magnification of 0 and an empty lens are none.
    ok(command(&mut core, Command::UpdateSetup { setup: a.id.clone(), patch: SetupPatch { lens: Some(" ".into()), magnification: Some(0.0), ..Default::default() } }));
    let a = setup_views(&mut core).into_iter().find(|s| s.setup.id == a.id).unwrap();
    assert_eq!((a.setup.lens, a.setup.magnification), (None, None));
}

// ---- the roll page's Conversion section (FR-LIB-13) ----

#[test]
fn the_roll_page_reads_and_changes_any_variant() {
    let mut core = opened(2);
    let Outcome::Ok(Reply::VariantCreated { variant }) =
        command(&mut core, Command::CreateVariant { scan: SCAN.into(), from: VariantSource::Auto, name: None }).response.outcome
    else {
        panic!()
    };
    let Outcome::Ok(Reply::Variant { variant: v }) = command(&mut core, Command::GetVariant { scan: SCAN.into(), variant: variant.clone() }).response.outcome else { panic!() };
    assert_eq!(v.controls.get(&Control::Process), Some(&ControlValue::Text("c41".into())));
    // Not the open variant: it changes, is saved and analysed, and says so.
    let set = |control, value: &str| Command::VariantControl { scan: SCAN.into(), variant: variant.clone(), control, op: Op::Set { value: ControlValue::Text(value.into()) } };
    let out = ok(command(&mut core, set(Control::Process, "bw")));
    let Outcome::Ok(Reply::Variant { variant: v }) = &out.response.outcome else { panic!() };
    assert_eq!(v.meta.film_type, FilmType::Bw);
    assert!(writes(&out).contains(&DocRef::Variant { scan: SCAN.into(), variant: variant.clone() }));
    assert!(out.effects.iter().any(|e| matches!(e, Effect::Analyse { variant: w, .. } if w == &variant)));
    ok(command(&mut core, set(Control::LevelsFrom, "frame")));
    // A frame's setting isn't the roll page's.
    let frame_control = Command::VariantControl { scan: SCAN.into(), variant: variant.clone(), control: Control::Rotate, op: Op::Reset };
    assert!(matches!(err(&command(&mut core, frame_control)), CommandError::WrongScope { .. }));
    // The open variant is as it was.
    let Outcome::Ok(Reply::Variant { variant: open }) = command(&mut core, Command::GetVariant { scan: SCAN.into(), variant: VariantId::first() }).response.outcome else { panic!() };
    assert_eq!(open.meta.film_type, FilmType::C41);
    // Offline, its files are out of reach.
    ok(core.handle(Input::Fact(Fact::ScanUnavailable { scan: SCAN.into() })));
    assert_eq!(err(&command(&mut core, set(Control::Process, "c41"))), &CommandError::Offline { scan: SCAN.into() });
}

#[test]
fn a_duplicate_is_named_after_its_source() {
    let mut core = opened(1);
    let dup = |core: &mut Core| {
        let Outcome::Ok(Reply::VariantCreated { variant }) =
            command(core, Command::CreateVariant { scan: SCAN.into(), from: VariantSource::Duplicate { variant: VariantId::first() }, name: None }).response.outcome
        else {
            panic!()
        };
        let Outcome::Ok(Reply::Variant { variant: v }) = command(core, Command::GetVariant { scan: SCAN.into(), variant }).response.outcome else { panic!() };
        v.meta.name
    };
    assert_eq!(dup(&mut core), "default copy");
    assert_eq!(dup(&mut core), "default copy 2");
}

// ---- offline scans and "Locate…" (FR-LIB-11) ----

/// A second scan of the roll at `path`, loaded.
fn with_second_scan(core: &mut Core, id: &str, path: &str) {
    let Input::Fact(Fact::Import(mut f)) = folder(path, ImportTarget::ExistingRoll { roll: ROLL.into() }, 2, None) else { unreachable!() };
    let mut file = scan_file(2);
    file.scan.id = id.into();
    f.state = FolderState::Saved { scan: Box::new(ExistingScan { variants: vec![variant("default", &file)], file }) };
    ok(core.handle(Input::Fact(Fact::Import(f))));
}

#[test]
fn the_other_offline_scans_are_looked_for_where_they_would_have_moved() {
    let mut core = opened(2);
    with_second_scan(&mut core, "s-000000000ccc", "/Volumes/A/2026/gold");
    with_second_scan(&mut core, "s-000000000ddd", "/Volumes/B/elsewhere");
    for s in [SCAN, "s-000000000ccc", "s-000000000ddd"] {
        ok(core.handle(Input::Fact(Fact::ScanUnavailable { scan: s.into() })));
    }
    // /scans/portra → /Volumes/A2/scans/portra: what was under / is under /Volumes/A2.
    let found = core.relink_candidates(&SCAN.into(), std::path::Path::new("/Volumes/A2/scans/portra"));
    assert_eq!(
        found,
        [
            ("s-000000000ccc".into(), "/Volumes/A2/Volumes/A/2026/gold".into()),
            ("s-000000000ddd".into(), "/Volumes/A2/Volumes/B/elsewhere".into())
        ]
    );
    // A drive renamed: only what was on it.
    let mut core2 = opened(2);
    with_second_scan(&mut core2, "s-000000000ccc", "/scans/gold");
    ok(core2.handle(Input::Fact(Fact::ScanUnavailable { scan: "s-000000000ccc".into() })));
    ok(core2.handle(Input::Fact(Fact::ScanUnavailable { scan: SCAN.into() })));
    let found = core2.relink_candidates(&SCAN.into(), std::path::Path::new("/Volumes/X/portra"));
    assert_eq!(found, [("s-000000000ccc".into(), "/Volumes/X/gold".into())], "it moved with its parent");
}

#[test]
fn a_scan_back_online_keeps_the_files_the_core_has_and_writes_them_back() {
    let mut core = opened(2);
    act(&mut core, 1, step(LabControl::D, true));
    ok(core.handle(Input::Fact(Fact::ScanUnavailable { scan: SCAN.into() })));
    let out = ok(core.handle(Input::Fact(Fact::FoldersChecked { folders: vec![FolderCheck { scan: SCAN.into(), there: true }] })));
    assert!(out.batch.events.contains(&Event::ScanStatus { scan: SCAN.into(), offline: false }));
    assert!(writes(&out).contains(&DocRef::Variant { scan: SCAN.into(), variant: VariantId::first() }), "written back");
    assert_eq!(frames(&mut core)[0].lab.d, 1, "not the folder's older files");
    assert!(out.effects.iter().any(|e| matches!(e, Effect::Analyse { .. })), "frames it couldn't read while gone are read now");
}

#[test]
fn a_relink_decides_from_what_the_folder_holds() {
    let brief_files = |e: &CommandError| match e {
        CommandError::NotThisScan { expected, found } => (expected.files, found.files, found.scan.clone()),
        other => panic!("{other:?}"),
    };
    let relink = |core: &mut Core, path: &str, files: &[&str], existing: Option<ExistingScan>| {
        let chosen = FoundFolder { path: path.into(), files: raws(files), state: saved(existing) };
        core.handle(Input::Fact(Fact::Relink { scan: SCAN.into(), chosen: Box::new(chosen), others: Vec::new() }))
    };
    let mut core = opened(2);
    ok(core.handle(Input::Fact(Fact::ScanUnavailable { scan: SCAN.into() })));
    // Another scan's state: refused, saying which.
    let mut other = scan_file(5);
    other.scan.id = "s-000000000eee".into();
    let out = relink(&mut core, "/x", &["IMG_0001.CR3"], Some(ExistingScan { variants: vec![], file: other }));
    assert_eq!(brief_files(err(&out)), (2, 5, Some("s-000000000eee".into())));
    // Other RAW files, without state: refused too.
    let out = relink(&mut core, "/y", &["DSC_0001.NEF", "IMG_0002.CR3", "IMG_0003.CR3"], None);
    assert_eq!(brief_files(err(&out)), (2, 3, None));
    // State that can't be read: refused, and nothing written there (NFR-REL-02).
    let chosen = FoundFolder { path: "/z".into(), files: raws(["DSC_0001.NEF", "DSC_0002.NEF"]), state: FolderState::Unreadable { problem: newer() } };
    let out = core.handle(Input::Fact(Fact::Relink { scan: SCAN.into(), chosen: Box::new(chosen), others: Vec::new() }));
    assert_eq!(err(&out), &CommandError::UnreadableState { problem: newer() });
    assert!(writes(&out).is_empty());
    // Its RAW files (and its flat-field): relinked, and its state written there.
    let out = ok(relink(&mut core, "/usb/portra", &["DSC_0001.NEF", "DSC_0002.NEF", "flat.NEF"], None));
    assert_eq!(out.response.outcome, Outcome::Ok(Reply::Relinked { scan: SCAN.into(), others: vec![], wrote_state: true }));
    assert!(writes(&out).contains(&DocRef::Scan { scan: SCAN.into() }));
    assert!(writes(&out).contains(&DocRef::Library), "its new place");
    assert_eq!(library(&mut core)[0].scans[0].path, std::path::PathBuf::from("/usb/portra"));
    assert!(out.effects.iter().any(|e| matches!(e, Effect::Analyse { scan, .. } if scan == &ScanId::from(SCAN))), "analysed where it is now");
}

/// The Export tab's preview (FR-EXP-04): the template, as the user set
/// it, names the frame on show; a broken one says what's wrong.
#[test]
fn a_frame_is_named_by_the_template() {
    let mut core = opened(12);
    let preview = |core: &mut Core| match ok(command(core, Command::NamePreview { frame: FrameId::for_index(7) })).response.outcome {
        Outcome::Ok(Reply::NamePreview { preview }) => preview,
        other => panic!("{other:?}"),
    };
    let first = preview(&mut core);
    assert_eq!(first.name.as_deref(), Some("dsc_0007.tif"), "{{original}} by default");
    assert_eq!((first.destination.as_deref(), first.writable), (Some(std::path::Path::new("/scans/portra/export")), None));
    // The shell checks where it would go before the preview.
    assert_eq!(core.needs(&Command::NamePreview { frame: FrameId::for_index(7) }).writable.as_deref(), Some(std::path::Path::new("/scans/portra/export")));
    ok(core.handle(Input::Fact(Fact::DestinationChecked { folder: "/scans/portra/export".into(), writable: false })));
    assert_eq!(preview(&mut core).writable, Some(false));
    let set = |core: &mut Core, control, value: ControlValue| ok(command(core, Command::SetPreference { control, op: Op::Set { value } }));
    set(&mut core, Control::ExportTemplate, ControlValue::Text("{roll}_{frame:02}".into()));
    set(&mut core, Control::ExportFormat, ControlValue::Text("jpeg".into()));
    let p = preview(&mut core);
    assert_eq!(p.name.as_deref(), Some("portra_400_aug_2026_07.jpg"));
    let value = |token| p.tokens.iter().find(|t| t.token == token).unwrap().value.clone();
    assert_eq!((value(Token::Scan), value(Token::ShotDate), value(Token::Stock)), ("1".into(), "2026_08_12".into(), "kodak_portra_400".into()));
    set(&mut core, Control::ExportTemplate, ControlValue::Text("{rol}".into()));
    let broken = preview(&mut core);
    assert_eq!(broken.name, None);
    assert!(matches!(broken.error.unwrap().problem, TemplateProblem::UnknownToken { suggestion: Some(Token::Roll), .. }));
    // The catalog carries every token, with its kind.
    let Outcome::Ok(Reply::Catalog { tokens, .. }) = ok(command(&mut core, Command::GetCatalog)).response.outcome else { panic!() };
    assert_eq!(tokens.len(), Token::ALL.len());
    assert!(tokens.iter().any(|t| t.name == "shotDate"));
}

// ---- the export plan (§6.9, FR-LAB-12) ---------------------------------------

/// A roll whose variant has been analysed: its base and roll levels known.
fn analysed(frames: u32) -> Core {
    opened_with(frames, |v| {
        v.base.rgb = Some([0.8, 0.5, 0.3]);
        v.levels.roll = Some(Levels { lo: [0.0; 3], hi: [1.2; 3] });
    })
}

fn plan(core: &mut Core, scope: halid_state::export::ExportScope) -> halid_state::export::ExportPlan {
    match ok(command(core, Command::PlanExport { scan: SCAN.into(), variant: VariantId::first(), scope })).response.outcome {
        Outcome::Ok(Reply::ExportPlan { plan }) => *plan,
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_plan_offers_what_the_guard_allows_and_names_the_files() {
    use halid_state::export::{ExportOffer, ExportScope};
    let mut core = analysed(6);
    for f in [1, 2, 4] {
        ok(act(&mut core, f, Action::Accept));
    }
    ok(act(&mut core, 3, Action::ToggleSkip));
    ok(act(&mut core, 5, step(LabControl::D, true)));
    let p = plan(&mut core, ExportScope::Roll);
    assert_eq!((p.accepted.clone(), p.corrected.clone(), p.auto.clone(), p.skipped.clone()), (vec![1, 2, 4], vec![5], vec![6], vec![3]));
    let offers: Vec<(ExportOffer, u32)> = p.offers.iter().map(|o| (o.offer.clone(), o.count)).collect();
    assert_eq!(offers, [(ExportOffer::Accepted, 3), (ExportOffer::All, 6)], "all: the skipped frame too");
    assert_eq!(p.note, None);
    assert_eq!(p.names, ["dsc_0001.tif", "dsc_0002.tif", "dsc_0004.tif"], "the main offer's files");
    // The file name field's preview: the first of them, with its tokens.
    let preview = p.preview.as_ref().unwrap();
    assert_eq!((preview.name.as_deref(), preview.destination.as_deref()), (Some("dsc_0001.tif"), Some(std::path::Path::new("/scans/portra/export"))));
    assert!(preview.tokens.iter().any(|t| t.token == halid_state::template::Token::Frame && t.value == "1"));
    assert_eq!(p.destination.as_deref(), Some(std::path::Path::new("/scans/portra/export")));
    assert_eq!((p.scan_number, p.pick, p.greyscale, p.blocked.clone()), (1, true, false, None));
    // One frame, even a skipped one.
    let one = plan(&mut core, ExportScope::Frame { frame: FrameId::for_index(3) });
    assert_eq!(one.offers.len(), 1);
    assert_eq!(one.names, ["dsc_0003.tif"]);
    // The plan changes nothing.
    assert_eq!(frames(&mut core)[2].state, FrameState::Skipped);
}

#[test]
fn the_plan_says_what_stops_an_export() {
    use halid_state::export::{ExportBlock, ExportScope};
    // Not analysed yet: no base, no roll levels.
    let mut fresh = opened(3);
    assert_eq!(plan(&mut fresh, ExportScope::Roll).blocked, Some(ExportBlock::NotAnalysed));

    let mut core = analysed(3);
    let set = |core: &mut Core, control, value: &str| ok(command(core, Command::SetPreference { control, op: Op::Set { value: ControlValue::Text(value.into()) } }));
    // A broken template.
    set(&mut core, Control::ExportTemplate, "{rol}");
    let p = plan(&mut core, ExportScope::Roll);
    assert!(matches!(p.blocked, Some(ExportBlock::Template { .. })) && p.names.is_empty(), "{:?}", p.blocked);
    assert!(p.preview.unwrap().error.is_some(), "the field shows what's wrong");
    set(&mut core, Control::ExportTemplate, "{roll}_{frame:02}");
    assert_eq!(plan(&mut core, ExportScope::Roll).names, ["portra_400_aug_2026_01.tif", "portra_400_aug_2026_02.tif", "portra_400_aug_2026_03.tif"]);
    // "A folder…" with none chosen.
    set(&mut core, Control::ExportDestination, "folder");
    let p = plan(&mut core, ExportScope::Roll);
    assert_eq!((p.blocked, p.destination), (Some(ExportBlock::NoFolder), None));
    set(&mut core, Control::ExportFolder, "/Volumes/Prints");
    // The shell checks the destination before the plan; a read-only one stops it.
    let needs = core.needs(&Command::PlanExport { scan: SCAN.into(), variant: VariantId::first(), scope: ExportScope::Roll });
    assert_eq!(needs.writable.as_deref(), Some(std::path::Path::new("/Volumes/Prints")));
    ok(core.handle(Input::Fact(Fact::DestinationChecked { folder: "/Volumes/Prints".into(), writable: false })));
    assert_eq!(plan(&mut core, ExportScope::Roll).blocked, Some(ExportBlock::NotWritable { folder: "/Volumes/Prints".into() }));
    ok(core.handle(Input::Fact(Fact::DestinationChecked { folder: "/Volumes/Prints".into(), writable: true })));
    assert_eq!(plan(&mut core, ExportScope::Roll).blocked, None);
    // An offline scan comes first, and its folder isn't checked.
    ok(core.handle(Input::Fact(Fact::ScanUnavailable { scan: SCAN.into() })));
    assert_eq!(plan(&mut core, ExportScope::Roll).blocked, Some(ExportBlock::Offline));
    set(&mut core, Control::ExportDestination, "beside");
    assert_eq!(core.needs(&Command::PlanExport { scan: SCAN.into(), variant: VariantId::first(), scope: ExportScope::Roll }).writable, None);
}

#[test]
fn none_accepted_offers_all_skipped_frames_included() {
    use halid_state::export::{ExportNote, ExportOffer, ExportScope};
    let mut core = analysed(2);
    let p = plan(&mut core, ExportScope::Roll);
    assert_eq!((p.offers[0].offer.clone(), p.offers[0].count, p.note), (ExportOffer::All, 2, Some(ExportNote::NoneAccepted)));
    ok(act(&mut core, 1, Action::ToggleSkip));
    ok(act(&mut core, 2, Action::ToggleSkip));
    let p = plan(&mut core, ExportScope::Roll);
    // Every frame skipped: "all" still exports them (#137).
    assert_eq!((p.offers[0].offer.clone(), p.offers[0].count, p.note), (ExportOffer::All, 2, Some(ExportNote::NoneAccepted)));
    assert_eq!(p.names, ["dsc_0001.tif", "dsc_0002.tif"]);
    assert_eq!(p.preview.unwrap().name.as_deref(), Some("dsc_0001.tif"));
}

/// The library's `Ctrl+E` plans a roll's pick that isn't open: its scan is
/// read first.
#[test]
fn an_unloaded_scan_is_read_before_its_plan() {
    use halid_state::export::ExportScope;
    let mut core = Core::new(
        Init {
            library: LibraryFile::new(vec![RollEntry {
                meta: meta(),
                scans: vec![ScanEntry { id: SCAN.into(), path: "/scans/portra".into(), summary: None }],
                pick: Some(Pick { scan: SCAN.into(), variant: VariantId::first() }),
            }]),
            ..Default::default()
        },
        Box::new(CountingIds::default()),
    );
    let cmd = Command::PlanExport { scan: SCAN.into(), variant: VariantId::first(), scope: ExportScope::Roll };
    let needs = core.needs(&cmd);
    assert_eq!(needs.scans, [ScanToLoad { scan: SCAN.into(), folder: "/scans/portra".into() }]);
    assert_eq!(needs.writable.as_deref(), Some(std::path::Path::new("/scans/portra/export")));
    assert!(matches!(err(&command(&mut core, cmd.clone())), CommandError::NotLoaded { .. }));
    // Its folder gone: offline, not "not loaded".
    ok(core.handle(Input::Fact(Fact::ScanUnavailable { scan: SCAN.into() })));
    assert!(matches!(err(&command(&mut core, cmd.clone())), CommandError::Offline { .. }));
    ok(core.handle(Input::Fact(Fact::FoldersChecked { folders: vec![FolderCheck { scan: SCAN.into(), there: true }] })));
    let file = scan_file(4);
    let v = variant("default", &file);
    ok(core.handle(Input::Fact(Fact::ScanLoaded { scan: SCAN.into(), files: present(&file), file: Box::new(file), variants: vec![v] })));
    let p = plan(&mut core, ExportScope::Roll);
    assert_eq!(p.auto, [1, 2, 3, 4]);
}

// ---- export jobs (FR-EXP-05) -------------------------------------------------

fn export_effects(out: &Output) -> Vec<halid_state::jobs::ExportJob> {
    out.effects.iter().filter_map(|e| if let Effect::Export { job } = e { Some((**job).clone()) } else { None }).collect()
}

fn jobs_event(out: &Output) -> Vec<halid_state::jobs::JobView> {
    out.batch.events.iter().rev().find_map(|e| if let Event::Exports { jobs } = e { Some(jobs.clone()) } else { None }).expect("an exports event")
}

#[test]
fn an_export_is_a_snapshot_that_waits_its_turn() {
    use halid_state::export::ExportOffer;
    use halid_state::jobs::{FrameOutcome, JobState};
    let mut core = analysed(4);
    for f in [1, 2] {
        ok(act(&mut core, f, Action::Accept));
    }
    ok(act(&mut core, 3, step(LabControl::D, true)));
    let export = |core: &mut Core, offer| ok(command(core, Command::Export { scan: SCAN.into(), variant: VariantId::first(), offer }));
    let out = export(&mut core, ExportOffer::Accepted);
    let Outcome::Ok(Reply::ExportStarted { job: a }) = out.response.outcome else { panic!() };
    let started = export_effects(&out);
    assert_eq!(started.len(), 1, "it runs at once");
    let job = &started[0];
    assert_eq!(job.job, a);
    assert_eq!(job.frames.iter().map(|f| (f.render.index, f.name.as_str())).collect::<Vec<_>>(), [(1, "dsc_0001.tif"), (2, "dsc_0002.tif")]);
    assert_eq!(job.destination, std::path::PathBuf::from("/scans/portra/export"));
    assert_eq!(jobs_event(&out)[0].state, JobState::Running);
    assert!(core.exporting());

    // A second waits; a change made meanwhile doesn't alter it.
    let out = export(&mut core, ExportOffer::All);
    let Outcome::Ok(Reply::ExportStarted { job: b }) = out.response.outcome else { panic!() };
    assert!(export_effects(&out).is_empty(), "it waits");
    assert_eq!(jobs_event(&out)[1].state, JobState::Waiting { place: 1 });
    ok(act(&mut core, 3, step(LabControl::D, true)));

    // The shell reports the first job's frames; finishing it starts the second.
    let fact = |core: &mut Core, f: Fact| ok(core.handle(Input::Fact(f)));
    let out = fact(&mut core, Fact::ExportFrameStarted { job: a, frame: FrameId::for_index(1) });
    assert_eq!(jobs_event(&out)[0].writing.len(), 1);
    let written = |n: u32| FrameOutcome::Written { path: format!("/scans/portra/export/dsc_{n:04}.tif").into(), renamed: false };
    fact(&mut core, Fact::ExportFrameEnded { job: a, frame: FrameId::for_index(1), outcome: written(1) });
    let out = fact(&mut core, Fact::ExportFrameEnded { job: a, frame: FrameId::for_index(2), outcome: FrameOutcome::Failed { reason: "the disk is full".into() } });
    let next = export_effects(&out);
    assert_eq!(next.iter().map(|j| j.job).collect::<Vec<_>>(), [b]);
    let f3 = next[0].frames.iter().find(|f| f.render.index == 3).unwrap();
    assert_eq!(f3.render.edit.lab.d, 1, "taken when Export was pressed, before the second step");
    let jobs = jobs_event(&out);
    assert_eq!((jobs[0].state, jobs[0].written, jobs[0].failed.len()), (JobState::Running, 0, 0), "the second, now running, comes first");
    assert_eq!((jobs[1].state, jobs[1].written, jobs[1].failed[0].reason.as_str()), (JobState::Done, 1, "the disk is full"));
}

#[test]
fn cancelling_an_export_stops_it_and_clearing_forgets_it() {
    use halid_state::export::ExportOffer;
    use halid_state::jobs::JobState;
    let mut core = analysed(3);
    let out = ok(command(&mut core, Command::Export { scan: SCAN.into(), variant: VariantId::first(), offer: ExportOffer::All }));
    let Outcome::Ok(Reply::ExportStarted { job }) = out.response.outcome else { panic!() };
    ok(core.handle(Input::Fact(Fact::ExportFrameStarted { job, frame: FrameId::for_index(1) })));
    let out = ok(command(&mut core, Command::CancelJob { job }));
    assert!(out.effects.contains(&Effect::CancelExport { job }));
    assert!(core.exporting(), "until the frame being written ends");
    let out = ok(core.handle(Input::Fact(Fact::ExportFrameEnded { job, frame: FrameId::for_index(1), outcome: halid_state::jobs::FrameOutcome::Cancelled })));
    assert_eq!(jobs_event(&out)[0].state, JobState::Cancelled);
    assert!(!core.exporting());
    let out = ok(command(&mut core, Command::ClearJobs));
    assert!(jobs_event(&out).is_empty());
    assert!(matches!(err(&command(&mut core, Command::CancelJob { job })), CommandError::NotFound { what: Thing::Job, .. }));
}

#[test]
fn an_export_that_cant_start_is_refused() {
    use halid_state::export::{ExportBlock, ExportOffer};
    let mut core = analysed(2);
    // Nothing accepted: there's no "accepted" offer.
    assert_eq!(err(&command(&mut core, Command::Export { scan: SCAN.into(), variant: VariantId::first(), offer: ExportOffer::Accepted })), &CommandError::NothingToExport);
    ok(command(&mut core, Command::SetPreference { control: Control::ExportTemplate, op: Op::Set { value: ControlValue::Text("{rol}".into()) } }));
    let out = command(&mut core, Command::Export { scan: SCAN.into(), variant: VariantId::first(), offer: ExportOffer::All });
    assert!(matches!(err(&out), CommandError::ExportBlocked { block: ExportBlock::Template { .. } }));
    assert!(out.effects.is_empty() && !core.exporting());
}

// ---- RAW files renamed or gone (FR-DATA-07), and read-only folders (FR-DATA-02) ----

/// A scan of `frames` frames whose RAW files' identities were recorded.
fn identified(frames: u32) -> ScanFile {
    let mut file = scan_file(frames);
    for (i, f) in file.scan.frames.iter_mut().enumerate() {
        f.identity = Some(RawIdentity { size: 5000 + i as u64, captured: format!("2026-09-20T10:00:{i:02}").parse().ok() });
    }
    file
}

#[test]
fn a_renamed_raw_is_found_again_and_a_gone_one_shows_as_missing() {
    let mut core = unloaded();
    let file = identified(3);
    let mut now: Vec<RawFile> = file.scan.frames.iter().map(|f| RawFile { name: f.file.clone(), identity: f.identity.unwrap() }).collect();
    now[1].name = "renamed in Finder.NEF".into();
    now.remove(2);
    let out = ok(core.handle(Input::Fact(Fact::ScanLoaded { scan: SCAN.into(), files: now, variants: vec![variant("default", &file)], file: Box::new(file) })));
    let saved = scan_files(&core, &out).into_iter().next().expect("scan.json is saved with the new name");
    assert_eq!(saved.scan.frames[1].file, "renamed in Finder.NEF");
    assert_eq!(saved.scan.frames[2].file, "DSC_0003.NEF", "a gone file keeps its frame");
    let open = ok(command(&mut core, Command::OpenScan { scan: SCAN.into(), variant: VariantId::first() }));
    let Some(Event::ScanOpened { snapshot }) = open.batch.events.iter().find(|e| matches!(e, Event::ScanOpened { .. })) else { panic!() };
    assert_eq!(snapshot.frames.iter().map(|f| f.missing).collect::<Vec<_>>(), [false, false, true]);
    assert_eq!(snapshot.frames[1].file, "renamed in Finder.NEF");
}

#[test]
fn a_scan_kept_in_the_data_directory_says_so() {
    let mut core = opened(2);
    let at = std::path::PathBuf::from("/data/scans/0123456789abcdef");
    let out = ok(core.handle(Input::Fact(Fact::KeptAt { scan: SCAN.into(), at: Some(at.clone()) })));
    assert!(out.batch.events.contains(&Event::ScanKeptAt { scan: SCAN.into(), at: Some(at.clone()) }));
    assert_eq!(core.kept_at(&SCAN.into()), Some(at.as_path()));
    let again = ok(core.handle(Input::Fact(Fact::KeptAt { scan: SCAN.into(), at: Some(at) })));
    assert!(again.batch.events.is_empty(), "told once");
}
