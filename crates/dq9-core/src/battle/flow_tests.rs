//! The battle's flow on synthetic data: initiative, surprise, flight, turn classes, rollback,
//! the end of a battle. The ROM-backed battles are `tests/battle_rom.rs`.

use std::collections::BTreeMap;

use super::*;
use crate::party::PARTY_MAX;

fn plain_attack(number: u16) -> Action {
    let mut a = Action::new(number, 1, Amount::Blow { multiplier: 1.0 });
    a.reach = Reach::Attack;
    a.element = 8;
    a.landing_element = 8;
    a.dodgeable = true;
    a.blockable = true;
    a.wakes_target = true;
    a.critical_percent = 100;
    a.chains_combo = true;
    a.multi_target_falloff = true;
    a.weapon_element = true;
    a.trait_accuracy_die = true;
    a
}

fn hero(hp: i32, agility: i32) -> PartyMember {
    let mut f = Fighter::new(Side::Party);
    f.hp = hp;
    f.max_hp = hp;
    f.mp = 10;
    f.attack = 100;
    f.defence = 0;
    f.agility = agility;
    f.evasion_rate = 2.0;
    PartyMember::new(f)
}

fn slime(group: usize, hp: i32, agility: i32) -> Monster {
    let mut f = Fighter::new(Side::Monster);
    f.hp = hp;
    f.max_hp = hp;
    f.attack = 10;
    f.defence = 0;
    f.agility = agility;
    Monster {
        number: 1,
        table_hp: hp as u16,
        group,
        fighter: f,
        ways: [1; 6],
        selector: 0,
        ai_mode: 1,
        extra_class: 0,
        once_mask: 0,
        remembers: false,
        experience: 2,
        gold: 4,
        drops: [22000, 22087],
        drop_steps: [0, 7],
    }
}

fn setup(monsters: Vec<Monster>, set_battle: bool) -> BattleSetup {
    let mut skills = BTreeMap::new();
    for number in [1, 2] {
        skills.insert(number, Skill::from_action(plain_attack(number)));
    }
    BattleSetup {
        monsters,
        skills,
        set_battle,
    }
}

fn attack(target: usize) -> Command {
    Command::Act {
        skill: Skill::from_action(plain_attack(1)),
        target: Target::Monster(target),
    }
}

fn battle(monsters: Vec<Monster>, party: Vec<PartyMember>, surprise: Surprise) -> Battle {
    Battle::new(
        setup(monsters, false),
        party,
        surprise,
        0x1234_5678_9abc_def0,
    )
    .unwrap()
}

/// The order of a round is `agility × NextRandomFloatBetween(0.51, 1.0)`, party first in the
/// draws, highest first.
#[test]
fn initiative_scores_agility_times_a_draw_in_party_then_monster_order() {
    let mut b = battle(
        vec![slime(0, 50, 30), slime(0, 50, 5)],
        vec![hero(100, 10)],
        Surprise::None,
    );
    let mut replay = Random::new(0x1234_5678_9abc_def0);
    let mut expected = vec![
        (Who::Party(0), 10.0 * replay.next_float_between(0.51, 1.0)),
        (Who::Monster(0), 30.0 * replay.next_float_between(0.51, 1.0)),
        (Who::Monster(1), 5.0 * replay.next_float_between(0.51, 1.0)),
    ];
    expected.sort_by(|a, b| b.1.total_cmp(&a.1));
    let report = b.round(&[attack(0)], &mut Random::new(1)).unwrap();
    assert_eq!(report.events[0], Event::Initiative(expected));
}

/// A surprise round leaves combatants out without a score: the party when the monsters have the
/// jump (the first monster always acts, each later one rolls `NextRandomMax(100)` and sits out
/// above 66), the monsters when the party has it.
#[test]
fn a_surprise_round_leaves_the_surprised_side_out_with_the_original_draws() {
    let mut b = battle(
        vec![slime(0, 50, 30), slime(0, 50, 20)],
        vec![hero(1000, 10)],
        Surprise::Monsters,
    );
    let mut replay = Random::new(0x1234_5678_9abc_def0);
    let mut expected = vec![(Who::Monster(0), 30.0 * replay.next_float_between(0.51, 1.0))];
    if replay.next_max(100) <= 66 {
        expected.push((Who::Monster(1), 20.0 * replay.next_float_between(0.51, 1.0)));
    }
    expected.sort_by(|a, b| b.1.total_cmp(&a.1));
    let report = b.round(&[attack(0)], &mut Random::new(1)).unwrap();
    assert_eq!(report.events[0], Event::Initiative(expected));

    let mut b = battle(
        vec![slime(0, 50, 30)],
        vec![hero(1000, 10)],
        Surprise::Party,
    );
    let report = b.round(&[attack(0)], &mut Random::new(1)).unwrap();
    let Event::Initiative(order) = &report.events[0] else {
        panic!("{:?}", report.events[0])
    };
    assert_eq!(
        order.iter().map(|o| o.0).collect::<Vec<_>>(),
        vec![Who::Party(0)]
    );
}

