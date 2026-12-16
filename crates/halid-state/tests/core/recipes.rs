//! Recipes (FR-ADJ-06).

use halid_core::model::Recipe;

use super::*;

const LED: LabCorrection = LabCorrection {
    d: 1,
    c: 0,
    m: -2,
    y: 0,
    k: 3,
    s: 0,
};

fn led() -> Recipe {
    Recipe {
        name: "LED panel".into(),
        steps: LED,
    }
}

/// [`unloaded`], these recipes in its library.
fn with_recipes(recipes: Vec<Recipe>) -> Core {
    unloaded_with(Init {
        recipes,
        ..Default::default()
    })
}

/// [`opened`], its frames' own steps these, from frame 1.
fn opened_with_steps(core: Core, steps: &[LabCorrection]) -> Core {
    let edit = |v: &mut Variant| {
        for (i, lab) in (1..).zip(steps) {
            let edit = FrameEdit {
                state: FrameState::Corrected,
                lab: *lab,
                ..Default::default()
            };
            v.frames.insert(FrameId::for_index(i), edit);
        }
    };
    opening_in(core, steps.len() as u32, edit).0
}

/// Of frame `from`'s own steps.
fn new_recipe(core: &mut Core, name: &str, from: u32) -> Recipe {
    let Outcome::Ok(Reply::Recipe { recipe }) = command(
        core,
        Command::CreateRecipe {
            name: name.into(),
            from: FrameId::for_index(from),
        },
    )
    .response
    .outcome
    else {
        panic!()
    };
    recipe
}

/// The recipes, and the one last used with each stock, as a snapshot has them.
fn recipes(core: &mut Core) -> (Vec<Recipe>, Vec<(String, String)>) {
    let out = command(core, Command::Snapshot);
    out.batch
        .events
        .into_iter()
        .find_map(|e| {
            if let Event::Recipes { recipes, by_stock } = e {
                Some((recipes, by_stock.into_iter().collect()))
            } else {
                None
            }
        })
        .unwrap()
}

/// A new roll of Portra 400, its first variant with `recipe`.
fn import_with_recipe(core: &mut Core, recipe: Option<&str>) -> Output {
    let Input::Fact(Fact::Import(mut f)) = folder(
        "/scans/led",
        ImportTarget::NewRoll { meta: meta() },
        3,
        None,
    ) else {
        unreachable!()
    };
    f.recipe = recipe.map(Into::into);
    core.handle(Input::Fact(Fact::Import(f)))
}

fn imported(out: &Output) -> ScanId {
    let Outcome::Ok(Reply::Imported { scan, .. }) = &out.response.outcome else {
        panic!("{:?}", out.response.outcome)
    };
    scan.clone()
}

fn saved_variant(core: &Core, out: &Output) -> Option<Variant> {
    written(core, out).into_iter().find_map(|d| {
        if let Doc::Variant { variant, .. } = d {
            Some(*variant)
        } else {
            None
        }
    })
}

fn variant_of(core: &mut Core, scan: &ScanId) -> VariantView {
    let Outcome::Ok(Reply::Variant { variant }) = command(
        core,
        Command::GetVariant {
            scan: scan.clone(),
            variant: VariantId::first(),
        },
    )
    .response
    .outcome
    else {
        panic!()
    };
    *variant
}

fn portra() -> (String, String) {
    ("kodak-portra-400".into(), "LED panel".into())
}

#[test]
fn a_recipe_chosen_at_import_renders_the_roll_with_it_and_every_frame_reads_step_0() {
    let mut core = opened_with_steps(unloaded(), &[LED]);
    flats_found(&mut core, &[FLAT]);
    let recipe = new_recipe(&mut core, "  LED   panel ", 1);
    assert_eq!(recipe, led(), "frame 1's steps, its name tidied");
    let out = ok(import_with_recipe(&mut core, Some("LED panel")));
    let scan = imported(&out);
    assert_eq!(
        saved_variant(&core, &out).unwrap().recipe,
        Some(recipe.clone()),
        "the variant keeps a copy"
    );
    assert!(writes(&out).contains(&DocRef::Recipes));
    assert_eq!(recipes(&mut core).1, [portra()], "the stock's recipe now");
    let out = ok(command(
        &mut core,
        Command::OpenScan {
            scan: scan.clone(),
            variant: VariantId::first(),
        },
    ));
    let looks: Vec<_> = out
        .effects
        .iter()
        .filter_map(|e| {
            if let Effect::Render { look, .. } = e {
                Some(look)
            } else {
                None
            }
        })
        .collect();
    assert!(
        !looks.is_empty() && looks.iter().all(|l| l.recipe.as_ref() == Some(&recipe)),
        "every frame renders with it"
    );
    assert!(
        frame_views(&mut core)
            .iter()
            .all(|f| f.steps.is_zero() && f.edit.state == FrameState::Auto),
        "and reads step 0"
    );
    assert_eq!(
        variant_of(&mut core, &scan).recipe,
        Some(recipe),
        "the roll page and header see it"
    );
}

