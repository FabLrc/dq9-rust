//! Patty's screen: the tag, the European line that carries it, and the two moves end to end.

use super::*;
use crate::talk::{ServiceTag, service_tag};
use dq9_core::party::Character;
use dq9_core::state::DayClock;

fn member(name: u8, hp: u16) -> Character {
    let mut member = Character::hero();
    member.name = [name, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    member.hp = hp;
    member.max_hp = hp;
    member
}

fn party() -> Party {
    let mut party = Party::new_game();
    party.members = vec![member(0x10, 10), member(0x11, 10)];
    party.standby = vec![member(0x12, 10), member(0x13, 10)];
    party.order = vec![0, 1];
    party
}

fn key(services: &mut Services, party: &mut Party, button: Button) {
    let mut rng = dq9_core::battle::Random::new(7);
    let mut clock = DayClock::new(0.0, true);
    services.press(button, party, &mut rng, &mut clock);
}

/// Reads every page of the run the screen is showing, until it is a list again.
fn read_pages(services: &mut Services, party: &mut Party) -> Vec<String> {
    let mut seen = Vec::new();
    while let Some(Step::Pages { pages, page, .. }) =
        services.partners.as_ref().map(|state| state.step.clone())
    {
        seen.push(String::from_utf8_lossy(&pages[page]).into_owned());
        key(services, party, Button::Confirm);
    }
    seen
}

fn stage(services: &Services) -> Option<Stage> {
    match services.partners.as_ref()?.step {
        Step::List(stage) => Some(stage),
        Step::Pages { .. } => None,
    }
}

/// The talk line that carries `<LUIDA>` in the European Stornway lobby file, NPC 210 (Patty),
/// record 2 (`docs/re/party.md`, § "Recruitment — Patty's Party Planning Place").
fn real_line(rom: &[u8]) -> Vec<u8> {
    use dq9_formats::dialogue;
    use dq9_formats::{Gpc2, Table};
    use nds_rom::Rom;
    let image = Rom::parse(rom).expect("the ROM");
    let file = image
        .file_by_path("data/scenario/R01C0.gp2")
        .expect("the Stornway talk file of chapter 3");
    let archive = Gpc2::parse(file).expect("a GPC2 archive");
    let entry = archive.find("210_en.bin").expect("NPC 210");
    let data = archive.member(entry).expect("its table");
    let table = Table::parse(&data).expect("a record table");
    let lines = dialogue::parse(&table).expect("dialogue records");
    let lines: Vec<&[u8]> = lines
        .iter()
        .filter_map(|line| line.text)
        .filter(|&text| service_tag(text) == Some(ServiceTag::Party))
        .collect();
    assert_eq!(lines.len(), 1, "one line of NPC 210 opens Patty's counter");
    lines[0].to_vec()
}

#[test]
fn the_luida_tag_is_code_five_and_the_real_line_carries_it() {
    assert_eq!(service_tag(b"<LUIDA>"), Some(ServiceTag::Party));
    assert_eq!(
        service_tag(b"<LUIDA>\n<TURN=0.00>"),
        Some(ServiceTag::Party)
    );
    assert_eq!(service_tag(b"<INN=2><LUIDA>"), Some(ServiceTag::Inn(2)));
    assert_eq!(service_tag(b"<LUIDA><INN=2>"), Some(ServiceTag::Party));

    let Some(rom) = testrom::load() else {
        eprintln!("skipping: DQ9_ROM missing");
        return;
    };
    let line = real_line(rom);
    assert_eq!(service_tag(&line), Some(ServiceTag::Party));
}

#[test]
fn the_real_line_opens_the_screen_and_members_move_between_the_party_and_the_list() {
    let Some(rom) = testrom::load() else {
        eprintln!("skipping: DQ9_ROM missing");
        return;
    };
    let line = real_line(rom);
    let tag = service_tag(&line).expect("the real line's tag");
    assert_eq!(tag, ServiceTag::Party);

    let mut services = Services::default();
    let mut party = party();
    services.set_names(vec![b"Hero".to_vec(), b"Ally".to_vec(), b"Other".to_vec()]);
    let clock = DayClock::new(0.0, true);
    services
        .open(tag, rom, &mut party, &clock)
        .expect("str_lui and bm_lui open the screen");
    assert_eq!(services.screen, Screen::Party);
    assert!(services.is_open());
    let greeting = read_pages(&mut services, &mut party);
    assert!(!greeting.is_empty(), "Patty greets before the menu");
    assert_eq!(stage(&services), Some(Stage::Menu));

    // "Call Up a Friend": the first standby character joins at the end.
    key(&mut services, &mut party, Button::Confirm);
    assert_eq!(stage(&services), Some(Stage::CallUp));
    key(&mut services, &mut party, Button::Confirm);
    let said = read_pages(&mut services, &mut party);
    assert!(
        said.iter().any(|page| page.contains("joins")),
        "the join line: {said:?}"
    );
    assert_eq!(party.members.len(), 3);
    assert_eq!(party.standby.len(), 1);
    assert_eq!(party.party_order(), [0, 1, 2]);
    assert_eq!(stage(&services), Some(Stage::Menu));

    // "Drop Off a Friend": the second member leaves; the ranks close and the order follows.
    key(&mut services, &mut party, Button::Down);
    key(&mut services, &mut party, Button::Confirm);
    assert_eq!(stage(&services), Some(Stage::DropOff));
    key(&mut services, &mut party, Button::Down); // member 1, "Ally"
    key(&mut services, &mut party, Button::Confirm);
    let said = read_pages(&mut services, &mut party);
    assert!(
        said.iter().any(|page| page.contains("Ally")),
        "the leave line names the member: {said:?}"
    );
    assert_eq!(party.members.len(), 2);
    assert_eq!(party.standby.len(), 2);
    assert_eq!(party.party_order(), [0, 2]);
    assert_eq!(stage(&services), Some(Stage::Menu));
}

/// A list index shifts after a move; the line follows the record's glyph name, not the index
/// that used to hold another member.
#[test]
fn a_moved_list_follows_the_record_name_not_the_index() {
    let services = Services {
        partners: Some(State {
            messages: BTreeMap::new(),
            labels: BTreeMap::new(),
            names: vec![
                (vec![0x10], b"Hero".to_vec()),
                (vec![0x12], b"Other".to_vec()),
            ],
            step: Step::List(Stage::DropOff),
        }),
        ..Services::default()
    };
    let members = [member(0x10, 10), member(0x12, 10)];
    assert_eq!(services.character_name(&members[1], 1), b"Other".to_vec());
    // The index that used to hold Ally now names Other.
    assert_eq!(services.character_name(&members[1], 0), b"Other".to_vec());
}

#[test]
fn patty_refuses_a_full_party_and_a_fallen_member() {
    let Some(rom) = testrom::load() else {
        eprintln!("skipping: DQ9_ROM missing");
        return;
    };
    let mut services = Services::default();
    let mut party = party();
    party.members = vec![
        member(0x10, 10),
        member(0x11, 10),
        member(0x12, 10),
        member(0x13, 10),
    ];
    party.order = vec![0, 1, 2, 3];
    services.set_names(vec![
        b"Hero".to_vec(),
        b"Ally".to_vec(),
        b"Three".to_vec(),
        b"Four".to_vec(),
    ]);
    let clock = DayClock::new(0.0, true);
    services
        .open(ServiceTag::Party, rom, &mut party, &clock)
        .unwrap();
    read_pages(&mut services, &mut party);

    // A full party: the call-up list refuses and the members stay.
    key(&mut services, &mut party, Button::Confirm);
    key(&mut services, &mut party, Button::Confirm);
    let said = read_pages(&mut services, &mut party);
    assert!(
        said.iter().any(|page| page.contains("whole bunch")),
        "the party-full line: {said:?}"
    );
    assert_eq!(party.members.len(), 4);
    assert_eq!(party.standby.len(), 2);

    // A fallen member cannot be left with Patty (line 12).
    party.members[1].hp = 0;
    key(&mut services, &mut party, Button::Cancel); // back to the menu
    key(&mut services, &mut party, Button::Down);
    key(&mut services, &mut party, Button::Confirm);
    key(&mut services, &mut party, Button::Down);
    key(&mut services, &mut party, Button::Confirm);
    let said = read_pages(&mut services, &mut party);
    assert!(
        said.iter().any(|page| page.contains("morgue")),
        "the fallen line: {said:?}"
    );
    assert_eq!(party.members.len(), 4);
    assert_eq!(party.standby.len(), 2);
}