/// Flight: refused from a set battle before any draw; free in the surprise round; free when the
/// party is three times as strong; otherwise a percentage (deftness × 0.05 + 10, floored by the
/// attempt: 25, 50, 75, 100) against the **world's** generator.
#[test]
fn flight_follows_the_original_order_of_tests() {
    // Set battle.
    let mut b = Battle::new(
        setup(vec![slime(0, 50, 30)], true),
        vec![hero(100, 10)],
        Surprise::None,
        7,
    )
    .unwrap();
    let before = b.generator_state();
    assert_eq!(
        b.round(&[Command::Flee], &mut Random::new(1)).unwrap_err(),
        BattleError::FleeForbidden
    );
    assert_eq!(b.generator_state(), before);

    // The surprise round: away with no draw from the world.
    let mut b = battle(vec![slime(0, 50, 30)], vec![hero(100, 10)], Surprise::Party);
    let mut world = Random::new(42);
    let report = b.round(&[Command::Flee], &mut world).unwrap();
    assert_eq!(
        report.events[0],
        Event::Flee {
            success: true,
            percent: None
        }
    );
    assert_eq!(b.result(), Some(BattleResult::Fled));
    assert_eq!(world, Random::new(42));

    // Three times as strong: attack 100 + defence 0 against 10 + 0.
    let mut b = battle(vec![slime(0, 50, 30)], vec![hero(100, 10)], Surprise::None);
    let report = b.round(&[Command::Flee], &mut Random::new(42)).unwrap();
    assert_eq!(
        report.events[0],
        Event::Flee {
            success: true,
            percent: None
        }
    );

    // A percentage: a strong monster, deftness 100 gives 15 and the first floor 25.
    let strong = |hp| {
        let mut m = slime(0, hp, 1);
        m.fighter.attack = 100;
        m
    };
    let mut member = hero(100, 10);
    member.fighter.attack = 10;
    member.fighter.deftness = 100;
    let mut b = battle(vec![strong(50)], vec![member], Surprise::None);
    let mut world = Random::new(99);
    let mut replay = world.clone();
    let report = b.round(&[Command::Flee], &mut world).unwrap();
    let got_away = replay.next_max(100) < 25;
    assert_eq!(
        report.events[0],
        Event::Flee {
            success: got_away,
            percent: Some(25)
        }
    );
    assert_eq!(world, replay, "one draw on the world's generator");
    if !got_away {
        // The second attempt is held to 50.
        let report = b.round(&[Command::Flee], &mut world).unwrap();
        let Event::Flee { percent, .. } = report.events[0] else {
            panic!()
        };
        assert_eq!(percent, Some(50));
    }
}

/// Species 38, 39 and 40 refuse flight before the surprise round and before any draw
/// (`func_ov000_0215f7a8`: `species - 0x26 < 3` over the battle's groups).
#[test]
fn flight_is_refused_against_species_38_to_40() {
    let with_species = |number: u16| {
        let mut monster = slime(0, 50, 1);
        monster.number = number;
        battle(vec![monster], vec![hero(1000, 10)], Surprise::Party)
    };
    for number in [38u16, 39, 40] {
        let mut b = with_species(number);
        let mut world = Random::new(42);
        let report = b.round(&[Command::Flee], &mut world).unwrap();
        assert_eq!(
            report.events[0],
            Event::Flee {
                success: false,
                percent: None
            },
            "species {number}"
        );
        assert_eq!(b.result(), None, "species {number}");
        assert_eq!(world, Random::new(42), "species {number}: no draw");
    }
    // The neighbours of the range keep the surprise round's free flight.
    for number in [37u16, 41] {
        let mut b = with_species(number);
        let mut world = Random::new(42);
        let report = b.round(&[Command::Flee], &mut world).unwrap();
        assert_eq!(
            report.events[0],
            Event::Flee {
                success: true,
                percent: None
            },
            "species {number}"
        );
    }
}

/// A generator whose next `NextRandomMax(100)` is exactly `draw`.
fn generator_drawing(draw: i32) -> Random {
    (0u64..)
        .map(Random::new)
        .find(|r| {
            let mut r = r.clone();
            r.next_max(100) == draw
        })
        .expect("a seed for every draw")
}