#[test]
fn editing_or_deleting_a_recipe_leaves_every_variant_as_it_was() {
    let steps = LabCorrection { y: 4, ..LED };
    let mut core = opened_with_steps(with_recipes(vec![led()]), &[steps]);
    let recipe = led();
    let scan = imported(&ok(import_with_recipe(&mut core, Some("LED panel"))));
    for c in [
        Command::UpdateRecipe {
            recipe: "LED panel".into(),
            patch: RecipePatch {
                from: Some(FrameId::for_index(1)),
                ..Default::default()
            },
        },
        Command::UpdateRecipe {
            recipe: "LED panel".into(),
            patch: RecipePatch {
                name: Some("LED panel, warm".into()),
                ..Default::default()
            },
        },
    ] {
        let out = ok(command(&mut core, c));
        assert!(
            renders(&out).is_empty()
                && out
                    .effects
                    .iter()
                    .all(|e| !matches!(e, Effect::Analyse { .. })),
            "nothing renders again"
        );
        assert_eq!(writes(&out), [DocRef::Recipes], "only the library is saved");
    }
    assert_eq!(
        recipes(&mut core),
        (
            vec![Recipe {
                name: "LED panel, warm".into(),
                steps
            }],
            vec![("kodak-portra-400".into(), "LED panel, warm".into())]
        ),
        "the stock follows the rename"
    );
    let out = ok(command(
        &mut core,
        Command::DeleteRecipe {
            recipe: "LED panel, warm".into(),
        },
    ));
    assert_eq!(writes(&out), [DocRef::Recipes]);
    assert_eq!(
        recipes(&mut core),
        (vec![], vec![]),
        "gone, from the stock too"
    );
    assert_eq!(
        variant_of(&mut core, &scan).recipe,
        Some(recipe),
        "the variant has its copy as it was"
    );
}

#[test]
fn a_variants_recipe_renders_every_frame_again_keeps_their_states_and_is_one_undo() {
    let (mut core, _) = opening_in(with_recipes(vec![led()]), 3, |v| {
        let accepted = FrameEdit {
            state: FrameState::Accepted,
            lab: LabCorrection {
                c: 2,
                ..Default::default()
            },
            ..Default::default()
        };
        v.frames.insert(FrameId::for_index(2), accepted);
    });
    let recipe = led();
    let set = |recipe: Option<&str>| Command::SetVariantRecipe {
        scan: SCAN.into(),
        variant: VariantId::first(),
        recipe: recipe.map(Into::into),
    };
    let out = ok(command(&mut core, set(Some("LED panel"))));
    let Outcome::Ok(Reply::Variant { variant }) = &out.response.outcome else {
        panic!()
    };
    assert_eq!(variant.recipe.as_ref(), Some(&recipe));
    assert_eq!(renders(&out).len(), 3, "every frame");
    assert!(
        writes(&out).contains(&DocRef::Variant {
            scan: SCAN.into(),
            variant: VariantId::first()
        }) && writes(&out).contains(&DocRef::Recipes)
    );
    let states: Vec<_> = frames(&mut core).iter().map(|f| (f.state, f.lab)).collect();
    assert_eq!(
        states[1],
        (
            FrameState::Accepted,
            LabCorrection {
                c: 2,
                ..Default::default()
            }
        ),
        "its state and own steps kept"
    );
    assert_eq!(
        recipes(&mut core).1,
        [portra()],
        "last used with Portra 400"
    );
    // One undo, from any frame, as a variant-wide change.
    ok(command(
        &mut core,
        Command::Undo {
            frame: FrameId::for_index(1),
            only: None,
        },
    ));
    assert_eq!(variant_view(&mut core).recipe, None);
    ok(command(
        &mut core,
        Command::Redo {
            frame: FrameId::for_index(1),
            only: None,
        },
    ));
    assert_eq!(variant_view(&mut core).recipe, Some(recipe));
    // None, chosen, is the stock's next start too.
    ok(command(&mut core, set(None)));
    assert_eq!(
        (variant_view(&mut core).recipe, recipes(&mut core).1),
        (None, vec![])
    );
    assert_eq!(
        err(&command(&mut core, set(Some("Tungsten")))),
        &CommandError::NotFound {
            what: Thing::Recipe,
            id: "Tungsten".into()
        }
    );
    ok(core.handle(Input::Fact(Fact::ScanUnavailable {
        scan: SCAN.into(),
        gone: None,
    })));
    assert_eq!(
        err(&command(&mut core, set(Some("LED panel")))),
        &CommandError::Offline { scan: SCAN.into() }
    );
}

