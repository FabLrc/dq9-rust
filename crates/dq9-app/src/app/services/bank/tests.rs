//! The bank screen: the flow over synthetic lines (no ROM), and the European file's own lines
//! opened from the real `<BANK>` talk line.

use super::super::Effect;
use super::*;
use crate::talk::{ServiceTag, service_tag};
use dq9_core::battle::Random;
use dq9_core::facility::bank::{PURSE_FULL, VAULT_MAX};
use dq9_core::party::GOLD_MAX;
use dq9_core::state::DayClock;

/// A file with a distinct word per line, so a test reads which line the screen is on. A
/// number in a line shows through `<val_1>`.
fn words() -> BTreeMap<u16, Vec<u8>> {
    let lines: [(u16, &str); 22] = [
        (0, "Deposit"),
        (1, "Withdrawal"),
        (2, "Leave"),
        (1000, "greeting one<PAGE>greeting two"),
        (1001, "none banked<ADD>"),
        (1002, "banked <val_1><ADD>"),
        (1010, "deposit how much<ADD>"),
        (1011, "deposited <val_1><PAGE>"),
        (1012, "not that much<PAGE>"),
        (1013, "under a unit<PAGE>"),
        (1014, "room for <val_1><PAGE>"),
        (1015, "vault full<PAGE>"),
        (1020, "withdraw from <val_1><ADD>"),
        (1021, "withdrew <val_1><PAGE>"),
        (1022, "over the balance<PAGE>"),
        (1023, "nothing banked<PAGE>"),
        (1024, "cannot carry<PAGE>"),
        (1030, "changed mind<PAGE>"),
        (1090, "bye <LEADER>"),
        (1091, "balance <val_1>"),
        (10, "Confirm"),
        (11, "Cancel"),
    ];
    lines
        .into_iter()
        .map(|(number, text)| (number, text.as_bytes().to_vec()))
        .collect()
}

fn party(gold: u32, bank: u32) -> Party {
    let mut party = Party::new_game();
    party.gold = gold;
    party.gold_in_bank = bank;
    party
}

/// A bank screen on the synthetic lines, at the greeting.
fn services(party: &Party) -> Services {
    let mut services = Services {
        screen: Screen::Bank,
        bank: Some(State {
            messages: words(),
            step: Step::Menu { text: Vec::new() },
        }),
        ..Services::default()
    };
    services.set_names(vec![b"Hero".to_vec()]);
    services.bank_say(&[(bank_line::GREETING, None)], false, After::Menu, party);
    services
}

fn key(services: &mut Services, party: &mut Party, button: Button) {
    services.press_bank(button, party);
}

/// Reads every page of the run of lines the bank is on, returning them, until it asks
/// something (the menu or the amount window) or closes.
fn read_pages(services: &mut Services, party: &mut Party) -> Vec<String> {
    let mut seen = Vec::new();
    while matches!(services.bank_step(), Some(Step::Pages { .. })) {
        seen.push(String::from_utf8(services.bank_text()).unwrap());
        key(services, party, Button::Confirm);
    }
    seen
}

/// Goes through the greeting to the menu.
fn to_menu(services: &mut Services, party: &mut Party) {
    let pages = read_pages(services, party);
    assert_eq!(pages, ["greeting one", "greeting two"]);
    assert!(matches!(services.bank_step(), Some(Step::Menu { .. })));
}

/// Picks `row` of the menu and confirms it.
fn choose(services: &mut Services, party: &mut Party, row: usize) {
    while services.cursor != row {
        key(services, party, Button::Down);
    }
    key(services, party, Button::Confirm);
}

#[test]
fn the_greeting_is_read_by_pages_and_the_menu_says_the_balance() {
    let mut p = party(0, 0);
    let mut s = services(&p);
    to_menu(&mut s, &mut p);
    assert_eq!(s.bank_text(), b"none banked");

    let mut p = party(0, 5_000);
    let mut s = services(&p);
    to_menu(&mut s, &mut p);
    assert_eq!(s.bank_text(), b"banked 5000");
}

