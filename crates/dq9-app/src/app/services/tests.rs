//! Regressions of the field menu's state machine that need no ROM data: the notice's return,
//! the item list's order (bag first, then the held slots), the held slot's compaction, and the
//! shop's buy/sell switch. Item movement and equipment are tested with their own rules in
//! `transfer.rs`; the prices and cures in `dq9_core::facility`.

use super::actions::consume_held;
use super::open::validate_inn_messages;
use super::*;
use crate::talk::{ServiceTag, VocationVisit};
use dq9_core::battle::Random;
use dq9_core::party::{BAG_CAPACITY, Bag, Party};
use dq9_core::state::abbey;
use dq9_render::ui::{Atlas, Image, Quad};

fn party() -> Party {
    let mut party = Party::new_game();
    party.members[0].held_items = [None; HELD_ITEMS];
    party
}

/// A one-member party whose bag is loaded from a synthetic save. A save can carry two
/// stacks of the same item, which `Bag::add` cannot create; the equip screen must keep both.
fn party_with_bag(slots: &[(u16, u8)]) -> Party {
    use dq9_formats::save::{Block, FILE_SIZE, Save};
    let mut bytes = vec![0u8; FILE_SIZE];
    bytes[7577] = 1; // party count
    let bag = Block::Main.start() + 0x1d5c; // Main+0x1d5c, `Party::from_slot`'s bag
    bytes[bag + 8..bag + 10].copy_from_slice(&(slots.len() as u16).to_le_bytes());
    let quantities = bag + 12 + 2 * slots.len();
    for (index, &(item, quantity)) in slots.iter().enumerate() {
        let at = bag + 12 + 2 * index;
        bytes[at..at + 2].copy_from_slice(&item.to_le_bytes());
        bytes[quantities + index] = quantity;
    }
    let save = Save::parse(&bytes).expect("the synthetic save");
    Party::from_slot(&save.slot(0).expect("slot 0")).expect("the synthetic party")
}

#[test]
fn a_notice_returns_to_its_screen_and_a_final_one_closes_the_facility() {
    let mut services = Services {
        screen: Screen::Notice,
        notice: Some(Notice {
            text: b"ok".to_vec(),
            values: Vec::new(),
            target: None,
            vocation: None,
            next: NoticeNext::Return,
            return_screen: Screen::Menu,
        }),
        ..Services::default()
    };
    let mut party = party();
    let mut rng = Random::new(1);
    let mut clock = DayClock::new(0.0, true);
    assert_eq!(
        services.press(Button::Confirm, &mut party, &mut rng, &mut clock),
        Effect::None
    );
    assert_eq!(services.screen, Screen::Menu);
    assert!(services.is_open());

    services.screen = Screen::Notice;
    services.notice = Some(Notice {
        text: b"bye".to_vec(),
        values: Vec::new(),
        target: None,
        vocation: None,
        next: NoticeNext::Close,
        return_screen: Screen::Inn,
    });
    services.press(Button::Confirm, &mut party, &mut rng, &mut clock);
    assert!(!services.is_open());
}

/// The field menu's sixth row opens the original's Misc. list; only Quick Save (entry code
/// 7) has a handler, it asks 4700 first, "No" returns to the list and "Yes" is the write.
#[test]
fn the_misc_list_asks_before_the_quick_save_writes() {
    let mut services = Services {
        screen: Screen::Menu,
        cursor: MENU
            .iter()
            .position(|(_, screen)| *screen == Screen::Misc)
            .unwrap(),
        ..Services::default()
    };
    let mut party = party();
    let mut rng = Random::new(1);
    let mut clock = DayClock::new(0.0, true);
    assert_eq!(
        services.press(Button::Confirm, &mut party, &mut rng, &mut clock),
        Effect::None
    );
    assert_eq!(services.screen, Screen::Misc);
    assert_eq!(services.cursor, 0);

    // The six entries this build does not model change nothing.
    assert_eq!(
        services.press(Button::Confirm, &mut party, &mut rng, &mut clock),
        Effect::None
    );
    assert_eq!(services.screen, Screen::Misc);
    for _ in 0..misc_line::QUICK_SAVE_ROW {
        services.press(Button::Down, &mut party, &mut rng, &mut clock);
    }
    assert_eq!(services.cursor, misc_line::QUICK_SAVE_ROW);

    // Quick Save asks first (4700) and "No" goes back to the list.
    assert_eq!(
        services.press(Button::Confirm, &mut party, &mut rng, &mut clock),
        Effect::None
    );
    assert_eq!(services.screen, Screen::Notice);
    assert_eq!(
        services.notice.as_ref().map(|notice| notice.next),
        Some(NoticeNext::QuickSave)
    );
    assert_eq!(
        services.press(Button::Cancel, &mut party, &mut rng, &mut clock),
        Effect::None
    );
    assert_eq!(services.screen, Screen::Misc);

    // "Yes" returns the write to the application.
    services.press(Button::Confirm, &mut party, &mut rng, &mut clock);
    assert_eq!(
        services.press(Button::Confirm, &mut party, &mut rng, &mut clock),
        Effect::Suspend
    );
    assert!(services.notice.is_none());
    assert_eq!(services.screen, Screen::Misc);

    // X on the list returns to the field menu with the Misc. row selected.
    services.press(Button::Cancel, &mut party, &mut rng, &mut clock);
    assert_eq!(services.screen, Screen::Menu);
    assert_eq!(
        MENU[services.cursor].1,
        Screen::Misc,
        "the cursor comes back to the row that was opened"
    );
}

/// The Misc. list's words are the ROM's (`str_tm`: 4000 the title, 4001..=4009 the labels,
/// 4020..=4028 the descriptions), and Allocate Skill Points and Quick Save are enabled.
#[test]
fn the_misc_list_reads_the_roms_own_rows() {
    let Some(rom) = testrom::load() else {
        eprintln!("skipped: no ROM");
        return;
    };
    let mut services = Services::default();
    let mut party = party();
    services.open_menu(rom, &mut party).unwrap();
    assert_eq!(services.misc_message(misc_line::TITLE), b"Misc.");
    assert!(!services.misc_message(misc_line::ASK).is_empty());
    let rows = services.misc_rows();
    assert_eq!(rows.len(), MISC_ROWS);
    assert_eq!(rows[0].0, b"Heal All");
    assert_eq!(rows[misc_line::QUICK_SAVE_ROW].0, b"Quick Save");
    assert_eq!(
        rows.iter()
            .map(|(_, enabled, _)| *enabled)
            .collect::<Vec<_>>(),
        (0..MISC_ROWS)
            .map(|code| {
                matches!(
                    code,
                    misc_line::TACTICS_ROW
                        | misc_line::ALLOCATE_ROW
                        | misc_line::QUEST_LIST_ROW
                        | misc_line::QUICK_SAVE_ROW
                )
            })
            .collect::<Vec<_>>(),
        "Tactics, Allocate Skill Points and Quest List open a screen, Quick Save writes; the rest stay disabled"
    );
    assert!(
        String::from_utf8_lossy(&rows[misc_line::QUICK_SAVE_ROW].2).contains("suspends"),
        "the description is the ROM's 4027"
    );
}

/// The other enabled row: Confirm on Allocate Skill Points opens `skillup`'s screen.
#[test]
fn the_allocate_row_opens_the_skill_screen() {
    let Some(rom) = testrom::load() else {
        eprintln!("skipped: no ROM");
        return;
    };
    let mut services = Services::default();
    let mut party = party();
    services.open_menu(rom, &mut party).unwrap();
    services.cursor = MENU
        .iter()
        .position(|(_, screen)| *screen == Screen::Misc)
        .unwrap();
    let mut rng = Random::new(1);
    let mut clock = DayClock::new(0.0, true);
    assert_eq!(
        services.press(Button::Confirm, &mut party, &mut rng, &mut clock),
        Effect::None
    );
    assert_eq!(services.screen, Screen::Misc);
    for _ in 0..misc_line::ALLOCATE_ROW {
        services.press(Button::Down, &mut party, &mut rng, &mut clock);
    }
    assert_eq!(services.cursor, misc_line::ALLOCATE_ROW);
    assert_eq!(
        services.press(Button::Confirm, &mut party, &mut rng, &mut clock),
        Effect::None
    );
    assert_eq!(services.screen, Screen::SkillUp);
}

#[test]
fn the_item_list_keeps_bag_order_then_the_held_slots() {
    let mut party = party();
    assert!(party.bag.add_copies(22000, 2));
    assert!(party.bag.add_copies(22004, 1));
    party.members[0].held_items[1] = Some(22019);
    party.members[0].held_items[6] = Some(22000);
    let services = Services::default();
    assert_eq!(
        services.item_sources(&party),
        [
            Source::Bag(22000),
            Source::Bag(22004),
            Source::Held(1),
            Source::Held(6),
        ]
    );
}

#[test]
fn a_used_held_item_compacts_the_holes_down() {
    let mut party = party();
    party.members[0].held_items = [
        Some(22000),
        Some(22004),
        Some(22019),
        None,
        None,
        None,
        None,
        None,
    ];
    consume_held(&mut party, 0);
    assert_eq!(
        party.members[0].held_items[..3],
        [Some(22004), Some(22019), None]
    );
    // A later slot leaves the earlier ones in place.
    consume_held(&mut party, 1);
    assert_eq!(party.members[0].held_items[0], Some(22004));
    assert_eq!(party.members[0].held_items[1], None);
}

#[test]
fn the_shop_switches_between_buying_and_selling() {
    let mut services = Services {
        screen: Screen::Shop,
        ..Services::default()
    };
    assert_eq!(services.shop_mode, ShopMode::Buy);
    services.side(true);
    assert_eq!(services.shop_mode, ShopMode::Sell);
    services.side(false);
    assert_eq!(services.shop_mode, ShopMode::Buy);
    services.side(true);
    assert_eq!(services.shop_mode, ShopMode::Sell);
}

#[test]
fn a_bag_full_of_other_items_still_takes_no_held_one() {
    let mut party = party();
    party.members[0].held_items[0] = Some(22000);
    for item in 22001..22001 + 152 {
        assert!(party.bag.add(item), "item {item}");
    }
    assert_eq!(
        party
            .bag
            .slots()
            .iter()
            .filter(|s| s.item.is_some())
            .count(),
        152
    );
    assert!(!held_to_bag(&mut party, 0));
    assert_eq!(party.members[0].held_items[0], Some(22000));
}