#[test]
fn a_recipe_needs_a_name_of_its_own_an_open_frame_and_steps_in_range() {
    let create = |name: &str, from: u32| Command::CreateRecipe {
        name: name.into(),
        from: FrameId::for_index(from),
    };
    assert_eq!(
        err(&command(&mut unloaded(), create("LED panel", 1))),
        &CommandError::NoOpenScan
    );
    let wild = LabCorrection {
        d: 1000,
        s: -1000,
        ..Default::default()
    };
    let mut core = opened_with_steps(unloaded(), &[LED, wild]);
    new_recipe(&mut core, "LED panel", 1);
    assert_eq!(
        err(&command(&mut core, create("   ", 1))),
        &CommandError::EmptyName
    );
    assert_eq!(
        err(&command(&mut core, create("Tungsten", 9))),
        &CommandError::NotFound {
            what: Thing::Frame,
            id: FrameId::for_index(9).to_string()
        }
    );
    assert_eq!(
        new_recipe(&mut core, " LED  panel", 1).name,
        "LED panel 2",
        "made unique, as a new setup's is"
    );
    let wild = new_recipe(&mut core, "Wild", 2);
    assert_eq!(
        (wild.steps.d, wild.steps.s),
        (LabControl::D.limit(), -LabControl::S.limit()),
        "clamped"
    );
    let rename = |name: &str| Command::UpdateRecipe {
        recipe: "Wild".into(),
        patch: RecipePatch {
            name: Some(name.into()),
            ..Default::default()
        },
    };
    assert_eq!(
        err(&command(&mut core, rename("LED panel"))),
        &CommandError::NameTaken {
            name: "LED panel".into()
        },
        "a rename isn't"
    );
    let out = ok(command(&mut core, rename("Wild")));
    assert!(writes(&out).is_empty(), "no change");
    // An import that names a recipe the library doesn't have changes nothing.
    let rolls = library(&mut core).len();
    assert_eq!(
        err(&import_with_recipe(&mut core, Some("Tungsten"))),
        &CommandError::NotFound {
            what: Thing::Recipe,
            id: "Tungsten".into()
        }
    );
    assert_eq!(library(&mut core).len(), rolls);
    // One with none forgets the stock's.
    ok(command(
        &mut core,
        Command::DeleteRecipe {
            recipe: "Wild".into(),
        },
    ));
    imported(&ok(import_with_recipe(&mut core, Some("LED panel"))));
    imported(&ok(import_with_recipe(&mut core, None)));
    assert!(recipes(&mut core).1.is_empty());
}

#[test]
fn pick_neutral_makes_up_what_the_recipe_leaves() {
    let mut core = opened_with(1, |v| {
        v.recipe = Some(Recipe {
            name: "LED panel".into(),
            steps: LabCorrection { c: 4, m: -2, ..LED },
        })
    });
    ok(core.handle(Input::Fact(Fact::NeutralSampled {
        scan: SCAN.into(),
        variant: VariantId::first(),
        frame: FrameId::for_index(1),
        n: [0.6, 0.5, 0.5],
        apply: true,
    })));
    let lab = frames(&mut core)[0].lab;
    // Without a recipe the sample takes C 10, M −5, Y −5 (see `edit`).
    assert_eq!((lab.c, lab.m, lab.y, lab.d), (6, -3, -5, 0));
}