#[test]
fn the_menu_wraps_over_deposit_withdrawal_and_leave() {
    let mut p = party(0, 0);
    let mut s = services(&p);
    to_menu(&mut s, &mut p);
    key(&mut s, &mut p, Button::Up);
    assert_eq!(s.cursor, 2, "up from the first row reaches Leave");
    key(&mut s, &mut p, Button::Down);
    assert_eq!(s.cursor, 0);
}

#[test]
fn leaving_and_cancelling_the_menu_say_the_farewell_and_close() {
    for button in [Button::Cancel, Button::Confirm] {
        let mut p = party(0, 0);
        let mut s = services(&p);
        to_menu(&mut s, &mut p);
        if button == Button::Confirm {
            s.cursor = 2;
        }
        key(&mut s, &mut p, button);
        assert_eq!(read_pages(&mut s, &mut p), ["bye Hero"], "{button:?}");
        assert!(!s.is_open());
        assert!(s.bank.is_none());
    }
}

#[test]
fn a_deposit_takes_the_chosen_units_and_the_farewell_holds_the_new_balance() {
    let mut p = party(12_345, 7_000);
    let mut s = services(&p);
    to_menu(&mut s, &mut p);
    choose(&mut s, &mut p, 0);
    assert_eq!(s.bank_text(), b"deposit how much");
    // 12 units on hand: left on the first column takes the largest amount.
    s.bank_side(false);
    key(&mut s, &mut p, Button::Confirm);
    assert_eq!((p.gold, p.gold_in_bank), (345, 19_000));
    assert_eq!(
        read_pages(&mut s, &mut p),
        ["deposited 12000", "balance 19000"]
    );
    assert!(!s.is_open(), "a paid transfer ends the visit");
}

#[test]
fn a_withdrawal_pays_the_chosen_units() {
    let mut p = party(500, 25_000);
    let mut s = services(&p);
    to_menu(&mut s, &mut p);
    choose(&mut s, &mut p, 1);
    assert_eq!(s.bank_text(), b"withdraw from 25000");
    // Three units: the last column up three times (the first column's digit stays 0).
    for _ in 0..3 {
        s.bank_side(true);
    }
    for _ in 0..3 {
        key(&mut s, &mut p, Button::Up);
    }
    key(&mut s, &mut p, Button::Confirm);
    assert_eq!((p.gold, p.gold_in_bank), (3_500, 22_000));
    assert_eq!(
        read_pages(&mut s, &mut p),
        ["withdrew 3000", "balance 22000"]
    );
    assert!(!s.is_open());
}

#[test]
fn emptying_the_account_says_the_empty_farewell() {
    let mut p = party(0, 4_000);
    let mut s = services(&p);
    to_menu(&mut s, &mut p);
    choose(&mut s, &mut p, 1);
    s.bank_side(false); // the largest amount: all 4 units
    key(&mut s, &mut p, Button::Confirm);
    assert_eq!((p.gold, p.gold_in_bank), (4_000, 0));
    assert_eq!(read_pages(&mut s, &mut p), ["withdrew 4000", "bye Hero"]);
}

#[test]
fn the_door_turns_a_transfer_away_with_its_line_and_the_farewell() {
    // (purse, account, menu row, line said)
    let cases = [
        (999, 0, 0, "under a unit"),
        (5_000, VAULT_MAX, 0, "vault full"),
        (5_000, 0, 1, "nothing banked"),
        (PURSE_FULL, 5_000, 1, "cannot carry"),
    ];
    for (gold, bank, row, said) in cases {
        let mut p = party(gold, bank);
        let before = p.clone();
        let mut s = services(&p);
        to_menu(&mut s, &mut p);
        choose(&mut s, &mut p, row);
        let pages = read_pages(&mut s, &mut p);
        assert_eq!(pages[0], said, "purse {gold}, account {bank}");
        assert_eq!(pages.len(), 2, "the line, then the farewell");
        assert_eq!(p, before, "nothing moved");
        assert!(!s.is_open());
    }
}