/// A tagged record table, as `dq9_re` reads the ROM's `.bin` files (the encoder of
/// `dq9_formats::test_util`, repeated here because that helper is crate-private).
fn encode_table(records: &[dq9_formats::table::Record<'_>]) -> Vec<u8> {
    let (mut body, mut pool) = (Vec::new(), Vec::new());
    for record in records {
        body.extend(record.kind.to_le_bytes());
        body.push(record.values.len() as u8);
        let mut types = vec![0u8; record.values.len().div_ceil(4)];
        for (index, value) in record.values.iter().enumerate() {
            let kind = match value {
                dq9_formats::table::Value::Str(_) => 0,
                dq9_formats::table::Value::Int(_) => 1,
                dq9_formats::table::Value::Float(_) => 2,
            };
            types[index / 4] |= kind << (2 * (index % 4));
        }
        body.extend(types);
        body.resize(body.len().next_multiple_of(4), 0xff);
        for value in &record.values {
            let raw = match *value {
                dq9_formats::table::Value::Str(Some(s)) => {
                    let at = pool.len() as u32;
                    pool.extend(s);
                    pool.push(0);
                    at
                }
                dq9_formats::table::Value::Str(None) => u32::MAX,
                dq9_formats::table::Value::Int(i) => i,
                dq9_formats::table::Value::Float(f) => f.to_bits(),
            };
            body.extend(raw.to_le_bytes());
        }
    }
    let pool_at = (0x10 + body.len()).next_multiple_of(16);
    let mut out = Vec::new();
    for word in [records.len(), pool_at, pool.len(), 0] {
        out.extend((word as u32).to_le_bytes());
    }
    out.extend(body);
    out.resize(pool_at, 0xff);
    out.extend(pool);
    out.resize(out.len().next_multiple_of(16), 0);
    out
}

/// One `itemdt_<category>` member: a 12-byte head and 32-byte records.
fn item_member(items: &[(u16, u16, u16)]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend((items.len() as u16).to_le_bytes());
    out.extend(0x8000u16.to_le_bytes());
    out.extend([0u8; 8]);
    for &(id, given, asked) in items {
        let mut record = [0u8; 32];
        record[0x18..0x1a].copy_from_slice(&(id as i16).to_le_bytes());
        record[0x1a..0x1c].copy_from_slice(&given.to_le_bytes());
        record[0x1c..0x1e].copy_from_slice(&asked.to_le_bytes());
        out.extend(record);
    }
    out
}

fn shop_services(party: &mut Party) -> Services {
    use dq9_formats::facility::shop::ShopTable;
    use dq9_formats::table::{Record, Value};
    let mut values = vec![Value::Int(32), Value::Int(3)];
    values.push(Value::Int(22000));
    for _ in 1..18 {
        values.push(Value::Int(0));
    }
    values.push(Value::Int(100));
    values.push(Value::Int(3));
    let table = encode_table(&[
        Record {
            kind: 0x66,
            values: vec![Value::Int(1)],
        },
        Record { kind: 0x67, values },
    ]);
    let member = item_member(&[(22000, 4, 0xFFFF)]);
    let prices = dq9_formats::facility::shop::ItemPrices::from_members(&[&member]).unwrap();
    let shops = ShopTable::parse(&table).unwrap();
    party.gold = 100;
    Services {
        shops: Some(shops),
        prices: Some(prices),
        shop_number: 32,
        shop_mode: ShopMode::Buy,
        screen: Screen::Shop,
        ..Services::default()
    }
}

#[test]
fn the_shop_buys_at_the_items_ask_word_and_takes_the_gold() {
    let mut party = party();
    let mut services = shop_services(&mut party);
    let mut rng = Random::new(1);
    let mut clock = DayClock::new(0.0, true);
    services.press(Button::Confirm, &mut party, &mut rng, &mut clock);
    assert_eq!(party.bag.count(22000), 1);
    assert_eq!(party.gold, 92, "the herb asks twice the four it gives");
    assert_eq!(services.screen, Screen::Notice);
    services.press(Button::Confirm, &mut party, &mut rng, &mut clock);
    assert_eq!(services.screen, Screen::Shop);
}

#[test]
fn the_shop_sells_what_a_shop_gives_and_holds_the_gold() {
    let mut party = party();
    assert!(party.bag.add_copies(22000, 2));
    let mut services = shop_services(&mut party);
    services.side(true);
    services.cursor = 0;
    let mut rng = Random::new(1);
    let mut clock = DayClock::new(0.0, true);
    services.press(Button::Confirm, &mut party, &mut rng, &mut clock);
    assert_eq!(party.bag.count(22000), 1);
    assert_eq!(party.gold, 104, "a herb gives four");
}

#[test]
fn an_inn_stay_pays_the_living_heals_them_and_sets_the_day() {
    use dq9_core::facility::inn::Choice;
    let mut party = party();
    let mut member = dq9_core::party::Character::hero();
    member.max_hp = 40;
    member.max_mp = 9;
    member.hp = 3;
    member.mp = 1;
    party.members[0] = member;
    let mut down = dq9_core::party::Character::hero();
    down.max_hp = 20;
    down.hp = 0;
    party.members.push(down);
    party.gold = 100;
    let mut messages = std::collections::BTreeMap::new();
    messages.insert(0, b"Stay Overnight".to_vec());
    messages.insert(1, b"Rest".to_vec());
    messages.insert(2, b"Cancel".to_vec());
    messages.insert(1010, b"Resting".to_vec());
    messages.insert(1011, b"Rested".to_vec());
    let mut services = Services {
        inn: Some(InnState {
            messages,
            per_head: 5,
            choices: vec![Choice::Stay, Choice::Rest, Choice::Cancel],
            labels: vec![
                b"Stay Overnight".to_vec(),
                b"Rest".to_vec(),
                b"Cancel".to_vec(),
            ],
        }),
        screen: Screen::Inn,
        ..Services::default()
    };
    let mut clock = DayClock::new(400.0, true);
    let mut rng = Random::new(1);
    // Stay is the first row by day.
    services.press(Button::Confirm, &mut party, &mut rng, &mut clock);
    assert_eq!(party.gold, 95, "5 a living head, the dead need no bed");
    assert_eq!(party.members[0].hp, 40);
    assert_eq!(party.members[0].mp, 9);
    assert_eq!(party.members[1].hp, 0, "the dead are not raised");
    assert_eq!(clock.seconds(), 210.0);
    assert_eq!(clock.phase(), dq9_core::state::TimeOfDay::Day);
    assert_eq!(services.screen, Screen::Notice);
}

#[test]
fn a_church_resurrection_raises_the_dead_member_and_charges_its_level_price() {
    use dq9_core::facility::church::Service;
    let mut party = party();
    let mut member = dq9_core::party::Character::hero();
    member.vocation = 6;
    member.levels[6] = 10;
    member.max_hp = 40;
    member.hp = 0;
    party.members[0] = member;
    party.gold = 100;
    let mut messages = std::collections::BTreeMap::new();
    messages.insert(Service::Resurrection.label(), b"Resurrection".to_vec());
    messages.insert(1030, b"Whose soul?".to_vec());
    messages.insert(1031, b"Prayer".to_vec());
    let mut services = Services {
        church: Some(ChurchState {
            messages,
            services: vec![Service::Resurrection],
            cursor: 0,
            selected: None,
            cure: None,
            member: 0,
            confirm: 0,
        }),
        statuses: vec![dq9_core::facility::church::MemberStatus::default()],
        screen: Screen::Church,
        ..Services::default()
    };
    let mut rng = Random::new(1);
    let mut clock = DayClock::new(0.0, true);
    services.press(Button::Confirm, &mut party, &mut rng, &mut clock);
    assert_eq!(services.screen, Screen::ChurchMembers);
    services.press(Button::Confirm, &mut party, &mut rng, &mut clock);
    assert_eq!(services.screen, Screen::ChurchConfirm);
    assert_eq!(
        services.church.as_ref().and_then(|church| church.cure),
        Some((Service::Resurrection, 0, 60)),
        "level 10 asks floor((100 + 20) / 20) * 10"
    );
    services.press(Button::Confirm, &mut party, &mut rng, &mut clock);
    assert_eq!(party.members[0].hp, 40);
    assert_eq!(party.gold, 40);
    assert_eq!(services.screen, Screen::Notice);
}

/// The night inn menu is Stay/Cancel; X on the paid notice must not return to a now-different
/// day menu where the displayed Cancel is Rest.
#[test]
fn the_night_paid_notice_cannot_charge_rest_from_a_stale_cancel_row() {
    use dq9_core::facility::inn::Choice;
    use dq9_core::state::TimeOfDay;
    let mut party = party();
    party.gold = 100;
    party.members[0].max_hp = 40;
    party.members[0].hp = 10;
    party.members[0].max_mp = 9;
    party.members[0].mp = 1;
    let mut messages = std::collections::BTreeMap::new();
    messages.insert(0, b"Stay Overnight".to_vec());
    messages.insert(1, b"Rest".to_vec());
    messages.insert(2, b"Cancel".to_vec());
    messages.insert(1010, b"Resting".to_vec());
    messages.insert(1011, b"Rested".to_vec());
    let mut services = Services {
        inn: Some(InnState {
            messages,
            per_head: 5,
            choices: vec![Choice::Stay, Choice::Cancel],
            labels: vec![b"Stay Overnight".to_vec(), b"Cancel".to_vec()],
        }),
        screen: Screen::Inn,
        ..Services::default()
    };
    let mut clock = DayClock::new(0.0, true);
    let mut rng = Random::new(1);
    assert_eq!(clock.phase(), TimeOfDay::Night);
    services.press(Button::Confirm, &mut party, &mut rng, &mut clock);
    assert_eq!(party.gold, 95, "5 for the one living member");
    assert_eq!(clock.seconds(), 210.0);
    assert_eq!(services.screen, Screen::Notice);
    assert_eq!(
        services.inn.as_ref().unwrap().choices,
        vec![Choice::Stay, Choice::Rest, Choice::Cancel],
        "the stored choices follow the clock"
    );
    assert_eq!(
        services.inn.as_ref().unwrap().labels.len(),
        services.inn.as_ref().unwrap().choices.len(),
        "labels and accepted rows stay together"
    );
    // X advances to the 1011 line, it does not re-open the menu.
    services.press(Button::Cancel, &mut party, &mut rng, &mut clock);
    assert_eq!(services.screen, Screen::Notice);
    assert_eq!(party.gold, 95, "no second charge");
    assert_eq!(clock.seconds(), 210.0, "the clock is not moved back");
    services.press(Button::Cancel, &mut party, &mut rng, &mut clock);
    assert!(!services.is_open());
    assert_eq!(party.gold, 95);
}

/// The inn file must carry the retail labels and price line; an explicit 0 price (inn 15)
/// is still valid. Missing or empty messages are an error, not a free inn with debug labels.
#[test]
fn a_malformed_inn_file_is_refused_but_a_free_price_is_not() {
    let mut messages = std::collections::BTreeMap::new();
    for (line, text) in [(0u16, "Stay"), (1, "Rest"), (2, "Cancel"), (10000, "0")] {
        messages.insert(line, text.as_bytes().to_vec());
    }
    assert!(
        validate_inn_messages(&messages).is_ok(),
        "the free inn passes"
    );
    let mut missing = messages.clone();
    missing.remove(&10000);
    assert!(validate_inn_messages(&missing).is_err());
    let mut empty = messages.clone();
    empty.insert(0, Vec::new());
    assert!(validate_inn_messages(&empty).is_err());
}

/// Divination must show its notice, return to the service row it was chosen from, and name
/// the member and vocation when the church file has the label.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn divination_shows_its_result_with_the_member_and_vocation() {
    use dq9_core::facility::church::Service;
    let Some(rom) = testrom::load() else {
        eprintln!("skipping: DQ9_ROM missing");
        return;
    };
    let data = crate::battle::data::Data::load(rom).expect("ROM tables");
    let mut party = party();
    let mut member = dq9_core::party::Character::hero();
    member.vocation = 6;
    member.levels[6] = 99;
    member.max_hp = 40;
    member.hp = 40;
    party.members[0] = member;
    let mut messages = std::collections::BTreeMap::new();
    messages.insert(36, b"Minstrel".to_vec());
    messages.insert(1022, b"<TARGET> has mastered <str_2>.".to_vec());
    let mut services = Services {
        data: Some(Box::new(data)),
        church: Some(ChurchState {
            messages,
            services: vec![Service::Divination],
            cursor: 3,
            selected: Some(Service::Divination),
            cure: None,
            member: 0,
            confirm: 0,
        }),
        statuses: vec![dq9_core::facility::church::MemberStatus::default()],
        screen: Screen::ChurchMembers,
        ..Services::default()
    };
    let mut rng = Random::new(1);
    let mut clock = DayClock::new(0.0, true);
    services.press(Button::Confirm, &mut party, &mut rng, &mut clock);
    assert_eq!(services.screen, Screen::Notice, "the result is drawn");
    let notice = services.notice.clone().expect("a divination notice");
    assert_eq!(notice.target, Some(services.name(0)));
    assert_eq!(notice.vocation.as_deref(), Some(&b"Minstrel"[..]));
    let text = services.resolved_notice_text(&notice);
    let text = String::from_utf8_lossy(&text);
    assert!(!text.contains("[Target0]"), "{text}");
    assert!(!text.contains("[STR_2]"), "{text}");
    assert!(text.contains("Member 1"), "{text}");
    assert!(text.contains("Minstrel"), "{text}");
    services.press(Button::Confirm, &mut party, &mut rng, &mut clock);
    assert_eq!(services.screen, Screen::Church);
    assert_eq!(services.cursor, 3, "back on the Divination row");

    // The Guardian's message 30 is in no European file: the tag stays unknown rather than
    // borrowing another vocation's label.
    let mut guardian = party;
    guardian.members[0].vocation = 0;
    guardian.members[0].levels[0] = 99;
    services.screen = Screen::ChurchMembers;
    services.cursor = 0;
    services.press(Button::Confirm, &mut guardian, &mut rng, &mut clock);
    let notice = services.notice.clone().expect("a guardian divination");
    assert_eq!(notice.vocation, None, "the Guardian label is not known");
    let text = String::from_utf8_lossy(&services.resolved_notice_text(&notice)).into_owned();
    assert!(text.contains("<str_2>"), "{text}");
}