#[test]
fn a_recipe_chosen_for_the_roll_its_steps_came_from_isnt_given_twice() {
    // #700: frame 2's steps became the recipe; frame 3's only look like part of it.
    let own = LabCorrection {
        d: 2,
        m: -1,
        ..Default::default()
    };
    let d2 = LabCorrection {
        d: 2,
        ..Default::default()
    };
    let mut core = opened_with(3, |v| {
        let edit = |state, lab| FrameEdit {
            state,
            lab,
            ..Default::default()
        };
        v.frames
            .insert(FrameId::for_index(2), edit(FrameState::Accepted, own));
        v.frames
            .insert(FrameId::for_index(3), edit(FrameState::Corrected, d2));
    });
    new_recipe(&mut core, "Portra on the Kaiser", 2);
    let out = ok(command(
        &mut core,
        Command::SetVariantRecipe {
            scan: SCAN.into(),
            variant: VariantId::first(),
            recipe: Some("Portra on the Kaiser".into()),
        },
    ));
    assert_eq!(renders(&out).len(), 3, "every frame renders again");
    let looks =
        |core: &mut Core| -> Vec<_> { frames(core).iter().map(|f| (f.state, f.lab)).collect() };
    let zero = LabCorrection::default();
    assert_eq!(
        looks(&mut core),
        [
            (FrameState::Auto, zero),
            (FrameState::Accepted, zero),
            (FrameState::Corrected, d2)
        ],
        "frame 2 has its steps once, from the recipe, and stays accepted"
    );
    let undo = |frame: u32| Command::Undo {
        frame: FrameId::for_index(frame),
        only: None,
    };
    ok(command(&mut core, undo(1)));
    assert_eq!(variant_view(&mut core).recipe, None);
    assert_eq!(
        looks(&mut core)[1],
        (FrameState::Accepted, own),
        "one undo gives the steps back"
    );
    ok(command(
        &mut core,
        Command::Redo {
            frame: FrameId::for_index(2),
            only: None,
        },
    ));
    assert!(variant_view(&mut core).recipe.is_some());
    assert_eq!(
        looks(&mut core)[1].1,
        zero,
        "and one redo, from that frame too"
    );
    ok(command(&mut core, undo(2)));
    assert_eq!(
        (variant_view(&mut core).recipe, looks(&mut core)[1].1),
        (None, own)
    );
}

#[test]
fn on_bw_a_frame_gives_up_only_the_steps_the_recipe_has_there() {
    let (mut core, _) = opening_in(with_recipes(vec![led()]), 1, |v| {
        v.meta.film_type = FilmType::Bw;
        v.frames.insert(
            FrameId::for_index(1),
            FrameEdit {
                state: FrameState::Corrected,
                lab: LabCorrection { c: 2, m: 5, ..LED },
                ..Default::default()
            },
        );
    });
    ok(command(
        &mut core,
        Command::SetVariantRecipe {
            scan: SCAN.into(),
            variant: VariantId::first(),
            recipe: Some("LED panel".into()),
        },
    ));
    let f = frames(&mut core).remove(0);
    assert_eq!(
        (f.state, f.lab),
        (
            FrameState::Corrected,
            LabCorrection {
                c: 2,
                m: 5,
                ..Default::default()
            }
        ),
        "its D and K go; the colour steps C-41 keeps stay hidden"
    );
}

#[test]
fn a_recipe_from_a_bw_frame_takes_its_d_and_k_not_the_colour_steps_it_keeps() {
    // #710: the C, M, Y and S a B&W frame keeps from C-41 are unseen, so a recipe takes none.
    let (mut core, _) = opening_in(with_recipes(vec![led()]), 1, |v| {
        v.meta.film_type = FilmType::Bw;
        let edit = FrameEdit {
            state: FrameState::Corrected,
            lab: LabCorrection {
                c: 2,
                y: -3,
                s: 4,
                ..LED
            },
            ..Default::default()
        };
        v.frames.insert(FrameId::for_index(1), edit);
    });
    let dk = LabCorrection {
        d: LED.d,
        k: LED.k,
        ..Default::default()
    };
    assert_eq!(new_recipe(&mut core, "HP5", 1).steps, dk, "a new one");
    ok(command(
        &mut core,
        Command::UpdateRecipe {
            recipe: "LED panel".into(),
            patch: RecipePatch {
                from: Some(FrameId::for_index(1)),
                ..Default::default()
            },
        },
    ));
    assert_eq!(recipes(&mut core).0[0].steps, dk, "one that takes them");
}