#[test]
fn a_deposit_over_the_vaults_ceiling_names_the_room_and_moves_nothing() {
    let mut p = party(9_000_000, VAULT_MAX - 3_000);
    let before = p.clone();
    let mut s = services(&p);
    to_menu(&mut s, &mut p);
    choose(&mut s, &mut p, 0);
    s.bank_side(false); // all 9,000 units on hand
    key(&mut s, &mut p, Button::Confirm);
    assert_eq!(p, before);
    let pages = read_pages(&mut s, &mut p);
    assert_eq!(pages[0], "room for 3000");
    assert_eq!(pages[1], format!("balance {}", VAULT_MAX - 3_000));
    assert!(!s.is_open());
}

#[test]
fn a_withdrawal_that_would_overflow_the_purse_is_refused() {
    // The window offers at most the units the purse still takes; a larger amount can only come
    // from a state that moved under it, so the rule is checked at the confirm.
    let mut p = party(GOLD_MAX - 1_500, 50_000);
    let mut s = services(&p);
    to_menu(&mut s, &mut p);
    choose(&mut s, &mut p, 1);
    let Some(Step::Amount { amount, .. }) = s.bank_step().cloned() else {
        panic!("the amount window");
    };
    assert_eq!(amount.max_units(), 1, "9,999 − 9,998 units of room");
    s.bank = s.bank.map(|mut state| {
        state.step = Step::Amount {
            service: Service::Withdraw,
            amount: {
                let mut wide = Amount::new(9);
                wide.left();
                wide
            },
            ask: Vec::new(),
        };
        state
    });
    let before = p.clone();
    key(&mut s, &mut p, Button::Confirm);
    assert_eq!(p, before, "9,000 would pass the purse's ceiling");
    assert_eq!(read_pages(&mut s, &mut p)[0], "cannot carry");
}

#[test]
fn an_amount_the_purse_cannot_pay_asks_the_window_again_from_zero() {
    let mut p = party(2_000, 0);
    let mut s = services(&p);
    to_menu(&mut s, &mut p);
    choose(&mut s, &mut p, 0);
    // A window wider than the purse: its largest amount is 5 units, the purse holds 2.
    s.bank = s.bank.map(|mut state| {
        state.step = Step::Amount {
            service: Service::Deposit,
            amount: Amount::new(5),
            ask: b"deposit how much".to_vec(),
        };
        state
    });
    s.bank_side(false);
    let before = p.clone();
    key(&mut s, &mut p, Button::Confirm);
    assert_eq!(p, before);
    assert_eq!(read_pages(&mut s, &mut p), ["not that much"]);
    let Some(Step::Amount { amount, .. }) = s.bank_step() else {
        panic!("the window asks again");
    };
    assert_eq!(amount.units(), 0, "the digits are reset");
    assert_eq!(amount.max_units(), 5, "with the same largest amount");
    assert!(s.is_open(), "the visit goes on");
}

#[test]
fn cancelling_the_window_or_confirming_zero_says_the_changed_mind_line() {
    for button in [Button::Cancel, Button::Confirm] {
        let mut p = party(5_000, 0);
        let before = p.clone();
        let mut s = services(&p);
        to_menu(&mut s, &mut p);
        choose(&mut s, &mut p, 0);
        key(&mut s, &mut p, button);
        assert_eq!(
            read_pages(&mut s, &mut p),
            ["changed mind", "bye Hero"],
            "{button:?}"
        );
        assert_eq!(p, before);
        assert!(!s.is_open());
    }
}

#[test]
fn a_map_change_closing_the_screen_leaves_no_bank_behind() {
    let mut p = party(5_000, 0);
    let mut s = services(&p);
    to_menu(&mut s, &mut p);
    s.close();
    assert!(!s.is_open());
    assert!(s.bank.is_none());
    // A key after the close is harmless.
    let mut rng = Random::new(1);
    let mut clock = DayClock::new(0.0, true);
    assert_eq!(
        s.press(Button::Confirm, &mut p, &mut rng, &mut clock),
        Effect::None
    );
}