/// A cure refused because the member needs nothing must still resolve `<TARGET>`.
#[test]
fn a_not_needed_cure_names_the_member() {
    use dq9_core::facility::church::Service;
    let mut party = party();
    party.members[0].max_hp = 40;
    party.members[0].hp = 40;
    let mut messages = std::collections::BTreeMap::new();
    messages.insert(1032, b"I can see that <TARGET> is alive and well.".to_vec());
    let mut services = Services {
        church: Some(ChurchState {
            messages,
            services: vec![Service::Resurrection],
            cursor: 2,
            selected: Some(Service::Resurrection),
            cure: None,
            member: 0,
            confirm: 0,
        }),
        statuses: vec![dq9_core::facility::church::MemberStatus::default()],
        screen: Screen::ChurchMembers,
        ..Services::default()
    };
    let mut rng = Random::new(1);
    let mut clock = DayClock::new(0.0, true);
    services.press(Button::Confirm, &mut party, &mut rng, &mut clock);
    let notice = services.notice.clone().expect("a refusal notice");
    assert_eq!(notice.target, Some(services.name(0)));
    let text = String::from_utf8_lossy(&services.resolved_notice_text(&notice)).into_owned();
    assert!(!text.contains("[Target0]"), "{text}");
    assert!(text.contains("Member 1"), "{text}");
}

/// Multiheal (action 34, reach All) heals every living member once, skips the dead and pays
/// its 16 MP once.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn multiheal_heals_all_living_members_for_one_cost() {
    let Some(rom) = testrom::load() else {
        eprintln!("skipping: DQ9_ROM missing");
        return;
    };
    let data = crate::battle::data::Data::load(rom).expect("ROM tables");
    let mut party = party();
    let mut leader = dq9_core::party::Character::hero();
    leader.vocation = 10;
    leader.levels[10] = 24;
    leader.max_hp = 60;
    leader.hp = 20;
    leader.max_mp = 100;
    leader.mp = 100;
    let mut second = dq9_core::party::Character::hero();
    second.max_hp = 30;
    second.hp = 10;
    let mut dead = dq9_core::party::Character::hero();
    dead.max_hp = 20;
    dead.hp = 0;
    party.members = vec![leader, second, dead];
    let mut services = Services {
        data: Some(Box::new(data)),
        screen: Screen::Spells,
        ..Services::default()
    };
    services.apply_levels(&mut party);
    let spells = services.spells(&party);
    let at = spells
        .iter()
        .position(|(action, _, _)| *action == 34)
        .expect("Multiheal is learned at vocation 10 level 24");
    assert!(spells[at].2, "the spell is usable");
    services.cursor = at;
    let mut rng = Random::new(1);
    let mut clock = DayClock::new(0.0, true);
    services.press(Button::Confirm, &mut party, &mut rng, &mut clock);
    assert!(party.members[0].hp > 20, "the leader is healed");
    assert!(party.members[1].hp > 10, "the second member is healed");
    assert_eq!(party.members[2].hp, 0, "the dead stay dead");
    assert_eq!(party.members[0].mp, 84, "16 MP once");
    assert_eq!(services.screen, Screen::Spells, "no single-target selector");
}

/// A dead leader cannot use an item or cast, and a dead target is refused visibly with the
/// pending action kept and nothing spent.
#[test]
fn dead_actors_and_targets_are_refused_visibly() {
    let mut down = party();
    down.members[0].max_hp = 40;
    down.members[0].hp = 0;
    down.members[0].mp = 10;
    assert!(down.bag.add(22000));
    let mut services = Services {
        screen: Screen::Items,
        ..Services::default()
    };
    let mut rng = Random::new(1);
    let mut clock = DayClock::new(0.0, true);
    services.press(Button::Confirm, &mut down, &mut rng, &mut clock);
    assert_eq!(services.screen, Screen::Notice, "the refusal is visible");
    assert_eq!(down.bag.count(22000), 1, "nothing was spent");

    // A living leader, a dead second member: the target cursor skips it, and a forced
    // confirm keeps the pending spell with no MP or HP change.
    let mut party = party();
    party.members[0].max_hp = 40;
    party.members[0].hp = 20;
    party.members[0].max_mp = 20;
    party.members[0].mp = 20;
    let mut dead = dq9_core::party::Character::hero();
    dead.max_hp = 30;
    dead.hp = 0;
    party.members.push(dead);
    let mut services = Services {
        screen: Screen::Targets,
        target_return: Screen::Spells,
        pending: Some(Pending::Spell {
            action: 30,
            cost: 2,
        }),
        cursor: 1,
        ..Services::default()
    };
    services.press(Button::Confirm, &mut party, &mut rng, &mut clock);
    assert_eq!(services.screen, Screen::Notice, "the refusal is visible");
    assert!(services.pending.is_some(), "the pending action is kept");
    assert_eq!(party.members[0].mp, 20, "no MP spent");
    assert_eq!(party.members[1].hp, 0, "the dead target stays dead");
}

/// Fullheal (action 33, learned by vocation 2 at level 47) heals the chosen member to its
/// maximum through the field menu, paying its 24 MP once.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn fullheal_heals_to_the_maximum_from_the_field_menu() {
    let Some(rom) = testrom::load() else {
        eprintln!("skipping: DQ9_ROM missing");
        return;
    };
    let data = crate::battle::data::Data::load(rom).expect("ROM tables");
    let mut party = party();
    let mut leader = dq9_core::party::Character::hero();
    leader.vocation = 2;
    leader.levels[2] = 47;
    leader.max_hp = 80;
    leader.hp = 20;
    leader.max_mp = 100;
    leader.mp = 100;
    party.members[0] = leader;
    let mut services = Services {
        data: Some(Box::new(data)),
        screen: Screen::Spells,
        ..Services::default()
    };
    services.apply_levels(&mut party);
    let spells = services.spells(&party);
    let at = spells
        .iter()
        .position(|(action, _, _)| *action == 33)
        .expect("Fullheal is learned at vocation 2 level 47");
    assert!(spells[at].2);
    services.cursor = at;
    let mut rng = Random::new(1);
    let mut clock = DayClock::new(0.0, true);
    services.press(Button::Confirm, &mut party, &mut rng, &mut clock);
    assert_eq!(
        services.screen,
        Screen::Targets,
        "Fullheal aims at one member"
    );
    services.press(Button::Confirm, &mut party, &mut rng, &mut clock);
    assert_eq!(party.members[0].hp, 80, "Fullheal fills the target");
    assert_eq!(party.members[0].mp, 76, "24 MP once");
}

/// Equipping a different weapon while the worn piece already has a 99 stack in the bag: the
/// old equipment stays worn and the chosen copy stays in the bag, through the real Equip
/// screen rather than `transfer::equip`.
#[test]
fn equipping_into_a_full_old_stack_keeps_both_pieces() {
    const OLD: u16 = 20005;
    const NEW: u16 = 20004;
    let mut party = party();
    party.bag = Bag::empty(BAG_CAPACITY);
    assert!(party.bag.add(NEW));
    assert!(party.bag.add_copies(OLD, 99));
    party.members[0].equipment.weapon = Some(OLD);
    party.members[0].held_items[2] = Some(22019);
    party.members[0].max_mp = 20;
    party.members[0].mp = 7;
    party.gold = 321;
    let mut services = Services {
        screen: Screen::Menu,
        cursor: 1,
        ..Services::default()
    };
    let mut rng = Random::new(1);
    let mut clock = DayClock::new(0.0, true);
    services.press(Button::Confirm, &mut party, &mut rng, &mut clock);
    assert_eq!(services.screen, Screen::Equip);
    services.press(Button::Confirm, &mut party, &mut rng, &mut clock);
    assert_eq!(
        services.screen,
        Screen::EquipChoice(dq9_formats::save::EquipSlot::Weapon)
    );
    assert_eq!(services.cursor, 0, "the new weapon is the first row");
    services.press(Button::Confirm, &mut party, &mut rng, &mut clock);

    assert_eq!(services.screen, Screen::Equip);
    assert_eq!(
        party.members[0].equipment.weapon,
        Some(OLD),
        "the worn sword stays worn"
    );
    assert_eq!(party.bag.count(OLD), 99);
    assert_eq!(party.bag.count(NEW), 1, "the new sword stays in the bag");
    assert_eq!(party.bag.count(OLD) + party.bag.count(NEW), 100);
    assert_eq!(
        party
            .bag
            .slots()
            .iter()
            .filter(|s| s.item.is_some())
            .count(),
        2
    );
    assert_eq!(party.members[0].held_items[2], Some(22019));
    assert_eq!((party.members[0].mp, party.gold), (7, 321));
    assert!(!services.look_dirty(), "no equip, no hero rebuild");
}

/// A 99 stack of the chosen weapon plus a single copy in an earlier slot; equipping the single
/// copy empties its slot, which then stores the old piece. A full bag stays full, and both
/// items are conserved.
#[test]
fn equipping_a_single_copy_beside_a_99_stack_reuses_the_freed_slot() {
    const OLD: u16 = 20005;
    const NEW: u16 = 20004;
    const OTHER: u16 = 13007;
    let mut party = party_with_bag(&[(NEW, 1), (NEW, 99), (OTHER, 1)]);
    assert_eq!(party.bag.capacity(), 3);
    assert_eq!(party.bag.count(NEW), 100, "a 99 stack plus the copy");
    assert_eq!(
        party
            .bag
            .slots()
            .iter()
            .filter(|s| s.item.is_none())
            .count(),
        0,
        "the bag starts full"
    );
    party.members[0].equipment.weapon = Some(OLD);
    party.members[0].held_items[4] = Some(22019);
    party.members[0].max_mp = 20;
    party.members[0].mp = 7;
    party.gold = 321;
    let mut services = Services {
        screen: Screen::Menu,
        cursor: 1,
        ..Services::default()
    };
    let mut rng = Random::new(1);
    let mut clock = DayClock::new(0.0, true);
    services.press(Button::Confirm, &mut party, &mut rng, &mut clock);
    assert_eq!(services.screen, Screen::Equip);
    services.press(Button::Confirm, &mut party, &mut rng, &mut clock);
    assert_eq!(
        services.screen,
        Screen::EquipChoice(dq9_formats::save::EquipSlot::Weapon)
    );
    assert_eq!(services.cursor, 0, "the duplicate weapon is one row");
    services.press(Button::Confirm, &mut party, &mut rng, &mut clock);

    assert_eq!(services.screen, Screen::Equip);
    assert_eq!(party.members[0].equipment.weapon, Some(NEW));
    assert_eq!(party.bag.count(NEW), 99, "the 99 stack is untouched");
    assert_eq!(
        party.bag.count(OLD),
        1,
        "the old piece is in the freed slot"
    );
    assert_eq!(party.bag.count(OTHER), 1);
    assert_eq!(
        party.bag.slots()[0].item,
        Some(OLD),
        "the emptied first slot took the old piece"
    );
    assert_eq!(
        party
            .bag
            .slots()
            .iter()
            .filter(|s| s.item.is_none())
            .count(),
        0,
        "the full bag stayed full"
    );
    assert_eq!(
        party.bag.count(NEW) + u32::from(party.members[0].equipment.weapon == Some(NEW)),
        100
    );
    assert_eq!(
        party.bag.count(OLD) + u32::from(party.members[0].equipment.weapon == Some(OLD)),
        1
    );
    assert_eq!(party.members[0].held_items[4], Some(22019));
    assert_eq!((party.members[0].mp, party.gold), (7, 321));
    assert!(
        services.look_dirty(),
        "the successful equip rebuilds the hero"
    );
}

