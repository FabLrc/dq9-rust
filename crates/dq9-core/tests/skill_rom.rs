//! The skill-point rules against the real `skilltable.bin`, the ARM9 and a DS save; skipped
//! without the ROM. The save test needs `DQ9_SAVE` (the demo cartridge's normal save) and is
//! skipped without it. `docs/re/battle-data.md`, "What a member has learned" and "Spending
//! skill points".

use dq9_core::skillup::{self, PANELS_PER_TREE, TREES};
use dq9_core::state::GameState;
use dq9_formats::battle::skill::SkillTable;
use dq9_formats::save::{SKILL_TREE_MAX, Save};
use nds_rom::Rom;

fn table(rom: &Rom) -> SkillTable {
    SkillTable::parse(rom.file_by_path("data/prm/skilltable.bin").unwrap()).unwrap()
}

/// The walk's assumptions hold on the cartridge's table: 26 groups of eleven in file order, one
/// tree per group (numbered 1 to 26 once each, not in order), costs ascending to 100 on the tenth and 0 on the eleventh,
/// and the record outside every tree last. Ids are not file positions inside a group.
#[test]
fn the_table_has_the_shape_the_walk_reads() {
    let Some(bytes) = testrom::load() else { return };
    let rom = Rom::parse(bytes).unwrap();
    let table = table(&rom);
    assert_eq!(table.panels.len(), TREES * PANELS_PER_TREE + 1);
    let mut blocks = Vec::new();
    let mut trees = Vec::new();
    for (g, group) in table.panels.chunks(PANELS_PER_TREE).take(TREES).enumerate() {
        assert_eq!(group.len(), PANELS_PER_TREE);
        // The groups are not in tree order: the walk reads each group's tree from its first
        // record.
        let tree = group[0].tree;
        assert!(
            group.iter().all(|p| p.tree == tree),
            "group {g} is tree {tree}"
        );
        trees.push(tree);
        assert!(
            group[..10].windows(2).all(|w| w[0].cost < w[1].cost),
            "tree {tree}: costs ascend strictly"
        );
        assert_eq!(
            group[9].cost, SKILL_TREE_MAX,
            "tree {tree}: the tenth costs 100"
        );
        assert_eq!(group[10].cost, 0, "tree {tree}: the eleventh costs 0");
        // A group's ids are one block of eleven consecutive ids, in some order, and the blocks
        // are not in tree order (tree 4's is 55..=65): the walk sets bits by the record's id.
        let mut places: Vec<u16> = group.iter().map(|p| p.place).collect();
        places.sort_unstable();
        assert_eq!(places[10] - places[0], 10, "tree {tree}: consecutive ids");
        assert_eq!(places[0] % 11, 0, "tree {tree}: a block of eleven");
        blocks.push(places[0] / 11);
        // Value 7 is the record's file position.
        assert!(
            group
                .iter()
                .enumerate()
                .all(|(i, p)| usize::from(p.order) == g * 11 + i),
            "tree {tree}: value 7 is the file position"
        );
    }
    trees.sort_unstable();
    assert_eq!(
        trees,
        (1..=TREES as u8).collect::<Vec<_>>(),
        "each tree once"
    );
    blocks.sort_unstable();
    assert_eq!(
        blocks,
        (0..TREES as u16).collect::<Vec<_>>(),
        "each block once"
    );
    let last = table.panels.last().unwrap();
    assert_eq!((last.place, last.tree), (286, 0));
}

/// `func_020dd11c`'s table: 5 trees per vocation 1 to 12, all in 1..=26, the fifth slot the
/// vocation's own tree (15 to 26, one each), vocation 0 none.
#[test]
fn every_vocation_lists_five_trees() {
    let Some(bytes) = testrom::load() else { return };
    let rom = Rom::parse(bytes).unwrap();
    let arm9 = rom.arm9().unwrap();
    let trees = skillup::vocation_trees(&arm9.data, arm9.load_addr).unwrap();
    assert_eq!(trees[0], [0; 5]);
    let mut own = Vec::new();
    for (v, row) in trees.iter().enumerate().skip(1) {
        assert!(
            row.iter().all(|t| (1..=26).contains(t)),
            "vocation {v}: {row:?}"
        );
        let mut sorted = *row;
        sorted.sort_unstable();
        assert!(
            sorted.windows(2).all(|w| w[0] != w[1]),
            "vocation {v}: five distinct trees"
        );
        own.push(row[4]);
    }
    own.sort_unstable();
    assert_eq!(own, (15..=26).collect::<Vec<u8>>());
    assert_eq!(trees[6], [1, 5, 8, 13, 20], "the Minstrel");
}

/// Spending the whole pool, tree by tree, on the real table learns exactly the ten reachable
/// panels of each tree and never the eleventh, and the walk over the totals agrees.
#[test]
fn spending_on_the_real_table_learns_ten_panels_a_tree() {
    let Some(bytes) = testrom::load() else { return };
    let rom = Rom::parse(bytes).unwrap();
    let table = table(&rom);
    let mut member = dq9_core::party::Character::hero();
    member.skill_points = 2_700;
    for tree in 1..=TREES as u8 {
        let spend = skillup::invest(&mut member, &table, tree, 100).unwrap();
        assert_eq!(spend.unlocked.len(), 10, "tree {tree}");
        assert_eq!(
            skillup::invest(&mut member, &table, tree, 1),
            Err(skillup::Refusal::TreeFull)
        );
    }
    assert_eq!(member.skill_points, 100);
    let learned = (0..287u16).filter(|&p| member.has_skill_panel(p)).count();
    assert_eq!(learned, 260);
    assert_eq!(skillup::owned(&table, &member.skill_trees).len(), 260);
    assert!(
        table
            .panels
            .chunks(11)
            .take(26)
            .all(|g| !member.has_skill_panel(g[10].place))
    );
}

/// The demo save's four members: every panel the walk owns from `+0xF6` is learned in `+0x11A`;
/// the panels learned beyond it are the ones granted outside the walk (listed on stderr).
#[test]
fn the_demo_save_tree_points_reproduce_the_learned_panels() {
    let Some(rom_bytes) = testrom::load() else {
        return;
    };
    let Some(save_bytes) = std::env::var_os("DQ9_SAVE").map(|p| std::fs::read(p).unwrap()) else {
        eprintln!("skipped: no DQ9_SAVE");
        return;
    };
    let table = table(&Rom::parse(rom_bytes).unwrap());
    let save = Save::parse(&save_bytes).unwrap();
    let state = GameState::from_save(&save).unwrap();
    for (i, member) in state.party.members.iter().enumerate() {
        let owned = skillup::owned(&table, &member.skill_trees);
        let learned: Vec<u16> = (0..287).filter(|&p| member.has_skill_panel(p)).collect();
        let missing: Vec<u16> = owned
            .iter()
            .copied()
            .filter(|p| !learned.contains(p))
            .collect();
        let extras: Vec<u16> = learned
            .iter()
            .copied()
            .filter(|p| !owned.contains(p))
            .collect();
        eprintln!(
            "member {i}: entry0 {} trees {:?} owned {} learned {} extras {extras:?} pool {}",
            member.skill_trees[0],
            &member.skill_trees[1..],
            owned.len(),
            learned.len(),
            member.skill_points
        );
        assert!(
            missing.is_empty(),
            "member {i}: owned but not learned {missing:?}"
        );
        // The walk run again finds nothing: the bits are already the walk's.
        let mut again = member.clone();
        assert!(skillup::learn_owned(&mut again, &table).is_empty());
    }
}
