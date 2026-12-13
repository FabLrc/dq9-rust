//! Spending skill points: the ownership walk that turns a tree's invested points into learned
//! panels, and the rule the allocation screen applies when points are added to a tree.
//! `docs/re/battle-data.md`, "What a member has learned" and "Spending skill points".
//!
//! port: 0x0209a688
//!
//! The walk is `func_0209a678` (EU `0x0209a688`): for each of the 26 groups of eleven records
//! of `skilltable.bin` it reads the points invested in the group's tree (the live `+0x464`
//! array, the save record's `+0xF6`), takes every record whose cost is at most those points
//! and sets the panel's bit in the learned array (`live+0x8EC`, record `+0x11A`) unless it is
//! set already, returning the panels it newly set. The allocation screen is overlay 13
//! (`ov_013::021847c4` and its states): it adds points to one of the member's five trees one at
//! a time, up to 100 on a tree and up to the free pool, and `ov_013::02184c8c` writes the pool
//! and the five tree totals back. The walk then runs from the caller (`ov_002::02168354`,
//! `ov_023`'s level-up window).

use dq9_formats::battle::skill::SkillTable;
use dq9_formats::level::VOCATION_COUNT;
use dq9_formats::save::{SKILL_TREE_COUNT, SKILL_TREE_MAX};

use crate::party::Character;

/// Trees in `skilltable.bin`, numbered 1 to 26 (`func_0209a678`'s `0x1a` groups).
pub const TREES: usize = 26;
/// Records per tree: ten that can be reached and the eleventh, cost 0, which cannot (the walk
/// stops at the hundred-point record).
pub const PANELS_PER_TREE: usize = 11;
/// Trees a vocation lists (`func_020dd11c`: five slots per vocation).
pub const VOCATION_TREE_SLOTS: usize = 5;
/// The literal word inside `func_020dd11c` (`0x020dd12c`) that holds the table's address
/// (`iRam020dd160`): `table[vocation * 5 + slot]` is the tree number of that slot.
pub const VOCATION_TREES_LITERAL: u32 = 0x020d_d160;

/// A panel a spend newly gave the member.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unlocked {
    /// The panel's id.
    pub panel: u16,
    /// The action it teaches, 0 for none (the Abilities list offers it when non-zero).
    pub action: u16,
}

/// What a spend changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spend {
    pub tree: u8,
    /// The points moved from the pool to the tree.
    pub points: u16,
    /// The tree's total afterwards.
    pub total: u8,
    /// The panels newly learned, in the walk's order.
    pub unlocked: Vec<Unlocked>,
}

/// Why a spend was refused; nothing changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// Zero points.
    NoPoints,
    /// Tree 0 or past 26, or a tree `skilltable.bin` has no panel for.
    InvalidTree,
    /// More points than the free pool (`ov_013::021864f0`'s state 1 stops adding at an empty
    /// pool).
    PoolShort,
    /// The tree would pass [`SKILL_TREE_MAX`].
    TreeFull,
}

/// The panels the invested `trees` points own, in table order: for each group of eleven the
/// leading records whose cost is below the points, plus the one whose cost equals them
/// (`func_0209a678`). `trees` is indexed by tree number, as the save's `+0xF6` array.
///
/// The original keeps scanning past a group when the points exceed every cost; its screen caps a
/// tree at 100 and the tenth record costs 100, so that never happens and the scan here stays in
/// the group.
pub fn owned(table: &SkillTable, trees: &[u8]) -> Vec<u16> {
    let mut panels = Vec::new();
    for group in table.panels.chunks(PANELS_PER_TREE).take(TREES) {
        let Some(first) = group.first() else { break };
        let points = trees.get(usize::from(first.tree)).copied().unwrap_or(0);
        let mut n = group.iter().take_while(|p| p.cost < points).count();
        if group.get(n).is_some_and(|p| p.cost == points) {
            n += 1;
        }
        panels.extend(group[..n].iter().map(|p| p.place));
    }
    panels
}

/// `func_0209a678`: sets the bit of every owned panel the member has not got and returns those,
/// with their actions.
pub fn learn_owned(member: &mut Character, table: &SkillTable) -> Vec<Unlocked> {
    let mut unlocked = Vec::new();
    for place in owned(table, &member.skill_trees) {
        if member.learn_skill_panel(place) {
            let action = table.at(place).map_or(0, |panel| panel.action);
            unlocked.push(Unlocked {
                panel: place,
                action,
            });
        }
    }
    unlocked
}

/// The cost of the next panel a tree has not reached with `points`: the first record of the tree
/// whose cost is above them, `None` once the tenth (cost 100) is owned.
pub fn next_cost(table: &SkillTable, tree: u8, points: u8) -> Option<u8> {
    table
        .panels
        .iter()
        .filter(|p| p.tree == tree && p.cost > points)
        .map(|p| p.cost)
        .min()
}

