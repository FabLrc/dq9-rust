//! The Abbey's screen through the real `bm_dama` labels: a change of vocation and a
//! revocation, on the live member.

use super::*;
use crate::talk::Button;
use dq9_core::battle::Random;
use dq9_core::party::{Party, REVOCATION_LEVEL};
use dq9_core::state::DayClock;

fn press(services: &mut Services, button: Button, party: &mut Party) {
    let mut rng = Random::new(1);
    let mut clock = DayClock::new(0.0, true);
    assert_eq!(
        services.press(button, party, &mut rng, &mut clock),
        Effect::None
    );
}

/// The vocation list is the Abbey's order and its labels are the European `bm_dama`:
/// Warrior first, the gated six in 7, 9, 8, 12, 10, 11, "Lv. " before the member's level and
/// one `*` a revocation mark.
#[test]
fn the_vocation_list_comes_from_the_rom_in_the_abbey_order() {
    let Some(rom) = testrom::load() else {
        eprintln!("skipping: DQ9_ROM missing");
        return;
    };
    let mut services = Services::default();
    let mut party = Party::new_game();
    services.open_vocation(rom, &mut party).unwrap();
    assert!(services.is_open());
    assert_eq!(services.screen, Screen::Vocation);
    assert_eq!(services.label(line::CHANGE), b"Change Vocation");
    assert_eq!(services.label(line::REVOCATE), b"Revocate");
    assert_eq!(services.vocation_name(1), b"Warrior");
    assert_eq!(services.vocation_name(12), b"Ranger");
    assert_eq!(ORDER.len(), 12);
    assert_eq!(ORDER[..6], [1, 2, 3, 4, 5, 6]);
    assert_eq!(ORDER[6..], [7, 9, 8, 12, 10, 11]);

    press(&mut services, Button::Confirm, &mut party); // Change Vocation
    assert_eq!(
        services.vocation.unwrap().stage,
        Stage::Members { revoke: false }
    );
    press(&mut services, Button::Confirm, &mut party); // the hero
    assert_eq!(
        services.vocation.unwrap().stage,
        Stage::Vocations { member: 0 }
    );
    // The cursor starts on the vocation held (the Minstrel, order index 5).
    assert_eq!(services.vocation.unwrap().cursor, 5);
    let view = services.vocation_view(&party);
    assert_eq!(view.rows.len(), 12);
    assert_eq!(view.rows[0].0, b"Warrior  Lv. 1");
    assert!(!view.rows[5].1, "the vocation held is refused");
    assert!(view.rows[0].1);
}

/// A change and a revocation through the screen: the change keeps the thirteen levels and
/// experiences and takes the member's own level in the new vocation; the revocation needs 99
/// and resets only the vocation held, one mark.
#[test]
fn the_screen_changes_and_revokes_a_vocation() {
    let Some(rom) = testrom::load() else {
        eprintln!("skipping: DQ9_ROM missing");
        return;
    };
    let mut services = Services::default();
    let mut party = Party::new_game();
    party.members[0].levels[1] = 12;
    party.members[0].experience[1] = 3456;
    services.open_vocation(rom, &mut party).unwrap();
    let levels = party.members[0].levels;
    let experience = party.members[0].experience;

    // Change Vocation → the hero → the Warrior (order index 0, the cursor starts on 5).
    press(&mut services, Button::Confirm, &mut party);
    press(&mut services, Button::Confirm, &mut party);
    for _ in 0..5 {
        press(&mut services, Button::Up, &mut party);
    }
    assert_eq!(services.vocation.unwrap().cursor, 0);
    press(&mut services, Button::Confirm, &mut party);

    let member = &party.members[0];
    assert_eq!(member.vocation, 1);
    assert_eq!(member.level(), 12);
    assert_eq!(member.levels, levels);
    assert_eq!(member.experience, experience);
    assert_eq!(services.screen, Screen::Notice, "the done line");
    press(&mut services, Button::Confirm, &mut party);
    assert_eq!(services.screen, Screen::Vocation);
    assert_eq!(
        services.vocation.unwrap().stage,
        Stage::Members { revoke: false }
    );

    // Back to the menu, then Revocate: nobody is at 99, so the Abbey says so and ends the
    // step (`ov_003::02156ad4` line 66).
    press(&mut services, Button::Cancel, &mut party);
    assert_eq!(services.vocation.unwrap().stage, Stage::Menu);
    press(&mut services, Button::Down, &mut party);
    press(&mut services, Button::Confirm, &mut party);
    assert_eq!(services.screen, Screen::Notice, "nobody at level 99");
    press(&mut services, Button::Confirm, &mut party);
    assert_eq!(services.vocation.unwrap().stage, Stage::Menu);
    assert_eq!(services.vocation.unwrap().cursor, 1);

    // At 99 the member list opens; a member below 99 is refused (`func_ov003_02155ffc`).
    party.members[0].levels[1] = REVOCATION_LEVEL;
    press(&mut services, Button::Confirm, &mut party);
    assert_eq!(
        services.vocation.unwrap().stage,
        Stage::Members { revoke: true }
    );
    party.members[0].levels[1] = 12;
    press(&mut services, Button::Confirm, &mut party);
    assert_eq!(
        services.screen,
        Screen::Notice,
        "a refusal names the missing level"
    );
    press(&mut services, Button::Confirm, &mut party);

    // At 99 the revocation asks Yes or No with the cursor on No, then revokes.
    party.members[0].levels[1] = REVOCATION_LEVEL;
    press(&mut services, Button::Confirm, &mut party);
    assert_eq!(
        services.vocation.unwrap().stage,
        Stage::Revoke { member: 0 }
    );
    assert_eq!(services.vocation.unwrap().cursor, 1, "on No");
    press(&mut services, Button::Confirm, &mut party); // No: back to the members
    assert_eq!(
        services.vocation.unwrap().stage,
        Stage::Members { revoke: true }
    );
    press(&mut services, Button::Confirm, &mut party);
    press(&mut services, Button::Up, &mut party);
    assert_eq!(services.vocation.unwrap().cursor, 0, "on Yes");
    press(&mut services, Button::Confirm, &mut party);

    let member = &party.members[0];
    assert_eq!(member.vocation, 1);
    assert_eq!(member.level(), 1);
    assert_eq!(member.experience_in(1), 0);
    assert_eq!(member.revocations_in(1), 1);
    assert_eq!(services.screen, Screen::Notice);
    press(&mut services, Button::Confirm, &mut party);
    assert_eq!(services.screen, Screen::Vocation);

    // X on the menu closes the visit without a save write (the live member was written).
    press(&mut services, Button::Cancel, &mut party);
    assert_eq!(services.vocation.unwrap().stage, Stage::Menu);
    press(&mut services, Button::Cancel, &mut party);
    assert!(!services.is_open());
}