#[test]
fn the_tag_is_found_among_other_tags_and_carries_no_number() {
    assert_eq!(service_tag(b"<BANK>"), Some(ServiceTag::Bank));
    assert_eq!(
        service_tag(b"//Ginny// Hello.<PAGE>Bye<BANK>"),
        Some(ServiceTag::Bank)
    );
    assert_eq!(
        service_tag(b"<INN=2><BANK>"),
        Some(ServiceTag::Inn(2)),
        "the first tag of the line"
    );
    assert_eq!(service_tag(b"<BANK><INN=2>"), Some(ServiceTag::Bank));
    assert_eq!(service_tag(b"<SHOP=32>"), Some(ServiceTag::Shop(32)));
    assert_eq!(service_tag(b"<CHURCH=1>"), Some(ServiceTag::Church(1)));
    assert_eq!(
        service_tag(b"<BANK"),
        None,
        "an unfinished tag names nothing"
    );
    assert_eq!(
        service_tag(b"<INN=>"),
        None,
        "a numbered tag needs its number"
    );
    assert_eq!(service_tag(b"no tag <,> here"), None);
}

/// The talk line that carries `<BANK>` in the European chapter 3 Stornway lobby file, NPC 212
/// (`docs/re/facility.md`, § "The bank").
fn real_line(rom: &[u8]) -> Vec<u8> {
    use dq9_formats::dialogue;
    use dq9_formats::{Gpc2, Table};
    use nds_rom::Rom;
    let image = Rom::parse(rom).expect("the ROM");
    let file = image
        .file_by_path("data/scenario/R01C0.gp2")
        .expect("the Stornway talk file of chapter 3");
    let archive = Gpc2::parse(file).expect("a GPC2 archive");
    let entry = archive.find("212_en.bin").expect("NPC 212");
    let data = archive.member(entry).expect("its table");
    let table = Table::parse(&data).expect("a record table");
    let lines = dialogue::parse(&table).expect("dialogue records");
    let banks: Vec<&[u8]> = lines
        .iter()
        .filter_map(|line| line.text)
        .filter(|&text| service_tag(text) == Some(ServiceTag::Bank))
        .collect();
    assert_eq!(banks.len(), 1, "one line of NPC 212 opens the bank");
    banks[0].to_vec()
}

fn rom() -> Option<Vec<u8>> {
    testrom::load().map(<[u8]>::to_vec)
}

#[test]
fn the_real_line_opens_the_european_bank_and_a_deposit_and_a_withdrawal_move_gold() {
    let Some(rom) = rom() else {
        eprintln!("skipping: DQ9_ROM missing");
        return;
    };
    let line = real_line(&rom);
    let tag = service_tag(&line).expect("the real line's tag");
    assert_eq!(tag, ServiceTag::Bank);

    let mut p = party(23_456, 1_000);
    let mut s = Services::default();
    s.set_names(vec![b"Hero".to_vec()]);
    let clock = DayClock::new(0.0, true);
    s.open(tag, &rom, &mut p, &clock).expect("str_bank");
    assert_eq!(s.screen, Screen::Bank);
    assert!(s.is_open());

    // The greeting's pages, then the menu with the three labels the file holds.
    let pages = read_pages(&mut s, &mut p);
    assert!(
        pages.len() >= 2,
        "the greeting has several pages: {pages:?}"
    );
    assert!(matches!(s.bank_step(), Some(Step::Menu { .. })));
    let labels: Vec<_> = (0..3)
        .map(|row| String::from_utf8_lossy(&s.bank.as_ref().unwrap().messages[&row]).into_owned())
        .collect();
    assert_eq!(labels, ["Deposit", "Withdrawal", "Leave"]);
    assert!(
        String::from_utf8_lossy(&s.bank_text()).contains("1000"),
        "the balance line names the account"
    );

    // Deposit 23 units: the whole purse in units. One transfer ends the visit.
    choose(&mut s, &mut p, 0);
    s.bank_side(false);
    key(&mut s, &mut p, Button::Confirm);
    assert_eq!((p.gold, p.gold_in_bank), (456, 24_000));
    let said = read_pages(&mut s, &mut p);
    assert!(said[0].contains("23000"), "the paid line: {said:?}");
    assert!(
        said.last().unwrap().contains("24000"),
        "the farewell: {said:?}"
    );
    assert!(!s.is_open());

    // A second visit: a withdrawal of 2 units.
    s.open(tag, &rom, &mut p, &clock).expect("str_bank");
    read_pages(&mut s, &mut p);
    choose(&mut s, &mut p, 1);
    for _ in 0..3 {
        s.bank_side(true);
    }
    key(&mut s, &mut p, Button::Up);
    key(&mut s, &mut p, Button::Up);
    key(&mut s, &mut p, Button::Confirm);
    assert_eq!((p.gold, p.gold_in_bank), (2_456, 22_000));
    read_pages(&mut s, &mut p);
    assert!(!s.is_open());
}