/// One wear-off tick on a party member holding `status`, drawing `draw` from the battle's
/// generator.
fn tick_wear_off(status: Status, draw: i32) -> Status {
    let mut b = battle(vec![slime(0, 50, 30)], vec![hero(100, 10)], Surprise::None);
    b.party_status[0] = status;
    b.rng = generator_drawing(draw);
    b.tick_status(Who::Party(0));
    *b.status(Who::Party(0))
}

/// The wear-off table is keyed by the **decremented** second count: defence and agility clear on
/// 62.5 %, 75 %, 87.5 % and 100 % (`0x02182ad4`, pointer `0x02158d68`), dazzle on its own 37.5 %,
/// 62.5 %, 87.5 % and 100 % (`0x02182bd4`, pointer `0x02158d6c`).
#[test]
fn wear_off_rolls_by_the_decremented_count_and_dazzle_has_its_own_table() {
    let with_defence = |second: u8| Status {
        defence_level: 1,
        defence_count: 6,
        defence_second: second,
        ..Status::default()
    };
    let with_agility = |second: u8| Status {
        agility_level: 1,
        agility_count: 6,
        agility_second: second,
        ..Status::default()
    };
    let with_dazzle = |second: u8| Status {
        dazzle_count: 4,
        dazzle_second: second,
        ..Status::default()
    };

    // Defence and agility: each roll clears below 63, 75, 88 and always on the last.
    for role in 0..2 {
        let holding = |second: u8| {
            if role == 0 {
                with_defence(second)
            } else {
                with_agility(second)
            }
        };
        let level = |status: &Status| {
            if role == 0 {
                status.defence_level
            } else {
                status.agility_level
            }
        };
        let second_of = |status: &Status| {
            if role == 0 {
                status.defence_second
            } else {
                status.agility_second
            }
        };
        let count_of = |status: &Status| {
            if role == 0 {
                status.defence_count
            } else {
                status.agility_count
            }
        };

        let cleared = tick_wear_off(holding(4), 62);
        assert_eq!(level(&cleared), 0, "roll one, 62.5 %");
        assert_eq!(
            (second_of(&cleared), count_of(&cleared)),
            (0, 0),
            "the clear pass"
        );
        let held = tick_wear_off(holding(4), 63);
        assert_eq!((level(&held), second_of(&held)), (1, 3));
        assert_eq!(level(&tick_wear_off(holding(3), 74)), 0, "roll two, 75 %");
        let held = tick_wear_off(holding(3), 75);
        assert_eq!((level(&held), second_of(&held)), (1, 2));
        assert_eq!(
            level(&tick_wear_off(holding(2), 87)),
            0,
            "roll three, 87.5 %"
        );
        let held = tick_wear_off(holding(2), 88);
        assert_eq!((level(&held), second_of(&held)), (1, 1));
        // The fourth roll reads index 0, 1.0: any draw clears.
        let cleared = tick_wear_off(holding(1), 99);
        assert_eq!((level(&cleared), second_of(&cleared)), (0, 0));
    }

    // Dazzle reads its own table: 37.5 %, 62.5 %, 87.5 %, 100 %.
    let cleared = tick_wear_off(with_dazzle(4), 37);
    assert_eq!((cleared.dazzle_count, cleared.dazzle_second), (0, 0));
    let held = tick_wear_off(with_dazzle(4), 38);
    assert_eq!((held.dazzle_count, held.dazzle_second), (4, 3));
    assert_eq!(tick_wear_off(with_dazzle(3), 62).dazzle_count, 0);
    let held = tick_wear_off(with_dazzle(3), 63);
    assert_eq!((held.dazzle_count, held.dazzle_second), (4, 2));
    assert_eq!(tick_wear_off(with_dazzle(2), 87).dazzle_count, 0);
    let held = tick_wear_off(with_dazzle(2), 88);
    assert_eq!((held.dazzle_count, held.dazzle_second), (4, 1));
    let cleared = tick_wear_off(with_dazzle(1), 99);
    assert_eq!((cleared.dazzle_count, cleared.dazzle_second), (0, 0));
    // Dazzle's clear leaves a level alone.
    assert_eq!(tick_wear_off(with_dazzle(4), 37).defence_level, 0);
}