/// The church in mode 2 after a wipe-out (`func_ov017_0219bfb4`): `chur_messet.bin` gives the
/// voice, and state 10 shows line 1082 of `str_ch<voice - 1>`. Angel Falls' voice 1 is
/// `str_ch0`; the silent voice 3 opens nothing.
#[test]
fn the_wipe_out_priest_says_line_1082_of_the_voices_file() {
    let Some(rom) = testrom::load() else {
        eprintln!("skipping: DQ9_ROM missing");
        return;
    };
    let mut services = Services::default();
    services.open_priest(rom, 1).expect("voice 1 opens str_ch0");
    let text = String::from_utf8_lossy(services.priest_line().expect("line 1082")).into_owned();
    assert!(text.contains("O Almighty One"), "{text}");
    assert!(text.contains("Amen!"), "{text}");
    assert!(services.is_open());
    let mut party = party();
    let mut rng = Random::new(1);
    let mut clock = DayClock::new(0.0, true);
    assert_eq!(
        services.press(Button::Confirm, &mut party, &mut rng, &mut clock),
        Effect::None
    );
    assert!(!services.is_open(), "the visit ends on the key");
    assert!(services.priest_line().is_none());
    // Dourbridge's voice 5 is `str_ch4`, whose line is the wipe-out scolding.
    services.open_priest(rom, 5).expect("voice 5 opens str_ch4");
    let text = String::from_utf8_lossy(services.priest_line().expect("str_ch4 line 1082"));
    assert!(text.contains("wiped out"), "{text}");
    // Voice 3 says nothing: the caller shows no window.
    assert!(services.open_priest(rom, 3).is_err());
}

/// The field menu spends an item only when its action changed something, the rule the battle
/// reads at `ResolveAction`'s applied counter and the field menu at `func_ov002_021536ec`'s
/// result (`func_ov002_0215a7b4`). A herb on a member at full HP stays in the bag; a wounded
/// member spends one copy.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_herb_at_full_hp_is_kept_and_a_heal_spends_one() {
    let Some(rom) = testrom::load() else {
        eprintln!("skipping: DQ9_ROM missing");
        return;
    };
    let data = crate::battle::data::Data::load(rom).expect("ROM tables");
    let mut party = party();
    let mut leader = dq9_core::party::Character::hero();
    leader.max_hp = 40;
    leader.hp = 40;
    leader.max_mp = 9;
    leader.mp = 9;
    party.members[0] = leader;
    assert!(party.bag.add(22000), "a medicinal herb");
    let mut services = Services {
        data: Some(Box::new(data)),
        screen: Screen::Items,
        ..Services::default()
    };
    services.apply_levels(&mut party);
    let mut rng = Random::new(1);
    let mut clock = DayClock::new(0.0, true);

    services.press(Button::Confirm, &mut party, &mut rng, &mut clock);
    assert_eq!(
        services.screen,
        Screen::Targets,
        "the herb asks for a member"
    );
    services.press(Button::Confirm, &mut party, &mut rng, &mut clock);
    assert_eq!(services.screen, Screen::Items);
    assert_eq!(party.members[0].hp, 40, "nothing to heal");
    assert_eq!(party.bag.count(22000), 1, "the herb is kept");

    party.members[0].hp = 10;
    services.press(Button::Confirm, &mut party, &mut rng, &mut clock);
    services.press(Button::Confirm, &mut party, &mut rng, &mut clock);
    assert!(party.members[0].hp > 10, "the herb healed");
    assert_eq!(party.bag.count(22000), 0, "the healing herb is spent");
}

/// The equipment screen refuses an armour whose vocation mask clears the leader's vocation and
/// says `str_eq` 10004; the all-vocation clothes go on as before (`func_020dd4c4`).
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn the_equipment_screen_refuses_an_armour_the_vocation_cannot_wear() {
    let Some(rom) = testrom::load() else {
        eprintln!("skipping: DQ9_ROM missing");
        return;
    };
    let data = crate::battle::data::Data::load(rom).expect("ROM tables");
    let rules = item_rules(rom).expect("the item rules");
    let messages = equipment_messages(rom).expect("str_eq");
    // 13001 "tussler's top" is the Martial Artist's alone (bit 3); 13005 "plain clothes" has
    // the all-vocation mask. The leader is a Minstrel (6, bit 5).
    assert_eq!(rules[&13001].vocations, 0x8);
    assert_eq!(rules[&13005].vocations, 0xfff);
    let mut party = party();
    party.members[0].vocation = 6;
    party.members[0].equipment.torso = None;
    assert!(party.bag.add(13005));
    assert!(party.bag.add(13001));
    let mut services = Services {
        data: Some(Box::new(data)),
        rules: Some(rules),
        equipment_messages: Some(messages),
        screen: Screen::EquipChoice(dq9_formats::save::EquipSlot::Torso),
        ..Services::default()
    };
    let mut rng = Random::new(1);
    let mut clock = DayClock::new(0.0, true);
    services.cursor = 1;
    services.press(Button::Confirm, &mut party, &mut rng, &mut clock);
    assert_eq!(services.screen, Screen::Notice, "the refusal is visible");
    let text = String::from_utf8_lossy(
        services
            .notice
            .as_ref()
            .map(|notice| notice.text.as_slice())
            .unwrap_or_default(),
    )
    .into_owned();
    assert!(text.contains("vocation"), "{text}");
    assert_eq!(party.members[0].equipment.torso, None, "nothing was worn");
    assert_eq!(party.bag.count(13001), 1);
    services.press(Button::Confirm, &mut party, &mut rng, &mut clock);
    assert_eq!(services.screen, Screen::Equip, "back to the slots");

    services.press(Button::Confirm, &mut party, &mut rng, &mut clock);
    services.cursor = 0;
    services.press(Button::Confirm, &mut party, &mut rng, &mut clock);
    assert_eq!(party.members[0].equipment.torso, Some(13005));
    assert_eq!(party.bag.count(13005), 0);
}

/// Benediction takes the cursed worn pieces off into the bag through the church screen; the
/// uncursed clothes stay worn and the cure's price is charged (`func_ov003_0215a740`, state 5).
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn benediction_takes_the_cursed_worn_piece_off_through_the_church() {
    let Some(rom) = testrom::load() else {
        eprintln!("skipping: DQ9_ROM missing");
        return;
    };
    let mut party = party();
    let mut leader = dq9_core::party::Character::hero();
    leader.vocation = 6;
    leader.levels[6] = 12;
    leader.equipment.head = Some(12184); // the skull helm, cursed
    leader.equipment.torso = Some(13005);
    party.members[0] = leader;
    party.gold = 1000;
    let mut services = Services::default();
    let mut clock = DayClock::new(0.0, true);
    let mut rng = Random::new(1);
    services
        .open(ServiceTag::Church(1), rom, &mut party, &clock)
        .expect("str_ch0");
    services.statuses[0].cursed = true;
    // Confession, Divination, Resurrection, Purification, Benediction, Nothing.
    for _ in 0..4 {
        services.press(Button::Down, &mut party, &mut rng, &mut clock);
    }
    services.press(Button::Confirm, &mut party, &mut rng, &mut clock);
    assert_eq!(services.screen, Screen::ChurchMembers);
    services.press(Button::Confirm, &mut party, &mut rng, &mut clock);
    assert_eq!(services.screen, Screen::ChurchConfirm);
    services.press(Button::Confirm, &mut party, &mut rng, &mut clock);

    assert_eq!(party.gold, 640, "30 × level 12");
    assert!(!services.statuses[0].cursed);
    assert_eq!(party.members[0].equipment.head, None, "the helm came off");
    assert_eq!(party.bag.count(12184), 1, "and went into the bag");
    assert_eq!(
        party.members[0].equipment.torso,
        Some(13005),
        "the plain clothes stay worn"
    );
}

/// The Confession's numbers and words are the European church file's own (`str_ch0`): the
/// cure's 1061/1062/1063/1070 are not part of it (`docs/re/facility.md`, § "The Confession").
#[test]
fn the_confession_lines_are_the_church_files_own() {
    let Some(rom) = testrom::load() else {
        eprintln!("skipping: DQ9_ROM missing");
        return;
    };
    let bytes = super::tables::archive_member(rom, "data/scenario/str_ch0.gp2", "str_ch0_en.nat")
        .expect("the European str_ch0");
    let church =
        dq9_formats::facility::inn_church::Church::parse(&bytes).expect("the church table");
    for (line, words) in [
        (100u16, "Saving adventure log"),
        (110, "Please turn the power OFF"),
        (1010, "would you permit me to record"),
        (1011, "I have successfully recorded your adventure log"),
        (1012, "You would prefer not to create a record"),
        (1013, "Do you intend to continue on your adventure"),
        (1014, "peaceful respite"),
        (
            1015,
            "restarting your adventure from the point of your last confession",
        ),
        (1016, "would you permit me to record"),
        (1090, "May the Almighty be with you"),
    ] {
        let text = church
            .message(line)
            .unwrap_or_else(|| panic!("str_ch0 holds no {line}"))
            .to_vec();
        let text = String::from_utf8_lossy(&text);
        assert!(text.contains(words), "{line}: {text}");
    }
    // The cure's lines exist in the same file and stay the cure's.
    for line in [1061u16, 1062, 1063, 1070] {
        assert!(church.message(line).is_some(), "str_ch0 holds no {line}");
    }
}

/// Stornway's weapon shop, shop 0 of `shopdata1.bin`: its 18 weapons in stock order, rate 100,
/// kind 0 (`crates/dq9-core/tests/facility_rom.rs`). The prices are the item records' two
/// words: 150 asks / 15 gives for the copper sword, the first row.
fn weapon_shop() -> Services {
    use dq9_formats::facility::shop::ShopTable;
    use dq9_formats::table::{Record, Value};
    const STOCK: [(u16, u16, u16); 18] = [
        (20004, 15, 0xFFFC),
        (20005, 120, 0xFFFF),
        (20003, 240, 0xFFFF),
        (20500, 8, 85),
        (20503, 225, 0xFFFF),
        (19050, 7, 0xFFFC),
        (19051, 100, 0xFFFF),
        (19052, 320, 0xFFFF),
        (20403, 12, 0xFFFC),
        (20494, 420, 0xFFFF),
        (20300, 48, 0xFFFD),
        (20301, 175, 0xFFFF),
        (20600, 4, 0xFFFC),
        (20601, 265, 0xFFFF),
        (20800, 50, 0xFFFF),
        (20801, 310, 0xFFFF),
        (20100, 11, 0xFFFC),
        (20101, 150, 0xFFFF),
    ];
    let mut values = vec![Value::Int(0), Value::Int(3)];
    values.extend(
        STOCK
            .iter()
            .map(|&(item, _, _)| Value::Int(u32::from(item))),
    );
    values.push(Value::Int(100));
    values.push(Value::Int(0));
    let table = encode_table(&[
        Record {
            kind: 0x66,
            values: vec![Value::Int(1)],
        },
        Record { kind: 0x67, values },
    ]);
    let member = item_member(&STOCK.map(|(item, given, asked)| (item, given, asked)));
    let prices = dq9_formats::facility::shop::ItemPrices::from_members(&[&member]).unwrap();
    let shops = ShopTable::parse(&table).unwrap();
    Services {
        shops: Some(shops),
        prices: Some(prices),
        shop_number: 0,
        shop_mode: ShopMode::Buy,
        screen: Screen::Shop,
        ..Services::default()
    }
}

/// The real `<SHOP=0>` line's shop: the copper sword bought for 150 then sold back for 15,
/// the first row of either mode.
#[test]
fn stornoways_weapon_shop_buys_and_sells_the_copper_sword() {
    let mut state = party();
    state.gold = 1_000;
    let mut services = weapon_shop();
    let mut rng = Random::new(1);
    let mut clock = DayClock::new(0.0, true);
    assert_eq!(services.shop_rows(&state).len(), 18);
    services.press(Button::Confirm, &mut state, &mut rng, &mut clock);
    assert_eq!(state.gold, 850);
    assert_eq!(state.bag.count(20004), 1);
    assert_eq!(
        services
            .notice
            .as_ref()
            .map(|notice| notice.text.as_slice()),
        Some(b"Bought for 150 gold.".as_slice())
    );
    services.press(Button::Confirm, &mut state, &mut rng, &mut clock);
    assert_eq!(services.screen, Screen::Shop);

    services.side(true);
    assert_eq!(services.shop_mode, ShopMode::Sell);
    assert_eq!(services.shop_rows(&state).len(), 1);
    services.press(Button::Confirm, &mut state, &mut rng, &mut clock);
    assert_eq!(state.gold, 865, "the record gives 15");
    assert_eq!(state.bag.count(20004), 0);
    assert_eq!(
        services
            .notice
            .as_ref()
            .map(|notice| notice.text.as_slice()),
        Some(b"Sold for 15 gold.".as_slice())
    );
}

