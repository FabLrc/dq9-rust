//! Bestiary entries and records counters: the save's `Monsters` block (`GameState+0x75f0`,
//! 308 `u32`) and the typed fields of the 176-byte records block (`GameState+0x7540`),
//! with the caps and update paths the original uses. Layout, addresses and what stays opaque
//! in `docs/re/records.md`.
//!
//! port: 0x020a0340, 0x020a0374, 0x020a0398, 0x020a03d4, 0x020a0408, 0x020a0444, 0x020a0470,
//! 0x020a04a4, 0x020a04d8, 0x020a0880, 0x020a08b4, 0x020a08e8, 0x020a091c, 0x020abe94
//!
//! The other `u32` fields of the records block (`+0x18..+0x68`) and its second 72-byte block
//! (`+0x68..+0xb0`: timers, compact counters, first-completion snapshot and the rank word) are
//! kept opaque by the save writers: only the typed fields below are read and written.

use core::ops::Range;

use dq9_formats::save::{MONSTER_COUNT, MonsterEntry, RecordsView, Slot, SlotMut};

/// Caps `func_020a0xxx` enforce (`ov_023::021edf54` caps a defeat count at 999, `uRam021eea90`).
pub const MAX_DEFEATED: u16 = 999;
/// Cap of a monster's ordinary/rare drop counter (`ov_024::021df924`, `ov_023::021f2e6c`).
pub const MAX_DROPS: u8 = 99;
/// Caps of the records fields, from the increment helpers in ARM9 (`0x020a0340`…`0x020a04d8`).
pub const MAX_BATTLE_VICTORIES: u32 = 99_999;
pub const MAX_QUESTS_COMPLETED: u8 = 250;
pub const MAX_GROTTOES_COMPLETED: u16 = 9_999;
pub const MAX_ACCOLADES_EARNED: u16 = 500;
pub const MAX_GUESTS_CANVASSED: u16 = 9_999;
pub const MAX_ALCHENOMICON_FOUND: u16 = 500;
pub const MAX_MONSTERS_DEFEATED: u16 = 500;
pub const MAX_ITEM_LIST_FOUND: u16 = 500;
pub const MAX_WARDROBE_FOUND: u16 = 1_500;

/// Totals the completion percentages divide by (`func_020a0870` 0x133 = 307,
/// `func_020a08d8` 0x3b0 = 944, `func_020a08a4` 0xe8 = 232, `func_020a090c` 0x1c0 = 448).
pub const MONSTER_LIST_TOTAL: u16 = 307;
pub const WARDROBE_TOTAL: u16 = 944;
pub const ITEM_LIST_TOTAL: u16 = 232;
pub const ALCHENOMICON_TOTAL: u16 = 448;

/// The 308 bestiary entries of a save (`Monsters` block).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bestiary {
    entries: Vec<MonsterEntry>,
}

impl Default for Bestiary {
    fn default() -> Self {
        Self {
            entries: vec![MonsterEntry::default(); MONSTER_COUNT],
        }
    }
}

impl Bestiary {
    pub fn from_slot(slot: &Slot<'_>) -> Self {
        let mut entries = Vec::with_capacity(MONSTER_COUNT);
        for index in 0..MONSTER_COUNT {
            entries.push(slot.monster(index).unwrap_or_default());
        }
        Self { entries }
    }

    /// Writes all 308 entries back (unchanged entries write the same bits).
    pub fn write_into(&self, slot: &mut SlotMut<'_>) -> Vec<Range<usize>> {
        let mut ranges = Vec::with_capacity(MONSTER_COUNT);
        for (index, entry) in self.entries.iter().enumerate() {
            if let Some(range) = slot.set_monster(index, *entry) {
                ranges.push(range);
            }
        }
        ranges
    }

    /// The entry of bestiary number `number` (1 to 307), indexed `number - 1`.
    pub fn entry(&self, number: u16) -> Option<&MonsterEntry> {
        let index = usize::from(number).checked_sub(1)?;
        self.entries.get(index)
    }