/// A class 1 action goes before a faster monster's class 0 one; a rolled-back round leaves the
/// battle as it was.
#[test]
fn turn_classes_reorder_and_an_unsupported_round_changes_nothing() {
    let mut priority = plain_attack(1);
    priority.number = 1;
    let mut skill = Skill::from_action(priority);
    skill.turn_class = 1;
    let command = Command::Act {
        skill,
        target: Target::Monster(0),
    };
    let mut b = battle(
        vec![slime(0, 500, 900)],
        vec![hero(1000, 1)],
        Surprise::None,
    );
    let report = b.round(&[command], &mut Random::new(1)).unwrap();
    let actors: Vec<Who> = report
        .events
        .iter()
        .filter_map(|e| {
            if let Event::Acted { who, .. } = e {
                Some(*who)
            } else {
                None
            }
        })
        .collect();
    assert_eq!(actors, vec![Who::Party(0), Who::Monster(0)]);

    // A monster whose way needs a handler that is not modelled: nothing changes.
    let mut odd = Skill::from_action(plain_attack(1));
    odd.number = 66;
    odd.handlers = [55, 55];
    let mut monsters = slime(0, 50, 5);
    monsters.ways = [66; 6];
    let mut s = setup(vec![monsters], false);
    s.skills.insert(66, odd);
    let mut b = Battle::new(s, vec![hero(1000, 10)], Surprise::None, 5).unwrap();
    let state = b.generator_state();
    let hp = b.monsters()[0].fighter.hp;
    let err = b.round(&[attack(0)], &mut Random::new(1)).unwrap_err();
    assert_eq!(
        err,
        BattleError::Unsupported(Unsupported::TargetHandler(55))
    );
    assert_eq!(b.generator_state(), state);
    assert_eq!(b.monsters()[0].fighter.hp, hp);
    assert_eq!(b.round_number(), 0);
}

/// A way marked once a battle is not tried again by its group; the others go on.
#[test]
fn a_once_a_battle_way_is_spent_for_the_whole_group() {
    let mut m = slime(0, 5000, 5);
    m.ways = [1, 2, 2, 2, 2, 2];
    m.once_mask = 0b11_1111;
    let mut b = battle(vec![m.clone(), m], vec![hero(100_000, 10)], Surprise::None);
    b.round(&[attack(0)], &mut Random::new(1)).unwrap();
    // Every slot of the group is spent after two monsters took one each.
    assert_ne!(b.once_used[0], 0);
    let spent = b.once_used[0].count_ones();
    assert!((1..=2).contains(&spent), "{spent}");
}

/// Victory: the sums of the beaten, the drops once per kind (rare first, ordinary only if the
/// rare did not land, `one in 1` always landing but still drawing), none on a defeat.
#[test]
fn a_won_battle_pays_the_sums_and_rolls_one_drop_per_kind() {
    let mut b = battle(
        vec![slime(0, 1, 5), slime(0, 1, 5)],
        vec![hero(100, 99)],
        Surprise::None,
    );
    let mut world = Random::new(3);
    while b.result().is_none() {
        let target = b.monsters().iter().position(|m| m.fighter.hp > 0).unwrap();
        b.round(&[attack(target)], &mut world).unwrap();
    }
    assert_eq!(b.result(), Some(BattleResult::Won));
    let mut rand = CRand::new(1);
    let end = b.finish(&mut rand).unwrap();
    assert_eq!((end.experience, end.gold), (4, 8));
    // Two slimes of one group are one kind: the ordinary drop (step 0, always) once; the rare
    // one is "never" and draws nothing.
    assert_eq!(end.drops, vec![22000]);
    let mut replay = CRand::new(1);
    replay.rand();
    assert_eq!(rand, replay, "exactly one draw on rand");
}

/// A party that falls loses, and takes nothing.
#[test]
fn a_wiped_out_party_loses_and_takes_nothing() {
    let mut killer = slime(0, 10_000, 5);
    killer.fighter.attack = 5000;
    let mut b = battle(vec![killer], vec![hero(1, 1)], Surprise::None);
    let mut world = Random::new(3);
    for _ in 0..50 {
        if b.result().is_some() {
            break;
        }
        b.round(&[attack(0)], &mut world).unwrap();
    }
    assert_eq!(b.result(), Some(BattleResult::Lost));
    let end = b.finish(&mut CRand::new(1)).unwrap();
    assert_eq!((end.experience, end.gold, end.drops.len()), (0, 0, 0));
    assert_eq!(
        b.round(&[Command::Skip], &mut world).unwrap_err(),
        BattleError::Over
    );
}

/// The drop roll is `(int)(oneIn × ((rand() − 1) / 32767.0)) == 0`: always for 1, never when the
/// draw is below `32767 / oneIn`.
#[test]
fn the_drop_roll_matches_the_formula_and_the_cap_is_eight() {
    let mut rand = CRand::new(7);
    let mut replay = rand.clone();
    for one_in in [1, 8, 16, 256] {
        let draw = (f64::from(one_in) * (f64::from(replay.rand() as i32 - 1) / 32767.0)) as i32;
        assert_eq!(drop_roll(&mut rand, one_in), draw == 0);
    }
    let mut b = battle(vec![slime(0, 1, 5)], vec![hero(100, 9)], Surprise::None);
    b.result = Some(BattleResult::Won);
    b.kills = (0..12)
        .map(|n| end::Kind {
            number: n,
            group: 0,
            drops: [100 + n, 200 + n],
            steps: [0, 0],
        })
        .collect();
    let end = b.finish(&mut CRand::new(1)).unwrap();
    assert_eq!(
        end.drops,
        (0..8).map(|n| 200 + n).collect::<Vec<u16>>(),
        "rare first, eight kept"
    );
}

