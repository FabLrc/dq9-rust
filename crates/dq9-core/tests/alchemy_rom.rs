//! Alchemy invariants on the real recipe table and the save's `Alchemy` block; skipped when
//! the ROM is absent (`docs/re/alchemy.md`).

use dq9_core::alchemy::{self, Alchemy, ChanceStats, CraftError, Progress};
use dq9_core::battle::Random;
use dq9_core::party::{Bag, Party};
use dq9_core::records::Records;
use dq9_formats::Gpc2;
use dq9_formats::alchemy::RecipeTable;
use dq9_formats::save::{ALCHEMY_ENTRY_COUNT, Block, FILE_SIZE, MAGIC, Save};
use nds_rom::Rom;

fn recipes() -> Option<RecipeTable> {
    let bytes = testrom::load()?;
    let rom = Rom::parse(bytes).unwrap();
    let archive = Gpc2::parse(rom.file_by_path("data/bin/recipe.gp2").unwrap()).unwrap();
    let member = archive
        .member(archive.find("recipe_en.bin").unwrap())
        .unwrap();
    Some(RecipeTable::parse(&member).expect("recipe_en.bin"))
}

#[test]
fn the_recipe_table_matches_the_rom() {
    let Some(table) = recipes() else { return };
    assert_eq!(table.recipes().len(), 470);
    assert!(table.recipe(359).is_none(), "359 is absent");
    assert_eq!(
        table.listed().count(),
        448,
        "the 22 superior halves are hidden"
    );
    let numbers: std::collections::BTreeSet<_> =
        table.recipes().iter().map(|recipe| recipe.number).collect();
    assert_eq!(numbers.len(), 470);
    assert_eq!(numbers.iter().min(), Some(&1));
    assert_eq!(numbers.iter().max(), Some(&471));

    let one = table.recipe(1).unwrap();
    assert_eq!(one.result, 0x4e20);
    assert_eq!(
        one.ingredients,
        [
            dq9_formats::alchemy::Ingredient {
                item: 0x4e25,
                count: 1
            },
            dq9_formats::alchemy::Ingredient {
                item: 0x4652,
                count: 1
            },
            dq9_formats::alchemy::Ingredient {
                item: 0x3070,
                count: 1
            },
        ]
    );
    assert_eq!((one.min_chance, one.max_chance, one.stat), (100, 100, 0));

    let seventeen = table.recipe(17).unwrap();
    let eighteen = table.recipe(18).unwrap();
    assert_eq!(seventeen.better, Some(18));
    assert_eq!(seventeen.fallback, None);
    assert!(seventeen.listed());
    assert_eq!(eighteen.better, None);
    assert_eq!(eighteen.fallback, Some(17));
    assert!(!eighteen.listed());
    assert_eq!(eighteen.stat, 1);
    assert_eq!(
        (
            eighteen.min_chance,
            eighteen.max_chance,
            eighteen.stat_min,
            eighteen.stat_max
        ),
        (10, 40, 300, 999)
    );

    assert_eq!(
        table.match_ingredients(&[(0x4e25, 2), (0x4652, 2), (0x3070, 2)]),
        Some((1, 2))
    );
    assert_eq!(
        table.match_ingredients(&[(0x4e25, 1), (0x4652, 2), (0x3070, 2)]),
        None
    );
}

fn seed_drawing(pred: impl Fn(i32) -> bool) -> u64 {
    (1u64..)
        .find(|&seed| {
            let mut rng = Random::new(seed);
            let draw = rng.next_max(10_000) / 100;
            pred(draw)
        })
        .unwrap()
}

#[test]
fn a_craft_consumes_adds_and_refuses_without_side_effects() {
    let Some(table) = recipes() else { return };
    let recipe = table.recipe(1).unwrap();
    let [a, b, c] = recipe.ingredients;
    let mut party = Party::new_game();
    assert!(party.bag.add_copies(a.item, 3));
    assert!(party.bag.add_copies(b.item, 3));
    assert!(party.bag.add_copies(c.item, 3));
    let mut progress = Alchemy::default();
    let mut records = Records::default();
    let mut rng = Random::new(7);
    let state = rng.state();
    let result = alchemy::craft(
        &table,
        &mut progress,
        &mut party,
        &mut records,
        recipe.number,
        2,
        &mut rng,
    )
    .expect("craft");
    assert_eq!(result.produced, recipe.result);
    assert_eq!(result.quantity, 2);
    assert!(!result.alchemiracle);
    assert_eq!(rng.state(), state, "an ordinary recipe draws nothing");
    assert_eq!(party.bag.count(a.item), 1);
    assert_eq!(party.bag.count(b.item), 1);
    assert_eq!(party.bag.count(c.item), 1);
    assert_eq!(party.bag.count(recipe.result), 2);
    assert_eq!(
        progress.progress(recipe.number),
        Progress {
            made: true,
            discovered: true
        }
    );
    assert_eq!(records.alchemy_performed, 1);
    assert_eq!(records.alchenomicon_found, 1);

    // Unknown recipe, missing ingredients and a full bag all leave everything untouched.
    let snapshot = (party.clone(), progress.clone(), records, rng.state());
    assert_eq!(
        alchemy::craft(
            &table,
            &mut progress,
            &mut party,
            &mut records,
            999,
            1,
            &mut rng
        ),
        Err(CraftError::UnknownRecipe(999))
    );
    assert_eq!(
        (party.clone(), progress.clone(), records, rng.state()),
        snapshot
    );
    // Recipe 2 has ingredients the party no longer holds in enough copies.
    assert!(matches!(
        alchemy::craft(
            &table,
            &mut progress,
            &mut party,
            &mut records,
            2,
            1,
            &mut rng
        ),
        Err(CraftError::MissingIngredients { .. })
    ));
    assert_eq!(
        (party.clone(), progress.clone(), records, rng.state()),
        snapshot
    );

    let mut tight = Party::new_game();
    tight.members[0].held_items = [
        Some(a.item),
        Some(b.item),
        Some(c.item),
        None,
        None,
        None,
        None,
        None,
    ];
    tight.bag = Bag::empty(1);
    assert!(tight.bag.add(22000));
    let tight_before = (tight.clone(), progress.clone(), records, rng.state());
    assert_eq!(
        alchemy::craft(
            &table,
            &mut progress,
            &mut tight,
            &mut records,
            1,
            1,
            &mut rng
        ),
        Err(CraftError::BagFull {
            item: recipe.result,
            quantity: 1
        })
    );
    assert_eq!(
        (tight.clone(), progress.clone(), records, rng.state()),
        tight_before
    );
}