    pub fn entries(&self) -> &[MonsterEntry] {
        &self.entries
    }

    /// How many entries have been defeated at least once (`(word & 0x3ff) != 0`, the save's
    /// own completion count in the demo save agrees with its `Monsters` block).
    pub fn known_count(&self) -> usize {
        self.entries.iter().filter(|entry| entry.known()).count()
    }

    /// `func_020abe84`: records a battle's defeats for this bestiary number. The original adds
    /// the battle's count to bits 0–9 capped at 999, and sets bit 10 when the battle result's
    /// byte is nonzero; an entry that was 0 and becomes nonzero also raised the distinct
    /// species counter (the caller passes that result to `func_020a0460`).
    pub fn record_battle(
        &mut self,
        number: u16,
        defeats: u16,
        flag: bool,
        drops: Option<(u8, u8)>,
    ) -> bool {
        let index = usize::from(number).saturating_sub(1);
        let Some(entry) = self.entries.get_mut(index) else {
            return false;
        };
        let was_known = entry.known();
        entry.defeated = entry.defeated.saturating_add(defeats).min(MAX_DEFEATED);
        if flag {
            entry.flag = true;
        }
        if let Some((ordinary, rare)) = drops {
            entry.dropped[0] = ordinary.min(MAX_DROPS);
            entry.dropped[1] = rare.min(MAX_DROPS);
        }
        !was_known && entry.known()
    }

    /// Adds one ordinary (slot 0) or rare (slot 1) drop to entry `number`, capped at 99
    /// (`ov_024::021df924`).
    pub fn add_drop(&mut self, number: u16, slot: usize, count: u8) {
        let index = usize::from(number).saturating_sub(1);
        if let Some(entry) = self.entries.get_mut(index)
            && let Some(counter) = entry.dropped.get_mut(slot)
        {
            *counter = counter.saturating_add(count).min(MAX_DROPS);
        }
    }
}

/// The records counters of the save's 176-byte block (`GameState+0x7540`). Fields not listed
/// here stay opaque in the save bytes (`RecordsView::opaque` / `summary`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Records {
    /// `+0x00`: play time `(hours, minutes, seconds)`.
    pub play_time: (u16, u8, u8),
    /// `+0x04`: the second timer (`func_020104cc`, set only while its writer is enabled;
    /// overlay 8 reads it as the second time in multiplayer) — the demo save has zero.
    pub multiplayer_time: (u16, u8, u8),
    /// `+0x08` bits 0–23: battle victories.
    pub battle_victories: u32,
    /// `+0x08` bits 24–31: quests completed.
    pub quests_completed: u8,
    /// `+0x0c` bits 14–27: grottoes completed.
    pub grottoes_completed: u16,
    /// `+0x10` bits 0–8: accolades earnt.
    pub accolades_earned: u16,
    /// `+0x10` bits 9–22: guests canvassed.
    pub guests_canvassed: u16,
    /// `+0x10` bits 23–31: alchenomicon entries discovered (divided by 448).
    pub alchenomicon_found: u16,
    /// `+0x14` bits 0–8: distinct monsters defeated (divided by 307).
    pub monsters_defeated: u16,
    /// `+0x14` bits 9–17: item list entries (divided by 232).
    pub item_list_found: u16,
    /// `+0x14` bits 18–28: wardrobe entries (divided by 944).
    pub wardrobe_found: u16,
    /// `Alchemy` block's first word (`GameState+0x7ac0`): times alchemy was performed.
    pub alchemy_performed: u32,
}

/// The four completion percentages of overlay 8 (`ov_008::02188408`), 0 to 100. A non-zero
/// count that rounds down to 0 reports 1 (`func_020a0870` and neighbours).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Completion {
    pub monster_list: u8,
    pub wardrobe: u8,
    pub item_list: u8,
    pub alchenomicon: u8,
}