/// The drops' passes (`ov_023::021f454c`, read at `0x021f4618`–`0x021f46b8` and
/// `0x021f49c4`–`0x021f4b30`): one leader pass, then **one extra pass per party slot** whose
/// member carries the item-finding flag (`func_02083b00(live, 0xA4)`, EU `0x02083b10`) and holds
/// at least half the battle's counter. A second member's flag therefore does add a pass: the
/// batch's premise that only the leader's matters is refuted by the code, not adopted.
#[test]
fn an_extra_pass_never_replays_a_certain_drop() {
    // Both steps are byte 0, "one in one". The leader's pass rolls the rare slot and keeps it;
    // an extra pass forces `N` to 0 for a byte-0 step (`0x021f49d8`–`0x021f49e0`,
    // `0x021f4aa0`–`0x021f4aa8`), so it draws nothing and repeats nothing.
    let mut b = battle(
        vec![slime(0, 1, 5)],
        vec![hero(100, 9), hero(100, 8)],
        Surprise::None,
    );
    b.result = Some(BattleResult::Won);
    b.kills = vec![end::Kind {
        number: 1,
        group: 0,
        drops: [22000, 22087],
        steps: [0, 0],
    }];
    b.round = 2;
    b.passes = [2, 2, 2, 2];
    b.party[1].item_finder = Some(50);
    let mut rand = CRand::new(1);
    let end = b.finish(&mut rand).unwrap();
    assert_eq!(end.drops, vec![22087], "the leader's one copy only");
    assert_eq!(
        rand,
        {
            let mut replay = CRand::new(1);
            replay.rand();
            replay
        },
        "exactly one draw"
    );
}

/// An extra pass needs half the battle's counter (`0x021f4674`–`0x021f4690`) and rolls
/// `N × 100 ÷ level` (`0x021f49c4`–`0x021f49d0`, the rare roll; `0x021f4a8c`–`0x021f4a98`, the
/// ordinary one), so its odds are `level ÷ 100` of the leader's. The site has no HP test.
#[test]
fn an_extra_pass_needs_half_the_counter_and_rolls_n_times_one_hundred_over_the_level() {
    let decision = |one_in: i32, draw: u32| {
        (f64::from(one_in) * (f64::from(draw as i32 - 1) / 32767.0)) as i32 == 0
    };
    // A draw band where 1 in 8 would hit and 1 in 16 cannot (`one_in × (draw − 1) < 32767`):
    // the leader's own draw misses, the extra pass's draw lands in it, so a drop there proves
    // the extra pass used 16 and not 8.
    let band = (1..=10_000)
        .find(|&seed| {
            let mut probe = CRand::new(seed);
            let first = probe.rand();
            let second = probe.rand();
            !decision(8, first) && !decision(16, second) && decision(8, second)
        })
        .expect("a seed whose second draw is in the 1-in-8-only band");
    let hit = (1..=10_000)
        .find(|&seed| {
            let mut probe = CRand::new(seed);
            let first = probe.rand();
            let second = probe.rand();
            !decision(8, first) && decision(16, second)
        })
        .expect("a seed where the leader misses and 1 in 16 hits");
    let setup = || {
        let mut b = battle(
            vec![slime(0, 1, 5)],
            vec![hero(100, 9), hero(100, 8)],
            Surprise::None,
        );
        b.result = Some(BattleResult::Won);
        // The ordinary slot is "never", the rare one 1 in 8: one draw per pass.
        b.kills = vec![end::Kind {
            number: 1,
            group: 0,
            drops: [22000, 22087],
            steps: [7, 1],
        }];
        b
    };
    let draws = |count: usize, seed| {
        let mut generator = CRand::new(seed);
        for _ in 0..count {
            generator.rand();
        }
        generator
    };
    // Exactly half the counter passes the float comparison; the extra pass draws with `100 ÷ 50`
    // and misses in the band, which 1 in 8 would have hit.
    let mut b = setup();
    b.passes = [2, 2, 2, 2];
    b.round = 4;
    b.party[1].item_finder = Some(50);
    let mut rand = CRand::new(band);
    assert!(b.finish(&mut rand).unwrap().drops.is_empty());
    assert_eq!(rand, draws(2, band), "one draw per pass");
    // Without the flag the leader's single miss is the whole story.
    b.party[1].item_finder = None;
    let mut rand = CRand::new(band);
    assert!(b.finish(&mut rand).unwrap().drops.is_empty());
    assert_eq!(rand, draws(1, band));
    // Below half the counter there is no extra pass either.
    b.party[1].item_finder = Some(50);
    b.round = 5;
    let mut rand = CRand::new(hit);
    assert!(b.finish(&mut rand).unwrap().drops.is_empty());
    assert_eq!(rand, draws(1, hit));
    // At exactly half the extra pass lands; the port evaluates neither HP nor the unmodelled
    // `live+0xA8` bit 0 gate, so a member down at the end still draws it.
    b.round = 4;
    b.party[1].fighter.hp = 0;
    let mut rand = CRand::new(hit);
    assert_eq!(b.finish(&mut rand).unwrap().drops, vec![22087]);
    assert_eq!(rand, draws(2, hit));
}