/// A stack of 99, 149 gold and a full bag each refuse the copper sword and change nothing.
#[test]
fn stornoways_weapon_shop_refuses_a_full_stack_poor_gold_and_a_full_bag() {
    let mut rng = Random::new(1);
    let mut clock = DayClock::new(0.0, true);
    let mut state = party();
    state.gold = 1_000;
    assert!(state.bag.add_copies(20004, 99));
    let mut services = weapon_shop();
    services.press(Button::Confirm, &mut state, &mut rng, &mut clock);
    assert_eq!(state.gold, 1_000);
    assert_eq!(state.bag.count(20004), 99);
    assert_eq!(
        services
            .notice
            .as_ref()
            .map(|notice| notice.text.as_slice()),
        Some(b"TooMany { held: 99 }".as_slice())
    );

    let mut poor = self::party();
    poor.gold = 149;
    let mut services = weapon_shop();
    services.press(Button::Confirm, &mut poor, &mut rng, &mut clock);
    assert_eq!(poor.gold, 149);
    assert_eq!(poor.bag.count(20004), 0);
    assert_eq!(
        services
            .notice
            .as_ref()
            .map(|notice| notice.text.as_slice()),
        Some(b"NotEnoughGold { price: 150 }".as_slice())
    );

    let mut full = self::party();
    full.gold = 1_000;
    for slot in 0..BAG_CAPACITY {
        assert!(full.bag.add(23000 + slot as u16), "slot {slot}");
    }
    let mut services = weapon_shop();
    services.press(Button::Confirm, &mut full, &mut rng, &mut clock);
    assert_eq!(full.gold, 1_000);
    assert_eq!(full.bag.count(20004), 0);
    assert_eq!(
        services
            .notice
            .as_ref()
            .map(|notice| notice.text.as_slice()),
        Some(b"BagFull".as_slice())
    );
}

/// The message font of the ROM and an atlas of synthetic border pieces: enough to turn the
/// Confession's text and windows into quads. The art is not what a test checks, the geometry
/// is (`docs/app/field-menu.md`, § "The Confession's screen").
#[cfg(not(target_arch = "wasm32"))]
fn ui(rom: &'static [u8]) -> (dq9_formats::Font<'static>, Atlas) {
    use dq9_formats::font::FontId;
    let parsed = nds_rom::Rom::parse(rom).expect("the ROM");
    let info = parsed
        .file_by_path("data/pack_lv5/fi_me.bin")
        .expect("the message font's info");
    let data = parsed
        .file_by_path("data/pack_lv5/fd_me.bin")
        .expect("the message font's data");
    let font = dq9_formats::Font::parse(info, data, FontId::Message).expect("the message font");
    let piece = |value: u8| Image {
        width: 8,
        height: 8,
        rgba: vec![value; 8 * 8 * 4],
    };
    let pieces: [Image; 8] = std::array::from_fn(|index| piece(index as u8 + 1));
    let arrow = Image {
        width: 16,
        height: 16,
        rgba: vec![9; 16 * 16 * 4],
    };
    let atlas = Atlas::build(&font, &pieces, &arrow);
    (font, atlas)
}

/// The church's Confession screen with its first question on show (1010's last page): the
/// service opens on the church list, whose first row is the Confession, and one key leaves
/// the greeting's first page for the one that asks.
#[cfg(not(target_arch = "wasm32"))]
fn confession_asking(rom: &'static [u8]) -> (Services, Party) {
    let mut party = self::party();
    // The DS's status window holds the party: four members for its four rows.
    while party.members.len() < 4 {
        let member = party.members[0].clone();
        party.members.push(member);
    }
    let mut clock = DayClock::new(0.0, true);
    let mut rng = Random::new(1);
    let mut services = Services::default();
    services
        .open(ServiceTag::Church(1), rom, &mut party, &clock)
        .expect("str_ch0");
    services.press(Button::Confirm, &mut party, &mut rng, &mut clock);
    assert_eq!(services.confession_line(), Some(1010));
    services.press(Button::Confirm, &mut party, &mut rng, &mut clock);
    (services, party)
}

/// `str_ch0`'s 1010 holds a `<PAGE>` (`build/evidence/v3-save-menu/str_ch0.txt`): the key on
/// its first page leaves for the second, where the question is, and only then does a key
/// answer — and Yes is the write (`ov_003::02159d0c`; `ds-greeting-2.png` →
/// `ds-greeting-question.png`). 1011's trailing marker leaves one page, not two.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn the_confession_greeting_pages_before_the_answer() {
    let Some(rom) = testrom::load() else {
        eprintln!("skipping: DQ9_ROM missing");
        return;
    };
    let mut party = self::party();
    let mut clock = DayClock::new(0.0, true);
    let mut rng = Random::new(1);
    let mut services = Services::default();
    services
        .open(ServiceTag::Church(1), rom, &mut party, &clock)
        .expect("str_ch0");
    services.press(Button::Confirm, &mut party, &mut rng, &mut clock);
    let confession = services.confession.as_ref().expect("the Confession");
    assert_eq!((confession.page, confession.pages), (0, 2));
    let effect = services.press(Button::Confirm, &mut party, &mut rng, &mut clock);
    assert_eq!(effect, Effect::None, "the page key writes nothing");
    assert_eq!(services.confession_line(), Some(1010), "still the greeting");
    let confession = services.confession.as_ref().expect("the Confession");
    assert_eq!((confession.page, confession.pages), (1, 2));
    // The question's own key takes the answer: the first row is Yes.
    let effect = services.press(Button::Confirm, &mut party, &mut rng, &mut clock);
    assert_eq!(effect, Effect::Save);
    assert_eq!(services.confession_line(), Some(100));

    let bytes = super::tables::archive_member(rom, "data/scenario/str_ch0.gp2", "str_ch0_en.nat")
        .expect("the European str_ch0");
    let church =
        dq9_formats::facility::inn_church::Church::parse(&bytes).expect("the church table");
    let pages = |line: u16| confession_pages(church.message(line).expect("the line"));
    assert_eq!(pages(1010), 2, "the greeting's `<PAGE>`");
    assert_eq!(pages(1015), 2, "the rest's question");
    assert_eq!(pages(1016), 2, "the greeting's words again");
    assert_eq!(pages(1011), 1, "a trailing `<PAGE>` shows no empty page");
}

/// The page count the keys read (the raw tags) equals the pages the window lays out (the ops
/// of `prepare`): a mismatch would page past what is drawn.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn the_confession_page_count_matches_the_drawn_pages() {
    let Some(rom) = testrom::load() else {
        eprintln!("skipping: DQ9_ROM missing");
        return;
    };
    let bytes = super::tables::archive_member(rom, "data/scenario/str_ch0.gp2", "str_ch0_en.nat")
        .expect("the European str_ch0");
    let church =
        dq9_formats::facility::inn_church::Church::parse(&bytes).expect("the church table");
    let (font, _) = ui(rom);
    let width = crate::talk::WINDOW[2] - 2 * crate::talk::TEXT_MARGIN[0];
    for line in [100u16, 110, 1010, 1011, 1012, 1013, 1014, 1015, 1016, 1090] {
        let text = church.message(line).expect("the Confession's line");
        let drawn = super::draw::glyph_pages(&font, text, width).len();
        assert_eq!(confession_pages(text), drawn, "line {line}");
    }
}

/// The Confession's windows are the DS's own (`geometry.txt`): the field message window
/// (`talk.rs` `WINDOW` [2, 116, 252, 74]) for the line, the service list at (153, 15), the
/// status window at (9, 17) and the purse at (162, 1) — not the facility screens' 248×184
/// window at (4, 4), and the old answer rows inside it are gone.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn the_confession_draws_the_ds_windows() {
    let Some(rom) = testrom::load() else {
        eprintln!("skipping: DQ9_ROM missing");
        return;
    };
    let (services, party) = confession_asking(rom);
    let (font, atlas) = ui(rom);
    let quads = services
        .quads(&atlas, &font, &party)
        .expect("the Confession screen");
    let window_fill = |rect: [i32; 4]| {
        [
            (rect[0] + 2) as f32,
            (rect[1] + 2) as f32,
            (rect[2] - 4) as f32,
            (rect[3] - 4) as f32,
        ]
    };
    let fill = |rect: [i32; 4]| {
        quads
            .iter()
            .any(|quad| quad.dst == window_fill(rect) && quad.color == crate::talk::FILL)
    };
    // x 3–252, y 117–188 measured: the field's message window frame [2, 116, 252, 74].
    assert!(fill([2, 116, 252, 74]), "the line window");
    // x 153–246, y 15–110; x 9–118, y 17–94; x 162–246, y 1–14.
    assert!(fill([153, 15, 94, 96]), "the service list");
    assert!(fill([9, 17, 110, 78]), "the status window");
    assert!(fill([162, 1, 85, 14]), "the purse");
    // x 215–252, y 73–114, on the question's last page.
    assert!(fill([215, 73, 38, 42]), "the answer window");
    assert!(
        !fill([4, 4, 248, 184]),
        "the facility screens' one big window is not the Confession's"
    );

    // The list draws the church's six labels with the chosen row marked, and the status
    // window a bar row a member: their quads' anchors are inside the DS rectangles.
    let in_rect = |x: f32, y: f32, rect: [i32; 4]| {
        x >= rect[0] as f32
            && x < (rect[0] + rect[2]) as f32
            && y >= rect[1] as f32
            && y < (rect[1] + rect[3]) as f32
    };
    let mut list_rows = 0;
    let mut status_rows = 0;
    for quad in &quads {
        if !in_rect(quad.dst[0], quad.dst[1], [153, 15, 94, 96]) {
            if quad.color == [0.08, 0.08, 0.12, 0.85]
                && in_rect(quad.dst[0], quad.dst[1], [9, 17, 110, 78])
            {
                status_rows += 1;
            }
            continue;
        }
        if quad.color == [0.95, 0.55, 0.1, 0.95] && quad.dst[2] == 88.0 {
            list_rows += 1;
        }
    }
    assert_eq!(list_rows, 1, "one chosen service row in the DS's orange");
    // Four members, each an HP and an MP track.
    assert_eq!(status_rows, 8, "the status window's bars");
}

/// The answer cursor is a visible quad, the DS's orange arrow, not the font's `>` (which the
/// game font draws blank: `dq9re font --text ">Yes"` inks only "Yes"). It sits on the
/// question's window only on the line's last page, and moves with the choice.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn the_confession_answer_cursor_is_a_visible_quad() {
    let Some(rom) = testrom::load() else {
        eprintln!("skipping: DQ9_ROM missing");
        return;
    };
    let (mut services, party) = confession_asking(rom);
    let (font, atlas) = ui(rom);
    let orange = [0.95, 0.55, 0.1, 0.95];
    let marker = |services: &Services, party: &Party| -> Vec<f32> {
        let quads = services
            .quads(&atlas, &font, party)
            .expect("the Confession screen");
        quads
            .iter()
            .filter(|quad| quad.color == orange && quad.dst[0] >= 215.0 && quad.dst[0] < 253.0)
            .map(|quad| quad.dst[1])
            .collect()
    };
    let yes = marker(&services, &party);
    assert!(!yes.is_empty(), "the Yes row's cursor is drawn");
    assert!(yes.iter().all(|y| (81.0..=93.0).contains(y)), "{yes:?}");
    let mut clock = DayClock::new(0.0, true);
    let mut rng = Random::new(1);
    let mut party = party;
    services.press(Button::Down, &mut party, &mut rng, &mut clock);
    let no = marker(&services, &party);
    assert!(!no.is_empty(), "the No row's cursor is drawn");
    assert!(
        no.iter().all(|y| (101.0..=113.0).contains(y)),
        "the cursor moved a row: {no:?}"
    );
}