fn percent(count: u16, total: u16) -> u8 {
    let raw = u32::from(count) * 100 / u32::from(total);
    if raw == 0 && count != 0 {
        1
    } else {
        raw.min(100) as u8
    }
}

impl Records {
    pub fn from_slot(slot: &Slot<'_>) -> Self {
        let view: RecordsView<'_> = slot.records();
        Self {
            play_time: view.play_time(),
            multiplayer_time: view.multiplayer_time(),
            battle_victories: view.battle_victories(),
            quests_completed: view.quests_completed(),
            grottoes_completed: view.grottoes_completed(),
            accolades_earned: view.accolades_earned(),
            guests_canvassed: view.guests_canvassed(),
            alchenomicon_found: view.alchenomicon_found(),
            monsters_defeated: view.monsters_defeated(),
            item_list_found: view.item_list_found(),
            wardrobe_found: view.wardrobe_found(),
            alchemy_performed: slot.alchemy_performed(),
        }
    }

    /// Writes the typed fields through the save setters; every other bit of the block stays
    /// whatever the slot held.
    pub fn write_into(&self, slot: &mut SlotMut<'_>) -> Vec<Range<usize>> {
        vec![
            slot.set_play_time(self.play_time.0, self.play_time.1, self.play_time.2),
            slot.set_multiplayer_time(
                self.multiplayer_time.0,
                self.multiplayer_time.1,
                self.multiplayer_time.2,
            ),
            slot.set_battle_victories(self.battle_victories),
            slot.set_quests_completed(self.quests_completed),
            slot.set_grottoes_completed(self.grottoes_completed),
            slot.set_accolades_earned(self.accolades_earned),
            slot.set_guests_canvassed(self.guests_canvassed),
            slot.set_alchenomicon_found(self.alchenomicon_found),
            slot.set_monsters_defeated(self.monsters_defeated),
            slot.set_item_list_found(self.item_list_found),
            slot.set_wardrobe_found(self.wardrobe_found),
            slot.set_alchemy_performed(self.alchemy_performed),
        ]
    }

    pub fn completion(&self) -> Completion {
        Completion {
            monster_list: percent(self.monsters_defeated, MONSTER_LIST_TOTAL),
            wardrobe: percent(self.wardrobe_found, WARDROBE_TOTAL),
            item_list: percent(self.item_list_found, ITEM_LIST_TOTAL),
            alchenomicon: percent(self.alchenomicon_found, ALCHENOMICON_TOTAL),
        }
    }

    /// `func_020a0330` (`ov_023::021eefd0` on a won battle).
    pub fn add_battle_victory(&mut self, count: u32) {
        self.battle_victories = self
            .battle_victories
            .saturating_add(count)
            .min(MAX_BATTLE_VICTORIES);
    }

    /// `func_020a0364` (`func_02096000` on a new quest completion, cap 250).
    pub fn add_quest_completed(&mut self, count: u8) {
        self.quests_completed = self
            .quests_completed
            .saturating_add(count)
            .min(MAX_QUESTS_COMPLETED);
    }

    /// `func_020a0388` (`ov_023::021eefd0` on a cleared grotto, cap 9,999).
    pub fn add_grotto_completed(&mut self, count: u16) {
        self.grottoes_completed = self
            .grottoes_completed
            .saturating_add(count)
            .min(MAX_GROTTOES_COMPLETED);
    }

    /// `func_020a03c4` (`ov_023::021ed724` awarding accolades, cap 500).
    pub fn add_accolades(&mut self, count: u16) {
        self.accolades_earned = self
            .accolades_earned
            .saturating_add(count)
            .min(MAX_ACCOLADES_EARNED);
    }

    /// `func_020a03f8` (`ov_003::0216c00c`, cap 9,999).
    pub fn add_guests_canvassed(&mut self, count: u16) {
        self.guests_canvassed = self
            .guests_canvassed
            .saturating_add(count)
            .min(MAX_GUESTS_CANVASSED);
    }

