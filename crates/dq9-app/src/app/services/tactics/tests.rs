//! The Tactics screen and what a tactic changes in the next fight, on the real tables (skipped
//! without the ROM).

use super::super::*;
use crate::battle::data::Data;
use crate::battle::fight::{Fight, Pad, Setup, World};
use dq9_core::battle::{Event, Random, Surprise, Who};
use dq9_core::party::{Party, Tactic};
use dq9_core::state::DayClock;

struct Rig {
    services: Services,
    party: Party,
    rng: Random,
    clock: DayClock,
}

impl Rig {
    fn press(&mut self, button: Button) -> Effect {
        self.services
            .press(button, &mut self.party, &mut self.rng, &mut self.clock)
    }

    fn rows(&self) -> Vec<(String, bool)> {
        self.services
            .tactics_view(&self.party)
            .rows
            .into_iter()
            .map(|(label, open)| (String::from_utf8_lossy(&label).into_owned(), open))
            .collect()
    }
}

/// A hero and a companion, the field menu open on its Misc. row.
fn rig(rom: &[u8]) -> Rig {
    let mut party = Party::new_game();
    let companion = party.members[0].clone();
    party.members.push(companion);
    let mut services = Services::default();
    services.open_menu(rom, &mut party).unwrap();
    services.set_names(vec![b"Hero".to_vec(), b"Friend".to_vec()]);
    services.cursor = MENU
        .iter()
        .position(|(_, screen)| *screen == Screen::Misc)
        .unwrap();
    Rig {
        services,
        party,
        rng: Random::new(1),
        clock: DayClock::new(0.0, true),
    }
}

/// Misc. entry 1 opens the screen with the ROM's own words: the title "Set Tactics" and the six
/// labels in the order of the stored value. Confirm on the companion's tactic writes it, X goes
/// back a list at a time, and the hero's row is greyed.
#[test]
fn misc_tactics_sets_the_companions_tactic_from_the_roms_labels() {
    let Some(rom) = testrom::load() else {
        eprintln!("skipped: no ROM");
        return;
    };
    let mut rig = rig(rom);
    rig.press(Button::Confirm);
    assert_eq!(rig.services.screen, Screen::Misc);
    rig.press(Button::Down);
    assert_eq!(rig.services.cursor, misc_line::TACTICS_ROW);
    rig.press(Button::Confirm);
    assert_eq!(rig.services.screen, Screen::Tactics);

    let view = rig.services.tactics_view(&rig.party);
    assert_eq!(view.title, b"Set Tactics");
    assert_eq!(view.cursor, 1, "the first companion, not the hero");
    println!(
        "Misc. -> Tactics, members: title {:?}, cursor {}, rows {:?}",
        String::from_utf8_lossy(&view.title),
        view.cursor,
        rig.rows()
    );
    assert_eq!(
        rig.rows(),
        vec![
            ("Hero  Follow Orders".to_owned(), false),
            ("Friend  Follow Orders".to_owned(), true)
        ]
    );
    // The hero's row does nothing on Confirm; the companion's opens the six tactics.
    rig.press(Button::Up);
    rig.press(Button::Confirm);
    assert_eq!(rig.services.tactics.unwrap().stage, tactics::Stage::Members);
    rig.press(Button::Down);
    rig.press(Button::Confirm);
    println!("tactics of the companion: {:?}", rig.rows());
    assert_eq!(
        rig.rows(),
        [
            "Show No Mercy",
            "Fight Wisely",
            "Mix It Up",
            "Focus On Healing",
            "Don't Use MP",
            "Follow Orders"
        ]
        .map(|label| (label.to_owned(), true))
    );
    assert_eq!(
        rig.services.tactics_view(&rig.party).cursor,
        5,
        "on Follow Orders"
    );
    for _ in 0..4 {
        rig.press(Button::Up);
    }
    rig.press(Button::Confirm);
    assert_eq!(rig.party.members[1].tactic, Tactic::FightWisely as u8);
    assert_eq!(rig.party.members[0].tactic, Tactic::FollowOrders as u8);
    assert_eq!(rig.rows()[1].0, "Friend  Fight Wisely");
    rig.press(Button::Cancel);
    assert_eq!(rig.services.screen, Screen::Misc);
    assert_eq!(rig.services.cursor, misc_line::TACTICS_ROW);
}

/// A tactic is not the player's command: with the party below, the same fight chooses a heal
/// under Fight Wisely (the hero is at 30 %, under its 40 %) and an attack under Show No Mercy
/// (under 8 % only), the companion not being asked either time.
#[test]
fn the_next_fight_obeys_the_tactic_the_screen_set() {
    let Some(rom) = testrom::load() else {
        eprintln!("skipped: no ROM");
        return;
    };
    let data = Data::load(rom).unwrap();
    // A vocation that knows Heal (action 30) at level 10.
    let vocation = (0u8..13)
        .find(|&v| data.spells_known(v, 10).contains(&30))
        .expect("a vocation that knows Heal");
    let mut chosen = Vec::new();
    for tactic in [Tactic::FightWisely, Tactic::ShowNoMercy] {
        let mut rig = rig(rom);
        rig.party.members[1].vocation = vocation;
        rig.party.members[1].levels[usize::from(vocation)] = 10;
        rig.party.members[0].levels[6] = 8;
        rig.party.apply_level_tables(&data.levels);
        let hero = &mut rig.party.members[0];
        hero.hp = hero.max_hp * 3 / 10;
        // The screen sets it, as the player does.
        rig.party.members[1].tactic = Tactic::FollowOrders as u8;
        rig.press(Button::Confirm);
        rig.press(Button::Down);
        rig.press(Button::Confirm);
        rig.press(Button::Confirm);
        for _ in 0..(5 - tactic as u8) {
            rig.press(Button::Up);
        }
        rig.press(Button::Confirm);
        assert_eq!(rig.party.members[1].tactic, tactic as u8);

        let mut world = World::seeded(5);
        let setup = Setup {
            groups: vec![(1, 4)],
            set_battle: false,
            surprise: Surprise::None,
            names: vec![b"Hero".to_vec(), b"Friend".to_vec()],
        };
        let mut fight =
            Fight::new(Data::load(rom).unwrap(), &rig.party, &setup, &mut world).unwrap();
        fight.set_tactic_wants(crate::app::fight::tactic_wants(rom).expect("overlay 24"));
        for _ in 0..30_000 {
            if !fight.last_events().is_empty() || fight.is_done() {
                break;
            }
            fight.step(
                Pad {
                    confirm: true,
                    ..Pad::default()
                },
                &mut world,
            );
            fight.take_cues();
        }
        let chose = fight.last_events().iter().find_map(|event| match event {
            Event::Chose {
                who: Who::Party(1),
                action,
                targets,
            } => Some((*action, targets.clone())),
            _ => None,
        });
        println!(
            "{tactic:?}: companion chose {chose:?}; events {:?}",
            fight.last_events()
        );
        chosen.push(chose);
    }
    assert_eq!(
        chosen[0],
        Some((30, vec![Who::Party(0)])),
        "Fight Wisely heals the hero"
    );
    let (action, targets) = chosen[1].clone().expect("Show No Mercy chose");
    assert_ne!(action, 30, "Show No Mercy does not heal a hero at 30 %");
    assert!(
        targets.iter().all(|t| matches!(t, Who::Monster(_))),
        "it aims at the monsters"
    );
}