/// The final damage of one hit is the quantity the executor stores at `sp+0x54` before the
/// action handler applies and shows it (`ov_024::021ec7ac`): the target's HP loses exactly that
/// amount and the report carries the same value, after the resistance, the block and the combo.
#[test]
fn the_final_damage_of_one_hit_is_the_hp_the_target_loses_and_the_report_carries() {
    let mut b = battle(vec![slime(0, 5000, 5)], vec![hero(100, 99)], Surprise::None);
    let mut world = Random::new(3);
    let report = b.round(&[attack(0)], &mut world).unwrap();
    let (target, outcome) = report
        .events
        .iter()
        .find_map(|event| match event {
            Event::Acted {
                who: Who::Party(0),
                outcomes,
                ..
            } => outcomes.first().cloned(),
            _ => None,
        })
        .expect("the hero acted");
    assert_eq!(target, Who::Monster(0));
    assert!(outcome.landed && !outcome.dodged && !outcome.blocked);
    assert!(outcome.amount > 0);
    assert_eq!(outcome.amount, outcome.hp_before - outcome.hp_after);
    assert_eq!(
        b.monsters()[0].fighter.hp,
        outcome.hp_after,
        "the HP the round applied is the amount the report carries"
    );
}

/// The battle's counter (`ov_026::021dacb0` → `PartyMember_AddBattleCounter`, `0x02053de0`):
/// one increment per round for every member the battle holds — the call site tests the slot's
/// presence, not its HP, so a member down at the round's start still takes it — and a round the
/// engine refuses leaves it unchanged. Equal counts are what make the counter cancel in
/// `func_ov023_021f4098`'s share.
#[test]
fn the_counter_adds_one_per_round_for_every_member_the_battle_holds() {
    let mut b = battle(
        vec![slime(0, 500, 5), slime(0, 500, 5)],
        vec![hero(100, 99), hero(0, 1)],
        Surprise::None,
    );
    assert_eq!(b.passes(), [0; PARTY_MAX], "nothing before the first round");
    let mut world = Random::new(3);
    b.round(&[attack(0), Command::Skip], &mut world).unwrap();
    assert_eq!(b.passes(), [1, 1, 0, 0], "the fallen member counts too");
    b.round(&[attack(0), Command::Skip], &mut world).unwrap();
    assert_eq!(b.passes(), [2, 2, 0, 0]);
    assert_eq!(b.passes()[0], b.round_number());

    // A refused round changes nothing, its counter included.
    let mut odd = Skill::from_action(plain_attack(1));
    odd.number = 66;
    odd.handlers = [55, 55];
    let mut monster = slime(0, 500, 5);
    monster.ways = [66; 6];
    let mut s = setup(vec![monster], false);
    s.skills.insert(66, odd);
    let mut b = Battle::new(s, vec![hero(1000, 10)], Surprise::None, 5).unwrap();
    b.round(&[attack(0)], &mut Random::new(1)).unwrap_err();
    assert_eq!(b.passes(), [0; PARTY_MAX]);
}

/// `func_ov000_02154f30`: 2 for a front-line member, 1 for a back-line one, and on a monster
/// whose record `+0x10` bit 26 is set, +2 for the slot in `+0x32` and +1 for the one in
/// `+0x34` — the two `func_0208978c` kept. The same slot in both takes both.
#[test]
fn a_remembering_monster_weighs_its_last_two_attackers() {
    let mut b = battle(
        vec![slime(0, 500, 5)],
        vec![hero(100, 10), hero(100, 10)],
        Surprise::None,
    );
    b.monsters[0].remembers = true;
    assert_eq!(b.target_weights(0, &[0, 1]), [2, 2], "no attacker yet");
    b.last_attackers[0] = [Some(1), Some(0)];
    assert_eq!(b.target_weights(0, &[0, 1]), [3, 4], "+1 then +2");
    b.last_attackers[0] = [Some(1), Some(1)];
    assert_eq!(b.target_weights(0, &[0, 1]), [2, 5], "both slots +3");
    b.party[1].back_line = true;
    assert_eq!(b.target_weights(0, &[0, 1]), [2, 4], "back line 1 + 3");
    b.monsters[0].remembers = false;
    assert_eq!(b.target_weights(0, &[0, 1]), [2, 1], "bit 26 clear");
}