    /// `func_020a0434` (`func_020ac104`, cap 500).
    pub fn add_alchenomicon_found(&mut self, count: u16) {
        self.alchenomicon_found = self
            .alchenomicon_found
            .saturating_add(count)
            .min(MAX_ALCHENOMICON_FOUND);
    }

    /// `func_020a0460` (`func_020abe84` after a battle, cap 500).
    pub fn add_monsters_defeated(&mut self, count: u16) {
        self.monsters_defeated = self
            .monsters_defeated
            .saturating_add(count)
            .min(MAX_MONSTERS_DEFEATED);
    }

    /// `func_020a0494` (`func_0207cc18` on an item of type 9, cap 500).
    pub fn add_item_list_found(&mut self, count: u16) {
        self.item_list_found = self
            .item_list_found
            .saturating_add(count)
            .min(MAX_ITEM_LIST_FOUND);
    }

    /// `func_020a04c8` (`func_0207cc18` / `func_0206e424`, cap 1,500).
    pub fn add_wardrobe_found(&mut self, count: u16) {
        self.wardrobe_found = self
            .wardrobe_found
            .saturating_add(count)
            .min(MAX_WARDROBE_FOUND);
    }

    /// `ov_006::02153cbc`'s alchemy counter.
    pub fn add_alchemy(&mut self, count: u32) {
        self.alchemy_performed = self.alchemy_performed.saturating_add(count);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caps_and_percentages_follow_the_originals_helpers() {
        let mut records = Records::default();
        records.add_battle_victory(100_000);
        assert_eq!(records.battle_victories, 99_999);
        records.add_quest_completed(255);
        assert_eq!(records.quests_completed, 250);
        records.add_grotto_completed(10_000);
        assert_eq!(records.grottoes_completed, 9_999);
        records.add_accolades(600);
        assert_eq!(records.accolades_earned, 500);
        records.add_guests_canvassed(20_000);
        assert_eq!(records.guests_canvassed, 9_999);
        records.add_alchenomicon_found(501);
        assert_eq!(records.alchenomicon_found, 500);
        records.add_monsters_defeated(501);
        assert_eq!(records.monsters_defeated, 500);
        records.add_item_list_found(501);
        assert_eq!(records.item_list_found, 500);
        records.add_wardrobe_found(1_501);
        assert_eq!(records.wardrobe_found, 1_500);
        let c = records.completion();
        assert_eq!(
            c,
            Completion {
                monster_list: 100,
                wardrobe: 100,
                item_list: 100,
                alchenomicon: 100
            }
        );
        let mut one = Records {
            monsters_defeated: 1,
            ..Records::default()
        };
        assert_eq!(one.completion().monster_list, 1);
        one.monsters_defeated = 274;
        assert_eq!(one.completion().monster_list, 89);
    }

    #[test]
    fn bestiary_entries_cap_and_count_new_species() {
        let mut bestiary = Bestiary::default();
        assert!(!bestiary.record_battle(1, 0, false, None));
        assert!(bestiary.record_battle(1, 1, true, Some((2, 1))));
        assert!(!bestiary.record_battle(1, 1, true, None));
        let entry = *bestiary.entry(1).unwrap();
        assert_eq!(entry.defeated, 2);
        assert!(entry.flag);
        assert_eq!(entry.dropped, [2, 1]);
        bestiary.record_battle(1, 2000, false, None);
        assert_eq!(bestiary.entry(1).unwrap().defeated, MAX_DEFEATED);
        bestiary.add_drop(1, 0, 200);
        assert_eq!(bestiary.entry(1).unwrap().dropped[0], MAX_DROPS);
        assert_eq!(bestiary.known_count(), 1);
        assert!(!bestiary.record_battle(500, 1, false, None));
    }
}