/// Adds `points` from the member's pool to `tree` and learns the panels that now belong to it.
///
/// The allocation screen adds them one at a time and commits the totals (`ov_013::02184c8c`:
/// pool and tree bytes); a leap of several points is the same total. Which trees a member may
/// pick (the vocation's five) is the screen's choice, [`vocation_trees`].
///
/// # Errors
/// [`Refusal`]; the member is unchanged.
pub fn invest(
    member: &mut Character,
    table: &SkillTable,
    tree: u8,
    points: u16,
) -> Result<Spend, Refusal> {
    if points == 0 {
        return Err(Refusal::NoPoints);
    }
    let index = usize::from(tree);
    if index == 0 || index > TREES || !table.panels.iter().any(|p| p.tree == tree) {
        return Err(Refusal::InvalidTree);
    }
    if points > member.skill_points {
        return Err(Refusal::PoolShort);
    }
    let total = u16::from(member.skill_trees[index]) + points;
    if total > u16::from(SKILL_TREE_MAX) {
        return Err(Refusal::TreeFull);
    }
    member.skill_trees[index] = total as u8;
    member.skill_points -= points;
    Ok(Spend {
        tree,
        points,
        total: total as u8,
        unlocked: learn_owned(member, table),
    })
}

/// The five trees each vocation lists, read from the ARM9 (`func_020dd11c`): `table[v][slot]`
/// is a tree number, 1 to 26; vocation 0 has none. `arm9` is the decompressed ARM9 image loaded
/// at `load_addr`. `None` when either read falls outside it.
pub fn vocation_trees(
    arm9: &[u8],
    load_addr: u32,
) -> Option<[[u8; VOCATION_TREE_SLOTS]; VOCATION_COUNT]> {
    let read = |address: u32, len: usize| {
        let at = usize::try_from(address.checked_sub(load_addr)?).ok()?;
        arm9.get(at..at.checked_add(len)?)
    };
    let pointer = u32::from_le_bytes(read(VOCATION_TREES_LITERAL, 4)?.try_into().ok()?);
    let bytes = read(pointer, VOCATION_COUNT * VOCATION_TREE_SLOTS)?;
    let mut table = [[0u8; VOCATION_TREE_SLOTS]; VOCATION_COUNT];
    for (row, chunk) in table.iter_mut().zip(bytes.chunks(VOCATION_TREE_SLOTS)) {
        row.copy_from_slice(chunk);
    }
    Some(table)
}

// The member's tree array is indexed by tree number: entry 0, then the 26 trees.
const _: () = assert!(SKILL_TREE_COUNT == TREES + 1);

#[cfg(test)]
mod tests {
    use super::*;
    use dq9_formats::battle::skill::Panel;

    /// Costs of one tree in the table's shape: ten reachable panels, the last at 100, and the
    /// eleventh at 0.
    const COSTS: [u8; PANELS_PER_TREE] = [1, 3, 4, 10, 20, 35, 50, 70, 85, 100, 0];

    /// 26 trees of eleven panels, ids in file order, every panel an ability whose action is
    /// `1000 + id`, and the one record outside every tree.
    fn table() -> SkillTable {
        let mut panels = Vec::new();
        for tree in 1..=TREES as u8 {
            for (i, cost) in COSTS.into_iter().enumerate() {
                let place = u16::from(tree - 1) * 11 + i as u16;
                panels.push(Panel {
                    place,
                    tree,
                    cost,
                    action: 1000 + place,
                    effect: 1,
                    amount: 0,
                    field_action: 0,
                    order: place,
                    message: 1,
                });
            }
        }
        panels.push(Panel {
            place: 286,
            tree: 0,
            cost: 0,
            action: 168,
            effect: 1,
            amount: 0,
            field_action: 0,
            order: 286,
            message: 0,
        });
        SkillTable { panels }
    }

    fn member(points: u16) -> Character {
        let mut member = Character::hero();
        member.skill_points = points;
        member
    }

    fn ids(spend: &Spend) -> Vec<u16> {
        spend.unlocked.iter().map(|u| u.panel).collect()
    }

    #[test]
    fn a_cost_equal_to_the_points_is_owned_and_the_next_is_not() {
        let table = table();
        let mut trees = [0u8; SKILL_TREE_COUNT];
        trees[2] = 4; // tree 2: panels 11.. cost 1, 3, 4, 10
        assert_eq!(owned(&table, &trees), [11, 12, 13]);
        trees[2] = 5;
        assert_eq!(owned(&table, &trees), [11, 12, 13], "5 is between 4 and 10");
        trees[2] = 10;
        assert_eq!(owned(&table, &trees), [11, 12, 13, 14]);
    }