/// A party of two against a remembering monster plays (it was refused with
/// `Unsupported::TargetMemory`), and each blow shifts the monster's memory: most recent first,
/// the one before second.
#[test]
fn a_party_of_two_plays_against_a_remembering_monster() {
    let mut b = battle(
        vec![slime(0, 500, 1)],
        vec![hero(100, 100), hero(100, 10)],
        Surprise::None,
    );
    b.monsters[0].remembers = true;
    assert_eq!(b.last_attackers[0], [None, None]);
    b.round(&[attack(0), attack(0)], &mut Random::new(7))
        .unwrap();
    assert_eq!(
        b.last_attackers[0],
        [Some(1), Some(0)],
        "the slower member struck last, the faster one before"
    );
    assert_eq!(b.target_weights(0, &[0, 1]), [3, 4]);
}

// ---- Tactics (`func_ov024_021f8f20`) -------------------------------------------------------------

mod tactics {
    use super::*;
    use crate::battle::ai::{TacticKit, TacticSlot, WANTS, WantRow};
    use crate::battle::model::ActionRange;
    use crate::party::Tactic;

    const SEED: u64 = 0x1234_5678_9abc_def0;
    const CRACK: u16 = 12;
    const HEAL: u16 = 30;

    fn spell(number: u16, kind: u8, mp: u8, least: u16, most: u16) -> Skill {
        let mut action = Action::new(
            number,
            kind,
            Amount::Range(ActionRange {
                spread: 0,
                monster_amount: 0,
                party_min: least,
                party_max: most,
                lo: 0,
                hi: 0,
                scaling: None,
            }),
        );
        action.mp_cost = mp;
        action.element = 0;
        Skill::from_action(action)
    }

    /// Rows like the ROM's: a chance, a least length in tenths, and a weight's bounds.
    fn rows() -> [WantRow; WANTS] {
        core::array::from_fn(|k| [(k as u8 * 4) % 101, (k as u8 % 3) * 10, 50, 50 + k as u8])
    }

    fn kit(tactic: Option<Tactic>, spells: Vec<Skill>) -> TacticKit {
        TacticKit {
            tactic,
            wants: rows(),
            attack: Skill::from_action(plain_attack(1)),
            spells,
        }
    }

    /// A hero who acts (attack 100, 20 MP), an ally at `ally_share` percent of 100 HP, and slimes
    /// of `slime_hp` HP: one blow of the hero's takes about 50.
    fn scene(ally_share: i32, slime_hp: &[i32]) -> Battle {
        let ally = {
            let mut member = hero(100, 5);
            member.fighter.hp = ally_share;
            member
        };
        battle(
            slime_hp.iter().map(|&hp| slime(0, hp, 1)).collect(),
            vec![hero(100, 10), ally],
            Surprise::None,
        )
    }

    fn choose(b: &mut Battle, tactic: Tactic) -> (u16, Target, TacticSlot) {
        let spells = vec![spell(CRACK, 1, 4, 90, 90), spell(HEAL, 2, 2, 30, 30)];
        let choice = b.tactic_turn(0, &kit(Some(tactic), spells)).unwrap();
        (choice.action, choice.target, choice.slot)
    }

    /// The five tactics choose differently on the same four turns: a heal below the tactic's
    /// threshold (8, 40, 25, 60, and no heal for Don't Use MP), then the damage slot when the
    /// battle is long enough for the tactic (4 and 2 attacks), else the plain Attack.
    #[test]
    fn the_five_tactics_choose_differently_by_threshold_and_battle_length() {
        use Tactic::*;
        // (the ally's HP of 100, the slimes' HP): the battle takes 6 blows when a slime has
        // 300 HP, 2 when it has 100.
        let turns = [(30, 300), (100, 100), (20, 300), (50, 300)];
        let mut table = Vec::new();
        for tactic in [ShowNoMercy, FightWisely, MixItUp, FocusOnHealing, DontUseMp] {
            let mut row = Vec::new();
            for (ally, hp) in turns {
                row.push(choose(&mut scene(ally, &[hp]), tactic).0);
            }
            table.push(row);
        }
        println!("tactic choices over {turns:?}:");
        for (tactic, row) in ["No Mercy", "Wisely", "Mix", "Healing", "No MP"]
            .iter()
            .zip(&table)
        {
            println!("  {tactic:<9} {row:?}");
        }
        assert_eq!(
            table,
            vec![
                vec![CRACK, CRACK, CRACK, CRACK],
                vec![HEAL, 1, HEAL, CRACK],
                vec![CRACK, CRACK, HEAL, CRACK],
                vec![HEAL, 1, HEAL, HEAL],
                vec![1, 1, 1, 1],
            ]
        );
    }