#[test]
fn the_real_files_refusals_are_said_and_move_nothing() {
    let Some(rom) = rom() else {
        eprintln!("skipping: DQ9_ROM missing");
        return;
    };
    let clock = DayClock::new(0.0, true);
    // (purse, account, row) → the first page must not be the menu or a paid line.
    for (gold, bank, row) in [
        (999, 0, 0),
        (5_000, VAULT_MAX, 0),
        (5_000, 0, 1),
        (PURSE_FULL, 5_000, 1),
    ] {
        let mut p = party(gold, bank);
        let mut s = Services::default();
        s.open(ServiceTag::Bank, &rom, &mut p, &clock).unwrap();
        let before = p.clone();
        read_pages(&mut s, &mut p);
        choose(&mut s, &mut p, row);
        let pages = read_pages(&mut s, &mut p);
        assert_eq!(pages.len(), 2, "the refusal and the farewell: {pages:?}");
        assert!(
            pages.iter().all(|page| !page.contains("<val_")),
            "{pages:?}"
        );
        assert_eq!(p, before);
        assert!(!s.is_open());
    }
    // Over the vault's ceiling: the room is named.
    let mut p = party(9_000_000, VAULT_MAX - 3_000);
    let mut s = Services::default();
    s.open(ServiceTag::Bank, &rom, &mut p, &clock).unwrap();
    read_pages(&mut s, &mut p);
    choose(&mut s, &mut p, 0);
    s.bank_side(false);
    key(&mut s, &mut p, Button::Confirm);
    let pages = read_pages(&mut s, &mut p);
    assert!(pages[0].contains("3000"), "the room: {pages:?}");
    assert_eq!(p.gold_in_bank, VAULT_MAX - 3_000);
}

/// The bank's two words follow a transfer into the save and back: the purse at `11448`, the
/// account at `11452` (`docs/re/save.md`, § `Main`).
#[test]
fn the_transfer_is_what_the_save_holds_and_reads_back() {
    use dq9_core::state::GameState;
    use dq9_formats::save::{FILE_SIZE, MAGIC, Save};
    let Some(rom) = rom() else {
        eprintln!("skipping: DQ9_ROM missing");
        return;
    };
    let mut bytes = vec![0; FILE_SIZE];
    bytes[..MAGIC.len()].copy_from_slice(MAGIC);
    bytes[21] = 1;
    let mut save = Save::parse(&bytes).unwrap();
    save.slot_mut(0).unwrap().seal();

    let mut state = GameState::new_game();
    state.party.gold = 12_345;
    state.party.gold_in_bank = 7_000;
    let clock = DayClock::new(0.0, true);
    let mut s = Services::default();
    s.open(ServiceTag::Bank, &rom, &mut state.party, &clock)
        .unwrap();
    read_pages(&mut s, &mut state.party);
    choose(&mut s, &mut state.party, 0);
    s.bank_side(false);
    key(&mut s, &mut state.party, Button::Confirm);
    assert_eq!((state.party.gold, state.party.gold_in_bank), (345, 19_000));

    {
        let mut slot = save.slot_mut(0).unwrap();
        state.write_into(&mut slot).unwrap();
        slot.seal();
    }
    let slot = save.slot(0).unwrap();
    assert_eq!(slot.gold_on_hand(), 345);
    assert_eq!(slot.gold_in_bank(), 19_000);
    let live = GameState::from_slot(&slot).unwrap();
    assert_eq!(
        (live.party.gold, live.party.gold_in_bank),
        (345, 19_000),
        "the slot reads back as it was written"
    );
}