    #[test]
    fn a_leap_unlocks_every_panel_it_crosses_at_once() {
        let table = table();
        let mut member = member(30);
        let spend = invest(&mut member, &table, 1, 10).unwrap();
        assert_eq!(
            ids(&spend),
            [0, 1, 2, 3],
            "costs 1, 3, 4 and 10 in one spend"
        );
        assert_eq!(spend.total, 10);
        assert_eq!(member.skill_points, 20);
        assert_eq!(member.skill_trees[1], 10);
        assert!(
            (0..4).all(|p| member.has_skill_panel(p)) && !member.has_skill_panel(4),
            "the bits follow the walk"
        );
        assert_eq!(spend.unlocked[0].action, 1000);
        // Points that cross nothing unlock nothing; the next crossing unlocks one panel.
        let spend = invest(&mut member, &table, 1, 5).unwrap();
        assert!(spend.unlocked.is_empty());
        let spend = invest(&mut member, &table, 1, 5).unwrap();
        assert_eq!(ids(&spend), [4], "cost 20");
    }

    #[test]
    fn a_learned_panel_is_not_reported_again() {
        let table = table();
        let mut member = member(10);
        member.learn_skill_panel(0);
        let spend = invest(&mut member, &table, 1, 1).unwrap();
        assert!(
            spend.unlocked.is_empty(),
            "panel 0 (cost 1) was already set"
        );
        assert_eq!(member.skill_trees[1], 1);
    }

    #[test]
    fn the_hundred_point_panel_is_the_last_and_the_eleventh_is_never_learned() {
        let table = table();
        let mut member = member(300);
        invest(&mut member, &table, 3, 99).unwrap();
        assert!(!member.has_skill_panel(2 * 11 + 9), "99 stops short of 100");
        let spend = invest(&mut member, &table, 3, 1).unwrap();
        assert_eq!(ids(&spend), [2 * 11 + 9]);
        assert_eq!(spend.total, 100);
        assert!(!member.has_skill_panel(2 * 11 + 10), "the cost-0 eleventh");
        assert_eq!(
            invest(&mut member, &table, 3, 1),
            Err(Refusal::TreeFull),
            "a hundred-and-first point"
        );
        assert_eq!(next_cost(&table, 3, 100), None);
        assert_eq!(next_cost(&table, 3, 50), Some(70));
        assert_eq!(member.skill_points, 200);
    }

    #[test]
    fn every_refusal_leaves_the_member_alone() {
        let table = table();
        let mut member = member(5);
        member.skill_trees[4] = 98;
        let before = member.clone();
        assert_eq!(invest(&mut member, &table, 1, 0), Err(Refusal::NoPoints));
        assert_eq!(invest(&mut member, &table, 0, 1), Err(Refusal::InvalidTree));
        assert_eq!(
            invest(&mut member, &table, 27, 1),
            Err(Refusal::InvalidTree)
        );
        assert_eq!(invest(&mut member, &table, 1, 6), Err(Refusal::PoolShort));
        assert_eq!(invest(&mut member, &table, 4, 3), Err(Refusal::TreeFull));
        assert_eq!(member, before);
        // A tree the table has no panel for is invalid even inside 1..=26.
        let mut sparse = table.clone();
        sparse.panels.retain(|p| p.tree != 9);
        assert_eq!(
            invest(&mut member, &sparse, 9, 1),
            Err(Refusal::InvalidTree)
        );
    }

    #[test]
    fn the_walk_reproduces_a_spend_and_extras_survive() {
        let table = table();
        let mut member = member(50);
        member.learn_skill_panel(286); // granted outside the walk
        invest(&mut member, &table, 5, 20).unwrap();
        invest(&mut member, &table, 6, 7).unwrap();
        let owned = owned(&table, &member.skill_trees);
        let set: Vec<u16> = (0..287).filter(|&p| member.has_skill_panel(p)).collect();
        let mut expected = owned.clone();
        expected.push(286);
        expected.sort_unstable();
        assert_eq!(set, expected);
        // Running the walk again finds nothing new.
        assert!(learn_owned(&mut member, &table).is_empty());
    }

    #[test]
    fn the_vocation_tree_table_follows_the_literal() {
        let load = 0x0200_0000u32;
        let table_at = 0x0200_1000u32;
        let literal = (VOCATION_TREES_LITERAL - load) as usize;
        let mut arm9 = vec![0u8; literal + 4];
        arm9[literal..literal + 4].copy_from_slice(&table_at.to_le_bytes());
        for (i, byte) in arm9[0x1000..0x1000 + 65].iter_mut().enumerate() {
            *byte = i as u8;
        }
        let trees = vocation_trees(&arm9, load).unwrap();
        assert_eq!(trees[0], [0, 1, 2, 3, 4]);
        assert_eq!(trees[12], [60, 61, 62, 63, 64]);
        assert!(vocation_trees(&arm9[..literal], load).is_none());
    }
}
