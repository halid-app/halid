//! Export presets (FR-EXP-08): made from the settings in use, chosen to set
//! them all, and marked changed when a setting moves afterwards.

use halid_core::model::{ExportFormat, ExportPreset, ExportSettings, Preferences};

use super::*;

fn prefs(core: &mut Core) -> Preferences {
    let out = command(core, Command::Snapshot);
    out.batch
        .events
        .into_iter()
        .find_map(|e| {
            if let Event::Preferences { preferences, .. } = e {
                Some(preferences)
            } else {
                None
            }
        })
        .unwrap()
}

/// The presets, and whether the settings in use have changed since the chosen one, as the last event said.
fn presets(out: &Output) -> Option<(Vec<ExportPreset>, bool)> {
    out.batch.events.iter().rev().find_map(|e| {
        if let Event::ExportPresets { presets, changed } = e {
            Some((presets.clone(), *changed))
        } else {
            None
        }
    })
}

/// The settings in use, changed by `f`, as the Export tab would.
fn set_export(core: &mut Core, f: impl FnOnce(&mut ExportSettings)) -> Output {
    let mut p = prefs(core);
    f(&mut p.export);
    ok(command(core, Command::SetPreferences { preferences: p }))
}

fn names(core: &mut Core) -> Vec<String> {
    presets(&command(core, Command::Snapshot))
        .unwrap()
        .0
        .into_iter()
        .map(|p| p.name)
        .collect()
}

#[test]
fn a_preset_is_the_settings_in_use_and_choosing_one_sets_them_all() {
    let mut core = unloaded();
    set_export(&mut core, |e| {
        (e.format, e.quality) = (ExportFormat::Jpeg, 80)
    });
    let out = ok(command(
        &mut core,
        Command::CreateExportPreset {
            name: "  Web ".into(),
        },
    ));
    let Outcome::Ok(Reply::ExportPreset { preset }) = &out.response.outcome else {
        panic!()
    };
    assert_eq!(
        (
            preset.name.as_str(),
            preset.settings.format,
            preset.settings.quality
        ),
        ("Web", ExportFormat::Jpeg, 80)
    );
    assert!(
        writes(&out).contains(&DocRef::ExportPresets)
            && writes(&out).contains(&DocRef::Preferences)
    );
    assert_eq!(presets(&out).map(|p| p.1), Some(false));
    assert_eq!(
        prefs(&mut core).export_preset.as_deref(),
        Some("Web"),
        "the chosen one"
    );

    // A setting moved: the preset stays, and the two differ.
    let out = set_export(&mut core, |e| e.quality = 70);
    assert_eq!(presets(&out), Some((vec![preset.clone()], true)));
    // Another from these, named apart, is the chosen one now.
    ok(command(
        &mut core,
        Command::CreateExportPreset { name: "Web".into() },
    ));
    assert_eq!(names(&mut core), ["Web", "Web 2"]);
    assert_eq!(prefs(&mut core).export_preset.as_deref(), Some("Web 2"));

    // Choosing one sets every setting.
    let out = ok(command(
        &mut core,
        Command::ChooseExportPreset {
            preset: Some("Web".into()),
        },
    ));
    assert_eq!(presets(&out).map(|p| p.1), Some(false));
    assert_eq!(
        (
            prefs(&mut core).export.quality,
            prefs(&mut core).export_preset.as_deref()
        ),
        (80, Some("Web"))
    );

    // Saved again, it takes the settings in use.
    set_export(&mut core, |e| e.quality = 60);
    let out = ok(command(
        &mut core,
        Command::SaveExportPreset {
            preset: "Web".into(),
        },
    ));
    let (list, changed) = presets(&out).unwrap();
    assert_eq!((list[0].settings.quality, changed), (60, false));

    // None chosen: the settings stay as they are.
    let out = ok(command(
        &mut core,
        Command::ChooseExportPreset { preset: None },
    ));
    assert_eq!(presets(&out).map(|p| p.1), Some(false));
    let p = prefs(&mut core);
    assert_eq!((p.export.quality, p.export_preset), (60, None));
    assert_eq!(
        err(&command(
            &mut core,
            Command::ChooseExportPreset {
                preset: Some("Print".into())
            }
        )),
        &CommandError::NotFound {
            what: Thing::ExportPreset,
            id: "Print".into()
        }
    );
}

#[test]
fn renaming_or_deleting_a_preset_keeps_the_settings_in_use() {
    let mut core = unloaded();
    set_export(&mut core, |e| e.format = ExportFormat::Jpeg);
    ok(command(
        &mut core,
        Command::CreateExportPreset { name: "Web".into() },
    ));
    ok(command(
        &mut core,
        Command::CreateExportPreset {
            name: "Print".into(),
        },
    ));
    let rename = |from: &str, to: &str| Command::RenameExportPreset {
        preset: from.into(),
        name: to.into(),
    };
    assert_eq!(
        err(&command(&mut core, rename("Web", "Print"))),
        &CommandError::NameTaken {
            name: "Print".into()
        }
    );
    assert_eq!(
        err(&command(&mut core, rename("Web", " "))),
        &CommandError::EmptyName
    );
    assert!(
        writes(&ok(command(&mut core, rename("Web", "Web")))).is_empty(),
        "no change"
    );
    // The chosen one renamed: the preferences follow it.
    ok(command(&mut core, rename("Print", "Print, TIFF")));
    assert_eq!(names(&mut core), ["Web", "Print, TIFF"]);
    assert_eq!(
        prefs(&mut core).export_preset.as_deref(),
        Some("Print, TIFF")
    );
    // Deleted: none chosen, the settings as they were.
    let out = ok(command(
        &mut core,
        Command::DeleteExportPreset {
            preset: "Print, TIFF".into(),
        },
    ));
    assert_eq!(
        presets(&out),
        Some((
            vec![ExportPreset {
                name: "Web".into(),
                settings: prefs(&mut core).export
            }],
            false
        ))
    );
    let p = prefs(&mut core);
    assert_eq!(
        (p.export.format, p.export_preset),
        (ExportFormat::Jpeg, None)
    );
    // The preferences can't name one there isn't.
    ok(command(
        &mut core,
        Command::SetPreferences {
            preferences: Preferences {
                export_preset: Some("Gone".into()),
                ..p
            },
        },
    ));
    assert_eq!(prefs(&mut core).export_preset, None);
}
