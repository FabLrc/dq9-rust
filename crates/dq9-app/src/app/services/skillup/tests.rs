//! The skill-point screen on the real tables: Misc. → Allocate Skill Points spends the leader's
//! pool, the panel bits follow, and the battle's Abilities list offers the new action. Skipped
//! without the ROM.

use super::super::*;
use dq9_core::battle::Random;
use dq9_core::party::Party;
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

    fn pool(&self) -> u16 {
        self.party.members[0].skill_points
    }
}

/// A Minstrel with `points` to spend, the field menu open on its Misc. row.
fn rig(rom: &[u8], points: u16) -> Rig {
    let mut party = Party::new_game();
    party.members[0].vocation = 6;
    party.members[0].skill_points = points;
    let mut services = Services::default();
    services.open_menu(rom, &mut party).unwrap();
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

/// Menu → Misc. → the Allocate Skill Points row.
fn open_screen(rig: &mut Rig) {
    rig.press(Button::Confirm);
    assert_eq!(rig.services.screen, Screen::Misc);
    for _ in 0..misc_line::ALLOCATE_ROW {
        rig.press(Button::Down);
    }
    assert_eq!(rig.press(Button::Confirm), Effect::None);
    assert_eq!(rig.services.screen, Screen::SkillUp);
}

/// The cost and action of the first panel of `tree` that teaches an action.
fn first_ability(rig: &Rig, tree: u8) -> (u16, u8, u16) {
    let data = rig.services.data.as_ref().unwrap();
    let panel = data
        .skills
        .panels
        .iter()
        .find(|p| p.tree == tree && p.action != 0)
        .unwrap();
    (panel.place, panel.cost, panel.action)
}

#[test]
fn allocating_points_spends_the_pool_and_learns_the_panel() {
    let Some(rom) = testrom::load() else {
        eprintln!("skipped: no ROM");
        return;
    };
    let mut rig = rig(rom, 30);
    open_screen(&mut rig);
    // The Minstrel's first tree is 1, the swords (`func_020dd11c`: [1, 5, 8, 13, 20]).
    assert_eq!(
        rig.services.skillup.as_ref().unwrap().trees,
        [1, 5, 8, 13, 20]
    );
    let (place, cost, action) = first_ability(&rig, 1);
    assert!(action != 0 && cost > 0);
    assert!(!rig.party.members[0].has_skill_panel(place));

    // Points added are pending: the member is untouched until Confirm.
    for _ in 0..cost {
        rig.services.side(true);
    }
    assert_eq!(rig.pool(), 30);
    assert!(!rig.party.members[0].has_skill_panel(place));
    assert_eq!(
        rig.services.skillup.as_ref().unwrap().left(),
        30 - u16::from(cost)
    );

    rig.press(Button::Confirm);
    assert_eq!(rig.pool(), 30 - u16::from(cost), "the pool went down");
    assert_eq!(rig.party.members[0].skill_trees[1], cost);
    assert!(
        rig.party.members[0].has_skill_panel(place),
        "the panel bit is set"
    );
    assert_eq!(rig.services.screen, Screen::Notice, "the learned line");
    let line = rig
        .services
        .resolved_notice_text(rig.services.notice.as_ref().unwrap());
    assert!(!line.is_empty());

    // The battle's Abilities list offers the new action (`Data::skills_known`).
    let known = rig
        .services
        .data
        .as_ref()
        .unwrap()
        .skills_known(&rig.party.members[0].skill_panels);
    assert!(known.contains(&action), "{known:?} offers {action}");

    rig.press(Button::Confirm);
    assert_eq!(rig.services.screen, Screen::SkillUp);
    assert_eq!(rig.services.skillup.as_ref().unwrap().base[0], cost);
}

#[test]
fn a_tree_stops_at_a_hundred_and_the_pool_at_zero() {
    let Some(rom) = testrom::load() else {
        eprintln!("skipped: no ROM");
        return;
    };
    let mut rig = rig(rom, 5);
    open_screen(&mut rig);
    for _ in 0..20 {
        rig.services.side(true);
    }
    assert_eq!(
        rig.services.skillup.as_ref().unwrap().left(),
        0,
        "five points, no more"
    );
    rig.services.side(false);
    assert_eq!(
        rig.services.skillup.as_ref().unwrap().left(),
        1,
        "left takes one back"
    );
    // A leader with 150 points: a tree takes 100 and refuses the next.
    let mut rig = self::rig(rom, 150);
    open_screen(&mut rig);
    for _ in 0..120 {
        rig.services.side(true);
    }
    assert_eq!(rig.services.skillup.as_ref().unwrap().pending[0], 100);
}

#[test]
fn x_discards_what_was_added_and_returns_to_the_misc_list() {
    let Some(rom) = testrom::load() else {
        eprintln!("skipped: no ROM");
        return;
    };
    let mut rig = rig(rom, 10);
    open_screen(&mut rig);
    rig.services.side(true);
    rig.press(Button::Cancel);
    assert_eq!(rig.services.screen, Screen::Misc);
    assert_eq!(rig.services.cursor, misc_line::ALLOCATE_ROW);
    assert_eq!(rig.pool(), 10);
    assert_eq!(rig.party.members[0].skill_trees[1], 0);
    // Opening again starts clean.
    rig.press(Button::Confirm);
    assert_eq!(rig.services.skillup.as_ref().unwrap().pending, [0; 5]);
}

#[test]
fn confirm_with_nothing_added_stages_the_next_panels_cost() {
    let Some(rom) = testrom::load() else {
        eprintln!("skipped: no ROM");
        return;
    };
    let mut rig = rig(rom, 30);
    open_screen(&mut rig);
    let (_, cost, _) = first_ability(&rig, 1);
    rig.press(Button::Confirm);
    let state = rig.services.skillup.as_ref().unwrap();
    assert!(state.pending[0] > 0 && state.pending[0] <= u16::from(cost));
    assert_eq!(rig.pool(), 30, "staged, not spent");
}

#[test]
fn the_rows_name_the_trees_and_the_title_the_screen() {
    let Some(rom) = testrom::load() else {
        eprintln!("skipped: no ROM");
        return;
    };
    let mut rig = rig(rom, 30);
    open_screen(&mut rig);
    let view = rig.services.skillup_view();
    let (title, rows, cursor, footer) = (view.title, view.rows, view.cursor, view.footer);
    assert!(title.starts_with(b"Allocate Skill Points"));
    assert_eq!(cursor, 0);
    assert_eq!(rows.len(), 5);
    assert!(
        rows[0].0.starts_with(b"Sword Skill"),
        "{:?}",
        String::from_utf8_lossy(&rows[0].0)
    );
    assert!(rows.iter().all(|(_, enabled)| *enabled));
    assert!(footer.starts_with(b"Next: "));
}

/// The demo save's leader (`DQ9_SAVE`): the screen spends on a real record, the walk still
/// covers what it learned, and the spend survives a write into the slot and a reload.
#[test]
fn the_demo_leader_spends_through_the_screen_and_the_slot_keeps_it() {
    use dq9_core::state::GameState;
    use dq9_formats::save::Save;
    let (Some(rom), Some(path)) = (testrom::load(), std::env::var_os("DQ9_SAVE")) else {
        eprintln!("skipped: no ROM or DQ9_SAVE");
        return;
    };
    let bytes = std::fs::read(path).unwrap();
    let mut save = Save::parse(&bytes).unwrap();
    let mut state = GameState::from_save(&save).unwrap();
    let mut rig = Rig {
        services: Services::default(),
        party: state.party.clone(),
        rng: Random::new(1),
        clock: DayClock::new(0.0, true),
    };
    rig.services.open_menu(rom, &mut rig.party).unwrap();
    rig.services.cursor = MENU
        .iter()
        .position(|(_, screen)| *screen == Screen::Misc)
        .unwrap();
    open_screen(&mut rig);
    let leader = rig.party.members[0].clone();
    let before_pool = leader.skill_points;
    let state_ui = rig.services.skillup.as_ref().unwrap().clone();
    // A tree of the leader's vocation that is not full.
    let slot = (0..5)
        .find(|&s| state_ui.trees[s] != 0 && state_ui.base[s] < 100)
        .expect("a tree with room");
    for _ in 0..slot {
        rig.press(Button::Down);
    }
    rig.press(Button::Confirm); // stages the next panel's cost
    let staged = rig.services.skillup.as_ref().unwrap().pending[slot];
    assert!(staged > 0 && staged <= before_pool);
    rig.press(Button::Confirm); // commits
    let member = &rig.party.members[0];
    let tree = usize::from(state_ui.trees[slot]);
    assert_eq!(member.skill_points, before_pool - staged);
    assert_eq!(
        u16::from(member.skill_trees[tree]),
        u16::from(leader.skill_trees[tree]) + staged
    );
    let table = &rig.services.data.as_ref().unwrap().skills;
    for place in dq9_core::skillup::owned(table, &member.skill_trees) {
        assert!(
            member.has_skill_panel(place),
            "panel {place} follows the totals"
        );
    }
    // Into the slot and back.
    state.party.members[0] = member.clone();
    {
        let mut slot_mut = save.slot_mut(save.current_slot().unwrap()).unwrap();
        state.write_into(&mut slot_mut).unwrap();
        slot_mut.seal();
    }
    let reloaded = GameState::from_save(&save).unwrap();
    assert_eq!(reloaded.party.members[0].skill_points, member.skill_points);
    assert_eq!(reloaded.party.members[0].skill_trees, member.skill_trees);
    assert_eq!(reloaded.party.members[0].skill_panels, member.skill_panels);
}