#[test]
fn the_alchemiracle_roll_uses_the_better_recipes_chance() {
    let Some(table) = recipes() else { return };
    let seventeen = table.recipe(17).unwrap();
    let eighteen = table.recipe(18).unwrap();
    let mut party = Party::new_game();
    // Strength at the floor gives recipe 18's minimum chance, 10 per cent.
    party.members[0].stats.strength = 0;
    let stats = ChanceStats::from(&party.members[0]);
    assert_eq!(alchemy::success_chance(eighteen, &stats), 10);
    party.members[0].stats.strength = 999;
    let stats = ChanceStats::from(&party.members[0]);
    assert_eq!(alchemy::success_chance(eighteen, &stats), 40);
    party.members[0].stats.strength = 0;
    for slot in &seventeen.ingredients {
        if slot.item != 0 {
            assert!(party.bag.add_copies(slot.item, slot.count * 2));
        }
    }
    let mut progress = Alchemy::default();
    let mut records = Records::default();

    let success_seed = seed_drawing(|draw| draw < 10);
    let mut rng = Random::new(success_seed);
    let result = alchemy::craft(
        &table,
        &mut progress,
        &mut party,
        &mut records,
        17,
        1,
        &mut rng,
    )
    .unwrap();
    assert!(result.alchemiracle);
    assert_eq!(result.produced, eighteen.result);
    assert!(progress.progress(18).made);
    assert!(!progress.progress(17).made);
    assert!(progress.progress(17).discovered);
    assert_eq!(
        records.alchenomicon_found, 0,
        "the 448-recipe total counts listed recipes made, not superior-only halves"
    );

    let fail_seed = seed_drawing(|draw| draw >= 10);
    let mut rng = Random::new(fail_seed);
    let result = alchemy::craft(
        &table,
        &mut progress,
        &mut party,
        &mut records,
        17,
        1,
        &mut rng,
    )
    .unwrap();
    assert!(!result.alchemiracle);
    assert_eq!(result.produced, seventeen.result);
    assert!(progress.progress(17).made);
    assert_eq!(records.alchenomicon_found, 1);
    assert_eq!(records.alchemy_performed, 2);
}

#[test]
fn a_save_round_trip_keeps_the_alchemy_state() {
    let mut bytes = vec![0u8; FILE_SIZE];
    bytes[..MAGIC.len()].copy_from_slice(MAGIC);
    bytes[21] = 1;
    let start = Block::Alchemy.start();
    let padding = start + 4 + ALCHEMY_ENTRY_COUNT * 2;
    bytes[padding] = 0xa5;
    bytes[padding + 1] = 0x5a;
    let mut save = Save::parse(&bytes).unwrap();
    save.slot_mut(0).unwrap().seal();
    let bytes = save.as_bytes().to_vec();

    let mut state = dq9_core::state::GameState::from_slot(&save.slot(0).unwrap()).unwrap();
    state.alchemy.mark(1, true, true);
    state.alchemy.mark(18, true, true);
    state.alchemy.mark(17, false, true);
    state.records.alchemy_performed = 7;
    state.records.alchenomicon_found = state
        .alchemy
        .alchenomicon_found(&recipes().expect("the recipe table in the save test"));
    state.party.bag = Bag::empty(4);
    assert!(state.party.bag.add_copies(0x4e20, 2));

    let mut rewritten = Save::parse(&bytes).unwrap();
    {
        let mut slot = rewritten.slot_mut(0).unwrap();
        state.write_into(&mut slot).unwrap();
        slot.seal();
    }
    let reloaded = Save::parse(rewritten.as_bytes()).unwrap();
    let back = dq9_core::state::GameState::from_slot(&reloaded.slot(0).unwrap()).unwrap();
    assert_eq!(back.alchemy, state.alchemy);
    assert!(back.alchemy.progress(1).made);
    assert!(back.alchemy.progress(17).discovered);
    assert!(!back.alchemy.progress(17).made);
    assert_eq!(back.records.alchemy_performed, 7);
    assert_eq!(back.records.alchenomicon_found, 1);
    assert_eq!(back.party.bag.count(0x4e20), 2);
    assert_eq!(
        &rewritten.as_bytes()[padding..padding + 2],
        &[0xa5, 0x5a],
        "the two padding bytes of the Alchemy block stay untouched"
    );

    // An unchanged state writes the same alchemy bytes back.
    let mut same = Save::parse(&bytes).unwrap();
    let loaded = dq9_core::state::GameState::from_slot(&same.slot(0).unwrap()).unwrap();
    let before = same.as_bytes().to_vec();
    {
        let mut slot = same.slot_mut(0).unwrap();
        loaded.write_into(&mut slot).unwrap();
        slot.seal();
    }
    assert_eq!(same.as_bytes(), &before[..]);
}
