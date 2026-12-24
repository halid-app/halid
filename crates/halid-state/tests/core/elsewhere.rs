//! A scan's files changed on another computer while it's open here (FR-DATA-09).

use super::*;

fn mine() -> DocRef {
    DocRef::Variant {
        scan: SCAN.into(),
        variant: VariantId::first(),
    }
}

fn stamp(s: &str) -> Stamp {
    Stamp(s.into())
}

fn stamps(scan: &str, variant: &str) -> Stamps {
    Stamps {
        scan: Some(stamp(scan)),
        variants: [(VariantId::first(), stamp(variant))].into(),
    }
}

/// Open, its files as read: `scan.json` as "s1", its variant as "v1".
fn read() -> Core {
    let mut core = unloaded();
    load(&mut core, stamps("s1", "v1"), |_| {});
    ok(command(
        &mut core,
        Command::OpenScan {
            scan: SCAN.into(),
            variant: VariantId::first(),
        },
    ));
    core
}

fn load(core: &mut Core, stamps: Stamps, edit: impl FnOnce(&mut Variant)) -> Output {
    let file = scan_file(3);
    let mut v = variant("default", &file);
    edit(&mut v);
    ok(core.handle(Input::Fact(Fact::ScanLoaded {
        kept_at: None,
        scan: SCAN.into(),
        files: present(&file),
        file: Box::new(file),
        variants: vec![v],
        stamps,
    })))
}

fn fact(core: &mut Core, fact: Fact) -> Output {
    ok(core.handle(Input::Fact(fact)))
}

/// The base each of `out`'s saves of a scan's files expects to find.
fn bases(core: &Core, out: &Output) -> Vec<Option<Stamp>> {
    written(core, out)
        .into_iter()
        .filter_map(|d| match d {
            Doc::Scan { base, .. } | Doc::Variant { base, .. } => Some(base),
            _ => None,
        })
        .collect()
}

fn looked_at(out: &Output) -> Option<u64> {
    out.effects.iter().find_map(|e| match e {
        Effect::CheckSaved { rev, .. } => Some(*rev),
        _ => None,
    })
}

fn reads(out: &Output) -> bool {
    out.effects
        .iter()
        .any(|e| matches!(e, Effect::ReadScan { scan, .. } if scan.as_str() == SCAN))
}

fn asked(out: &Output) -> Option<Vec<ScanId>> {
    event_of(out, |e| match e {
        Event::ChangedElsewhere { scans } => Some(scans.clone()),
        _ => None,
    })
}

fn d(core: &mut Core) -> i32 {
    frames(core)[0].lab.d
}

#[test]
fn a_save_expects_the_file_as_it_was_last_read_or_written() {
    let mut core = read();
    let out = ok(act(&mut core, 1, step(LabControl::D, true)));
    assert_eq!(bases(&core, &out), [Some(stamp("v1"))]);
    fact(
        &mut core,
        Fact::Saved {
            doc: mine(),
            stamp: stamp("v2"),
            kept_at: None,
        },
    );
    let out = ok(act(&mut core, 1, step(LabControl::D, true)));
    assert_eq!(bases(&core, &out), [Some(stamp("v2"))]);
}

#[test]
fn changed_elsewhere_with_nothing_to_save_the_open_scan_is_read_again() {
    let mut core = read();
    ok(act(&mut core, 1, step(LabControl::D, true)));
    // On focus, once what it had to save is saved.
    let rev = looked_at(&command(&mut core, Command::CheckScans)).expect("a look");
    let out = fact(
        &mut core,
        Fact::SavedChecked {
            scan: SCAN.into(),
            rev,
            stamps: Some(stamps("s1", "v1")),
        },
    );
    assert!(!reads(&out), "unchanged: nothing to read");

    let rev = looked_at(&command(&mut core, Command::CheckScans)).unwrap();
    let out = fact(
        &mut core,
        Fact::SavedChecked {
            scan: SCAN.into(),
            rev,
            stamps: Some(stamps("s1", "theirs")),
        },
    );
    assert!(reads(&out));
    let out = load(&mut core, stamps("s1", "theirs"), |v| {
        v.frame_mut(&FrameId::for_index(1)).unwrap().lab.d = 5;
    });
    assert!(event_of(&out, |e| matches!(e, Event::ScanOpened { .. })
        .then_some(()))
    .is_some());
    assert!(event_of(&out, |e| matches!(e, Event::ScanReloaded { .. })
        .then_some(()))
    .is_some());
    assert_eq!(d(&mut core), 5, "theirs");
    let undo = command(
        &mut core,
        Command::Undo {
            frame: FrameId::for_index(1),
            only: None,
        },
    );
    assert_eq!(
        undo.response.outcome,
        Outcome::Ok(Reply::Nothing),
        "its history starts over"
    );
}

#[test]
fn a_look_made_stale_by_a_change_is_dropped() {
    let mut core = read();
    let rev = looked_at(&command(&mut core, Command::CheckScans)).unwrap();
    ok(act(&mut core, 1, step(LabControl::D, true)));
    let out = fact(
        &mut core,
        Fact::SavedChecked {
            scan: SCAN.into(),
            rev,
            stamps: Some(stamps("s1", "theirs")),
        },
    );
    assert!(
        !reads(&out),
        "the change isn't dropped: the next focus looks again"
    );
}

#[test]
fn a_save_refused_asks_and_keep_mine_writes_over_theirs() {
    let mut core = read();
    ok(act(&mut core, 1, step(LabControl::D, true)));
    let out = fact(
        &mut core,
        Fact::ChangedElsewhere {
            doc: mine(),
            stamp: stamp("theirs"),
        },
    );
    assert_eq!(asked(&out), Some(vec![SCAN.into()]));
    assert_eq!(
        looked_at(&command(&mut core, Command::CheckScans)),
        None,
        "not looked at again while it's asked about"
    );
    let out = ok(command(&mut core, Command::KeepMine { scan: SCAN.into() }));
    assert_eq!(asked(&out), Some(vec![]));
    assert_eq!(writes(&out), [mine()]);
    assert_eq!(bases(&core, &out), [Some(stamp("theirs"))], "over theirs");
    assert_eq!(d(&mut core), 1, "mine");
}

#[test]
fn take_theirs_reads_the_scan_again_in_place_of_its_changes() {
    let mut core = read();
    ok(act(&mut core, 1, step(LabControl::D, true)));
    fact(
        &mut core,
        Fact::ChangedElsewhere {
            doc: mine(),
            stamp: stamp("theirs"),
        },
    );
    let out = ok(command(
        &mut core,
        Command::TakeTheirs { scan: SCAN.into() },
    ));
    assert_eq!(asked(&out), Some(vec![]));
    assert!(reads(&out));
    assert!(writes(&out).is_empty(), "nothing written over theirs");
    load(&mut core, stamps("s1", "theirs"), |_| {});
    assert_eq!(d(&mut core), 0, "theirs");
    // The next save expects theirs.
    let out = ok(act(&mut core, 1, step(LabControl::D, true)));
    assert_eq!(bases(&core, &out), [Some(stamp("theirs"))]);
}

#[test]
fn a_scan_removed_is_no_longer_asked_about() {
    let mut core = read();
    fact(
        &mut core,
        Fact::ChangedElsewhere {
            doc: mine(),
            stamp: stamp("theirs"),
        },
    );
    let out = ok(command(
        &mut core,
        Command::RemoveFromLibrary {
            target: RemoveTarget::Scan { scan: SCAN.into() },
            apply: true,
        },
    ));
    assert_eq!(asked(&out), Some(vec![]));
}