/// 1010's two pages are drawn one at a time: page 1's glyphs are not in page 2's quads, and
/// the answer window appears only on the last page.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn the_confession_draws_one_page_at_a_time() {
    let Some(rom) = testrom::load() else {
        eprintln!("skipping: DQ9_ROM missing");
        return;
    };
    let mut party = self::party();
    let mut clock = DayClock::new(0.0, true);
    let mut rng = Random::new(1);
    let mut services = Services::default();
    services
        .open(ServiceTag::Church(1), rom, &mut party, &clock)
        .expect("str_ch0");
    services.press(Button::Confirm, &mut party, &mut rng, &mut clock);
    let (font, atlas) = ui(rom);
    let text = services
        .confession_line_text()
        .expect("the greeting")
        .1
        .to_vec();
    let width = crate::talk::WINDOW[2] - 2 * crate::talk::TEXT_MARGIN[0];
    let pages = super::draw::glyph_pages(&font, &super::draw::confession_words(&text), width);
    assert_eq!(pages.len(), 2, "1010's two pages");
    let rows = |page: usize| -> Vec<Quad> {
        let mut quads = Vec::new();
        for (row, line) in pages[page].iter().enumerate().take(3) {
            atlas.text(
                line,
                crate::talk::WINDOW[0] + crate::talk::TEXT_MARGIN[0],
                crate::talk::WINDOW[1]
                    + crate::talk::TEXT_MARGIN[1]
                    + row as i32 * crate::talk::LINE_HEIGHT,
                [1.0; 4],
                &mut quads,
            );
        }
        quads
    };
    let answer = |services: &Services, party: &Party| {
        services
            .quads(&atlas, &font, party)
            .expect("the Confession screen")
            .iter()
            .any(|quad| quad.dst == [217.0, 75.0, 34.0, 38.0] && quad.color == crate::talk::FILL)
    };
    let first = services.quads(&atlas, &font, &party).expect("the screen");
    assert!(
        rows(0).iter().all(|quad| first.contains(quad)),
        "page 1's glyphs are drawn"
    );
    assert!(
        rows(1).iter().any(|quad| !first.contains(quad)),
        "page 2's glyphs are not drawn with page 1's"
    );
    assert!(!answer(&services, &party), "page 1 shows no answer window");
    services.press(Button::Confirm, &mut party, &mut rng, &mut clock);
    let second = services.quads(&atlas, &font, &party).expect("the screen");
    assert!(
        rows(1).iter().all(|quad| second.contains(quad)),
        "page 2's glyphs are drawn"
    );
    assert!(
        rows(0).iter().any(|quad| !second.contains(quad)),
        "page 1's glyphs are gone"
    );
    assert!(answer(&services, &party), "page 2 shows the answer window");
}

/// The abbey's line on the cartridge: NPC 17 (the Jack of Alltrades) of `X02G0`, record 0, is
/// exactly `<DAMA>` (`dq9re talk data/scenario/X02G0.gp2 017_en.bin --step 1 --zone 193
/// --no-triggers`; records 2 to 4 of the same file, record 1 of `X02F0`, records 0 and 2 to 4
/// of `X02K0` and records 0, 2, 3, 5 and 6 of `X02Q0` carry it too). The tag is code 9 of
/// `func_0206f550`'s table; the line
/// says nothing else, so the conversation hands it over without a window and [`Services::open`]
/// shows the screen `ov_003::02154af4` drives (`docs/re/facility.md`, § "Alltrades Abbey").
///
/// The tag carries the live gates: `0x799` clear refuses on a line, `0x796` chooses the menu.
#[test]
fn the_abbeys_talk_tag_opens_the_vocation_screen() {
    let Some(rom) = testrom::load() else {
        eprintln!("skipping: DQ9_ROM missing");
        return;
    };
    let mut talk = crate::talk::Talk::default();
    talk.set_rom(rom);
    let mut state = dq9_core::trigger::State::default();
    let track = state.track;
    state.tracks[track].chapter = 7; // letter `G`: the archive `X02G0`
    state.tracks[track].step = 1; // record 0's range, 1..=99
    let mut party = party();
    let clock = DayClock::new(0.0, true);

    // Flag 0x799 clear: the tag still starts the task, whose step 0 ends on its line.
    // Record 0's slot is 193 (`group 2`, `context == 193`), the Abbey's own talk zone.
    talk.start(rom, "X02I00", &mut state, 17, 193)
        .expect("NPC 17 of X02G0 speaks its tag");
    assert!(!talk.is_active(), "a lone tag opens no window");
    let closed = talk.take_service().expect("the tag");
    assert_eq!(
        closed,
        ServiceTag::Vocation(VocationVisit {
            master: false,
            gates: abbey::Gates::read(|index| state.flags.contains(&index)),
        })
    );
    assert!(!closed_vocation_gates(closed).open, "0x799 is clear");
    assert!(talk.take_ended().is_none(), "the end waits for the screen");
    let mut services = Services::default();
    services
        .open(closed, rom, &mut party, &clock)
        .expect("the Abbey's tables load");
    assert_eq!(
        services.screen,
        Screen::Notice,
        "a refusal line, not a screen"
    );
    talk.finish_service();
    assert!(
        talk.take_ended().is_some(),
        "the line ends the conversation"
    );

    // 0x799 and 0x796 set: the menu opens, as the story-gated Abbey does.
    state.flags.insert(abbey::OPEN);
    state.flags.insert(abbey::REVOCATION);
    talk.start(rom, "X02I00", &mut state, 17, 193)
        .expect("NPC 17 of X02G0 speaks its tag");
    let tag = talk.take_service().expect("the tag");
    assert_eq!(
        tag,
        ServiceTag::Vocation(VocationVisit {
            master: false,
            gates: abbey::Gates::read(|index| state.flags.contains(&index)),
        })
    );
    let mut services = Services::default();
    services
        .open(tag, rom, &mut party, &clock)
        .expect("the vocation screen opens on the Abbey's tables");
    assert_eq!(services.screen, Screen::Vocation);
    assert_eq!(
        services.vocation.map(|state| state.stage),
        Some(super::vocation::Stage::Menu)
    );
    assert!(services.is_open());

    talk.finish_service();
    let ended = talk
        .take_ended()
        .expect("the conversation ends after the screen");
    assert_eq!((ended.npc, ended.context, ended.answer), (17, 193, None));
}

/// The gates a [`ServiceTag::Vocation`] carries (tests only).
fn closed_vocation_gates(tag: ServiceTag) -> abbey::Gates {
    match tag {
        ServiceTag::Vocation(visit) => visit.gates,
        other => panic!("not the Abbey's tag: {other:?}"),
    }
}

/// The Zoom menu lists the learned destinations (flags `0x200 + n`) in place order, and a
/// cast leaves the table's map, position and facing for the application with no MP spent.
#[test]
#[cfg(not(target_arch = "wasm32"))]
fn zoom_lists_the_learned_destinations_and_a_cast_arrives_at_the_table() {
    let Some(rom) = testrom::load() else {
        eprintln!("skipped: DQ9_ROM missing");
        return;
    };
    let mut party = party();
    assert!(dq9_core::spell::learn(
        &mut party.members[0].record.0,
        dq9_core::spell::ZOOM_PLACE
    ));
    let mut services = Services::default();
    services.open_menu(rom, &mut party).expect("the menu opens");
    party.members[0].max_mp = 20;
    party.members[0].mp = 10;
    services.set_zoom_world((1 << 0) | (1 << 4), 2);
    assert_eq!(services.zoom_title(), b"To where?");
    assert_eq!(
        services
            .zoom_row(&party)
            .map(|(_, cost, usable)| (cost, usable)),
        Some((0, true)),
        "Zoom is the table's action 0xca, costing 0 MP"
    );

    // The field menu's Spells row opens the healing list, then the Zoom list.
    services.screen = Screen::Spells;
    services.cursor = services.spells(&party).len();
    let mut rng = Random::new(1);
    let mut clock = DayClock::new(0.0, true);
    services.press(Button::Confirm, &mut party, &mut rng, &mut clock);
    assert_eq!(services.screen, Screen::Zoom);
    let rows = services.zoom_rows();
    assert_eq!(
        rows.iter()
            .map(|(name, place)| (name.as_slice(), *place))
            .collect::<Vec<_>>(),
        [
            (b"Angel Falls".as_slice(), 0),
            (b"Alltrades Abbey".as_slice(), 4)
        ],
        "the learned set only, in place order"
    );
    assert!(
        rows.iter().all(|(name, _)| name != b"Zere"),
        "an unflagged place is not offered"
    );

    services.cursor = 1;
    services.press(Button::Confirm, &mut party, &mut rng, &mut clock);
    assert!(!services.is_open(), "the cast closes the menu");
    let change = services.take_zoom_change().expect("a Zoom map change");
    assert_eq!(change.destination, 20007);
    assert_eq!(change.cause, dq9_core::field::Cause::Zoom { place: 4 });
    let fx = |v: f32| (4096.0 * v) as i32 as f32 / 4096.0;
    assert_eq!(
        change.position,
        Some(glam::Vec3::new(fx(-16.99), fx(1.28), fx(-35.55)))
    );
    assert_eq!(change.angle, Some(0.0));
    assert_eq!(party.members[0].mp, 10, "Zoom spends no MP");
    assert!(services.zoom_change.is_none());
}

/// Without the learned spell bit the Spells list has no Zoom row; with it, an empty list,
/// an unknown place, a ceiling map and an unusable map refuse without a map change.
#[test]
#[cfg(not(target_arch = "wasm32"))]
fn zoom_refuses_the_failures_and_the_default_spells_list_is_unchanged() {
    let Some(rom) = testrom::load() else {
        eprintln!("skipped: DQ9_ROM missing");
        return;
    };
    let mut party = party();
    let mut services = Services::default();
    services.open_menu(rom, &mut party).expect("the menu opens");
    let mut rng = Random::new(1);
    let mut clock = DayClock::new(0.0, true);
    assert!(
        services.zoom_row(&party).is_none(),
        "no Zoom row before the Hero knows the spell"
    );
    services.screen = Screen::Spells;
    services.cursor = 0;
    services.press(Button::Confirm, &mut party, &mut rng, &mut clock);
    assert_eq!(
        services.screen,
        Screen::Spells,
        "the default Spells path is unchanged"
    );

    assert!(dq9_core::spell::learn(
        &mut party.members[0].record.0,
        dq9_core::spell::ZOOM_PLACE
    ));
    assert!(services.zoom_row(&party).is_some());
    let zoom_cursor = services.spells(&party).len();

    // Empty list: "But the spell fails." (str_tm 9016).
    services.set_zoom_world(0, 2);
    services.screen = Screen::Spells;
    services.cursor = zoom_cursor;
    services.press(Button::Confirm, &mut party, &mut rng, &mut clock);
    assert_eq!(services.screen, Screen::Notice);
    assert_eq!(
        services.notice.as_ref().map(|n| n.text.as_slice()),
        Some(b"But the spell fails.".as_slice())
    );
    assert!(services.take_zoom_change().is_none());
    services.press(Button::Confirm, &mut party, &mut rng, &mut clock);
    assert_eq!(services.screen, Screen::Spells);
    assert!(services.notice.is_none());

    // A place known when the list opened but refused when chosen: unknown destination.
    services.set_zoom_world(1, 2);
    services.screen = Screen::Spells;
    services.cursor = zoom_cursor;
    services.press(Button::Confirm, &mut party, &mut rng, &mut clock);
    assert_eq!(services.screen, Screen::Zoom);
    services.set_zoom_world(0, 2);
    services.press(Button::Confirm, &mut party, &mut rng, &mut clock);
    assert_eq!(services.screen, Screen::Notice);
    assert_eq!(
        services.notice.as_ref().map(|n| n.text.as_slice()),
        Some(b"But the spell fails.".as_slice())
    );
    assert!(services.take_zoom_change().is_none());
    services.press(Button::Confirm, &mut party, &mut rng, &mut clock);
    assert_eq!(services.screen, Screen::Spells);

    // Under a roof (kind 1): the strstd 57 ceiling line, nothing spent.
    services.set_zoom_world(1, 1);
    services.screen = Screen::Zoom;
    services.cursor = 0;
    services.press(Button::Confirm, &mut party, &mut rng, &mut clock);
    assert_eq!(services.screen, Screen::Notice);
    assert!(
        services
            .notice
            .as_ref()
            .unwrap()
            .text
            .windows(b"ceiling".len())
            .any(|window| window == b"ceiling"),
        "strstd 57 names the ceiling"
    );
    assert!(services.take_zoom_change().is_none());
    services.press(Button::Confirm, &mut party, &mut rng, &mut clock);
    assert_eq!(services.screen, Screen::Spells);

    // Map kind 0 (or flag 0x113a): the spell fails.
    services.set_zoom_world(1, 0);
    services.screen = Screen::Zoom;
    services.cursor = 0;
    services.press(Button::Confirm, &mut party, &mut rng, &mut clock);
    assert_eq!(services.screen, Screen::Notice);
    assert_eq!(
        services.notice.as_ref().map(|n| n.text.as_slice()),
        Some(b"But the spell fails.".as_slice())
    );
    assert!(services.take_zoom_change().is_none());
}

