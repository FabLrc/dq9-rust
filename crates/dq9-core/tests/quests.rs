//! Quest and accolade invariants on the real game data; skipped when the ROM is absent.

use dq9_core::quest::{self, QuestState};
use dq9_formats::Gpc2;
use dq9_formats::quest::{AccoladeTable, QuestCancels, QuestOffers, QuestOrder, QuestTable};
use dq9_formats::save::{Block, FILE_SIZE, Save};
use nds_rom::Rom;

/// The three quest files and the two language tables parse and agree: 185 quests with ids
/// 0 to 184, 185 ordered slots, 203 offer records, 203 cancel records and 444 accolades.
#[test]
fn the_quest_and_accolade_tables_match_the_rom() {
    let Some(bytes) = testrom::load() else { return };
    let rom = Rom::parse(bytes).unwrap();

    let archive = Gpc2::parse(rom.file_by_path("data/scenario/questmsg.gp2").unwrap()).unwrap();
    let member = archive
        .member(archive.find("questmsg_en.bin").unwrap())
        .unwrap();
    let table = QuestTable::parse(&member).expect("questmsg_en.bin");
    assert_eq!(table.quests.len(), 185);
    let mut ids: Vec<_> = table.quests.iter().map(|quest| quest.id).collect();
    ids.sort_unstable();
    assert_eq!(
        ids,
        (0..185).collect::<Vec<_>>(),
        "the 18 records whose id is 0xff are placeholders, not quests"
    );
    let first = table.quest(1).expect("quest 1");
    assert_eq!(first.title(), Some(&b"One Good Turn"[..]));
    assert!(
        first
            .description()
            .is_some_and(|text| text.windows(9).any(|w| w == b"tangleweb"))
    );
    assert!(
        first
            .completion()
            .is_some_and(|text| text.windows(9).any(|w| w == b"tangleweb"))
    );

    let order = QuestOrder::parse(rom.file_by_path("data/scenario/questidtbl.bin").unwrap())
        .expect("questidtbl.bin");
    let listed: Vec<_> = order.listed().collect();
    assert_eq!(listed.len(), 185);
    assert_eq!(&listed[..4], &[(0, 0), (1, 1), (2, 3), (3, 4)]);
    assert_eq!(listed.last().map(|(slot, _)| *slot), Some(184));

    let offers = QuestOffers::parse(rom.file_by_path("data/scenario/questorder3.bin").unwrap())
        .expect("questorder3.bin");
    assert_eq!(offers.offers.len(), 203);
    let offer = offers.offer(1).expect("quest 1's offer");
    assert_eq!(offer.progress(), (2, 7));
    assert_eq!(offer.prerequisite, None);
    let offer = offers.offer(20).expect("quest 20's offer");
    assert_eq!(offer.prerequisite, Some(14));

    let cancels = QuestCancels::parse(rom.file_by_path("data/scenario/questcancel.bin").unwrap())
        .expect("questcancel.bin");
    assert_eq!(cancels.quests.len(), 203);
    assert_eq!(
        cancels.quest(2).expect("quest 2's cancel").items,
        [22175],
        "the item word's low half"
    );

    let archive = Gpc2::parse(rom.file_by_path("data/bin/ttlname.gp2").unwrap()).unwrap();
    let member = archive
        .member(archive.find("ttlname_en.bin").unwrap())
        .unwrap();
    let accolades = AccoladeTable::parse(&member).expect("ttlname_en.bin");
    assert_eq!(accolades.accolades.len(), 444);
    let first = accolades.accolade(2).expect("accolade 2");
    assert_eq!(first.male, Some(&b"Celestial Sentinel"[..]));
    assert_eq!(first.female, Some(&b"Celestial Sentinel"[..]));
    let last = accolades.accolade(0x1c6).expect("accolade 454");
    assert_eq!(last.male, Some(&b"Storied Saviour"[..]));
    assert!(
        accolades
            .accolades
            .iter()
            .all(|a| usize::from(a.id) < dq9_formats::quest::ACCOLADE_BITS)
    );
}

/// The rules on the real tables: quest 1 is offered, accepted and completed; its completion
/// text is the quest file's last non-empty slot (the reward line the list shows), and a
/// cancel gives back the cancel table's item list.
#[test]
fn a_quest_transition_reads_the_real_tables() {
    let Some(bytes) = testrom::load() else { return };
    let rom = Rom::parse(bytes).unwrap();
    let archive = Gpc2::parse(rom.file_by_path("data/scenario/questmsg.gp2").unwrap()).unwrap();
    let member = archive
        .member(archive.find("questmsg_en.bin").unwrap())
        .unwrap();
    let table = QuestTable::parse(&member).unwrap();
    let offers =
        QuestOffers::parse(rom.file_by_path("data/scenario/questorder3.bin").unwrap()).unwrap();

    let mut states = std::collections::BTreeMap::new();
    let mut log = Vec::new();
    let offer = offers.offer(1).unwrap();
    assert!(quest::offerable(&states, offer, 2, 7));
    assert!(!quest::offerable(&states, offer, 2, 6));
    assert!(quest::offer(&mut states, 1).unwrap());
    let entry = quest::accept(&mut states, &mut log, 1).expect("quest 1 is available");
    assert_eq!(entry.word & 0x1ff, 1);
    assert_eq!(entry.word & quest::ACCEPTED_BIT, quest::ACCEPTED_BIT);
    assert_eq!(quest::state(&states, 1), QuestState::Accepted);
    let removed = quest::complete(&mut states, &mut log, 1).unwrap();
    assert!(removed.is_some());
    assert_eq!(quest::state(&states, 1), QuestState::Completed);
    let completion = table.quest(1).unwrap().completion().unwrap();
    assert!(
        completion.windows(9).any(|w| w == b"tangleweb"),
        "the reward line: {}",
        String::from_utf8_lossy(completion)
    );

    let cancels =
        QuestCancels::parse(rom.file_by_path("data/scenario/questcancel.bin").unwrap()).unwrap();
    let cancel = cancels.quest(2).unwrap();
    assert_eq!(cancel.items, [22175]);
}

/// The quest log and the accolades block are opaque to the writer: a load/write round trip
/// keeps every byte of `QuestLog`, `QuestTimers` and `Accolades`.
#[test]
fn a_save_round_trip_keeps_the_quest_and_accolade_bytes() {
    let mut data = vec![0u8; FILE_SIZE];
    data[..15].copy_from_slice(b"DRAGON QUEST IX");
    // Plant non-zero patterns in the three blocks (slot 0 is at file offset 0).
    for block in [Block::QuestLog, Block::QuestTimers, Block::Accolades] {
        let start = block.start();
        for (index, byte) in data[start..start + block.len()].iter_mut().enumerate() {
            *byte = (index as u8)
                .wrapping_mul(31)
                .wrapping_add(block.start() as u8);
        }
    }
    let save = Save::parse(&data).expect("the synthetic container");
    let state = dq9_core::state::GameState::from_slot(&save.slot(0).unwrap()).expect("the state");
    let mut save = Save::parse(&data).expect("the synthetic container");
    state
        .write_into(&mut save.slot_mut(0).unwrap())
        .expect("the write");
    let slot = save.slot(0).unwrap();
    for block in [Block::QuestLog, Block::QuestTimers, Block::Accolades] {
        let start = block.start();
        assert_eq!(
            slot.block(block),
            &data[start..start + block.len()],
            "{block:?} changed"
        );
    }
}
