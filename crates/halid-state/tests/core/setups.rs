//! The scan-setup library (FR-LENS-02) and flat-field files (FR-LENS-03).

use super::*;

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
    let frames = event_of(&out, |e| if let Event::FramesChanged { frames } = e { Some(frames) } else { None }).expect("the frames, again");
    assert_eq!(frames[0].layout.as_ref().map(|l| l.turn.flip), Some(true), "the view shows the frame flipped back");
    // `]` and `.` turn it clockwise as shown, and Copy reads it as shown.
    ok(act(&mut core, 1, control(Control::Rotate, nudge(true))));
    let out = ok(act(&mut core, 1, control(Control::Straighten, nudge(true))));
    let view = &changed_frames(&out)[0];
    assert_eq!((view.edit.geometry.rotate90, view.edit.geometry.straighten), (3, -0.1), "kept before the flip");
    assert_eq!((&view.controls[&Control::Rotate], &view.controls[&Control::Straighten]), (&ControlValue::Text("90".into()), &ControlValue::Number(0.1)));
    let out = ok(command(&mut core, Command::CopySettings { frame: FrameId::for_index(1) }));
    let copied = event_of(&out, |e| if let Event::Clipboard { copied } = e { Some(copied.controls.clone()) } else { None }).unwrap();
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

#[test]
fn flipping_a_whole_scan_takes_its_side_to_its_setup_and_to_no_other_scan() {
    let mut core = opened(2);
    let other = led_scan(&mut core);
    let id = setup_views(&mut core)[0].setup.id.clone();
    ok(command(&mut core, Command::SetScanSetup { scan: SCAN.into(), setup: id }));
    let out = ok(command(&mut core, Command::FlipScan { frame: FrameId::for_index(1) }));
    assert!(setup_views(&mut core)[0].setup.mirrored, "the next import starts from the side");
    assert!(writes(&out).contains(&DocRef::Setups));
    let copy = written(&core, &out).into_iter().find_map(|d| if let Doc::Scan { file, .. } = d { file.scan.setup.clone() } else { None }).unwrap();
    assert!(copy.mirrored);
    assert!(sources(&out, &other).is_empty(), "the other scan made with it keeps its copy");
    let scan = ScanId::from(SCAN);
    assert!(!sources(&out, &scan).is_empty() && sources(&out, &scan).iter().all(|s| s.optics.mirrored), "the scan renders mirrored");
}