/// The real field: loading M01 (1100) learns Angel Falls (`0x200`) from overlay 17's table,
/// and a Zoom cast changes the map and position through `change_map`; the default step path
/// without a cast keeps the map and pose.
#[test]
#[cfg(not(target_arch = "wasm32"))]
fn zoom_cast_changes_the_map_and_position_and_map_load_learns_the_destination() {
    let Some(rom) = testrom::load() else {
        eprintln!("skipped: DQ9_ROM missing");
        return;
    };
    let options = crate::app::test_support::map_options("M01", (1, 1, 1, true));
    let mut app = crate::app::App::new_headless(options, Some(rom.to_vec()));
    assert_eq!(app.current.as_ref().map(|(entry, _)| entry.id), Some(1100));
    assert!(
        app.state.flags.contains(&0x200),
        "M01 (1100) sets Angel Falls's flag 0x200 on load"
    );
    assert!(
        !app.state.flags.contains(&0x201),
        "no other place is learned"
    );
    let changes = app.journal.steps.len();
    app.run_steps(1);
    assert_eq!(app.current.as_ref().map(|(entry, _)| entry.id), Some(1100));
    assert!(
        !app.journal
            .steps
            .iter()
            .skip(changes)
            .any(|(_, step)| matches!(step, dq9_core::scenario::Step::MapChange { .. })),
        "the default step path changes no map"
    );

    assert!(dq9_core::spell::learn(
        &mut app.party.members[0].record.0,
        dq9_core::spell::ZOOM_PLACE
    ));
    app.sync_services_zoom();
    assert!(app.open_field_menu());
    for _ in 0..3 {
        app.service_button(Button::Down);
    }
    app.service_button(Button::Confirm);
    assert_eq!(app.services.screen, Screen::Spells);
    app.services.cursor = app.services.spells(&app.party).len();
    app.service_button(Button::Confirm);
    assert_eq!(app.services.screen, Screen::Zoom);
    let rows = app.services.zoom_rows();
    assert_eq!(
        rows.iter()
            .map(|(name, _)| name.as_slice())
            .collect::<Vec<_>>(),
        [b"Angel Falls".as_slice()],
        "the map load learned exactly Angel Falls"
    );
    app.service_button(Button::Confirm);
    assert!(!app.services.is_open());
    assert!(
        app.services.zoom_change.is_some(),
        "the cast left a map change"
    );
    app.run_steps(1);
    assert_eq!(
        app.current.as_ref().map(|(entry, _)| entry.id),
        Some(20001),
        "the cast loaded the table's map"
    );
    let fx = |v: f32| (4096.0 * v) as i32 as f32 / 4096.0;
    let expected = glam::Vec3::new(fx(-67.27), fx(0.17), fx(-10.49));
    let position = app.hero.expect("the hero").position();
    assert!(
        (position - expected).length() < 1e-3,
        "arrived at {position:?}, expected {expected:?}"
    );
    assert!(
        app.journal.steps.iter().any(|(_, step)| matches!(
            step,
            dq9_core::scenario::Step::MapChange { to: 20001, cause, .. }
                if cause.contains("Zoom")
        )),
        "the map change went through the existing path"
    );
}

/// A field map outside the landing table learns no destination and its default path (no
/// cast) neither changes map nor pose.
#[test]
#[cfg(not(target_arch = "wasm32"))]
fn a_map_outside_the_landing_table_learns_nothing_and_the_field_path_is_unchanged() {
    let Some(rom) = testrom::load() else {
        eprintln!("skipped: DQ9_ROM missing");
        return;
    };
    let options = crate::app::test_support::map_options("F02", (1, 2, 1, true));
    let mut app = crate::app::App::new_headless(options, Some(rom.to_vec()));
    assert_eq!(app.current.as_ref().map(|(entry, _)| entry.id), Some(20002));
    for place in 0..dq9_formats::zoom::PLACE_COUNT as i32 {
        assert!(
            !app.state.flags.contains(&(0x200 + place)),
            "F02 is not in the landing table"
        );
    }
    let position = app.hero.expect("the hero").position();
    app.run_steps(1);
    assert_eq!(app.current.as_ref().map(|(entry, _)| entry.id), Some(20002));
    assert_eq!(app.hero.unwrap().position(), position);
    app.sync_services_zoom();
    assert!(app.open_field_menu());
    assert!(
        app.services.zoom_row(&app.party).is_none(),
        "without the Zoom spell bit the Spells list is the port's healing list"
    );
    assert!(app.services.zoom_rows().is_empty());
}

/// Misc. → Quest List (entry code 6): the screen lists every quest whose save nibble is not
/// state 0, in `questidtbl.bin`'s order, with its state; the completed quest's footer is its
/// completion text (`str_que`'s date lines stay unread, the log's date halfwords being
/// unknown).
#[test]
fn the_quest_list_lists_the_saved_states() {
    let Some(rom) = testrom::load() else {
        eprintln!("skipped: no ROM");
        return;
    };
    let mut services = Services::default();
    let mut party = party();
    services.open_menu(rom, &mut party).unwrap();
    // Slots 1, 2 and 3 of `questidtbl.bin` name quests 1, 3 and 4.
    let states = [(1, 2), (3, 3), (4, 1)].into_iter().collect();
    services.set_quests(&states);

    let rows = services.quest_rows();
    assert_eq!(rows.len(), 3, "only the three quests in a state are listed");
    let label = |index: usize| String::from_utf8_lossy(&rows[index].0).into_owned();
    assert!(label(0).contains("One Good Turn") && label(0).contains("[Accepted]"));
    assert!(label(1).contains("We Like to Party") && label(1).contains("[Completed]"));
    assert!(label(2).contains("Pick Me Up a Panacea") && label(2).contains("[Available]"));
    assert!(
        String::from_utf8_lossy(&rows[1].2).contains("taught you the"),
        "the completed quest's footer is its completion text"
    );

    services.cursor = MENU
        .iter()
        .position(|(_, screen)| *screen == Screen::Misc)
        .unwrap();
    let mut key = |services: &mut Services, button| {
        services.press(
            button,
            &mut party,
            &mut Random::new(1),
            &mut DayClock::new(0.0, true),
        );
    };
    key(&mut services, Button::Confirm); // Menu -> Misc.
    assert_eq!(services.screen, Screen::Misc);
    for _ in 0..misc_line::QUEST_LIST_ROW {
        key(&mut services, Button::Down);
    }
    assert_eq!(services.cursor, misc_line::QUEST_LIST_ROW);
    key(&mut services, Button::Confirm);
    assert_eq!(services.screen, Screen::QuestList);
    key(&mut services, Button::Cancel);
    assert_eq!(services.screen, Screen::Misc);
    assert_eq!(services.cursor, misc_line::QUEST_LIST_ROW);
}

/// The Quest List draws through the facility window: the selected row's highlight sits at
/// the row's geometry (`WINDOW` + margin + title row + `cursor` × `ROW`) and the screen has
/// its window and glyph quads.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn the_quest_list_draws_its_rows() {
    let Some(rom) = testrom::load() else {
        eprintln!("skipped: no ROM");
        return;
    };
    let mut services = Services::default();
    let mut party = party();
    services.open_menu(rom, &mut party).unwrap();
    services.set_quests(&[(1, 2), (3, 3), (4, 1)].into_iter().collect());
    services.screen = Screen::QuestList;
    services.cursor = 1;
    let (font, atlas) = ui(rom);
    let quads = services.quads(&atlas, &font, &party).expect("the screen");
    let y = WINDOW[1] + MARGIN[1] + 20 + ROW - 2;
    assert!(
        quads.iter().any(|quad| quad.color == crate::talk::SELECTED
            && quad.dst == [10.0, y as f32, 236.0, (ROW - 2) as f32]),
        "the second row is highlighted"
    );
    assert!(quads.len() > 20, "the window and the texts have quads");
}

/// Battle Records reads the save's counters through `str_jr` and the Defeated Monster List the
/// ROM's `mon_list`/`mons_info2`/`enchab` tables; the flow reaches a detail page and back.
#[test]
fn battle_records_and_bestiary_show_the_save_and_rom_values() {
    let Some(rom) = testrom::load() else {
        eprintln!("skipped: no ROM");
        return;
    };
    let mut services = Services::default();
    let mut party = party();
    services.open_menu(rom, &mut party).unwrap();
    let records = dq9_core::records::Records {
        play_time: (12, 34, 56),
        battle_victories: 1234,
        quests_completed: 7,
        grottoes_completed: 2,
        accolades_earned: 5,
        guests_canvassed: 3,
        alchenomicon_found: 10,
        monsters_defeated: 100,
        item_list_found: 20,
        wardrobe_found: 30,
        alchemy_performed: 9,
        ..Default::default()
    };
    let mut bestiary = dq9_core::records::Bestiary::default();
    assert!(bestiary.record_battle(1, 12, true, Some((1, 2))));
    services.set_records(&records, &bestiary);

    let records_rows = services.records_rows();
    let text = |row: &(Vec<u8>, bool)| String::from_utf8_lossy(&row.0).into_owned();
    assert!(text(&records_rows[0]).contains("Play Time: 12:34"));
    let labels: Vec<String> = records_rows.iter().map(text).collect();
    assert!(
        labels.iter().any(|label| label.contains("1234")),
        "{labels:?}"
    );
    assert!(
        labels
            .iter()
            .any(|label| label.contains("100%") || label.contains("32%")),
        "{labels:?}"
    );
    assert_eq!(labels.last().unwrap(), "Defeated Monster List");

    let rows = services.bestiary_rows();
    assert_eq!(rows.len(), 307);
    assert!(rows[0].1, "entry 1 was defeated in the save");
    assert_ne!(rows[0].0, b"?????????");
    assert!(!rows[1].1, "entry 2 is unknown");
    assert_eq!(rows[1].0, b"?????????");

    services.cursor = MENU
        .iter()
        .position(|(_, screen)| *screen == Screen::Records)
        .unwrap();
    let mut key = |services: &mut Services, button| {
        services.press(
            button,
            &mut party,
            &mut Random::new(1),
            &mut DayClock::new(0.0, true),
        );
    };
    key(&mut services, Button::Confirm);
    assert_eq!(services.screen, Screen::Records);
    services.cursor = services.records_bestiary_row();
    key(&mut services, Button::Confirm);
    assert_eq!(services.screen, Screen::Bestiary);
    key(&mut services, Button::Confirm);
    assert_eq!(services.screen, Screen::BestiaryDetail);
    let detail: Vec<String> = services
        .bestiary_detail_rows()
        .iter()
        .map(|(label, _)| String::from_utf8_lossy(label).into_owned())
        .collect();
    assert!(detail[0].starts_with("No. 001"), "{detail:?}");
    assert!(detail.iter().any(|row| row == "Defeated: 12"), "{detail:?}");
    assert!(
        detail
            .iter()
            .any(|row| row.contains("x1") && row.contains("x2"))
    );
    assert!(detail.iter().any(|row| row.starts_with("Habitat: ")));
    assert!(!services.bestiary_description().is_empty());
    key(&mut services, Button::Cancel);
    assert_eq!(services.screen, Screen::Bestiary);
    assert_eq!(services.cursor, 0);
    key(&mut services, Button::Cancel);
    assert_eq!(services.screen, Screen::Records);
    assert_eq!(services.cursor, services.records_bestiary_row());
}