    /// A heal aims at the most wounded standing ally; an attack at the monster it finishes, else
    /// the one it hurts most, the more wounded winning a tie.
    #[test]
    fn heals_go_to_the_most_wounded_ally_and_blows_to_the_monster_they_finish() {
        let mut b = scene(30, &[300]);
        assert_eq!(
            choose(&mut b, Tactic::FocusOnHealing),
            (HEAL, Target::Party(1), TacticSlot::Heal)
        );
        // Two slimes: the second has 40 HP, which one blow of the Attack finishes.
        let mut b = scene(100, &[300, 40]);
        assert_eq!(
            choose(&mut b, Tactic::DontUseMp),
            (1, Target::Monster(1), TacticSlot::Attack)
        );
    }

    /// The draws are `func_ov024_021f7478`'s, in its order: a float dropped, 21 rolls against the
    /// chances, 21 weights between the bounds, one float; and the handler draws nothing more.
    #[test]
    fn a_tactic_turn_draws_the_wants_in_the_originals_order() {
        let mut b = scene(100, &[300]);
        let k = kit(Some(Tactic::MixItUp), Vec::new());
        let choice = b.tactic_turn(0, &k).unwrap();
        let mut replay = Random::new(SEED);
        replay.next_float01();
        let rolls: Vec<i32> = (0..WANTS).map(|_| replay.next_max(100)).collect();
        let weights: Vec<u8> = k
            .wants
            .iter()
            .map(|row| replay.next_between(i32::from(row[2]), i32::from(row[3])) as u8)
            .collect();
        replay.next_float_between(0.0, 0.9);
        assert_eq!(b.generator_state(), replay.state());
        assert_eq!(choice.weights.to_vec(), weights);
        for (k, row) in k.wants.iter().enumerate() {
            // The gate is the battle's length (6) against the row's tenths and the two members.
            let gated = choice.length < i32::from(row[1]) * 2 / 10;
            assert_eq!(
                choice.wants[k],
                rolls[k] < i32::from(row[0]) && !gated,
                "want {k}"
            );
        }
    }

    /// A stored value of 6 or more skips the wants and every draw (`func_ov024_021f8628`) and
    /// attacks the monster with the lowest share of its HP; Follow Orders is not the engine's.
    #[test]
    fn a_high_value_attacks_the_weakest_monster_without_a_draw_and_follow_orders_refuses() {
        let mut b = scene(100, &[100, 100, 100]);
        b.monsters[0].fighter.hp = 90;
        b.monsters[1].fighter.hp = 30;
        b.monsters[2].fighter.hp = 30;
        let before = b.generator_state();
        let choice = b.tactic_turn(0, &kit(None, Vec::new())).unwrap();
        assert_eq!(choice.target, Target::Monster(1), "the first of the lowest");
        assert_eq!(choice.slot, TacticSlot::Weakest);
        assert_eq!(b.generator_state(), before);
        assert!(matches!(
            b.tactic_turn(0, &kit(Some(Tactic::FollowOrders), Vec::new())),
            Err(BattleError::Invalid(_))
        ));
    }

    /// In a round the tactic member's choice is reported at its turn and resolved like a player's
    /// command; the other members still take theirs.
    #[test]
    fn a_round_resolves_what_the_tactic_chose() {
        let mut b = scene(100, &[300]);
        let spells = vec![spell(CRACK, 1, 4, 90, 90)];
        let report = b
            .round(
                &[
                    Command::Tactic(Box::new(kit(Some(Tactic::ShowNoMercy), spells))),
                    Command::Defend,
                ],
                &mut Random::new(1),
            )
            .unwrap();
        let chose = report.events.iter().find_map(|e| match e {
            Event::Chose {
                who: Who::Party(0),
                action,
                targets,
            } => Some((*action, targets.clone())),
            _ => None,
        });
        assert_eq!(chose, Some((CRACK, vec![Who::Monster(0)])));
        assert!(report.events.iter().any(|e| matches!(
            e,
            Event::Acted {
                who: Who::Party(0),
                action: CRACK,
                ..
            }
        )));
        assert_eq!(
            b.party()[0].fighter.mp,
            6,
            "the spell's 4 MP are paid by the resolution"
        );
    }
}