/// With the demo cartridge (`DQ9_SAVE`), Battle Records reads its counters and the Defeated
/// Monster List its `Monsters` block: 98:32 play time and the save's own known entries.
#[test]
fn battle_records_show_the_demo_save_counters() {
    let (Some(rom), Some(path)) = (testrom::load(), std::env::var_os("DQ9_SAVE")) else {
        eprintln!("skipped: no ROM or DQ9_SAVE");
        return;
    };
    let bytes = std::fs::read(path).expect("reading DQ9_SAVE");
    let save = dq9_formats::save::Save::parse(&bytes).expect("parsing the demo save");
    let slot = save
        .slot(save.resume_slot().expect("a resume slot"))
        .expect("slot");
    let records = dq9_core::records::Records::from_slot(&slot);
    let bestiary = dq9_core::records::Bestiary::from_slot(&slot);
    let mut services = Services::default();
    let mut party = party();
    services.open_menu(rom, &mut party).unwrap();
    services.set_records(&records, &bestiary);
    let rows: Vec<String> = services
        .records_rows()
        .iter()
        .map(|(label, _)| String::from_utf8_lossy(label).into_owned())
        .collect();
    assert_eq!(records.play_time, (98, 32, 44));
    assert!(rows.iter().any(|row| row.contains("98:32")), "{rows:?}");
    let bestiary_rows = services.bestiary_rows();
    let known = bestiary_rows.iter().filter(|(_, enabled)| *enabled).count();
    assert_eq!(known, bestiary.known_count());
    assert!(known > 0, "the demo save has defeated monsters");
}

/// The Krak Pot (`<RENKIN>`): the Alchenomicon lists the 448 recipes, a recipe's detail
/// shows its ingredient counts, a craft consumes the ingredients and adds the result, and a
/// second craft without ingredients refuses with the bag unchanged.
#[test]
fn the_krak_pot_lists_the_recipes_and_crafts() {
    let Some(rom) = testrom::load() else {
        eprintln!("skipped: no ROM");
        return;
    };
    let mut services = Services::default();
    let mut party = party();
    assert!(party.bag.add_copies(0x4e25, 1));
    assert!(party.bag.add_copies(0x4652, 1));
    assert!(party.bag.add_copies(0x3070, 1));
    let mut clock = DayClock::new(0.0, true);
    let mut rng = Random::new(1);
    services
        .open(ServiceTag::Alchemy, rom, &mut party, &clock)
        .unwrap();
    assert_eq!(services.screen, Screen::Alchemy);
    let rows = services.alchemy_rows();
    assert_eq!(rows.len(), 448, "the book lists the 448 normal recipes");
    let index = services
        .alchemy_data
        .as_ref()
        .unwrap()
        .order
        .iter()
        .position(|&number| number == 1)
        .expect("recipe 1 is listed");
    services.alchemy_view.as_mut().unwrap().cursor = index;
    services.press(Button::Confirm, &mut party, &mut rng, &mut clock);
    let detail = services.alchemy_detail_rows(&party, 1);
    assert_eq!(detail.len(), 4, "the result and three ingredients");
    assert!(detail[0].0.starts_with(b"Result: x1 "));
    assert!(detail[1..].iter().all(|(label, enabled)| {
        *enabled && String::from_utf8_lossy(label).contains("(have 1)")
    }));
    services.press(Button::Confirm, &mut party, &mut rng, &mut clock);
    assert_eq!(party.bag.count(0x4e20), 1, "the warrior's sword was added");
    assert_eq!(party.bag.count(0x4e25), 0);
    assert_eq!(services.records.alchemy_performed, 1);
    assert_eq!(services.records.alchenomicon_found, 1);
    assert!(services.alchemy.progress(1).made);
    assert!(services.alchemy.progress(1).discovered);
    let (alchemy, records) = services.take_progress().expect("the craft moved progress");
    assert!(alchemy.progress(1).made);
    assert_eq!(records.alchemy_performed, 1);

    // A second craft finds the bag without the ingredients and changes nothing.
    let bag_before = party.bag.clone();
    services.press(Button::Confirm, &mut party, &mut rng, &mut clock);
    assert_eq!(party.bag, bag_before);
    let message = services.alchemy_view.as_ref().unwrap().message.clone();
    assert!(
        String::from_utf8_lossy(&message).contains("Not enough"),
        "{}",
        String::from_utf8_lossy(&message)
    );
    services.press(Button::Cancel, &mut party, &mut rng, &mut clock);
    assert_eq!(services.screen, Screen::Alchemy);
    services.press(Button::Cancel, &mut party, &mut rng, &mut clock);
    assert!(!services.is_open());
}

/// The Starflight conductors' list reads the ROM's words and table: the offered stops come
/// from trigger action 215, the first row rides to the table's map/position, and a stop the
/// train already stands at asks line 101 before moving to its own place.
#[test]
#[cfg(not(target_arch = "wasm32"))]
fn starflight_list_uses_the_rom_rows_and_leaves_the_travel() {
    use super::starflight::World;
    use dq9_core::starflight::{Gates, Mode, StationCall, Stop};

    let Some(rom) = testrom::load() else {
        eprintln!("skipped: DQ9_ROM missing");
        return;
    };
    let mut party = party();
    let mut services = Services::default();
    let mut rng = Random::new(1);
    let mut clock = DayClock::new(0.0, true);
    let call = StationCall {
        mode: Mode::Stella,
        stops: vec![Stop::Observatory, Stop::AlltradesAbbey],
    };
    services.set_starflight_world(World {
        current: Some(Stop::AlltradesAbbey),
        story: (6, 1, 1),
        gates: Gates::default(),
    });
    services
        .open_starflight(rom, call.clone())
        .expect("the conductor table and words load");
    assert_eq!(services.screen, Screen::Starflight);
    let rows = services.starflight_rows();
    assert_eq!(
        rows.iter().map(Vec::as_slice).collect::<Vec<_>>(),
        [
            b"The Observatory".as_slice(),
            b"Alltrades Abbey".as_slice(),
            b"Cancel".as_slice()
        ]
    );
    assert!(
        String::from_utf8_lossy(&services.starflight_title()).contains("Stella"),
        "line 100 names the conductress"
    );
    services.press(Button::Cancel, &mut party, &mut rng, &mut clock);
    assert!(!services.is_open(), "X closes the list");

    services.set_starflight_world(World {
        current: Some(Stop::AlltradesAbbey),
        story: (6, 1, 1),
        gates: Gates::default(),
    });
    services.open_starflight(rom, call.clone()).unwrap();
    services.cursor = 0;
    services.press(Button::Confirm, &mut party, &mut rng, &mut clock);
    assert!(
        !services.is_open(),
        "another stop leaves for the map change"
    );
    let pending = services.take_starflight_travel().expect("a pending ride");
    assert_eq!(pending.stop, Stop::Observatory);
    assert_eq!(pending.arrival.map, 4504);
    assert_eq!(pending.arrival.position, [-0xd000, 0x4333, -0xd000]);
    assert_eq!(pending.leaving, Some(29515));
    assert_eq!(pending.arrival_scene, Some(29507));
    assert!(pending.ride);

    // Same stop: line 101 asks; Yes shows line 102 and then leaves the same-stop travel.
    services.set_starflight_world(World {
        current: Some(Stop::Observatory),
        story: (6, 1, 1),
        gates: Gates::default(),
    });
    services.open_starflight(rom, call).unwrap();
    services.cursor = 0;
    services.press(Button::Confirm, &mut party, &mut rng, &mut clock);
    assert_eq!(services.screen, Screen::Notice);
    assert!(
        String::from_utf8_lossy(&services.notice.as_ref().unwrap().text).contains("already"),
        "line 101 is the same-stop question"
    );
    services.press(Button::Confirm, &mut party, &mut rng, &mut clock);
    assert_eq!(services.screen, Screen::Notice);
    assert!(
        String::from_utf8_lossy(&services.notice.as_ref().unwrap().text).contains("All change"),
        "line 102 is the same-stop yes"
    );
    services.press(Button::Confirm, &mut party, &mut rng, &mut clock);
    let pending = services
        .take_starflight_travel()
        .expect("the same-stop travel");
    assert_eq!(pending.stop, Stop::Observatory);
    assert_eq!(pending.arrival.map, 4504);
    assert!(!pending.ride);
    assert_eq!(pending.leaving, None);
}

/// A headless app on S14M01: the service's pending travel changes the map and position once
/// through the existing map change path, and sets the stop global for condition 0x5f.
#[test]
#[cfg(not(target_arch = "wasm32"))]
fn starflight_travel_changes_the_map_and_position() {
    use dq9_core::starflight::{Mode, StationCall, Stop};

    let Some(rom) = testrom::load() else {
        eprintln!("skipped: DQ9_ROM missing");
        return;
    };
    let options = crate::app::test_support::map_options("S14M01", (6, 1, 1, true));
    let mut app = crate::app::App::new_headless(options, Some(rom.to_vec()));
    assert_eq!(app.current.as_ref().map(|(entry, _)| entry.id), Some(6401));
    dq9_core::starflight::set_stop(&mut app.state, Some(Stop::AlltradesAbbey));
    app.sync_services_starflight();
    app.services
        .open_starflight(
            rom,
            StationCall {
                mode: Mode::Stella,
                stops: vec![Stop::Observatory, Stop::AlltradesAbbey],
            },
        )
        .expect("the list opens");
    app.service_button(Button::Confirm);
    assert!(!app.services.is_open());
    app.run_steps(1);
    assert_eq!(app.current.as_ref().map(|(entry, _)| entry.id), Some(4504));
    assert_eq!(
        dq9_core::starflight::current_stop(&app.state),
        Some(Stop::Observatory)
    );
    let position = app.hero.expect("the hero").position();
    let expected = glam::Vec3::new(-13.0, 0x4333 as f32 / 4096.0, -13.0);
    assert!(
        (position - expected).length() < 0.05,
        "arrived at {position:?}, expected {expected:?}"
    );
    assert!(
        app.journal
            .steps
            .iter()
            .any(|(_, step)| matches!(step, dq9_core::scenario::Step::MapChange { to: 4504, .. }))
    );
}

/// The station hook: facing Stella on S14M01 at story 6.1, the action key opens the ROM's
/// conductors' list through trigger action 215 instead of a conversation.
#[test]
#[cfg(not(target_arch = "wasm32"))]
fn the_station_talk_trigger_opens_the_list() {
    use dq9_core::starflight::Stop;

    let Some(rom) = testrom::load() else {
        eprintln!("skipped: DQ9_ROM missing");
        return;
    };
    let options = crate::app::test_support::map_options("S14M01", (6, 1, 1, true));
    let mut app = crate::app::App::new_headless(options, Some(rom.to_vec()));
    assert_eq!(app.current.as_ref().map(|(entry, _)| entry.id), Some(6401));
    dq9_core::starflight::set_stop(&mut app.state, Some(Stop::AlltradesAbbey));
    app.sync_services_starflight();
    // Stella stands at (3.54, 0.6, -3.49); stand in front of her facing -z (yaw 0).
    app.hero = Some(dq9_core::Hero::at(glam::Vec3::new(3.54, 0.6, -2.2), 0.0));
    app.talk.press(Button::Confirm);
    app.run_steps(1);
    assert_eq!(
        app.services.screen,
        Screen::Starflight,
        "action 215 opened the conductors' list"
    );
    let rows = app.services.starflight_rows();
    assert_eq!(
        rows.iter().map(Vec::as_slice).collect::<Vec<_>>(),
        [
            b"The Observatory".as_slice(),
            b"Alltrades Abbey".as_slice(),
            b"Cancel".as_slice()
        ]
    );
}
