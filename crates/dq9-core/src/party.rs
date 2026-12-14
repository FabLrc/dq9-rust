//! The party: ordered members, gold and the bag, as a save restores them and as a new game
//! creates the hero. Pure data; the level tables that fill the computed values are supplied
//! by the caller ([`Party::apply_level_tables`]). Field origins are in `docs/re/party.md`.
//!
//! A member is the persistent character record (`save::Character`, 572 bytes) plus the
//! values the game keeps beside it: the eight held items of its party slot and the maximum
//! HP/MP the record's stat block carries. The record stores, per character:
//!
//! - name at `+0x140` (10 glyph indices, zero-terminated) and sex at `+0x174` bit 0;
//! - current vocation at `+0x50`, levels `+0x02` and experience `+0x1C`, one per vocation;
//! - the skill-point pool at `+0xF4`;
//! - equipment around `+0x160` (ten `s16` slots: torso, legwear, face, hair, arms, footwear,
//!   headgear, weapon, shield, accessory);
//! - fourteen 10-bit stat fields at `+0x14C`: fields 0 to 6 are the base attributes
//!   (strength, resilience, agility, deftness, charm, magical mending, magical might),
//!   fields 7 and 8 the **current** HP and MP and fields 9 and 10 the **maximum** HP and
//!   MP (`func_020830cc` writes both pairs from the member object's `+0x1c`/`+0x1e` and
//!   `+0x6c`/`+0x6e`; `Save_UnpackMain` (`0x020a95b4`) and `func_02082d7c` read only 7 and 8
//!   back into the member's HP and MP (`melonds::copies::member_fields`, `+0x1c`/`+0x1e`).
//!   A save therefore restores a wounded character **wounded**, at the record's own value,
//!   while the load recomputes the attributes and the maxima from the level file, the seeds
//!   and the equipment (`func_02082fc4`, `func_02083e28`). Fields 0 to 6 and 9 to 10 are the
//!   writer's cache, never its input.
//!
//! A new game's hero is the record character creation writes (`ov_009` `0x0218636c` and the
//! `u16` list at `0x0218ab78`): the Minstrel's vocation (6), level 1 in every vocation, no
//! experience, the copper sword and the opening clothes (items 20004, 13007, 16215 and
//! 17120). The values the level table computes are left empty until
//! [`Party::apply_level_tables`] runs.

use dq9_formats::battle::equipment::BattleParams;
use dq9_formats::hero::{HeroLook, Sex};
use dq9_formats::item::ItemStats;
use dq9_formats::level::{LevelStat, LevelTables};
use dq9_formats::save::{
    Block, CHARACTER_RECORD_SIZE, Character as SaveCharacter, EquipSlot, NAME_LEN, NO_ITEM,
    SKILL_TREE_COUNT, Slot, VOCATION_COUNT,
};

use crate::battle::model::{Fighter, Side, WeaponReach};
use crate::collision::CollisionWorld;
use crate::fx::Fx3;
use crate::movement::Hero;

/// Characters a party holds (`cmp r0, #4`, `ov_003::021621a4` and its neighbours).
pub const PARTY_MAX: usize = 4;
/// Character records the game keeps: `func_ov003_02160c58` holds the list to
/// `min(word + 8, 12)` (`0x02160c70`-`0x02160c80`), and the save's `Main` block has thirteen
/// records (`docs/re/save.md`), one more than that cap (`docs/re/party.md`).
pub const ROSTER_CAPACITY: usize = 12;
/// Held items a party member carries (`7578 + 18 i`, 8 × u16).
pub const HELD_ITEMS: usize = 8;
/// Bytes of the learned skill panels (`+0x11A`): one bit per panel, 36 bytes for the 287
/// panels 0 to 286 (`docs/re/battle-data.md`, "Skill panels").
pub const SKILL_PANELS_BYTES: usize = 36;
/// Bag slots the game keeps (`GameState_Party+0`, capacity 152 in the oracle states).
pub const BAG_CAPACITY: usize = 152;
/// Gold the party may hold (`func_0207d2c4`'s literal `0x98967f`, and
/// `func_ov023_021f5150`'s cap when a battle's gold is added).
pub const GOLD_MAX: u32 = 9_999_999;
/// Skill points a character may hold (`iRam021f1224` at `0xA28`, the cap
/// `func_ov023_021f0a5c` applies when a level grants more than the room left).
pub const SKILL_POINTS_MAX: u16 = 2600;
/// Items in one bag slot (`func_0207c378` clamps a stack to `0x63`).
pub const BAG_STACK: u8 = 99;

/// A member's tactic (`+0x13F >> 3` in the save record, `+0x94C` in the live member object;
/// `func_02082d6c` / `func_020830cc`). The values are the labels of the tactics list in order
/// (`str_tm` 4252-4257: Show No Mercy, Fight Wisely, Mix It Up, Focus On Healing, Don't Use MP,
/// Follow Orders); `func_ov024_021f8f20` hands 0 to 4 to the companion AI, leaves 5 to the
/// player's command, and sends a value of 6 or more to `func_ov024_021f8628`
/// (`docs/re/battle.md`, "The companions' tactics").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tactic {
    ShowNoMercy = 0,
    FightWisely = 1,
    MixItUp = 2,
    FocusOnHealing = 3,
    DontUseMp = 4,
    FollowOrders = 5,
}

impl Tactic {
    /// The six tactics in the order of the list.
    pub const ALL: [Tactic; 6] = [
        Tactic::ShowNoMercy,
        Tactic::FightWisely,
        Tactic::MixItUp,
        Tactic::FocusOnHealing,
        Tactic::DontUseMp,
        Tactic::FollowOrders,
    ];

    /// The tactic a stored value names; `None` past 5 (the list never writes one).
    pub fn from_byte(value: u8) -> Option<Self> {
        Self::ALL.get(usize::from(value)).copied()
    }
}

/// What a new record and the loaded hero carry: Follow Orders (`func_02086404` writes `0x28` to
/// the record's `+0x13F`, i.e. 5 in bits 3-7, and `func_020a95a4` sets `+0x94C` to 5 for member
/// id 0 after the load).
pub const DEFAULT_TACTIC: u8 = Tactic::FollowOrders as u8;
/// The `k` bands of `expadj.nat`, as `func_ov023_021f5578` reads them: the most experience a
/// band holds and its `k`. The file is not in the batch's ownership; these three bands are
/// the ones recorded in `docs/re/party.md`.
const EXP_BANDS: [(u32, u32); 3] = [(10_000, 4), (20_000, 3), (u32::MAX, 2)];
/// The elements the twenty resistance bytes of `itembtlprm.nat` belong to, in their order
/// (`func_02083e28`; 8 and 22 are absent).
const EQUIPMENT_ELEMENTS: [u8; 20] = [
    1, 2, 3, 4, 5, 6, 7, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21,
];

/// The bag inside the `Main` block: 12 header bytes, then the ids (`u16`), then the
/// quantities (`u8`). The two leading words are runtime pointers to the two arrays
/// (`bag+0xc` and `bag+0x13c` in the oracle states); the `u16` at `+8` is the capacity.
const BAG_OFFSET: usize = 0x1d5c;
const BAG_BLOCK_SIZE: usize = 0x1d4;
const BAG_HEADER: usize = 12;

/// Vocation of a new game's hero: the Minstrel (level table `level6`, confirmed by the guide;
/// `str_tm` 2106).
pub const NOVICE_VOCATION: u8 = 6;

/// Highest revocation count one vocation holds (`ov_003::02155e38`: `cmp r0, #0xa` / `movhi
/// r0, #0xa`).
pub const REVOCATION_MAX: u8 = 10;

/// Level a revocation needs in the vocation (`ov_003::02155ffc`, `cmp r0, #0x63`).
pub const REVOCATION_LEVEL: u8 = 99;

/// Why the Abbey refused a change of vocation or a revocation (`ov_003::0215582c`,
/// `ov_003::02155e38` and the flow's checks).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VocationError {
    /// No vocation 0 (the Guardian) and nothing past 12 is offered: the list is 1..=12
    /// (`ov_003::02156054`), and `func_ov003_02155e14`'s equipment block exists for 1 to 12
    /// only.
    UnknownVocation(u8),
    /// The vocation the member already holds: the list keeps it but choosing it is refused
    /// (`func_ov003_02155f40`, line 48).
    AlreadyThatVocation,
    /// The member has no level in the chosen vocation (a level byte of 0): the game's level
    /// tables start at 1 and character creation writes 1 in all thirteen (`0x02086450`).
    NoLevelInVocation(u8),
    /// A fallen member may not change vocation (`ov_003::02156d40`, line 49).
    Fallen,
    /// A revocation needs level [`REVOCATION_LEVEL`] in the current vocation
    /// (`ov_003::02155ffc`).
    NotAtMaximumLevel,
}

impl core::fmt::Display for VocationError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::UnknownVocation(vocation) => write!(f, "vocation {vocation} is not 1 to 12"),
            Self::AlreadyThatVocation => f.write_str("the member already holds that vocation"),
            Self::NoLevelInVocation(vocation) => {
                write!(f, "the member has no level in vocation {vocation}")
            }
            Self::Fallen => f.write_str("a fallen member cannot change vocation"),
            Self::NotAtMaximumLevel => f.write_str("a revocation needs level 99"),
        }
    }
}

impl std::error::Error for VocationError {}

/// Clothes character creation equips (`ov_009` `0x0218636c`, list `0x0218ab78`; the oracle
/// states' hero wears them, `pro1.ml1`/`pro11.ml1`).
pub const NEW_GAME_ARMOUR: u16 = 13007;
pub const NEW_GAME_LEGWEAR: u16 = 16215;
pub const NEW_GAME_FOOTWEAR: u16 = 17120;

/// Base attributes of a character at its current vocation and level: the level table's
/// columns 1 to 7, before seeds and equipment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BaseStats {
    pub strength: u16,
    pub resilience: u16,
    pub agility: u16,
    pub deftness: u16,
    pub charm: u16,
    pub magical_might: u16,
    pub magical_mending: u16,
}

impl BaseStats {
    /// The attributes a level table record gives.
    pub fn from_level(level: &LevelStat) -> Self {
        Self {
            strength: level.strength,
            resilience: level.resilience,
            agility: level.agility,
            deftness: level.deftness,
            charm: level.charm,
            magical_might: level.magical_might,
            magical_mending: level.magical_mending,
        }
    }
}

/// What a character wears, by item id; `None` is an empty slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Equipment {
    pub torso: Option<u16>,
    pub legs: Option<u16>,
    pub arms: Option<u16>,
    pub feet: Option<u16>,
    pub head: Option<u16>,
    pub weapon: Option<u16>,
    pub shield: Option<u16>,
    pub accessory: Option<u16>,
}

impl Equipment {
    /// The item in `slot`.
    pub fn get(&self, slot: EquipSlot) -> Option<u16> {
        match slot {
            EquipSlot::Torso => self.torso,
            EquipSlot::Legs => self.legs,
            EquipSlot::Arms => self.arms,
            EquipSlot::Feet => self.feet,
            EquipSlot::Head => self.head,
            EquipSlot::Weapon => self.weapon,
            EquipSlot::Shield => self.shield,
            EquipSlot::Accessory => self.accessory,
        }
    }

    pub fn set(&mut self, slot: EquipSlot, item: Option<u16>) {
        let field = match slot {
            EquipSlot::Torso => &mut self.torso,
            EquipSlot::Legs => &mut self.legs,
            EquipSlot::Arms => &mut self.arms,
            EquipSlot::Feet => &mut self.feet,
            EquipSlot::Head => &mut self.head,
            EquipSlot::Weapon => &mut self.weapon,
            EquipSlot::Shield => &mut self.shield,
            EquipSlot::Accessory => &mut self.accessory,
        };
        *field = item;
    }
}

/// One item word of the bag.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ItemStack {
    /// Item id; `None` for an empty slot.
    pub item: Option<u16>,
    pub quantity: u8,
}

/// The bag: `GameState_Party+0`, `Main+0x1d5c` in the save.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bag {
    slots: Vec<ItemStack>,
}

impl Bag {
    /// `capacity` empty slots.
    pub fn empty(capacity: usize) -> Self {
        Self {
            slots: vec![ItemStack::default(); capacity],
        }
    }

    /// Parses the bag from the `Main` block (`Slot::block(Block::Main)`).
    fn from_main(main: &[u8]) -> Result<Self, PartyError> {
        let block = main
            .get(BAG_OFFSET..BAG_OFFSET + BAG_BLOCK_SIZE)
            .ok_or(PartyError::BadBag)?;
        let capacity = usize::from(u16::from_le_bytes([block[8], block[9]]));
        if BAG_HEADER + 3 * capacity > BAG_BLOCK_SIZE {
            return Err(PartyError::BadBag);
        }
        let ids = BAG_HEADER;
        let quantities = BAG_HEADER + 2 * capacity;
        let slots = (0..capacity)
            .map(|i| {
                let at = ids + 2 * i;
                let id = u16::from_le_bytes([block[at], block[at + 1]]);
                ItemStack {
                    item: worn(id),
                    quantity: block[quantities + i],
                }
            })
            .collect();
        Ok(Self { slots })
    }

    pub fn slots(&self) -> &[ItemStack] {
        &self.slots
    }

    pub fn capacity(&self) -> usize {
        self.slots.len()
    }

    /// Whether the bag holds nothing.
    pub fn is_empty(&self) -> bool {
        self.slots.iter().all(|s| s.item.is_none())
    }

    /// Copies of `item` in the bag (`Bag_Count`, `0x0207c7a0`).
    pub fn count(&self, item: u16) -> u32 {
        self.slots
            .iter()
            .filter(|s| s.item == Some(item))
            .map(|s| u32::from(s.quantity))
            .sum()
    }

    /// Adds one copy of `item` (`func_0207c378`): the first stack of it, else the first empty
    /// slot. A stack is held to 99. `false` when the bag is full, the copy then being lost.
    pub fn add(&mut self, item: u16) -> bool {
        self.add_copies(item, 1)
    }

    /// Adds `copies` of `item`; same rule as [`Bag::add`]. The game adds them to one stack
    /// and clamps that stack to 99 rather than starting a second one.
    pub fn add_copies(&mut self, item: u16, copies: u8) -> bool {
        if worn(item).is_none() || copies == 0 {
            return false;
        }
        if let Some(stack) = self.slots.iter_mut().find(|s| s.item == Some(item)) {
            stack.quantity = stack.quantity.saturating_add(copies).min(BAG_STACK);
            return true;
        }
        if let Some(stack) = self.slots.iter_mut().find(|s| s.item.is_none()) {
            stack.item = Some(item);
            stack.quantity = copies.min(BAG_STACK);
            return true;
        }
        false
    }

    /// Removes up to `quantity` copies of `item` (`Bag_Remove`, `0x020a0a18`: "decrements a bag
    /// slot, frees it at 0"), across the stacks that hold it, and returns how many went.
    ///
    /// A stack that reaches 0 empties its slot; no slot is merged with another and the slots
    /// keep their order, so a bag that held one stack of an item still does. A quantity past
    /// what the bag holds removes what there is. `0` for an item the bag does not hold
    /// (`docs/re/save.md` reads `Bag_Remove(…, 0x5612, 99)` as the save's own call).
    pub fn remove(&mut self, item: u16, quantity: u8) -> u32 {
        let mut left = u32::from(quantity);
        let mut removed = 0;
        for stack in &mut self.slots {
            if left == 0 {
                break;
            }
            if stack.item != Some(item) {
                continue;
            }
            let taken = u32::from(stack.quantity).min(left);
            stack.quantity -= taken as u8;
            left -= taken;
            removed += taken;
            if stack.quantity == 0 {
                *stack = ItemStack::default();
            }
        }
        removed
    }
}

/// One party member: the character record plus the party slot's held items.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Character {
    /// Glyph indices of the name (`+0x140`), zero-terminated.
    pub name: [u8; NAME_LEN],
    pub sex: Sex,
    /// Current vocation (`+0x50`): 0 Guardian, 1 Warrior … 6 Minstrel … 12 Ranger.
    pub vocation: u8,
    /// Level in every vocation (`+0x02`).
    pub levels: [u8; VOCATION_COUNT],
    /// Revocation count of every vocation (`+0x0F`; the live mirror is `+0x186`), capped at
    /// [`REVOCATION_MAX`] by the Abbey's revocation (`ov_003::02155e38`).
    pub revocations: [u8; VOCATION_COUNT],
    /// Experience in every vocation (`+0x1C`).
    pub experience: [u32; VOCATION_COUNT],
    /// Current HP and MP, as the save carries them (`+0x14c` fields 7 and 8): the load
    /// restores the saved value, wounded included, not the maximum.
    pub hp: u16,
    pub max_hp: u16,
    pub mp: u16,
    pub max_mp: u16,
    /// Base attributes at the current vocation and level, before seeds and equipment;
    /// [`Character::apply_level_tables`] fills them.
    pub stats: BaseStats,
    pub equipment: Equipment,
    /// Skill points not yet spent (`+0xF4`).
    pub skill_points: u16,
    /// The skill panels learned (`+0x11A`, 36 bytes): bit `p % 8` of byte `p / 8` says panel
    /// `p`, 0 to 286. The original's per-character bit array is `live+0x8EC`, written by the
    /// ownership walk (`0x02083acc`, `docs/re/battle-data.md`); a new game starts with none
    /// **(the creation initialiser's bits are not read)**.
    pub skill_panels: [u8; SKILL_PANELS_BYTES],
    /// The tactic (`+0x13F` bits 3-7, the live `+0x94C`): see [`Tactic`]. The hero's is 5
    /// whatever the record holds (`func_020a95a4` sets it after the load).
    pub tactic: u8,
    /// The skill points invested in each tree (`+0xF6`, the member's `+0x464`), indexed by tree
    /// number: entry `t` is tree `t` of `skilltable.bin`, 1 to 26 (entry 0 is read by nothing).
    /// The ownership walk derives the learned panels from it ([`crate::skillup::owned`]).
    pub skill_trees: [u8; SKILL_TREE_COUNT],
    /// The eight held items of the party slot (`7578 + 18 i`), [`NO_ITEM`] or 0 empty.
    pub held_items: [Option<u16>; HELD_ITEMS],
    /// The member's **live** status word (`+0x130`, [`Status`]): bit 0 is down. It is seeded
    /// from the record's saved flags at load (`func_02082d6c` ORs `+0x13E`'s bits into the
    /// live block, `func_02053c4c` points `+0x130` at it) and changed only by the live
    /// functions ([`Status::damage`], [`Status::heal`], [`Status::restore`]); the record's own
    /// copy is the saved one, so a reloaded member can be down at full HP or standing at 0 HP.
    /// The save writer (`func_020830cc`) ORs the member's flag word into `+0x13E` and never
    /// clears a bit; that write-back is not modelled.
    pub status: Status,
    /// Face, hair, appearance bits and the worn item bands, as the hero rig builds them
    /// (`HeroLook::from_character`, `docs/re/characters.md` § "The hero"). It is read once,
    /// from the same record as the equipment, by [`Character::from_record`].
    pub look: HeroLook,
    /// The record the character came from, byte for byte. `GameState::write_into` copies it
    /// before overlaying every field the model owns, so the fields it does not interpret (the
    /// character id at `+0x00`, the seeds at `+0x58`, the stat cache's fields 0-6 and 11-13,
    /// the spells at `+0x111`, the per-vocation equipment at `+0x17C`) follow a recruit or a
    /// leave instead of staying at the index it left.
    pub record: RecordBytes,
}

/// A character record's bytes, outside the state the model interprets. Two of them compare
/// equal whatever they hold: a reloaded character is the same character although its record
/// has been rewritten by a save.
#[derive(Debug, Clone)]
pub struct RecordBytes(pub [u8; CHARACTER_RECORD_SIZE]);

impl PartialEq for RecordBytes {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for RecordBytes {}

impl core::ops::Deref for RecordBytes {
    type Target = [u8; CHARACTER_RECORD_SIZE];

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl core::ops::DerefMut for RecordBytes {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

impl Character {
    /// Converts a save record and the held items of its party slot. The stat block's fields 7
    /// and 8 are the saved current HP and MP (`PartyMember_LoadRecord`, `0x02082d7c`), 9 and
    /// 10 the maxima `func_020830cc` cached from the member's `+0x6c`/`+0x6e`. A maximum of 0
    /// (a new game's hero before the level tables) leaves [`Character::apply_level_tables`]
    /// to fill both the maximum and the current value.
    pub fn from_record(record: &SaveCharacter<'_>, held: [u16; HELD_ITEMS]) -> Self {
        let bytes = record.bytes();
        let hp = stat_field(bytes, 7);
        let max_hp = stat_field(bytes, 9);
        let mp = stat_field(bytes, 8);
        let max_mp = stat_field(bytes, 10);
        let mut equipment = Equipment::default();
        for slot in EquipSlot::ALL {
            equipment.set(slot, worn(record.equipment(slot)));
        }
        let flags = record.proficiency_flags();
        let mut skill_panels = [0u8; SKILL_PANELS_BYTES];
        let copied = flags.len().min(SKILL_PANELS_BYTES);
        skill_panels[..copied].copy_from_slice(&flags[..copied]);
        // `func_02082d6c` (`PartyMember_LoadRecord`) ORs bits 0 to 2 of the record's `+0x13E`
        // into the live block's word 0 (`func_02053c4c` points the member's `+0x130` at it).
        let at = 0x13e;
        let status = Status::from_record(u32::from_le_bytes([
            bytes[at],
            bytes[at + 1],
            bytes[at + 2],
            bytes[at + 3],
        ]));
        let mut source = [0u8; CHARACTER_RECORD_SIZE];
        source.copy_from_slice(&bytes[..CHARACTER_RECORD_SIZE]);
        Self {
            name: core::array::from_fn(|i| record.name_raw()[i]),
            sex: if record.gender() & 1 == 1 {
                Sex::Woman
            } else {
                Sex::Man
            },
            vocation: record.vocation(),
            levels: core::array::from_fn(|v| record.level(v).unwrap_or(0)),
            revocations: core::array::from_fn(|v| record.revocations(v).unwrap_or(0)),
            experience: core::array::from_fn(|v| record.experience(v).unwrap_or(0)),
            hp,
            max_hp,
            mp,
            max_mp,
            stats: BaseStats::default(),
            equipment,
            tactic: record.tactic(),
            skill_points: record.unallocated_skill_points(),
            skill_panels,
            skill_trees: core::array::from_fn(|t| record.skill_tree_point(t).unwrap_or(0)),
            held_items: held.map(worn),
            status,
            look: HeroLook::from_character(record),
            record: RecordBytes(source),
        }
    }

    /// The hero character creation makes: Minstrel, level 1 everywhere, no experience, the
    /// copper sword and the opening clothes. The vocation is the one `pro1.ml1`'s member
    /// object holds (`+0x950`, and `level6`'s level-1 row matches its stats); the thirteen
    /// levels at 1 and experiences at 0 are the creation initialiser's loop (`0x02086450`);
    /// the items are `ov_009` `0x0218636c` / `0x0218ab78`. The name is empty and the sex a
    /// man: **[hypothesis]**, the name is typed on the creation screen and its default look
    /// was not read. Base attributes and HP/MP are left empty: the player types the name, and
    /// the values come from the level table ([`Character::apply_level_tables`]).
    pub fn hero() -> Self {
        let equipment = Equipment {
            torso: Some(NEW_GAME_ARMOUR),
            legs: Some(NEW_GAME_LEGWEAR),
            feet: Some(NEW_GAME_FOOTWEAR),
            weapon: Some(crate::state::NEW_GAME_WEAPON),
            ..Equipment::default()
        };
        Self {
            name: [0; NAME_LEN],
            sex: Sex::Man,
            vocation: NOVICE_VOCATION,
            levels: [1; VOCATION_COUNT],
            revocations: [0; VOCATION_COUNT],
            experience: [0; VOCATION_COUNT],
            hp: 0,
            max_hp: 0,
            mp: 0,
            max_mp: 0,
            stats: BaseStats::default(),
            equipment,
            skill_points: 0,
            tactic: DEFAULT_TACTIC,
            skill_panels: [0; SKILL_PANELS_BYTES],
            skill_trees: [0; SKILL_TREE_COUNT],
            held_items: [None; HELD_ITEMS],
            status: Status::default(),
            look: HeroLook::new_game(),
            record: RecordBytes([0; CHARACTER_RECORD_SIZE]),
        }
    }

    /// The name up to its first zero byte.
    pub fn name(&self) -> &[u8] {
        let end = self.name.iter().position(|&b| b == 0).unwrap_or(NAME_LEN);
        &self.name[..end]
    }

    /// Level in `vocation` (0 outside the thirteen).
    pub fn level_in(&self, vocation: u8) -> u8 {
        self.levels.get(usize::from(vocation)).copied().unwrap_or(0)
    }

    /// Level in the current vocation.
    pub fn level(&self) -> u8 {
        self.level_in(self.vocation)
    }

    /// Whether the character has learned skill panel `place` (`+0x11A` bit, 0 to 286).
    pub fn has_skill_panel(&self, place: u16) -> bool {
        let place = usize::from(place);
        self.skill_panels
            .get(place / 8)
            .is_some_and(|byte| byte >> (place % 8) & 1 != 0)
    }

    /// Sets the bit of skill panel `place` (`func_02083acc`); `false` when it was set already or
    /// is past the array.
    pub fn learn_skill_panel(&mut self, place: u16) -> bool {
        if self.has_skill_panel(place) {
            return false;
        }
        let place = usize::from(place);
        match self.skill_panels.get_mut(place / 8) {
            Some(byte) => {
                *byte |= 1 << (place % 8);
                true
            }
            None => false,
        }
    }

    /// Experience in `vocation`.
    pub fn experience_in(&self, vocation: u8) -> u32 {
        self.experience
            .get(usize::from(vocation))
            .copied()
            .unwrap_or(0)
    }

    /// Experience in the current vocation.
    pub fn current_experience(&self) -> u32 {
        self.experience_in(self.vocation)
    }

    /// Revocation count of `vocation` (0 outside the thirteen).
    pub fn revocations_in(&self, vocation: u8) -> u8 {
        self.revocations
            .get(usize::from(vocation))
            .copied()
            .unwrap_or(0)
    }

    /// Changes the current vocation the way Alltrades Abbey does (`ov_003::0215582c`,
    /// reached from step 3 of `ov_003::0215704c`).
    ///
    /// **Nothing is reset**: the thirteen levels, the thirteen experiences, the thirteen
    /// revocation counts, the skill points, the skill trees and the per-vocation seed blocks
    /// are untouched; the apply routine writes only the current vocation (`func_02083ca0`,
    /// `+0x950` and its bit in `+0x954`). The new level is the member's own level in that
    /// vocation ([`Character::level_in`]), never 1: there is no level requirement and no test
    /// of the "has been held" mask. The base attributes come from the new vocation's level
    /// table at that level (`func_02083cbc`), the maxima from the same row here, and HP and
    /// MP are filled after the ceremony (`ov_003::02155740`, mode 0); the original recomputes
    /// the maxima with the vocation's seeds and worn items (`func_02083e28`) and
    /// stows/re-equips equipment, which this model does not carry (docs/re/party.md,
    /// § "Changing vocation").
    ///
    /// A fallen member is refused (line 49), the vocation already held (line 48), and 0 or
    /// 13 and beyond are not in the list at all.
    ///
    /// # Errors
    /// [`VocationError`] when the request is one the Abbey refuses.
    pub fn change_vocation(
        &mut self,
        vocation: u8,
        tables: &LevelTables,
    ) -> Result<(), VocationError> {
        if !(1..VOCATION_COUNT as u8).contains(&vocation) {
            return Err(VocationError::UnknownVocation(vocation));
        }
        if vocation == self.vocation {
            return Err(VocationError::AlreadyThatVocation);
        }
        if self.hp == 0 && self.max_hp != 0 {
            return Err(VocationError::Fallen);
        }
        let level = self.level_in(vocation);
        let Some(stat) = tables.stat(vocation, level) else {
            return Err(VocationError::NoLevelInVocation(vocation));
        };
        self.vocation = vocation;
        self.stats = BaseStats::from_level(stat);
        self.max_hp = stat.max_hp;
        self.max_mp = stat.max_mp;
        self.hp = self.max_hp;
        self.mp = self.max_mp;
        Ok(())
    }

    /// Revokes the current vocation (`ov_003::02155e38`, step 4 of the Abbey,
    /// `ov_003::021575dc`).
    ///
    /// Only the vocation held is touched: its level becomes 1, its experience 0 and its
    /// revocation count grows by one, held to [`REVOCATION_MAX`] (`cmp r0, #0xa`). The other
    /// twelve vocations, the skill points, the skill trees and the equipment are untouched;
    /// the base attributes come from the level-1 row and HP and MP are filled. The caller
    /// checks the member is at level [`REVOCATION_LEVEL`] (`func_ov003_02155ffc`) and the
    /// first revocation's medal and the `0x118B + v` flag stay with the flow.
    ///
    /// # Errors
    /// [`VocationError::NotAtMaximumLevel`] unless the current vocation is at 99.
    pub fn revoke(&mut self, tables: &LevelTables) -> Result<(), VocationError> {
        let vocation = self.vocation;
        if self.level() != REVOCATION_LEVEL {
            return Err(VocationError::NotAtMaximumLevel);
        }
        let Some(stat) = tables.stat(vocation, 1) else {
            return Err(VocationError::NoLevelInVocation(vocation));
        };
        let Some(level) = self.levels.get_mut(usize::from(vocation)) else {
            return Err(VocationError::UnknownVocation(vocation));
        };
        *level = 1;
        if let Some(experience) = self.experience.get_mut(usize::from(vocation)) {
            *experience = 0;
        }
        if let Some(count) = self.revocations.get_mut(usize::from(vocation)) {
            *count = count.saturating_add(1).min(REVOCATION_MAX);
        }
        self.stats = BaseStats::from_level(stat);
        self.max_hp = stat.max_hp;
        self.max_mp = stat.max_mp;
        self.hp = self.max_hp;
        self.mp = self.max_mp;
        Ok(())
    }

    /// Fills the values the game computes from the level table: the base attributes at the
    /// current vocation and level, and, for a character that has none yet (a new game's
    /// hero), the maximum and current HP and MP. A character restored from a save keeps the
    /// record's own current HP and MP and its cached maxima (`+0x14c` fields 7 to 10); the
    /// original recomputes the maxima the same way at load (`func_02082fc4`) and a fallen
    /// member stays at 0 rather than standing back up.
    pub fn apply_level_tables(&mut self, tables: &LevelTables) {
        let Some(stat) = tables.stat(self.vocation, self.level()) else {
            return;
        };
        self.stats = BaseStats::from_level(stat);
        if self.max_hp == 0 {
            self.max_hp = stat.max_hp;
            if self.hp == 0 {
                self.hp = self.max_hp;
            }
        }
        if self.max_mp == 0 {
            self.max_mp = stat.max_mp;
            if self.mp == 0 {
                self.mp = self.max_mp;
            }
        }
    }

    /// Sets the current HP the battle ends with, held to the maximum.
    pub fn set_hp(&mut self, hp: u16) {
        self.hp = hp.min(self.max_hp);
    }

    /// Sets the current MP the battle ends with, held to the maximum.
    pub fn set_mp(&mut self, mp: u16) {
        self.mp = mp.min(self.max_mp);
    }

    /// The battle's exit sync (`func_02048b0c`, EU `0x02048b1c`, `arm9.c:59211`): rebuilds
    /// the live status word (`+0x130` word 0) from the battle record (`+0x138`). The original,
    /// called for every party member by the battle's exit `func_ov000_021688dc`
    /// (`ov_000.c:15082`), writes word 0 to 0, then record `+0x14` bit 1 → `| 2`, bit 0 →
    /// `= 1`, bit 2 → `| 4`; its HP and MP (`+4`, `+6`) take the record's `+0` and `+2`.
    ///
    /// The port holds no battle record beside the fighter: the record's death flag is the
    /// fighter's HP 0 (the battle's damage applicator `func_ov000_0215a004`, `ov_000.c:4903`,
    /// resets the record through `func_02088e80`, `0x02088e80`, when the HP reaches 0), so the
    /// caller writes the HP and MP first ([`Character::set_hp`], [`Character::set_mp`]) and
    /// this sets bit 0 from the HP. Bits 1 and 2 (poison and the kept curse) are the live
    /// word's own: the port models no battle poison write, and `func_02048150` keeps bit 2.
    pub fn settle_battle(&mut self) {
        let kept = self.status.word() & !Status::DOWN;
        self.status = Status::from_record(u32::from(
            kept | if self.hp == 0 { Status::DOWN } else { 0 },
        ));
    }

    /// The battle numbers of this member: the level table's attributes plus what is worn,
    /// through [`ItemStats`] and `itembtlprm.nat` ([`BattleParams`]). The caller has applied
    /// [`Character::apply_level_tables`] (a restored save leaves `stats` empty otherwise).
    ///
    /// The sums are the ones `func_02083e28` makes over the eleven worn places: item `+0x08`
    /// bits 0–9/10–19 add to attack/defence, `+0x10` bits 0–9/10–19/20–29 to
    /// deftness/agility/magical might. Evasion is `GetEvasionRate`'s `2.0` plus the item
    /// `+0x0c` bits 10–19 over `10.0` (`func_02084f68`); block the `+0x0c` bits 0–9 over
    /// `10.0` (`func_02084ef8`, nothing with no shield); the critical bonus the `+0x0c` bits
    /// 20–29 over `10.0` (`func_02084e78`). Resistances start at 100 and add the twenty
    /// signed bytes of each worn `itembtlprm` record on elements 1–7 and 9–21, held at
    /// nothing below (`func_02083e28`). Fields the game keeps in skill panels or traits but
    /// this model does not hold stay at the kernel's neutral value.
    pub fn fighter(&self, items: &ItemStats, equipment: &BattleParams) -> Fighter {
        let mut fighter = Fighter::new(Side::Party);
        fighter.hp = i32::from(self.hp);
        fighter.max_hp = i32::from(self.max_hp);
        fighter.mp = i32::from(self.mp);
        // The tension flat bonus's dealer level (`0x021e6d0c`): the live record's level table at
        // `+0x16c`, indexed by the current vocation at `+0x950`. The save's thirteen level bytes
        // are that table's low bytes (`PartyMember_LoadRecord`), so the value is the save's.
        fighter.level = i32::from(self.level());
        let mut attack = i32::from(self.stats.strength);
        let mut defence = i32::from(self.stats.resilience);
        let mut agility = i32::from(self.stats.agility);
        let mut deftness = i32::from(self.stats.deftness);
        let mut magical_might = i32::from(self.stats.magical_might);
        let (mut block, mut evasion, mut critical) = (0u32, 0u32, 0u32);
        for slot in EquipSlot::ALL {
            let Some(id) = self.equipment.get(slot) else {
                continue;
            };
            if let Some(stats) = items.get(id) {
                attack += i32::from(stats.attack);
                defence += i32::from(stats.defence);
                deftness += i32::from(stats.deftness);
                agility += i32::from(stats.agility);
                magical_might += i32::from(stats.magical_might);
                block += u32::from(stats.block);
                evasion += u32::from(stats.evasion);
                critical += u32::from(stats.critical);
            }
            if let Some(param) = equipment.find(id as i16) {
                // `func_02085474`: any worn `itembtlprm` record whose `+0x00` bit 18 is set
                // (armours 13020, 13172, 13173 and 13506) grants the 1-in-4 spell reflect.
                fighter.reflect_trait |= (param.flags >> 18) & 1 != 0;
                for (i, &element) in EQUIPMENT_ELEMENTS.iter().enumerate() {
                    let byte = &mut fighter.resistances[usize::from(element) - 1];
                    let value = i16::from(*byte) + i16::from(param.resistances[i]);
                    *byte = value.clamp(0, 255) as u8;
                }
                if slot == EquipSlot::Weapon {
                    // 8 is the plain Attack's element, i.e. no elemental weapon.
                    let element = param.weapon_element();
                    fighter.weapon_element = if element == 8 { 0 } else { element };
                    // `func_ov017_021b3780` copies the worn `itembtlprm` records into the
                    // character (`+0x2F4`, 44 bytes a slot) in the order `08 00 09 07 05 01 06
                    // 0A`: its record 0 is live slot 8, the weapon. `func_02085128` reads that
                    // record's `+0x00` bit 4 (the "+1 against metal") and `func_020851d8` its
                    // bit 10 (the poison needle); both also require a positive weapon id
                    // (`+0x2AC`, the item record slot 8's id).
                    fighter.metal_bonus = (param.flags >> 4) & 1 != 0;
                    fighter.poison_needle = (param.flags >> 10) & 1 != 0;
                    // The same record's bits 0–1 are the weapon's reach, which a plain Attack
                    // takes (`func_ov000_021540fc`): bit 0 a group, bit 1 everyone, neither one
                    // target (`docs/re/item.md`, "The weapon words").
                    fighter.weapon_reach = match param.weapon_reach() {
                        3 => WeaponReach::All,
                        4 => WeaponReach::Group,
                        _ => WeaponReach::One,
                    };
                    // The twelve killer-bonus fields of the same copied record
                    // (`CalculateFinalDamage`'s `func_02085968` … `func_02085888`, tenths with
                    // 10 none). Only the weapon's record is read, and an empty slot keeps the
                    // kernel's "no bonus" ten.
                    fighter.family_bonus = param.family_bonus;
                }
            }
        }
        fighter.attack = attack;
        fighter.defence = defence;
        fighter.agility = agility;
        fighter.deftness = deftness;
        fighter.magical_might = magical_might;
        // Magical mending has no established equipment field in an item stats entry: the
        // level table's value is the whole of it here.
        fighter.magical_mending = i32::from(self.stats.magical_mending);
        fighter.evasion_rate = 2.0 + evasion as f32 / 10.0;
        // `GetBlockRate` returns zero without a shield before summing anything.
        fighter.block_rate = if self.equipment.shield.is_some() {
            block as f32 / 10.0
        } else {
            0.0
        };
        fighter.crit_accessory_bonus = critical as f32 / 10.0;
        // The book's critical bonus comes from skill panels, not from the equipment records
        // read here; the trait fields (0x11d, the accuracy die) are not established.
        fighter.crit_book_bonus = 0.0;
        fighter.crit_trait_11d = false;
        fighter.accuracy_die_trait = false;
        // The passive counter's vocation chance table (`func_ov000_02156558`, `0x02182ab8`)
        // and its skill panel `0x36` (54).
        fighter.vocation = self.vocation;
        fighter.counter_panel = self.has_skill_panel(54);
        fighter
    }

    /// Adds `gain` experience to the current vocation and takes every level its column 0
    /// reaches (`func_02082064` accepts a row whose `experience` is not above the total).
    /// `None` when no level was gained; the experience is added either way.
    fn gain_experience(&mut self, gain: u32, tables: &LevelTables) -> Option<LevelUp> {
        let vocation = usize::from(self.vocation);
        let table = tables.table(self.vocation)?;
        let experience = self.experience.get_mut(vocation)?;
        *experience = experience.saturating_add(gain);
        let total = *experience;
        let old_level = self.level();
        let old_row = table.level(old_level)?;
        let mut new_level = old_level;
        while new_level < 99 {
            let next = table.level(new_level + 1)?;
            if total < next.experience {
                break;
            }
            new_level += 1;
        }
        if new_level == old_level {
            return None;
        }
        let new_row = table.level(new_level)?;
        let skill_delta = new_row.skill_points.saturating_sub(old_row.skill_points);
        let skill_gain = skill_delta.min(SKILL_POINTS_MAX.saturating_sub(self.skill_points));
        self.skill_points += skill_gain;
        self.stats = BaseStats::from_level(new_row);
        self.max_hp = self
            .max_hp
            .saturating_add(new_row.max_hp.saturating_sub(old_row.max_hp));
        self.max_mp = self
            .max_mp
            .saturating_add(new_row.max_mp.saturating_sub(old_row.max_mp));
        self.levels[vocation] = new_level;
        Some(LevelUp {
            member: 0,
            level: new_level,
            strength: new_row.strength.saturating_sub(old_row.strength),
            resilience: new_row.resilience.saturating_sub(old_row.resilience),
            agility: new_row.agility.saturating_sub(old_row.agility),
            deftness: new_row.deftness.saturating_sub(old_row.deftness),
            charm: new_row.charm.saturating_sub(old_row.charm),
            magical_might: new_row.magical_might.saturating_sub(old_row.magical_might),
            magical_mending: new_row
                .magical_mending
                .saturating_sub(old_row.magical_mending),
            max_hp: new_row.max_hp.saturating_sub(old_row.max_hp),
            max_mp: new_row.max_mp.saturating_sub(old_row.max_mp),
            skill_points: skill_gain,
        })
    }
}

/// A party member's live status word, word 0 of the block `+0x130` points at (HP and MP are
/// its `+4` and `+6`, the rest is not modelled). Bit 0 is **down**, and the follow rule reads
/// it instead of the HP (`0x020391ac`: `(**(uint **)(member + 0x130)) & 1`; `func_02010088`
/// reads the record's own copy, `(*(uint *)(*(member + 0x138) + 0x14)) & 1`).
///
/// It is **not** `hp == 0`:
///
/// - lethal damage sets both (`func_020482e0`),
/// - a non-lethal zero leaves HP at 1 and the word alone (the same function's `param_3`),
/// - restoring HP raises it but touches no bit (`func_02048228`): a healed member that was
///   knocked out stays down while its HP is above 0,
/// - a restore (revive) writes the HP and clears every bit but [`Status::KEPT`]
///   (`func_02048150`),
/// - a load ORs the record's flags into the word (`func_02082d6c`), independently of the HP it
///   copies; the battle's own rebuild (`func_02048b0c`) reads the live block's `+0xA8`, not the
///   record, and only ever sets bit 0.
///
/// The caller keeps one beside each [`Character`]: the record is the save's, the word is the
/// live object's ([`Character::status`], seeded by [`Status::from_record`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Status(u16);

impl Status {
    /// Bit 0: the member is down, knocked out.
    pub const DOWN: u16 = 1;
    /// Bit 2: kept across a restore and a lethal hit (`0x020482e0`, `0x02048150` keep it).
    pub const KEPT: u16 = 4;

    /// The word's bits.
    pub fn word(self) -> u16 {
        self.0
    }

    pub fn is_down(self) -> bool {
        self.0 & Self::DOWN != 0
    }

    pub fn set_down(&mut self, down: bool) {
        if down {
            self.0 |= Self::DOWN;
        } else {
            self.0 &= !Self::DOWN;
        }
    }

    /// `func_02082d6c` (`PartyMember_LoadRecord`): the word's bits 0 to 2, which the load ORs
    /// in from the save's `+0x13E` byte onto the live block (`+0x130` word 0). A member can
    /// load down at full HP, or standing at 0 HP, by its record.
    pub fn from_record(flags: u32) -> Self {
        Self((flags & 0x7) as u16)
    }

    /// `func_020482e0` (`0x020482e0`): `amount` damage, returning the HP it took.
    /// `can_fall` is its `param_3`: when the hit reaches the HP and this is false, the member
    /// is left at 1 HP and the word is untouched; when it is true, HP goes to 0 and bit 0 is
    /// set (every bit but [`Status::KEPT`] cleared).
    pub fn damage(&mut self, member: &mut Character, amount: u16, can_fall: bool) -> u16 {
        if amount < member.hp {
            member.hp -= amount;
            return amount;
        }
        if can_fall {
            let taken = member.hp;
            member.hp = 0;
            self.0 = Self::DOWN | (self.0 & Self::KEPT);
            taken
        } else {
            let taken = member.hp.saturating_sub(1);
            member.hp = 1;
            taken
        }
    }

    /// `func_02048228` (`0x02048228`): restores HP up to the maximum and returns the amount
    /// restored. The word is neither read nor changed, so a knocked-out member healed this way
    /// keeps bit 0.
    pub fn heal(&self, member: &mut Character, amount: u16) -> u16 {
        let missing = member.max_hp.saturating_sub(member.hp);
        let healed = amount.min(missing);
        member.hp += healed;
        healed
    }

    /// `func_02048150` (`0x02048150`): writes the HP (`hp` of 0 restores the maximum when the
    /// member is at 0) and clears every bit but [`Status::KEPT`]. The original also plays the
    /// revival effect when the old word held bit 0; that effect and `param_3` are not modelled.
    pub fn restore(&mut self, member: &mut Character, hp: u16) {
        if hp == 0 {
            if member.hp == 0 {
                member.hp = member.max_hp;
            }
        } else {
            member.hp = hp.min(member.max_hp);
        }
        self.0 &= Self::KEPT;
    }
}

/// One member's level-up, as the battle's result window shows it: the new level and the
/// increases it prints (`func_ov023_021f0a5c` applies the same values).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LevelUp {
    /// Index in [`Party::members`].
    pub member: usize,
    /// Level reached in the current vocation.
    pub level: u8,
    pub strength: u16,
    pub resilience: u16,
    pub agility: u16,
    pub deftness: u16,
    pub charm: u16,
    pub magical_might: u16,
    pub magical_mending: u16,
    pub max_hp: u16,
    pub max_mp: u16,
    /// Skill points the levels handed out, after the pool's cap.
    pub skill_points: u16,
}

/// A stat field of the record's `+0x14C` block: three 10-bit fields per word.
fn stat_field(bytes: &[u8], field: usize) -> u16 {
    let at = 0x14c + 4 * (field / 3);
    let word = u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
    ((word >> (10 * (field % 3))) & 0x3ff) as u16
}

/// An equipment or held-item word: [`NO_ITEM`] and 0 are empty slots.
fn worn(id: u16) -> Option<u16> {
    (id != NO_ITEM && id != 0).then_some(id)
}

/// The party a save restores: members in order (the leader first), the characters kept at
/// the inn, gold and bag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Party {
    pub members: Vec<Character>,
    /// The characters not in the party, kept with Patty (`func_02086778` appends a record to
    /// the same array; the save writes them before the party's, `docs/re/party.md`). The
    /// save's `standby_count` is their number.
    pub standby: Vec<Character>,
    /// The save's party order (`7573`): entry `i` is the member-object id the game gives party
    /// slot `i`; the hero is id 0. The port has no member objects, so a recruit appends the
    /// first free id and a leave drops its entry.
    pub order: Vec<u8>,
    /// The save's standby capacity word (`Main+0x2c38`, `GameState+0x3974`): the list holds
    /// `min(n + 8, 12)` characters (`func_ov003_02160c58`). 0 on the demo.
    pub roster_word: u32,
    /// Gold on hand (`Main+0x2c30`, `GameState+0x3970`).
    pub gold: u32,
    /// Gold in the bank (`Main+0x2c34`, `GameState+0x396c`; `docs/re/facility.md`, § "The bank").
    pub gold_in_bank: u32,
    pub bag: Bag,
    /// The other members on the field, behind the leader ([`PartyField`]).
    pub field: PartyField,
}

impl Party {
    /// A new game: the hero alone, no gold, an empty bag.
    pub fn new_game() -> Self {
        Self {
            members: vec![Character::hero()],
            standby: Vec::new(),
            order: vec![0],
            roster_word: 0,
            gold: 0,
            gold_in_bank: 0,
            bag: Bag::empty(BAG_CAPACITY),
            field: PartyField::default(),
        }
    }

    /// What `Save_UnpackMain` (`0x020a95b4`) restores: party slot `i` is record
    /// `standby_count + i` (the hero first) with held items `i`.
    pub fn from_slot(slot: &Slot<'_>) -> Result<Self, PartyError> {
        let count = usize::from(slot.party_count());
        if count > PARTY_MAX {
            return Err(PartyError::TooManyMembers);
        }
        let standby = usize::from(slot.standby_count());
        if standby + count > ROSTER_CAPACITY + 1 {
            return Err(PartyError::MissingCharacter);
        }
        let mut kept = Vec::with_capacity(standby);
        for index in 0..standby {
            let record = slot.character(index).ok_or(PartyError::MissingCharacter)?;
            kept.push(Character::from_record(&record, [NO_ITEM; HELD_ITEMS]));
        }
        let mut members = Vec::with_capacity(count);
        for i in 0..count {
            let index = standby.checked_add(i).ok_or(PartyError::MissingCharacter)?;
            let record = slot.character(index).ok_or(PartyError::MissingCharacter)?;
            let held = slot.held_items(i).ok_or(PartyError::MissingCharacter)?;
            let mut member = Character::from_record(&record, held);
            // `func_020a95a4`: the member object that gets id 0 (the hero) is given tactic 5
            // after the record's load, whatever `+0x13F` holds.
            if slot.party_order().get(i) == Some(&0) {
                member.tactic = DEFAULT_TACTIC;
            }
            members.push(member);
        }
        let mut order = slot.party_order().to_vec();
        if order.len() != count {
            order = (0..count as u8).collect();
        }
        Ok(Self {
            members,
            standby: kept,
            order,
            roster_word: slot.roster_word(),
            gold: slot.gold_on_hand(),
            gold_in_bank: slot.gold_in_bank(),
            bag: Bag::from_main(slot.block(Block::Main))?,
            field: PartyField::default(),
        })
    }

    /// The leader: the first member, who the world talks to (`0x0200fddc`).
    pub fn leader(&self) -> Option<&Character> {
        self.members.first()
    }

    /// The save's party order list (`7573`).
    pub fn party_order(&self) -> &[u8] {
        &self.order
    }

    /// The characters kept with Patty, in list order.
    pub fn standby(&self) -> &[Character] {
        &self.standby
    }

    /// The standby list's capacity: `min(n + 8, 12)` with `n` held to 4
    /// (`func_ov003_02160c58`).
    pub fn roster_capacity(&self) -> usize {
        (self.roster_word.min(4) as usize + 8).min(ROSTER_CAPACITY)
    }

    /// Applies the level tables to every member, the characters kept at the inn included.
    pub fn apply_level_tables(&mut self, tables: &LevelTables) {
        for member in &mut self.members {
            member.apply_level_tables(tables);
        }
        for member in &mut self.standby {
            member.apply_level_tables(tables);
        }
    }

    /// Calls a standby character up (`ov_003::0216253c`, the "Call Up a Friend" list): it
    /// joins at the end of the party, so the order list gains a free member-object id. The
    /// original refuses when the party already holds four (`cmp r0, #4`, `0x021621a4`) and for
    /// a member in a state its own list turns down; this model tests the party limit.
    pub fn recruit(&mut self, standby: usize) -> Result<(), PartyRefusal> {
        if standby >= self.standby.len() {
            return Err(PartyRefusal::NoSuchStandby);
        }
        if self.members.len() >= PARTY_MAX {
            return Err(PartyRefusal::PartyFull);
        }
        let member = self.standby.remove(standby);
        self.members.push(member);
        let id = (0..=u8::MAX)
            .find(|id| !self.order.contains(id))
            .unwrap_or(self.order.len() as u8);
        self.order.push(id);
        Ok(())
    }

    /// Drops a party member off with Patty (`ov_003::02162ba8`): the member moves to the end
    /// of the standby list, the party closes its ranks and the member's eight held items go
    /// into the bag (message 14/86, "all `<TARGET>`'s unequipped items").
    ///
    /// The original's refusals: the party of one (`0x021621a4`'s neighbours), the fallen
    /// member (`[obj+0x130] & 1`, line 12, "does this place look like a morgue?"), and a full
    /// list (`func_ov003_02160c58` returns no free record, line 69).
    pub fn leave(&mut self, member: usize) -> Result<(), PartyRefusal> {
        if member >= self.members.len() {
            return Err(PartyRefusal::NoSuchMember);
        }
        if member == 0 {
            return Err(PartyRefusal::Leader);
        }
        if self.members.len() == 1 {
            return Err(PartyRefusal::LastMember);
        }
        if self.members[member].hp == 0 {
            return Err(PartyRefusal::Fallen);
        }
        // `func_ov003_02160c58` returns `capacity − standby_count` and the drop-off asks for
        // `free == 0`; the party's records are not in this list, so only the standby count
        // counts (a malformed save above the capacity is not refused, as the original only
        // tests the equality).
        if self.standby.len() == self.roster_capacity() {
            return Err(PartyRefusal::RosterFull);
        }
        // `func_ov017_021b6bb8` adds each held item to the bag and **discards the result**
        // (`func_020a095c`), then `ov_003::02162ba8` appends the record whatever happened: a
        // full bag takes what it can and the rest is lost.
        let index = member;
        for item in self.members[index].held_items.iter().flatten() {
            self.bag.add(*item);
        }
        let mut member = self.members.remove(index);
        member.held_items = [None; HELD_ITEMS];
        self.standby.push(member);
        if index < self.order.len() {
            self.order.remove(index);
        }
        Ok(())
    }

    /// Applies a won battle's experience, gold and drops, and levels the members up, with
    /// the neutral share: every member counts one round and no equipment table is given, so
    /// the counter cancels in every share and no bonus applies. The original increments the
    /// counter once per round for **every** member the battle holds, dead or standing, so the
    /// counter cancels in a battle of a fixed party: this is exact there, and only a member that
    /// joins mid-battle or a worn experience-bonus item differs. [`Party::award_with`] takes the
    /// battle's own counters ([`crate::battle::Battle::passes`]) and the item table.
    pub fn award(
        &mut self,
        experience: u32,
        gold: u32,
        drops: &[u16],
        tables: &LevelTables,
    ) -> Vec<LevelUp> {
        self.award_with(experience, gold, drops, tables, &Share::neutral())
    }

    /// [`Party::award`] with the share's own inputs.
    ///
    /// Experience is shared the way `func_ov023_021f4098` does it: a member who is down
    /// (`func_02061bd8`; this model's `hp == 0`) receives and weighs nothing; for the rest
    ///
    /// ```text
    /// weight = (k + level) × rounds
    /// share  = ⌈ total × weight ÷ Σ weight ⌉      (× 1.05 before the rounding, with the bonus)
    /// ```
    ///
    /// `level` is the member's level in its current vocation (`func_0202053c`, the halfword
    /// at `+0x16c + 2 × vocation`); `rounds` is the battle's per-member counter
    /// ([`Share::rounds`]); `k` is the band of `expadj.nat` the truncated total falls in (4
    /// up to 10,000, 3 up to 20,000, 2 beyond; `func_ov023_021f5534`). The game first
    /// multiplies the total by `1 + (n − 1) ÷ 10` for `n` connected players; this model has
    /// one player, so that factor is exactly 1 (`0x021f4214`).
    ///
    /// The division and the rounding are the original's 32-bit float operations in its order
    /// (`weight ÷ Σ weight` then `× total`, `0x021f4370`), so a share whose exact value the
    /// format cannot represent rounds up where integer arithmetic would not. A sum of 0
    /// counts as 1 (`0x021f4318`), so counters all 0 give every member 0.
    ///
    /// × 1.05 (`0x3f866666`) applies when any worn item's `itembtlprm.nat` record carries
    /// flag bit 16 (`func_0208539c`): the share is then multiplied before the rounding, so
    /// the shares can come to more than the total. The share is added to the current
    /// vocation's experience (`func_ov023_021f5150`), never to the other vocations.
    ///
    /// A level is reached when the row's column 0 (`experience`) is not above the new total
    /// (`func_ov023_021f0a5c`, `func_02082064`): every level gained at once is taken. The
    /// attributes become the new row's, the maxima grow by the row's difference (seeds and
    /// equipment then still count), HP and MP are **not** healed (the game's level-up writes
    /// the maxima, not the current values), and the skill-point pool receives column 10's
    /// difference, held to 2,600 (`iRam021f1224`).
    ///
    /// Gold is added whole and held to [`GOLD_MAX`] (`func_ov023_021f5150`); each drop takes
    /// [`Bag::add`]'s rule. [`Character::apply_level_tables`] must have run before a level-up
    /// is awarded.
    pub fn award_with(
        &mut self,
        experience: u32,
        gold: u32,
        drops: &[u16],
        tables: &LevelTables,
        share: &Share<'_>,
    ) -> Vec<LevelUp> {
        self.gold = self.gold.saturating_add(gold).min(GOLD_MAX);
        for &item in drops {
            self.bag.add(item);
        }
        // `_ffltu([battle + 0x58c0])`: the total is a float, truncated once for the band
        // lookup (`0x021f4240`) and kept whole for the shares (`0x021f4348`).
        let total = experience as f32;
        let band = EXP_BANDS
            .iter()
            .find(|(bound, _)| (total as u32) <= *bound)
            .map_or(2, |(_, k)| *k);
        let k = band as f32;
        let mut weights = [0.0f32; PARTY_MAX];
        for (index, member) in self.members.iter().enumerate().take(PARTY_MAX) {
            if member.hp == 0 {
                continue;
            }
            weights[index] = (k + f32::from(member.level())) * share.rounds[index] as f32;
        }
        // `p3 + (p2 + (p0 + p1))` (`0x021f42e8`), with a sum of 0 taken as 1.
        let mut sum = weights[3] + (weights[2] + (weights[0] + weights[1]));
        if sum == 0.0 {
            sum = 1.0;
        }
        let mut level_ups = Vec::new();
        for (index, &weight) in weights.iter().enumerate() {
            let Some(member) = self.members.get(index) else {
                break;
            };
            if member.hp == 0 {
                continue;
            }
            let mut value = total * (weight / sum);
            if wears_experience_bonus(member, share.equipment) {
                value *= 1.05;
            }
            let amount = rounded_up(value);
            if let Some(level_up) = self.members[index].gain_experience(amount, tables) {
                level_ups.push(LevelUp {
                    member: index,
                    level: self.members[index].level(),
                    ..level_up
                });
            }
        }
        level_ups
    }
}

/// Slots of a follower's queue of its followed member's positions (`0x020391ac`: the queue at
/// `+0x1d0`, eight bytes per (x, z); the head `+0x1cb` and the tail `+0x1cc` are indices modulo
/// 16).
pub const TRAIL_SLOTS: usize = 16;
/// The followed member must be this far from the queue's newest point for one to be appended
/// (`0x020391ac`'s `iVar8 = 0x800`): 0.5 world unit.
pub const TRAIL_SPACING: i32 = 0x800;
/// The spacing while the follower **and** the member it follows are both down (bit 0 of the
/// status word `+0x130`) and fewer than three points wait (`iRam02039714` = `0xe66`, 0.90
/// unit): a corpse trails further behind.
pub const TRAIL_SPACING_DOWN: i32 = 0xe66;
/// The follower consumes the queue's oldest point within this distance of it (`0x801`).
pub const TRAIL_ARRIVE: i32 = 0x801;
/// Top speeds `+0xb4` by the queue's length (`0x020391ac`): `0x9d` under two queued points
/// (2.30 units/s), `0x189` at two (`0x02039710`, the leader's own, 5.76 units/s) and `0x24d`
/// beyond (`0x02039718`, 8.63 units/s: a companion further behind runs faster).
pub const TRAIL_SLOW_SPEED: i32 = 0x9d;
pub const TRAIL_TOP_SPEED: i32 = 0x189;
pub const TRAIL_FAST_SPEED: i32 = 0x24d;
/// Added to the spacing for the catch-up test of `0x020391ac` (`0xb33`, 0.70 unit): a follower
/// whose queue is empty still walks while the member it follows is more than spacing + `0xb33`
/// away (1.2 units at the normal spacing, 1.6 while both are down).
pub const TRAIL_CATCH_UP: i32 = 0xb33;
/// The scene formation's walk stops this close to the leader (`0x1000`, one unit;
/// `0x020391ac`'s `if (iVar3 < 0x1000)`), and runs at the leader's own top speed
/// [`TRAIL_TOP_SPEED`] (`uRam02039710` again).
pub const SCENE_ARRIVE: i32 = 0x1000;
/// The inherited alpha `SetInheritedAlpha` gives a companion standing in a scene formation
/// (`0x1f`, 31: opaque; `0x020391ac`'s step 3-5 branch and `0x020399b0`'s placement).
pub const SCENE_ALPHA: u8 = 0x1f;

/// The scene formation `func_020398b4` (`0x020398b4`) copies onto the party leader's `+0x26c`
/// block: a 0x64-byte record a script (or `Object_Place`, `0x020399c0`) fills. While its mode
/// is not 0, `0x020391ac` leaves the follow queue alone and moves every companion by the block
/// instead: steps 0 to 2 walk it towards the leader at the leader's speed and fade it out, steps
/// 3 to 5 snap it onto the leader. `func_02038508` (`0x02038508`) clears the block, which
/// `func_02039d84` does on leaving the scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SceneFormation {
    /// `+0x26c`: the mode. 0 is none; `Object_Place` (`0x020399c0`) starts a door walk with 1.
    pub mode: u8,
    /// `+0x26d`: the step. A door walk starts at 2 (`Object_Place`); `func_02038598`
    /// (`0x02038598`) advances it 2 → 4/5 past the destination, then 5 ends the walk.
    pub step: u8,
}

impl SceneFormation {
    /// No formation: the follow queue runs as on the field.
    pub const NONE: Self = Self { mode: 0, step: 0 };

    pub fn is_active(self) -> bool {
        self.mode != 0
    }

    /// Steps 0 to 2: the companion walks towards the leader and stands within
    /// [`SCENE_ARRIVE`] (`0x020391ac`'s `bVar1 <= 2`).
    pub fn walks(self) -> bool {
        self.is_active() && self.step <= 2
    }

    /// Steps 3 to 5: the companion is snapped onto the leader (`2 < bVar1` and `bVar1` one of
    /// 3, 4, 5). Any other step over 2 makes the rule return without touching the companion.
    pub fn snaps(self) -> bool {
        self.is_active() && matches!(self.step, 3..=5)
    }
}

/// A member's state byte `+0xbe`, set by `Character_SetState` (`0x02033b78`): idle.
pub const STATE_IDLE: u8 = 0;
/// Walking (`Character_AdvanceWalk` `0x0203349c` advances only from this state).
pub const STATE_WALK: u8 = 1;
/// The battle-transition state. `0x020391ac` copies it from the followed member to every
/// follower and returns before the queue, the facing and `+0xb4` (`Character_SetState(2)`).
pub const STATE_MIRROR: u8 = 2;

/// One follower's queue of the member it follows (`0x020391ac`): up to sixteen (x, z) pairs,
/// a head and a tail. The rule appends the followed member's position when it is more than
/// [`TRAIL_SPACING`] from the newest point, walks to the oldest one and consumes it within
/// [`TRAIL_ARRIVE`], so the companion traces the followed member's steps half a unit apart.
///
/// The queue is empty (head = tail = 0, nothing recorded) until the followed member moves:
/// that is what a melonDS state of a party of four shows after the party is placed on a map
/// (`build/melonds/dq9.ml1`, all four at the same pose).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Trail {
    points: [[i32; 2]; TRAIL_SLOTS],
    head: u8,
    tail: u8,
    started: bool,
}

impl Default for Trail {
    fn default() -> Self {
        Self {
            points: [[0; 2]; TRAIL_SLOTS],
            head: 0,
            tail: 0,
            started: false,
        }
    }
}

/// What one update of the follower rule asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrailStep {
    /// The queue's oldest point, to walk to; `None` leaves the member standing.
    pub target: Option<[i32; 2]>,
    /// `+0xb4`, the top speed of this update.
    pub max_speed: i32,
    /// Points waiting, `(head − tail) & 15`.
    pub gap: u8,
}

impl Trail {
    /// Points waiting in the queue.
    pub fn gap(&self) -> u8 {
        self.head.wrapping_sub(self.tail) & 0x0f
    }

    /// The newest point recorded, for the reports.
    pub fn newest(&self) -> [i32; 2] {
        self.points[usize::from(self.head)]
    }

    /// Empties the queue as `func_02039d24` (`0x02039d24`) does when the party is placed or a
    /// scene formation snaps a companion onto the leader: head and tail to 0, not started, the
    /// sixteen points zeroed.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// `0x020391ac` on one update, after the follower's own generic update. `own` and
    /// `followed` are x and z in `fx32`; `moving` is the followed member's animation kind 1..5
    /// (its walking state), the gate that starts the queue the first time;
    /// `followed_distance` is the horizontal distance to the member it follows, which makes a
    /// companion with an empty queue keep walking while that member is far; `both_down` is bit
    /// 0 of the status word `+0x130` on both of them.
    pub fn step(
        &mut self,
        own: [i32; 2],
        followed: [i32; 2],
        moving: bool,
        followed_distance: i32,
        both_down: bool,
    ) -> TrailStep {
        if !self.started {
            if !moving {
                return TrailStep {
                    target: None,
                    max_speed: TRAIL_SLOW_SPEED,
                    gap: 0,
                };
            }
            self.started = true;
            self.points[usize::from(self.head)] = followed;
        }
        // The spacing the queue is fed at, and the one the catch-up test adds `0xb33` to: a
        // wider one while both members are down and fewer than three points wait.
        let spacing = if both_down && self.gap() < 3 {
            TRAIL_SPACING_DOWN
        } else {
            TRAIL_SPACING
        };
        if planar(followed, self.points[usize::from(self.head)]) > spacing {
            self.head = (self.head + 1) & 0x0f;
            self.points[usize::from(self.head)] = followed;
        }
        let gap = self.gap();
        let max_speed = match gap {
            0 | 1 => TRAIL_SLOW_SPEED,
            2 => TRAIL_TOP_SPEED,
            _ => TRAIL_FAST_SPEED,
        };
        let target = self.points[usize::from(self.tail)];
        // `func_02046b08(GameResources+0x36fc)` gates the catch-up alone; the caller applies it
        // (an active field task keeps an empty queue from catching up, `PartyField`).
        let walking = gap > 0 || spacing + TRAIL_CATCH_UP < followed_distance;
        if !walking {
            return TrailStep {
                target: None,
                max_speed,
                gap,
            };
        }
        if self.tail != self.head && planar(own, target) < TRAIL_ARRIVE {
            self.tail = (self.tail + 1) & 0x0f;
        }
        TrailStep {
            target: Some(target),
            max_speed,
            gap,
        }
    }
}

/// Horizontal `VEC_Distance` of two (x, z) pairs (`fx::mag` of the 3D vector with y = 0).
fn planar(a: [i32; 2], b: [i32; 2]) -> i32 {
    crate::fx::mag([a[0] - b[0], 0, a[1] - b[1]])
}

/// One companion on the field: its body, its queue of the positions of the member it follows,
/// the distance it covered on the last update and what the rule asked for at its end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Follower {
    hero: Hero,
    trail: Trail,
    moved: i32,
    /// `+0xae`: the heading the rule set at the end of the last update, used by the next one.
    heading: i32,
    /// `+0xb4`: the top speed the rule set at the end of the last update.
    max_speed: i32,
    /// `+0xbe`: the state byte (`Character_SetState` `0x02033b78`); 1 walks, 2 is the
    /// battle-transition state a member mirrors from the one it follows.
    state: u8,
    /// The inherited alpha, 0 to 31 (`SetInheritedAlpha`): 31 normally, `31 - fade` while a
    /// scene formation walks the companion towards the leader (`0x020391ac`).
    alpha: u8,
    /// `+0x268`, the fade accumulator the formation's walk adds `1.5 × ticks` to; the field
    /// branch keeps it at 0.
    fade: i32,
}

impl Follower {
    /// The follower's body (`+0x44`, `+0x54`; see [`Hero`]).
    pub fn hero(&self) -> &Hero {
        &self.hero
    }

    /// The state byte `+0xbe` the last rule pass left: [`STATE_IDLE`], [`STATE_WALK`] or
    /// [`STATE_MIRROR`].
    pub fn state(&self) -> u8 {
        self.state
    }

    /// Horizontal distance covered on the last update, `fx32`; the application turns it into
    /// the gait (`Gait::from_speed`).
    pub fn moved(&self) -> i32 {
        self.moved
    }

    /// The queue of the followed member's positions.
    pub fn trail(&self) -> &Trail {
        &self.trail
    }

    /// The inherited alpha `SetInheritedAlpha` last set, 0 (invisible) to 31 (opaque).
    pub fn alpha(&self) -> u8 {
        self.alpha
    }
}

/// The party's other members on the field, behind the leader. Each one follows the member
/// before it in the party order through its own [`Trail`] (`0x020391ac` reads the followed
/// index at `+0x1c8` and the leader's at `+0x1ca`; `ov_017::02190884` and `0x020391ac`'s
/// formation set the chain, and a melonDS state of a save's party of four shows it as
/// `0 ← 3 ← 2 ← 1` in the order `[0, 3, 2, 1]`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PartyField {
    followers: Vec<Follower>,
    /// The leader's scene formation (`+0x26c`), which replaces the queue while it is active.
    formation: SceneFormation,
    /// `func_02046b08(GameResources+0x36fc) == 0` is false: the game's field-task list holds a
    /// node, so a companion with an empty queue does not catch up (`0x020391ac`).
    field_tasks: bool,
}

impl PartyField {
    pub fn is_empty(&self) -> bool {
        self.followers.is_empty()
    }

    pub fn len(&self) -> usize {
        self.followers.len()
    }

    pub fn followers(&self) -> &[Follower] {
        &self.followers
    }

    /// The (x, z) of every companion in world units, hero excluded: the map screen's dots.
    pub fn positions(&self) -> impl Iterator<Item = (f32, f32)> + '_ {
        self.followers.iter().map(|f| {
            let at = f.hero.position();
            (at.x, at.z)
        })
    }

    /// `count` companions standing on the leader's pose. `ov_017::0218f064` creates every
    /// member at `Save_Warp+0x10`, the point the party arrives at, so they start together and
    /// the queues fill from the leader's steps.
    pub fn place(&mut self, leader: Fx3, angle: i32, count: usize) {
        let count = count.min(PARTY_MAX - 1);
        self.followers.clear();
        self.followers.extend((0..count).map(|_| Follower {
            hero: Hero::place(leader, angle),
            trail: Trail::default(),
            moved: 0,
            heading: angle,
            max_speed: 0,
            state: STATE_IDLE,
            alpha: SCENE_ALPHA,
            fade: 0,
        }));
    }

    /// The leader's scene formation (`+0x26c`), the scripted placement that replaces the follow
    /// queue while it runs. [`SceneFormation::NONE`] (the default) is the field.
    pub fn set_formation(&mut self, formation: SceneFormation) {
        self.formation = formation;
    }

    pub fn formation(&self) -> SceneFormation {
        self.formation
    }

    /// One update of the leader's formation walk (`func_02038598`, `0x020385a8`), which
    /// advances the leader's block before `0x020391ac` reads it:
    ///
    /// - steps 0 to 2 turn and walk the leader to the destination; past it the walk goes to
    ///   step 4 (the doors' snap, `*(leader + 0x288) < local_50` in `0x02038598`) or 6 (a map
    ///   change). **The port runs no walk**: its map arrival already stands at the
    ///   destination and its traversal is a teleport, so a walking formation goes straight to
    ///   4;
    /// - step 4 ends its animation into step 5 (the companion is snapped both ways);
    /// - step 5 ends the walk and clears the block (`func_02038508`, `0x02038518`).
    ///
    /// A formation that is not active is left alone. The hidden flag `+0x1ce` bit 2 and the
    /// camera sides `+0x26f` `0x02038598` also drives are not modelled.
    pub fn advance_formation(&mut self) {
        if !self.formation.is_active() {
            return;
        }
        self.formation = match self.formation.step {
            0..=2 => SceneFormation {
                step: 4,
                ..self.formation
            },
            4 => SceneFormation {
                step: 5,
                ..self.formation
            },
            5 => SceneFormation::NONE,
            _ => self.formation,
        };
    }

    /// Whether the list at `GameResources+0x36fc` (the **field-task list [hypothesis]**: 8-byte
    /// nodes with a byte id, pushed by the quest and warp handlers) holds a node:
    /// `func_02046b08` (`0x02046b08`) tests its head. The list is empty on the field (the
    /// default, so an empty queue catches up); a node linked into it stops a companion with an
    /// empty queue from catching up.
    pub fn set_field_tasks(&mut self, active: bool) {
        self.field_tasks = active;
    }

    /// One field update of every companion, leader first. `down` is the status bit 0 of each
    /// party member (`+0x130`), leader first: two members both down space their queue at
    /// [`TRAIL_SPACING_DOWN`]. `leader_angle` is the leader's model angle `+0x54` and
    /// `leader_state` its state byte `+0xbe`, which the first companion copies from the member
    /// it follows (the next ones read the previous companion's). The order is the original's
    /// (`0x02037d8`: the generic update, then the rule): the companion moves with the heading
    /// and top speed the rule asked for at the end of the previous update, and the rule then
    /// reads the pose it has now.
    ///
    /// Three branches of `0x020391ac` come before the queue:
    ///
    /// - the followed member in [`STATE_MIRROR`] sets the companion to the same state
    ///   (`Character_SetState(2)` `0x02033b78`) and the rule returns; leaving it sets the
    ///   companion back to [`STATE_IDLE`] and the rule continues in the same update;
    /// - the **leader's** scene formation (`+0x26c`, [`PartyField::set_formation`]) replaces
    ///   the queue: steps 3 to 5 put the companion on the leader's pose, empty its queue and
    ///   set [`SCENE_ALPHA`]; steps 0 to 2 turn it towards the leader, walk at
    ///   [`TRAIL_TOP_SPEED`] until [`SCENE_ARRIVE`] and fade it out by `1.5 × ticks` per
    ///   update from [`SCENE_ALPHA`];
    /// - a companion whose own fall speed `+0xac` is not 0 is airborne: in the walking branch
    ///   its facing and model angle snap to the followed member's `+0x54` (`0x02033874`) and
    ///   it takes [`STATE_IDLE`] instead of walking.
    ///
    /// The catch-up of an empty queue also reads `func_02046b08(GameResources+0x36fc)`
    /// (`0x02046b08`): it runs only while the game's field-task list is empty
    /// ([`PartyField::set_field_tasks`]).
    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        world: &CollisionWorld,
        leader: Fx3,
        leader_walking: bool,
        leader_angle: i32,
        leader_state: u8,
        down: &[bool],
        ticks: i32,
    ) {
        let mut followed = [leader[0], leader[2]];
        let mut moving = leader_walking;
        let mut followed_angle = leader_angle;
        let mut followed_state = leader_state;
        let mut followed_down = down.first().copied().unwrap_or(false);
        let formation = self.formation;
        let catch_up = !self.field_tasks;
        for (index, follower) in self.followers.iter_mut().enumerate() {
            let before = follower.hero.position_fx();
            follower
                .hero
                .step_toward(world, follower.heading, follower.max_speed, ticks);
            let after = follower.hero.position_fx();
            let own = [after[0], after[2]];
            follower.moved = planar(own, [before[0], before[2]]);
            let own_down = down.get(index + 1).copied().unwrap_or(false);
            if followed_state == STATE_MIRROR {
                // 0x020391ac: the followed member is in state 2, so the companion takes it
                // and the rule returns. `+0xb4` and the facing stay as they were; a state
                // other than 1 does not walk (`0x0203349c`).
                follower.state = STATE_MIRROR;
                follower.max_speed = 0;
            } else {
                if follower.state == STATE_MIRROR {
                    // `Character_SetState(0)` on the way out; the rule then continues.
                    follower.state = STATE_IDLE;
                }
                if formation.is_active() {
                    // `0x020391ac`: the leader's `+0x26c` is set, so the rule returns before
                    // the queue, the facing and `+0xb4` of the field branch are used.
                    if formation.snaps() {
                        // Steps 3 to 5: `Vector3i::operator=(+0x44, leader+0x44)` on all
                        // three axes, `func_02039d24` empties the queue, alpha 31,
                        // `Character_SetState(0)` and bit 2 of `+0x1ce`.
                        follower.fade = 0;
                        follower.hero.snap_pose(leader);
                        follower.trail.clear();
                        follower.alpha = SCENE_ALPHA;
                        follower.max_speed = 0;
                        follower.state = STATE_IDLE;
                    } else if formation.walks() {
                        // Steps 0 to 2: turn to the leader, walk at `0x189` until one unit
                        // away, and fade: `SetInheritedAlpha(0x1f - +0x268)` then
                        // `+0x268 += 1.5 × ticks` (`0x3fc00000`), held at 0x1f.
                        let delta = [leader[0] - own[0], 0, leader[2] - own[1]];
                        let distance = crate::fx::mag(delta);
                        let direction = crate::fx::normalize(delta);
                        follower.heading = crate::fx::atan2(direction[0], direction[2]);
                        follower.max_speed = if distance < SCENE_ARRIVE {
                            // `Character_SetState(0)`: `+0xb4` stays, the state stands it.
                            0
                        } else {
                            TRAIL_TOP_SPEED
                        };
                        follower.state = if follower.max_speed > 0 {
                            STATE_WALK
                        } else {
                            STATE_IDLE
                        };
                        follower.alpha = SCENE_ALPHA.saturating_sub(follower.fade as u8);
                        follower.fade = (follower.fade + 3 * ticks / 2).min(i32::from(SCENE_ALPHA));
                    }
                } else {
                    // `+0x268 = 0` in the field branch.
                    follower.fade = 0;
                    let step = follower.trail.step(
                        own,
                        followed,
                        moving,
                        planar(own, followed),
                        own_down && followed_down,
                    );
                    // `bVar10` of 0x020391ac: the own fall speed `+0xac`, read after the
                    // generic update; it forces the walking branch even with an empty queue.
                    let airborne = follower.hero.is_airborne();
                    // `func_02046b08(GameResources+0x36fc)`: an empty queue only catches up
                    // while the field-task list is empty.
                    let target = if step.gap > 0 || catch_up {
                        step.target
                    } else {
                        None
                    };
                    if airborne {
                        // 0x02033874: the facing and the model angle take the followed
                        // member's `+0x54`; `Character_SetState(0)` then stands the companion.
                        follower.hero.snap_facing(followed_angle);
                        follower.heading = follower.hero.angle();
                        follower.max_speed = 0;
                        follower.state = STATE_IDLE;
                    } else if let Some(target) = target {
                        let delta =
                            crate::fx::normalize([target[0] - own[0], 0, target[1] - own[1]]);
                        follower.heading = crate::fx::atan2(delta[0], delta[2]);
                        follower.max_speed = step.max_speed;
                        follower.state = STATE_WALK;
                    } else {
                        follower.heading = follower.hero.angle();
                        follower.max_speed = 0;
                        follower.state = STATE_IDLE;
                    }
                }
            }
            followed = own;
            moving = follower.hero.is_walking();
            followed_angle = follower.hero.angle();
            followed_state = follower.state;
            followed_down = own_down;
        }
    }
}

/// The inputs `func_ov023_021f4098` takes besides the battle's totals.
#[derive(Debug, Clone, Copy)]
pub struct Share<'a> {
    /// The battle's counter for each party slot, in party order: `[[member + 0x19c] + 8]`
    /// (`func_02053dfc`). The battle installs the block and clears the counter
    /// (`func_02053da0`, `0x02053db0`), then adds one for each member it holds on every pass of
    /// its round (`func_02053dd0`, `ov_026::021dacb0`), unless bit 0 of
    /// `[[member + 0x138] + 0x14]` holds it. The call site tests the slot's presence, not its
    /// HP, so every member present from the start carries the same count and the counter
    /// cancels in every share; it only separates a member that joins mid-battle (fewer passes)
    /// or one the gate holds (0, hence 0 experience). [`crate::battle::Battle::passes`] gives
    /// the battle's own. **[unknown]**: what bit 0 of `live + 0xA8` (`member + 0x138` points at
    /// the live record's `+0x94`) means.
    pub rounds: [u32; PARTY_MAX],
    /// `itembtlprm.nat`, for the experience bonus; `None` applies none.
    pub equipment: Option<&'a BattleParams>,
}

impl<'a> Share<'a> {
    /// One round for every slot and no equipment table: the counter cancels in every share
    /// and no bonus applies, so the split is the level weight alone.
    pub fn neutral() -> Self {
        Self {
            rounds: [1; PARTY_MAX],
            equipment: None,
        }
    }
}

/// `⌈ value ⌉` as the original rounds it (`0x021f43a8`): truncate, and add 1.0 when the
/// fraction is above 0, then truncate again.
fn rounded_up(value: f32) -> u32 {
    let truncated = value.trunc();
    let fraction = value - truncated;
    let adjusted = if 0.0 < fraction { value + 1.0 } else { value };
    adjusted as u32
}

/// Whether a worn item's `itembtlprm.nat` record carries flag bit 16 (`func_0208539c`, which
/// walks the eight equipment slots of the live member).
fn wears_experience_bonus(member: &Character, equipment: Option<&BattleParams>) -> bool {
    let Some(equipment) = equipment else {
        return false;
    };
    EquipSlot::ALL.iter().any(|&slot| {
        member
            .equipment
            .get(slot)
            .and_then(|id| equipment.find(id as i16))
            .is_some_and(|param| param.experience_bonus())
    })
}

/// Why Patty turns a party change down (`ov_003::0216201c`, `ov_003::02162ba8`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartyRefusal {
    /// The party index is past its members.
    NoSuchMember,
    /// The standby index is past the characters kept at the inn.
    NoSuchStandby,
    /// Four members are already in the party (`cmp r0, #4`, `0x021621a4`).
    PartyFull,
    /// The leader (the hero) cannot be left with Patty.
    Leader,
    /// The party would hold nobody (`0x021621a4`'s own count test).
    LastMember,
    /// A fallen member cannot be dropped off (line 12).
    Fallen,
    /// The character list holds no free record (`func_ov003_02160c58`, line 69).
    RosterFull,
}

impl core::fmt::Display for PartyRefusal {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(match self {
            Self::NoSuchMember => "no such party member",
            Self::NoSuchStandby => "no standby character",
            Self::PartyFull => "the party already holds four",
            Self::Leader => "the leader cannot leave the party",
            Self::LastMember => "the party would hold nobody",
            Self::Fallen => "a fallen member cannot be left at the inn",
            Self::RosterFull => "the character list is full",
        })
    }
}

impl std::error::Error for PartyRefusal {}

/// Why a party could not be read from a slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartyError {
    /// The party count says more than four members.
    TooManyMembers,
    /// A member's record (or its held items) is past the block.
    MissingCharacter,
    /// The bag's capacity does not fit its block.
    BadBag,
}

impl core::fmt::Display for PartyError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(match self {
            Self::TooManyMembers => "the save holds more than four party members",
            Self::MissingCharacter => "the save's party points past its character records",
            Self::BadBag => "the save's bag does not fit its block",
        })
    }
}

impl std::error::Error for PartyError {}

#[cfg(test)]
mod tests {
    use super::*;
    use dq9_formats::save::{FILE_SIZE, Save};

    fn blank_save() -> Vec<u8> {
        vec![0; FILE_SIZE]
    }

    /// A slot with two party members (records 1 and 2), held items, gold and a small bag.
    fn party_save() -> Save {
        fn record(bytes: &mut [u8], n: usize, name: [u8; NAME_LEN], vocation: u8) {
            let at = 136 + n * 572;
            bytes[at + 0x140..at + 0x140 + NAME_LEN].copy_from_slice(&name);
            bytes[at + 2 + 6] = 7; // level 7 in the Minstrel
            bytes[at + 28 + 4 * 6..at + 32 + 4 * 6].copy_from_slice(&42u32.to_le_bytes());
            bytes[at + 80] = vocation;
            bytes[at + 244..at + 246].copy_from_slice(&9u16.to_le_bytes());
            bytes[at + 352..at + 354].copy_from_slice(&13007u16.to_le_bytes());
            bytes[at + 366..at + 368].copy_from_slice(&20004u16.to_le_bytes());
            bytes[at + 372] = 1; // a woman
            // +0x14C: word 2 fields 7 and 8 are the current HP and MP (30/12), word 3
            // fields 9 and 10 the maxima (40/20) — `func_020830cc`'s layout.
            let word = (30u32 << 10) | (12u32 << 20);
            bytes[at + 0x154..at + 0x158].copy_from_slice(&word.to_le_bytes());
            let word = 40u32 | (20u32 << 10);
            bytes[at + 0x158..at + 0x15c].copy_from_slice(&word.to_le_bytes());
        }

        let mut bytes = blank_save();
        bytes[7572] = 1; // standby
        bytes[7573..7575].copy_from_slice(&[0, 1]); // party order
        bytes[7577] = 2; // party count
        for (i, id) in [22159u16, NO_ITEM].iter().enumerate() {
            let at = 7578 + 2 * i;
            bytes[at..at + 2].copy_from_slice(&id.to_le_bytes());
        }
        bytes[11448..11452].copy_from_slice(&1234u32.to_le_bytes());
        record(&mut bytes, 1, [0x12, 0x2f, 0, 0, 0, 0, 0, 0, 0, 0], 6);
        record(&mut bytes, 2, [0x30, 0, 0, 0, 0, 0, 0, 0, 0, 0], 1);

        let bag = 136 + BAG_OFFSET;
        bytes[bag + 8..bag + 10].copy_from_slice(&3u16.to_le_bytes());
        for (i, id) in [22159u16, 22000, NO_ITEM].iter().enumerate() {
            let at = bag + BAG_HEADER + 2 * i;
            bytes[at..at + 2].copy_from_slice(&id.to_le_bytes());
        }
        for (i, n) in [2u8, 1, 0].iter().enumerate() {
            bytes[bag + BAG_HEADER + 6 + i] = *n;
        }
        Save::parse(&bytes).unwrap()
    }

    #[test]
    fn new_game_is_the_hero_alone_with_the_creation_equipment() {
        let party = Party::new_game();
        assert_eq!(party.members.len(), 1);
        let hero = party.leader().unwrap();
        assert_eq!(hero.vocation, NOVICE_VOCATION);
        assert_eq!(hero.levels, [1; VOCATION_COUNT]);
        assert_eq!(hero.experience, [0; VOCATION_COUNT]);
        assert_eq!(hero.sex, Sex::Man);
        assert_eq!(hero.name(), []);
        assert_eq!(hero.equipment.weapon, Some(crate::state::NEW_GAME_WEAPON));
        assert_eq!(hero.equipment.torso, Some(NEW_GAME_ARMOUR));
        assert_eq!(hero.equipment.legs, Some(NEW_GAME_LEGWEAR));
        assert_eq!(hero.equipment.feet, Some(NEW_GAME_FOOTWEAR));
        assert_eq!(hero.equipment.head, None);
        assert_eq!(party.gold, 0);
        assert_eq!(party.bag.capacity(), BAG_CAPACITY);
        assert!(party.bag.is_empty());
    }

    #[test]
    fn a_slot_restores_its_members_in_order_with_held_items_and_bag() {
        let save = party_save();
        let party = Party::from_slot(&save.slot(0).unwrap()).unwrap();
        assert_eq!(party.members.len(), 2);
        let hero = &party.members[0];
        assert_eq!(hero.name(), [0x12, 0x2f]);
        assert_eq!(hero.vocation, 6);
        assert_eq!(hero.levels[6], 7);
        assert_eq!(hero.experience_in(6), 42);
        assert_eq!(hero.skill_points, 9);
        assert_eq!(hero.sex, Sex::Woman);
        assert_eq!(hero.equipment.torso, Some(13007));
        assert_eq!(hero.equipment.weapon, Some(20004));
        assert_eq!(hero.equipment.head, None);
        assert_eq!(hero.held_items[0], Some(22159));
        assert_eq!(hero.held_items[1], None);
        assert_eq!((hero.hp, hero.mp), (30, 12));
        assert_eq!((hero.max_hp, hero.max_mp), (40, 20));
        assert_eq!(party.members[1].vocation, 1);
        assert_eq!(party.gold, 1234);
        assert_eq!(party.bag.capacity(), 3);
        assert_eq!(party.bag.count(22159), 2);
        assert_eq!(party.bag.count(22000), 1);
        assert_eq!(party.bag.count(20004), 0);
        assert_eq!(party.bag.slots()[2], ItemStack::default());
        // The look the rig builds is the record's own (`HeroLook::from_character`), read from
        // the same record as the equipment: the two cannot drift apart at the parse.
        for (i, member) in party.members.iter().enumerate() {
            let record = save.slot(0).unwrap().character(1 + i).unwrap();
            assert_eq!(member.look, HeroLook::from_character(&record));
            assert_eq!(member.look.armour, Some(13007));
            assert_eq!(member.look.sex, Sex::Woman, "+372 bit 0");
        }
        // A party restored from a save places no companion until its map loads.
        assert!(party.field.is_empty());
    }

    #[test]
    fn a_wounded_record_reloads_wounded_and_keeps_its_maxima() {
        let save = party_save();
        let mut party = Party::from_slot(&save.slot(0).unwrap()).unwrap();
        let hero = &party.members[0];
        assert_eq!((hero.hp, hero.max_hp), (30, 40));
        assert_eq!((hero.mp, hero.max_mp), (12, 20));
        // The level tables supply the attributes and would supply the maxima of a character
        // that has none; a restored character keeps both its own maxima and its current
        // value (`func_02082fc4` recomputes only the maxima).
        let tables = synthetic_tables(&level_file());
        party.apply_level_tables(&tables);
        let hero = &party.members[0];
        assert_ne!(
            hero.stats,
            BaseStats::default(),
            "the level fixed the tables"
        );
        assert_eq!((hero.hp, hero.max_hp), (30, 40));
        assert_eq!((hero.mp, hero.max_mp), (12, 20));
        // A fallen member stays down: its maximum is established, so nothing fills its HP.
        party.members[0].hp = 0;
        party.apply_level_tables(&tables);
        assert_eq!(party.members[0].hp, 0);
    }

    #[test]
    fn a_removal_takes_copies_and_frees_the_slot_at_nought() {
        let mut bag = Bag::empty(4);
        bag.add_copies(22000, 5);
        bag.add_copies(22001, 3);
        assert_eq!(bag.remove(22000, 2), 2);
        assert_eq!(bag.count(22000), 3);
        assert_eq!(
            bag.slots()[0],
            ItemStack {
                item: Some(22000),
                quantity: 3
            }
        );
        assert_eq!(bag.slots()[1].item, Some(22001), "the next stack stays put");
        // More than the bag holds removes what there is, and the slot is freed.
        assert_eq!(bag.remove(22000, 9), 3);
        assert_eq!(bag.slots()[0], ItemStack::default());
        assert_eq!(bag.remove(22000, 1), 0);
        assert_eq!(bag.remove(22001, 0), 0);
        assert_eq!(bag.count(22001), 3);
    }

    #[test]
    fn more_than_four_members_is_rejected() {
        let mut bytes = blank_save();
        bytes[7577] = 5;
        let save = Save::parse(&bytes).unwrap();
        assert_eq!(
            Party::from_slot(&save.slot(0).unwrap()),
            Err(PartyError::TooManyMembers)
        );
    }

    #[test]
    fn a_member_past_the_character_records_is_rejected() {
        let mut bytes = blank_save();
        bytes[7572] = 13;
        bytes[7577] = 1;
        let save = Save::parse(&bytes).unwrap();
        assert_eq!(
            Party::from_slot(&save.slot(0).unwrap()),
            Err(PartyError::MissingCharacter)
        );
    }

    /// Patty's two moves keep the save's arrangement: a recruit appends at the end and takes
    /// the first free order id; a leave closes the ranks, drops the order entry and puts the
    /// member's held items in the bag (`ov_003::0216253c`, `ov_003::02162ba8`).
    #[test]
    fn a_recruit_appends_and_a_leave_moves_the_member_to_standby() {
        let save = party_save();
        let mut party = Party::from_slot(&save.slot(0).unwrap()).unwrap();
        assert_eq!(party.party_order(), [0, 1]);

        party.recruit(0).unwrap();
        assert_eq!(party.members.len(), 3);
        assert!(party.standby.is_empty());
        assert_eq!(party.party_order(), [0, 1, 2]);

        party.members[1].held_items[0] = Some(22000);
        let before = party.bag.count(22000);
        party.leave(1).unwrap();
        assert_eq!(party.members.len(), 2);
        assert_eq!(party.standby.len(), 1);
        assert_eq!(party.party_order(), [0, 2]);
        assert_eq!(party.bag.count(22000), before + 1);
        assert_eq!(party.members[1].held_items, [None; HELD_ITEMS]);
    }

    /// The original's refusals: a full party, a full list, the leader, a fallen member and a
    /// bag that cannot take the held items.
    #[test]
    fn the_party_limits_and_refusals_are_the_originals() {
        let save = party_save();
        let start = Party::from_slot(&save.slot(0).unwrap()).unwrap();

        let mut party = start.clone();
        assert_eq!(party.recruit(1), Err(PartyRefusal::NoSuchStandby));
        let mut four = start.clone();
        four.members = vec![Character::hero(); PARTY_MAX];
        four.order = vec![0, 1, 2, 3];
        assert_eq!(four.clone().recruit(0), Err(PartyRefusal::PartyFull));

        let mut party = start.clone();
        assert_eq!(party.leave(0), Err(PartyRefusal::Leader));
        let mut alone = start.clone();
        alone.members.truncate(1);
        alone.order.truncate(1);
        assert_eq!(alone.clone().leave(0), Err(PartyRefusal::Leader));

        let mut fallen = start.clone();
        fallen.members[1].hp = 0;
        assert_eq!(fallen.leave(1), Err(PartyRefusal::Fallen));

        // The list holds min(n + 8, 12): n = 0 caps it at 8, and the drop-off asks for a free
        // one whatever the party holds (the party's records are not in this list).
        let mut full = start.clone();
        full.standby = vec![Character::hero(); 8];
        assert_eq!(full.leave(1), Err(PartyRefusal::RosterFull));
        let mut room = start.clone();
        room.roster_word = 4; // capacity 12
        room.standby = vec![Character::hero(); 10];
        room.leave(1).unwrap();
        assert_eq!(room.standby.len(), 11);

        // `func_ov017_021b6bb8` ignores its bag add's result: a full bag loses the held
        // items but the member still leaves.
        let mut tight = start.clone();
        tight.bag = Bag::empty(0);
        tight.members[1].held_items[0] = Some(22000);
        tight.leave(1).unwrap();
        assert_eq!(tight.members.len(), 1);
        assert_eq!(tight.standby.len(), start.standby.len() + 1);
        assert_eq!(tight.bag.count(22000), 0, "the item is lost");

        // The original tests `free == 0`, not `standby > capacity`.
        let mut above = start.clone();
        above.standby = vec![Character::hero(); 9];
        above.leave(1).unwrap();
        assert_eq!(above.standby.len(), 10);
    }

    #[test]
    fn a_bag_capacity_larger_than_its_block_is_rejected() {
        let mut bytes = blank_save();
        bytes[136 + BAG_OFFSET + 8..136 + BAG_OFFSET + 10].copy_from_slice(&u16::MAX.to_le_bytes());
        let save = Save::parse(&bytes).unwrap();
        assert_eq!(
            Party::from_slot(&save.slot(0).unwrap()),
            Err(PartyError::BadBag)
        );
    }

    #[test]
    fn level_tables_fill_the_hero_attributes_and_health() {
        let files: [Vec<u8>; VOCATION_COUNT] = core::array::from_fn(|_| level_file());
        let files: [&[u8]; VOCATION_COUNT] = files.each_ref().map(Vec::as_slice);
        let tables = LevelTables::parse(files).unwrap();
        let mut party = Party::new_game();
        party.apply_level_tables(&tables);
        let hero = &party.members[0];
        assert_eq!(
            hero.stats,
            BaseStats {
                strength: 40,
                resilience: 41,
                agility: 42,
                deftness: 43,
                charm: 44,
                magical_might: 45,
                magical_mending: 46,
            }
        );
        assert_eq!((hero.max_hp, hero.max_mp), (47, 48));
        assert_eq!((hero.hp, hero.mp), (47, 48));
    }

    /// A synthetic equipment member: `(id, stats index, attack, rates, attributes)`.
    fn equipment_member(entries: &[(u16, u16, u32, u32, u32)]) -> Vec<u8> {
        const RECORD: usize = 0x20;
        let count = entries.len();
        let records = 12 + count * RECORD;
        let mut data = vec![0u8; records + count * RECORD];
        data[..2].copy_from_slice(&(count as u16).to_le_bytes());
        for (i, &(id, stats_index, attack, rates, attributes)) in entries.iter().enumerate() {
            let at = 12 + i * RECORD;
            data[at..at + 4].copy_from_slice(&u32::from(stats_index).to_le_bytes());
            data[at + 0x18..at + 0x1a].copy_from_slice(&id.to_le_bytes());
            let stats_at = records + usize::from(stats_index) * RECORD;
            data[stats_at + 0x08..stats_at + 0x0c].copy_from_slice(&attack.to_le_bytes());
            data[stats_at + 0x0c..stats_at + 0x10].copy_from_slice(&rates.to_le_bytes());
            data[stats_at + 0x10..stats_at + 0x14].copy_from_slice(&attributes.to_le_bytes());
        }
        data
    }

    /// `itembtlprm.nat` with the opening equipment: copper sword, celestial costume and a
    /// shield whose first resistance byte is −20 (element 1).
    fn battle_params() -> BattleParams {
        let mut records = Vec::new();
        for (id, element, resistance) in [(20004u16, 0u32, 0i8), (13007, 0, 0), (21000, 0, -20)] {
            let mut record = [0u8; 44];
            record[..4].copy_from_slice(&(element << 23).to_le_bytes());
            record[0x14] = resistance as u8;
            record[0x28..0x2a].copy_from_slice(&(id as i16).to_le_bytes());
            records.extend(record);
        }
        let mut data = (3u32).to_le_bytes().to_vec();
        data.extend(records);
        BattleParams::parse(&data).unwrap()
    }

    fn equipment_stats() -> ItemStats {
        // Copper sword 7 attack; celestial costume 2 defence; the shield 5 block.
        let data = equipment_member(&[
            (20004, 0, 7, 0, 0),
            (13007, 1, 2 << 10, 0, 0),
            (21000, 2, 0, 5, 0),
        ]);
        ItemStats::from_members(&[&data]).unwrap()
    }

    /// `itembtlprm.nat` with one record carrying `flags`.
    fn params_with_flags(id: u16, flags: u32) -> BattleParams {
        let mut record = [0u8; 44];
        record[..4].copy_from_slice(&flags.to_le_bytes());
        record[0x28..0x2a].copy_from_slice(&(id as i16).to_le_bytes());
        let mut data = 1u32.to_le_bytes().to_vec();
        data.extend(record);
        BattleParams::parse(&data).unwrap()
    }

    #[test]
    fn a_hero_fighter_sums_the_worn_weapon_and_armour() {
        let mut hero = Character::hero();
        hero.stats = BaseStats {
            strength: 9,
            resilience: 8,
            agility: 8,
            deftness: 12,
            charm: 9,
            magical_might: 6,
            magical_mending: 7,
        };
        hero.hp = 20;
        hero.max_hp = 20;
        hero.mp = 6;
        hero.max_mp = 6;
        hero.equipment.shield = Some(21000);
        let fighter = hero.fighter(&equipment_stats(), &battle_params());
        assert_eq!(fighter.side, Side::Party);
        assert_eq!((fighter.hp, fighter.max_hp, fighter.mp), (20, 20, 6));
        assert_eq!(fighter.attack, 9 + 7);
        assert_eq!(fighter.defence, 8 + 2);
        assert_eq!((fighter.agility, fighter.deftness), (8, 12));
        assert_eq!((fighter.magical_might, fighter.magical_mending), (6, 7));
        // The shield blocks 5 tenths of a hundredth; evasion starts at GetEvasionRate's 2.0.
        assert_eq!(fighter.block_rate, 0.5);
        assert_eq!(fighter.evasion_rate, 2.0);
        // The shield's first resistance byte is element 1; element 8 stays 100.
        assert_eq!(fighter.resistances[0], 80);
        assert_eq!(fighter.resistances[7], 100);
        assert_eq!(fighter.weapon_element, 0);
        assert_eq!(fighter.crit_accessory_bonus, 0.0);
    }

    /// The redirect's two party traits: an `itembtlprm` `+0x00` bit 18 on any worn item sets
    /// `reflect_trait` (`func_02085474`), and skill panel 54 sets `counter_panel`
    /// (`func_02083b00(live, 0x36)`), beside the current vocation.
    #[test]
    fn a_party_fighter_carries_the_reflect_trait_and_counter_panel() {
        let mut hero = Character::hero();
        hero.equipment = Equipment {
            torso: Some(13007),
            ..Equipment::default()
        };
        assert!(hero.learn_skill_panel(54));
        hero.vocation = 2;
        let fighter = hero.fighter(&equipment_stats(), &params_with_flags(13007, 1 << 18));
        assert!(fighter.reflect_trait);
        assert!(fighter.counter_panel);
        assert_eq!(fighter.vocation, 2);

        let plain = hero.fighter(&equipment_stats(), &battle_params());
        assert!(!plain.reflect_trait);
        assert!(plain.counter_panel);
    }

    /// `Character::fighter` carries the member's live level (`0x021e6d0c` reads the record's
    /// table at `+0x16c` by the current vocation at `+0x950`), the value the tension flat bonus
    /// divides by ten; another vocation's level does not answer.
    #[test]
    fn a_party_fighter_carries_its_level() {
        let mut hero = Character::hero();
        assert_eq!(hero.level(), 1);
        let low = hero.fighter(&equipment_stats(), &battle_params());
        assert_eq!(low.level, 1);

        hero.levels[usize::from(hero.vocation)] = 30;
        let high = hero.fighter(&equipment_stats(), &battle_params());
        assert_eq!(high.level, 30);

        // A level in a vocation the member is not in does not answer: the live one does.
        hero.levels[0] = 47;
        assert_eq!(hero.fighter(&equipment_stats(), &battle_params()).level, 30);
        hero.vocation = 0;
        assert_eq!(hero.fighter(&equipment_stats(), &battle_params()).level, 47);
    }

    #[test]
    fn a_won_battle_keeps_a_new_game_hero_at_level_one() {
        let mut party = Party::new_game();
        let tables = synthetic_tables(&leveling_file());
        party.apply_level_tables(&tables);
        let level_ups = party.award(7, 13, &[22087], &tables);
        assert!(level_ups.is_empty());
        let hero = &party.members[0];
        assert_eq!((hero.level(), hero.current_experience()), (1, 7));
        assert_eq!(party.gold, 13);
        assert_eq!(party.bag.count(22087), 1);
        assert_eq!((hero.hp, hero.max_hp), (101, 101));
    }

    #[test]
    fn experience_crossing_levels_takes_the_level_table_rows() {
        let mut party = Party::new_game();
        let tables = synthetic_tables(&leveling_file());
        party.apply_level_tables(&tables);
        let level_ups = party.award(250, 0, &[], &tables);
        assert_eq!(
            level_ups,
            vec![LevelUp {
                member: 0,
                level: 3,
                strength: 2,
                resilience: 2,
                agility: 2,
                deftness: 2,
                charm: 2,
                magical_might: 2,
                magical_mending: 2,
                max_hp: 2,
                max_mp: 2,
                skill_points: 20,
            }]
        );
        let hero = &party.members[0];
        assert_eq!(hero.level(), 3);
        assert_eq!(hero.current_experience(), 250);
        assert_eq!(hero.stats.strength, 3);
        // Level-up raises the maxima and leaves the current HP/MP alone.
        assert_eq!((hero.hp, hero.max_hp), (101, 103));
        assert_eq!((hero.mp, hero.max_mp), (201, 203));
        assert_eq!(hero.skill_points, 20);
        assert_eq!(party.bag.count(22087), 0);
    }

    #[test]
    fn experience_is_shared_by_the_level_weight_of_the_standing_members() {
        let mut party = Party::new_game();
        let mut second = Character::hero();
        second.levels[6] = 2;
        party.members.push(second);
        let tables = synthetic_tables(&leveling_file());
        party.apply_level_tables(&tables);
        let level_ups = party.award(11, 0, &[], &tables);
        // k = 4: weights 5 and 6, sum 11, so 5 and 6 experience (rounded up).
        assert_eq!(party.members[0].current_experience(), 5);
        assert_eq!(party.members[1].current_experience(), 6);
        assert!(level_ups.is_empty());
        // A member who is down receives and weighs nothing.
        party.members[1].hp = 0;
        party.members[0].experience[6] = 0;
        party.members[1].experience[6] = 0;
        let level_ups = party.award(11, 0, &[], &tables);
        assert_eq!(party.members[0].current_experience(), 11);
        assert_eq!(party.members[1].current_experience(), 0);
        assert!(level_ups.is_empty());
    }

    #[test]
    fn one_member_takes_the_whole_total_whatever_its_counter() {
        let mut party = Party::new_game();
        let tables = synthetic_tables(&leveling_file());
        party.apply_level_tables(&tables);
        // The counter cancels against itself: 11 × 5 × c ÷ (5 × c) is 11 for any c above 0.
        for rounds in [1, 7] {
            party.members[0].experience[6] = 0;
            let share = Share {
                rounds: [rounds, 0, 0, 0],
                equipment: None,
            };
            party.award_with(11, 0, &[], &tables, &share);
            assert_eq!(party.members[0].current_experience(), 11);
        }
        // No counter at all: the sum is taken as 1 and every weight is 0 × (k + level).
        party.members[0].experience[6] = 0;
        let share = Share {
            rounds: [0; PARTY_MAX],
            equipment: None,
        };
        party.award_with(11, 0, &[], &tables, &share);
        assert_eq!(party.members[0].current_experience(), 0);
    }

    #[test]
    fn the_counters_weight_each_share() {
        let mut party = two_member_party();
        let tables = synthetic_tables(&leveling_file());
        party.apply_level_tables(&tables);
        // k = 4: the weights are (4 + 1) × 3 and (4 + 2) × 1, 15 and 6 of 21, so 8 and 4
        // after the rounding rather than the even split of the counter-less rule.
        let share = Share {
            rounds: [3, 1, 0, 0],
            equipment: None,
        };
        party.award_with(11, 0, &[], &tables, &share);
        assert_eq!(party.members[0].current_experience(), 8);
        assert_eq!(party.members[1].current_experience(), 4);
    }

    #[test]
    fn the_share_follows_the_originals_float_rounding() {
        let mut party = two_member_party();
        party.members[0].levels[6] = 3;
        party.members[1].levels[6] = 2;
        let tables = synthetic_tables(&leveling_file());
        party.apply_level_tables(&tables);
        // Weights 7 and 6 of 13. In 32-bit floats 7 ÷ 13 is a hair above the exact ratio, so
        // 13 × it is 7.0000005 and rounds up to 8; 6 ÷ 13 lands exactly and stays 6
        // (`0x021f4370`).
        party.award_with(13, 0, &[], &tables, &Share::neutral());
        assert_eq!(party.members[0].current_experience(), 8);
        assert_eq!(party.members[1].current_experience(), 6);
    }

    #[test]
    fn an_experience_bonus_item_multiplies_the_share_before_the_rounding() {
        let mut party = Party::new_game();
        let tables = synthetic_tables(&leveling_file());
        party.apply_level_tables(&tables);
        party.members[0].equipment.accessory = Some(22000);
        let params = bonus_params(22000);
        let share = Share {
            rounds: [1; PARTY_MAX],
            equipment: Some(&params),
        };
        // 7 experience with the whole weight: 7 × 1.05 = 7.35, rounded up to 8.
        party.award_with(7, 0, &[], &tables, &share);
        assert_eq!(party.members[0].current_experience(), 8);
        // The same award without the table keeps the total whole.
        party.members[0].experience[6] = 0;
        party.award_with(7, 0, &[], &tables, &Share::neutral());
        assert_eq!(party.members[0].current_experience(), 7);
    }

    /// The hero and a second Minstrel one level above him, both at full health.
    fn two_member_party() -> Party {
        let mut party = Party::new_game();
        let mut second = Character::hero();
        second.levels[6] = 2;
        party.members.push(second);
        party
    }

    /// `itembtlprm.nat` with one record whose flags carry the experience bonus (bit 16).
    fn bonus_params(id: u16) -> BattleParams {
        let mut record = [0u8; 44];
        record[..4].copy_from_slice(&(1u32 << 16).to_le_bytes());
        record[0x28..0x2a].copy_from_slice(&(id as i16).to_le_bytes());
        let mut data = 1u32.to_le_bytes().to_vec();
        data.extend(record);
        BattleParams::parse(&data).unwrap()
    }

    #[test]
    fn gold_is_capped_and_a_stack_holds_ninety_nine() {
        let mut party = Party::new_game();
        party.gold = GOLD_MAX - 5;
        let tables = synthetic_tables(&leveling_file());
        party.award(0, 10, &[22000, 22000, 22000], &tables);
        assert_eq!(party.gold, GOLD_MAX);
        assert_eq!(party.bag.count(22000), 3);
        assert!(party.bag.add_copies(22000, 200));
        assert_eq!(party.bag.count(22000), BAG_STACK as u32);
        let mut small = Bag::empty(1);
        assert!(small.add(22000));
        assert!(!small.add(22087));
    }

    /// The synthetic level table used above: every level row the same, so the assertions do
    /// not depend on the level.
    fn level_file() -> Vec<u8> {
        let mut records = Vec::new();
        for _ in 0..99 {
            let values = [0u32, 40, 41, 42, 43, 44, 45, 46, 47, 48, 200];
            let mut record = 0x66u16.to_le_bytes().to_vec();
            record.push(11);
            record.extend([0x55, 0x55, 0x15]);
            record.extend([0xFF, 0xFF]);
            for v in values {
                record.extend(v.to_le_bytes());
            }
            records.push(record);
        }
        let body: Vec<u8> = records.concat();
        let pool_offset = (0x10 + body.len()).next_multiple_of(16);
        let mut out = Vec::new();
        for word in [records.len(), pool_offset, 0, 0] {
            out.extend((word as u32).to_le_bytes());
        }
        out.extend(body);
        out.resize(pool_offset, 0xFF);
        out
    }

    fn synthetic_tables(file: &[u8]) -> LevelTables {
        let files: [&[u8]; VOCATION_COUNT] = core::array::from_fn(|_| file);
        LevelTables::parse(files).unwrap()
    }

    /// A level table per vocation whose rows differ by vocation, so a change shows: every
    /// row is the same within a vocation, with `10 × vocation` added to each attribute.
    fn vocation_level_file(vocation: u32) -> Vec<u8> {
        let mut records = Vec::new();
        for _ in 0..99 {
            let base = 10 * vocation;
            let values = [
                0u32,
                10 + base,
                11 + base,
                12 + base,
                13 + base,
                14 + base,
                15 + base,
                16 + base,
                100 + base,
                200 + base,
                0,
            ];
            let mut record = 0x66u16.to_le_bytes().to_vec();
            record.push(11);
            record.extend([0x55, 0x55, 0x15]);
            record.extend([0xFF, 0xFF]);
            for v in values {
                record.extend(v.to_le_bytes());
            }
            records.push(record);
        }
        let body: Vec<u8> = records.concat();
        let pool_offset = (0x10 + body.len()).next_multiple_of(16);
        let mut out = Vec::new();
        for word in [records.len(), pool_offset, 0, 0] {
            out.extend((word as u32).to_le_bytes());
        }
        out.extend(body);
        out.resize(pool_offset, 0xFF);
        out
    }

    fn distinct_tables() -> LevelTables {
        let files: [Vec<u8>; VOCATION_COUNT] =
            core::array::from_fn(|vocation| vocation_level_file(vocation as u32));
        let files: [&[u8]; VOCATION_COUNT] = files.each_ref().map(Vec::as_slice);
        LevelTables::parse(files).unwrap()
    }

    /// Alltrades Abbey's change (`ov_003::0215582c`): the thirteen levels, experiences,
    /// revocations and the skill points stay, the new level is the member's own level in the
    /// chosen vocation, and the attributes, maxima and fighter follow that row.
    #[test]
    fn a_change_of_vocation_keeps_every_vocation_and_takes_its_own_level() {
        let tables = distinct_tables();
        let mut hero = Character::hero();
        hero.apply_level_tables(&tables);
        hero.levels = core::array::from_fn(|v| (v + 1) as u8);
        hero.levels[1] = 12;
        hero.experience = core::array::from_fn(|v| 1000 * v as u32 + 7);
        hero.revocations = core::array::from_fn(|v| v as u8);
        hero.skill_points = 77;
        hero.skill_trees[1] = 5;
        hero.hp = 3;
        hero.mp = 2;
        let levels = hero.levels;
        let experience = hero.experience;
        let revocations = hero.revocations;

        hero.change_vocation(1, &tables).unwrap();

        assert_eq!(hero.vocation, 1);
        assert_eq!(hero.level(), 12, "the member's own level in the vocation");
        assert_eq!(hero.levels, levels);
        assert_eq!(hero.experience, experience);
        assert_eq!(hero.revocations, revocations);
        assert_eq!((hero.skill_points, hero.skill_trees[1]), (77, 5));
        let stat = tables.stat(1, 12).unwrap();
        assert_eq!(hero.stats, BaseStats::from_level(stat));
        assert_eq!((hero.max_hp, hero.hp), (stat.max_hp, stat.max_hp));
        assert_eq!((hero.max_mp, hero.mp), (stat.max_mp, stat.max_mp));
        let fighter = hero.fighter(&equipment_stats(), &battle_params());
        assert_eq!(fighter.level, 12);
        assert_eq!(fighter.attack, i32::from(stat.strength) + 7);
        assert_eq!(fighter.max_hp, i32::from(stat.max_hp));
    }

    /// The Abbey's refusals: the vocation already held (line 48), 0 and 13 (the list is
    /// 1..=12), a level byte of 0 (no table row), a fallen member (line 49) and a revocation
    /// below level 99 (`ov_003::02155ffc`).
    #[test]
    fn the_abbey_refuses_what_the_original_refuses() {
        let tables = distinct_tables();
        let mut hero = Character::hero();
        hero.apply_level_tables(&tables);
        assert_eq!(
            hero.change_vocation(NOVICE_VOCATION, &tables),
            Err(VocationError::AlreadyThatVocation)
        );
        assert_eq!(
            hero.change_vocation(0, &tables),
            Err(VocationError::UnknownVocation(0))
        );
        assert_eq!(
            hero.change_vocation(13, &tables),
            Err(VocationError::UnknownVocation(13))
        );
        hero.levels[2] = 0;
        assert_eq!(
            hero.change_vocation(2, &tables),
            Err(VocationError::NoLevelInVocation(2))
        );
        hero.levels[2] = 1;
        hero.hp = 0;
        assert_eq!(hero.change_vocation(2, &tables), Err(VocationError::Fallen));
        hero.hp = hero.max_hp;
        assert_eq!(hero.revoke(&tables), Err(VocationError::NotAtMaximumLevel));
    }

    /// A revocation (`ov_003::02155e38`) touches only the vocation held: level 1, no
    /// experience, one more mark held to ten, and the level-1 row's attributes and maxima.
    #[test]
    fn a_revocation_resets_the_current_vocation_only() {
        let tables = distinct_tables();
        let mut hero = Character::hero();
        hero.apply_level_tables(&tables);
        hero.levels = core::array::from_fn(|v| 5 + v as u8);
        hero.levels[usize::from(hero.vocation)] = REVOCATION_LEVEL;
        hero.experience = core::array::from_fn(|v| 3000 + v as u32);
        hero.revocations = core::array::from_fn(|v| v as u8);
        let vocation = usize::from(hero.vocation);
        let levels = hero.levels;
        let experience = hero.experience;

        hero.revoke(&tables).unwrap();

        assert_eq!(hero.vocation as usize, vocation);
        assert_eq!(hero.levels[vocation], 1);
        assert_eq!(hero.experience[vocation], 0);
        assert_eq!(hero.revocations[vocation], vocation as u8 + 1);
        for v in 0..VOCATION_COUNT {
            if v != vocation {
                assert_eq!(hero.levels[v], levels[v]);
                assert_eq!(hero.experience[v], experience[v]);
                assert_eq!(hero.revocations[v], v as u8);
            }
        }
        let stat = tables.stat(hero.vocation, 1).unwrap();
        assert_eq!(hero.stats, BaseStats::from_level(stat));
        assert_eq!((hero.max_hp, hero.hp), (stat.max_hp, stat.max_hp));
        assert_eq!((hero.max_mp, hero.mp), (stat.max_mp, stat.max_mp));
        assert_eq!(hero.fighter(&equipment_stats(), &battle_params()).level, 1);

        // The counter holds at ten (`cmp r0, #0xa` / `movhi r0, #0xa`).
        hero.levels[vocation] = REVOCATION_LEVEL;
        hero.revocations[vocation] = REVOCATION_MAX;
        hero.revoke(&tables).unwrap();
        assert_eq!(hero.revocations[vocation], REVOCATION_MAX);
    }

    /// A changed member round-trips through the slot: the vocation, the thirteen levels,
    /// experiences and revocation counts and the per-vocation seed blocks (which no setter
    /// touches) come back from a write and a reload.
    #[test]
    fn a_changed_vocation_round_trips_through_the_slot() {
        use crate::state::GameState;
        let tables = distinct_tables();
        let mut bytes = blank_save();
        bytes[7577] = 1; // party count
        let at = 136;
        bytes[at + 0x50] = NOVICE_VOCATION;
        for v in 0..VOCATION_COUNT {
            bytes[at + 0x02 + v] = (v + 1) as u8;
            bytes[at + 0x0f + v] = v as u8;
            bytes[at + 0x1c + 4 * v..at + 0x20 + 4 * v]
                .copy_from_slice(&(1000 * v as u32 + 7).to_le_bytes());
        }
        bytes[at + 0x02 + 1] = 12; // the member's level in the Warrior
        for (i, byte) in bytes[at + 0x58..at + 0x94].iter_mut().enumerate() {
            *byte = (i as u8).wrapping_mul(13) | 1;
        }
        let seeds = bytes[at + 0x58..at + 0x94].to_vec();
        let save = Save::parse(&bytes).unwrap();
        let mut state = GameState::from_slot(&save.slot(0).unwrap()).unwrap();
        assert_eq!(state.party.members[0].revocations[3], 3);
        state.party.members[0].change_vocation(1, &tables).unwrap();

        let mut rewritten = Save::parse(&bytes).unwrap();
        {
            let mut slot = rewritten.slot_mut(0).unwrap();
            state.write_into(&mut slot).unwrap();
            slot.seal();
        }
        let reloaded = GameState::from_slot(&rewritten.slot(0).unwrap()).unwrap();
        let member = &reloaded.party.members[0];
        assert_eq!(member.vocation, 1);
        assert_eq!(member.level(), 12);
        assert_eq!(
            member.levels,
            core::array::from_fn(|v| { if v == 1 { 12 } else { (v + 1) as u8 } })
        );
        assert_eq!(
            member.experience,
            core::array::from_fn(|v| 1000 * v as u32 + 7)
        );
        assert_eq!(member.revocations, core::array::from_fn(|v| v as u8));
        assert_eq!(
            &rewritten.as_bytes()[at + 0x58..at + 0x94],
            seeds.as_slice(),
            "the per-vocation seeds are untouched"
        );
    }

    /// A level table whose rows grow with the level: level `i` is reached at `100 (i − 1)`,
    /// gives each attribute `i + column`, and 10 more skill points than the level before.
    fn leveling_file() -> Vec<u8> {
        let mut records = Vec::new();
        for i in 1..=99u32 {
            let experience = if i == 1 { 0 } else { (i - 1) * 100 };
            let values = [
                experience,
                i,
                i + 1,
                i + 2,
                i + 3,
                i + 4,
                i + 5,
                i + 6,
                100 + i,
                200 + i,
                if i == 1 { 0 } else { (i - 1) * 10 },
            ];
            let mut record = 0x66u16.to_le_bytes().to_vec();
            record.push(11);
            record.extend([0x55, 0x55, 0x15]);
            record.extend([0xFF, 0xFF]);
            for v in values {
                record.extend(v.to_le_bytes());
            }
            records.push(record);
        }
        let body: Vec<u8> = records.concat();
        let pool_offset = (0x10 + body.len()).next_multiple_of(16);
        let mut out = Vec::new();
        for word in [records.len(), pool_offset, 0, 0] {
            out.extend((word as u32).to_le_bytes());
        }
        out.extend(body);
        out.resize(pool_offset, 0xFF);
        out
    }

    #[test]
    fn the_record_status_flags_seed_the_live_word_at_load() {
        // `func_02082d6c` ORs bits 0 to 2 of the record's `+0x13E` into the live word: a saved
        // member can reload down at full HP, and one saved at 0 HP with a clear flag standing.
        let mut bytes = party_save().as_bytes().to_vec();
        // Record 1 is the party's leader (record 0 is the standby character): +0x13E bit 0.
        let at = 136 + 572 + 0x13e;
        bytes[at] = 1;
        let save = Save::parse(&bytes).unwrap();
        let party = Party::from_slot(&save.slot(0).unwrap()).unwrap();
        assert!(party.members[0].status.is_down());
        assert!(party.members[0].hp > 0, "down at full HP");
        assert!(!party.members[1].status.is_down());
        assert_eq!(party.members[1].hp, 30);
    }
}

#[cfg(test)]
mod trail_tests {
    use super::*;

    /// `u(1.0)` in `fx32`.
    fn u(v: f32) -> i32 {
        (v * 4096.0) as i32
    }

    /// A queue started by one step of the followed member at the origin.
    fn started() -> Trail {
        let mut trail = Trail::default();
        trail.step([0, 0], [0, 0], true, 0, false);
        trail
    }

    #[test]
    fn an_idle_followed_member_records_nothing_until_it_moves() {
        let mut trail = Trail::default();
        // The animation kind is 0 (standing): the queue does not start and the member stands.
        for _ in 0..5 {
            let step = trail.step([0, 0], [0, 0], false, 0, false);
            assert_eq!(step.target, None);
            assert_eq!(step.gap, 0);
        }
        // A walking followed member starts it on its own position, one point; the follower has
        // nothing to walk to yet and stands.
        let step = trail.step([0, 0], [u(1.0), 0], true, 0, false);
        assert_eq!(step.target, None);
        assert_eq!(step.gap, 0);
        assert_eq!(trail.newest(), [u(1.0), 0]);
    }

    #[test]
    fn a_point_is_appended_every_half_unit_and_the_follower_consumes_them() {
        // 0x020391ac: the newest point moves on when the followed member is more than 0x800
        // away from it, and the follower consumes the oldest within 0x801.
        let mut trail = started();
        let away = [u(-5.0), 0];
        // Under half a unit: nothing appended.
        trail.step(away, [u(0.49), 0], true, 0, false);
        assert_eq!(trail.gap(), 0);
        // Beyond half a unit: one point, the target is the old one.
        trail.step(away, [u(0.51), 0], true, 0, false);
        assert_eq!(trail.gap(), 1);
        assert_eq!(trail.newest(), [u(0.51), 0]);
        // Two points queued, the oldest one is the target.
        let step = trail.step(away, [u(1.2), 0], true, 0, false);
        assert_eq!(step.target, Some([0, 0]));
        assert_eq!(trail.gap(), 2);
        // Within 0.5+1 of the oldest point it is consumed: this update's target was still it,
        // the next one is the point after it.
        let step = trail.step([u(0.4), 0], [u(1.2), 0], true, 0, false);
        assert_eq!(step.target, Some([0, 0]));
        assert_eq!(trail.gap(), 1);
        let step = trail.step([u(0.6), 0], [u(1.2), 0], true, 0, false);
        assert_eq!(step.target, Some([u(0.51), 0]));
        assert_eq!(trail.gap(), 0);
    }

    #[test]
    fn the_top_speed_rises_with_the_queue() {
        // A follower one point behind walks at 0x9d, two points at 0x189, three or more at
        // 0x24d (`0x020391ac`, constants `0x02039710`/`0x02039718`).
        let mut trail = started();
        let speed = |trail: &mut Trail, at: f32| {
            trail
                .step([u(-10.0), 0], [u(at), 0], true, 0, false)
                .max_speed
        };
        assert_eq!(speed(&mut trail, 0.6), TRAIL_SLOW_SPEED);
        assert_eq!(speed(&mut trail, 1.2), TRAIL_TOP_SPEED);
        assert_eq!(speed(&mut trail, 1.8), TRAIL_FAST_SPEED);
        assert_eq!(speed(&mut trail, 2.4), TRAIL_FAST_SPEED);
        assert_eq!(TRAIL_SLOW_SPEED, 0x9d);
        assert_eq!(TRAIL_TOP_SPEED, 0x189);
        assert_eq!(TRAIL_FAST_SPEED, 0x24d);
    }

    #[test]
    fn the_queue_holds_sixteen_points_and_stops_on_a_sharp_turn() {
        // The ring is sixteen slots: a seventeenth point overwrites the oldest, and a follower
        // that turns back walks the points in the order they were recorded.
        let mut trail = started();
        let away = [u(-5.0), 0];
        for i in 1..=20 {
            trail.step(away, [u(i as f32), 0], true, 0, false);
        }
        // Twenty points recorded in sixteen slots: the oldest four were overwritten, and the
        // target is the oldest one left (16.0), not the newest (20.0).
        assert_eq!(trail.gap(), 4);
        // A U-turn: the followed member comes back; every point keeps the place it was
        // recorded at, so the follower walks them one by one instead of cutting the corner.
        let step = trail.step(away, [u(20.0), u(0.5)], true, 0, false);
        assert_eq!(step.target, Some([u(16.0), 0]));
        assert_eq!(trail.gap(), 4);
    }

    #[test]
    fn an_empty_queue_still_walks_while_the_followed_member_is_far() {
        // 0x020391ac: with nothing queued, a companion more than `spacing + 0xb33` (0x1333,
        // 1.2 units) from the member it follows keeps walking towards the newest point;
        // nearer, it stands.
        let mut trail = started();
        let catch_up = TRAIL_SPACING + TRAIL_CATCH_UP;
        let far = trail.step([0, 0], [0, 0], false, catch_up + 1, false);
        assert!(far.target.is_some());
        assert_eq!(far.gap, 0);
        let near = trail.step([0, 0], [0, 0], false, catch_up, false);
        assert_eq!(near.target, None);
        assert_eq!(PARTY_MAX, 4);
        assert_eq!(TRAIL_SPACING, 0x800);
        assert_eq!(TRAIL_ARRIVE, 0x801);
        assert_eq!(catch_up, 0x1333);
    }

    #[test]
    fn two_down_members_space_their_queue_at_the_wider_threshold() {
        // 0x020391ac: when the follower and the followed member are both down and fewer than
        // three points wait, the spacing is `iRam02039714` (0xe66) instead of 0x800, and the
        // catch-up test adds 0xb33 to that.
        let mut trail = started();
        let away = [u(-20.0), 0];
        // 0.8 unit away: below 0xe66 (0.90), nothing appended while both are down…
        trail.step(away, [u(0.8), 0], true, 0, true);
        assert_eq!(trail.gap(), 0);
        // …and appended at the normal spacing when they are not (0.8 > 0.5).
        trail.step(away, [u(0.8), 0], true, 0, false);
        assert_eq!(trail.gap(), 1);
        // 1.4 units from the newest point: appended even with both down (1.4 > 0.90).
        trail.step(away, [u(2.2), 0], true, 0, true);
        assert_eq!(trail.gap(), 2);
        // Two points waiting still take the wide spacing: 0.6 unit more is not enough.
        trail.step(away, [u(2.8), 0], true, 0, true);
        assert_eq!(trail.gap(), 2);
        // One more point at the normal spacing; with three waiting the gate `gap < 3` fails,
        // so 0.6 more appends even with both down.
        trail.step(away, [u(2.8), 0], true, 0, false);
        assert_eq!(trail.gap(), 3);
        trail.step(away, [u(3.4), 0], true, 0, true);
        assert_eq!(trail.gap(), 4);
        assert_eq!(TRAIL_SPACING_DOWN, 0xe66);
    }

    #[test]
    fn the_companions_chain_on_the_leader_and_follow_the_queue() {
        // A party of four on a flat floor: each companion follows the one before it, so the
        // last one lags behind the first, and none stands on the leader.
        use crate::collision::STAND_HEIGHT;
        use crate::testing::{floor, world};
        let w = world(&floor(30_000, 0));
        let mut field = PartyField::default();
        let start = [0, STAND_HEIGHT, 0];
        field.place(start, 0, 3);
        assert_eq!(field.len(), 3);
        // The leader walks 4 units north at full speed (0x189 per tick, two ticks a step).
        let mut leader = [0, STAND_HEIGHT, 0];
        for _ in 0..120 {
            leader[2] -= 0x189 * 2;
            field.step(&w, leader, true, 0, STATE_WALK, &[], 2);
        }
        let zs: Vec<i32> = field
            .followers()
            .iter()
            .map(|f| f.hero().position_fx()[2])
            .collect();
        assert!(zs[0] < -0x1000, "the first companion moved: {zs:?}");
        assert!(zs[0] > leader[2], "and stays behind the leader");
        assert!(zs[1] >= zs[0] && zs[2] >= zs[1], "each one behind: {zs:?}");
        // Party of one: nothing to step.
        let mut solo = PartyField::default();
        solo.place(start, 0, 0);
        assert!(solo.is_empty());
        solo.step(&w, leader, true, 0, STATE_WALK, &[], 2);
        assert!(solo.followers().is_empty());
    }

    /// A flat platform over a floor a whole unit below, so a character that walks off it
    /// finds ground far below and falls (`CollisionWorld::resolve`, the ledge probes).
    fn ledge() -> crate::collision::CollisionWorld {
        use crate::testing::{floor, world};
        let mut triangles = Vec::new();
        triangles.extend_from_slice(&floor(200, 0));
        triangles.extend_from_slice(&floor(3000, -256));
        world(&triangles)
    }

    #[test]
    fn an_airborne_follower_copies_the_leader_angle_and_stands() {
        // 0x020391ac: `bVar10 = +0xac != 0` forces the walking branch, copies the followed
        // member's model angle +0x54 through 0x02033874 (+0xae and +0x54 at once) and sets
        // state 0 instead of walking.
        use crate::collision::STAND_HEIGHT;
        let w = ledge();
        let mut field = PartyField::default();
        let start = [0, STAND_HEIGHT, 0];
        field.place(start, 0, 2);
        let mut leader = [0, STAND_HEIGHT, 0];
        // A facing the walk towards the queue's points would never give it (east, while the
        // leader walks north).
        let leader_angle = 0x2000;
        let mut airborne = false;
        for _ in 0..60 {
            leader[2] -= 0x189 * 2;
            field.step(&w, leader, true, leader_angle, STATE_WALK, &[], 2);
            let first = &field.followers()[0];
            if first.hero().is_airborne() {
                airborne = true;
                assert_eq!(
                    first.hero().angle(),
                    leader_angle,
                    "the airborne companion copies the leader's model angle"
                );
                assert_eq!(first.state(), STATE_IDLE, "and stands, it does not walk");
                break;
            }
        }
        assert!(airborne, "the first companion never left the platform");
    }

    #[test]
    fn a_state_two_member_mirrors_the_state_into_its_followers() {
        // 0x020391ac: a followed member in state 2 makes the companion take state 2
        // (Character_SetState(2), 0x02033b78) and the rule returns, before the queue, the
        // facing and +0xb4; leaving state 2 sets the companion back to 0 and the rule
        // continues in the same update.
        use crate::collision::STAND_HEIGHT;
        use crate::testing::{floor, world};
        let w = world(&floor(30_000, 0));
        let mut field = PartyField::default();
        let start = [0, STAND_HEIGHT, 0];
        field.place(start, 0, 3);
        let leader = start;
        for _ in 0..5 {
            field.step(&w, leader, true, 0, STATE_MIRROR, &[], 2);
        }
        assert!(
            field.followers().iter().all(|f| f.state() == STATE_MIRROR),
            "every companion takes the followed member's state 2"
        );
        assert!(
            field.followers().iter().all(|f| f.trail().gap() == 0),
            "the rule returned before feeding the queue"
        );
        let before: Vec<i32> = field
            .followers()
            .iter()
            .map(|f| f.hero().position_fx()[2])
            .collect();
        for _ in 0..5 {
            field.step(&w, leader, true, 0, STATE_MIRROR, &[], 2);
        }
        let after: Vec<i32> = field
            .followers()
            .iter()
            .map(|f| f.hero().position_fx()[2])
            .collect();
        assert_eq!(before, after, "a state-2 companion stands");
        // The non-state-2 path: back to idle, then the rule runs again.
        field.step(&w, leader, true, 0, STATE_WALK, &[], 2);
        assert!(
            field.followers().iter().all(|f| f.state() == STATE_IDLE),
            "leaving the mirror returns every companion to state 0"
        );
        assert_eq!(STATE_MIRROR, 2);
    }

    #[test]
    fn the_live_down_flag_is_the_status_word_not_the_hp() {
        // 0x020391ac reads bit 0 of the live status word (`+0x130`), not `hp == 0`: a heal
        // (`func_02048228`) brings the HP back without clearing it, and a load
        // (`func_02048b0c`) rebuilds it from the record independently of the HP.
        let mut member = Character::hero();
        member.max_hp = 40;
        member.hp = 40;
        let mut status = Status::default();
        assert!(!status.is_down());
        // A lethal hit: HP 0 and bit 0, the kept bit preserved (`func_020482e0`).
        status = Status::from_record(Status::KEPT as u32);
        assert_eq!(status.damage(&mut member, 40, true), 40);
        assert_eq!(member.hp, 0);
        assert!(status.is_down());
        assert_eq!(status.word(), Status::DOWN | Status::KEPT);
        // Healed above 0 and still down: `hp == 0` no longer says down, the word does.
        assert_eq!(status.heal(&mut member, 10), 10);
        assert_eq!(member.hp, 10);
        assert!(status.is_down());
        // A restore clears the word but for the kept bit (`func_02048150`); 0 means the
        // maximum only when the member is at 0 HP.
        status.restore(&mut member, 0);
        assert_eq!(member.hp, 10);
        assert!(!status.is_down());
        assert_eq!(status.word(), Status::KEPT);
        member.hp = 0;
        status.restore(&mut member, 0);
        assert_eq!(member.hp, 40);
        // A non-lethal zero floors the HP at 1 and leaves the word alone.
        assert_eq!(status.damage(&mut member, 1000, false), 39);
        assert_eq!(member.hp, 1);
        assert!(!status.is_down());
        // A load rebuilds bit 0 from the record's flags, whatever the HP (`0x02048b0c`):
        // 0 HP with the flag clear is a standing member, and the flag set is down at full HP.
        member.hp = 0;
        assert_eq!(member.hp, 0);
        assert!(!Status::default().is_down());
        assert!(Status::from_record(1).is_down());
    }

    #[test]
    fn a_battle_knockout_writes_the_live_word_the_field_and_church_read() {
        // `func_02048b0c` (EU `0x02048b1c`), the battle's exit sync: the live word's bit 0
        // follows the battle record's death flag, the fighter's HP 0 in the port.
        let mut member = Character::hero();
        member.max_hp = 40;
        member.hp = 0;
        member.status = Status::from_record(Status::KEPT as u32);
        member.settle_battle();
        assert_eq!(member.status.word(), Status::DOWN | Status::KEPT);
        assert!(
            member.status.is_down(),
            "the field's down flag (0x020391ac) is this bit, not the HP"
        );

        // A standing member keeps the saved poison (bit 1) and the kept curse (bit 2); the
        // death bit is clear whatever the record's other flags.
        member.hp = 17;
        member.status = Status::from_record((Status::KEPT | 0b010) as u32);
        member.settle_battle();
        assert_eq!(member.status.word(), Status::KEPT | 0b010);
        assert!(!member.status.is_down());

        // A non-lethal hit leaves the HP above 0 and never sets the bit (`func_020482e0`'s
        // `param_3` true with a smaller amount, or false with a zero).
        let mut member = Character::hero();
        member.max_hp = 40;
        member.hp = 40;
        let mut status = Status::default();
        assert_eq!(status.damage(&mut member, 39, true), 39);
        assert_eq!(member.hp, 1);
        assert!(!status.is_down());
        member.settle_battle();
        assert!(!member.status.is_down());
    }

    #[test]
    fn a_scene_formation_snaps_and_walks_the_companions() {
        // 0x020391ac: while the leader's `+0x26c` is set the follow queue is not fed nor
        // walked. Steps 3 to 5 snap every companion onto the leader's pose and empty its
        // queue; steps 0 to 2 walk it to the leader at `0x189` until `0x1000` and fade it.
        use crate::collision::STAND_HEIGHT;
        use crate::testing::{floor, world};
        let w = world(&floor(30_000, 0));
        let start = [0, STAND_HEIGHT, 0];
        assert_eq!(SCENE_ARRIVE, 0x1000);
        assert_eq!(SCENE_ALPHA, 0x1f);
        assert!(!SceneFormation::NONE.is_active());
        assert!(SceneFormation { mode: 1, step: 0 }.walks());
        assert!(SceneFormation { mode: 1, step: 3 }.snaps());
        assert!(!SceneFormation { mode: 1, step: 6 }.snaps());
        assert!(!SceneFormation { mode: 0, step: 4 }.snaps());

        // A snap puts each companion exactly on the leader, queue emptied, alpha 31.
        let mut field = PartyField::default();
        field.place(start, 0, 2);
        field.set_formation(SceneFormation { mode: 1, step: 4 });
        let leader = [u(3.0), STAND_HEIGHT, u(-2.0)];
        // Both members down: the formation ignores the queue's wider spacing.
        let down = [true, true, true];
        field.step(&w, leader, true, 0, STATE_WALK, &down, 2);
        for follower in field.followers() {
            assert_eq!(
                follower.hero().position_fx(),
                leader,
                "snapped onto the leader"
            );
            assert_eq!(follower.trail().gap(), 0, "the queue was emptied");
            assert_eq!(follower.state(), STATE_IDLE);
            assert_eq!(follower.alpha(), SCENE_ALPHA);
        }

        // A walk: the companion walks to the leader at `0x189` and fades out from alpha 31
        // (`+0x268 += 1.5 × ticks`), while the down flags leave the queue alone.
        let mut field = PartyField::default();
        field.place(start, 0, 2);
        field.set_formation(SceneFormation { mode: 1, step: 2 });
        let far = [u(6.0), STAND_HEIGHT, 0];
        field.step(&w, far, true, 0, STATE_WALK, &down, 2);
        let first = &field.followers()[0];
        assert_eq!(first.state(), STATE_WALK, "one unit away is out of reach");
        assert_eq!(first.alpha(), SCENE_ALPHA);
        assert_eq!(
            first.trail().gap(),
            0,
            "the formation never feeds the queue"
        );
        field.step(&w, far, true, 0, STATE_WALK, &down, 2);
        assert_eq!(field.followers()[0].alpha(), SCENE_ALPHA - 3);
        for _ in 0..10 {
            field.step(&w, far, true, 0, STATE_WALK, &down, 2);
        }
        assert_eq!(field.followers()[0].alpha(), 0, "faded out");
        for _ in 0..50 {
            field.step(&w, far, true, 0, STATE_WALK, &down, 2);
        }
        let at = field.followers()[0].hero().position_fx();
        let distance = planar([at[0], at[2]], [far[0], far[2]]);
        assert!(
            distance <= SCENE_ARRIVE && distance > SCENE_ARRIVE - 900,
            "stops within one unit of the leader: {distance}"
        );
        assert_eq!(field.followers()[0].state(), STATE_IDLE);
        assert_eq!(field.followers()[0].trail().gap(), 0);
    }

    #[test]
    fn an_active_field_task_stops_an_empty_queue_from_catching_up() {
        // `func_02046b08(GameResources+0x36fc)` answers whether the game's field-task list is
        // empty; `0x020391ac` catches an empty queue up only while it is.
        use crate::collision::STAND_HEIGHT;
        use crate::testing::{floor, world};
        let w = world(&floor(30_000, 0));
        let start = [0, STAND_HEIGHT, 0];
        let far = [u(8.0), STAND_HEIGHT, 0];
        let mut field = PartyField::default();
        field.place(start, 0, 1);
        // The leader stands on the companion: the queue starts on its pose.
        field.step(&w, start, true, 0, STATE_WALK, &[], 2);
        // The leader is now far. The first update appends it and consumes the old point,
        // which was the companion's own pose.
        field.set_field_tasks(true);
        field.step(&w, far, false, 0, STATE_IDLE, &[], 2);
        let held = field.followers()[0].hero().position_fx();
        for _ in 0..20 {
            field.step(&w, far, false, 0, STATE_IDLE, &[], 2);
        }
        assert_eq!(
            field.followers()[0].hero().position_fx(),
            held,
            "a running field task keeps the empty queue standing"
        );
        // The list emptied: the same updates catch up.
        field.set_field_tasks(false);
        for _ in 0..20 {
            field.step(&w, far, false, 0, STATE_IDLE, &[], 2);
        }
        assert!(
            field.followers()[0].hero().position_fx()[0] > held[0],
            "nothing queued, the companion walks to the leader again"
        );
    }

    #[test]
    fn a_down_member_differs_from_a_dead_one() {
        // The app's down flags are bit 0 of the live word (`+0x130`), not `hp == 0`
        // (`0x020391ac`): a member healed above 0 can stay down, a reloaded one can be down
        // at full HP, and a member at 0 HP whose word is clear is **not** down.
        let mut down = Character::hero();
        down.hp = 12;
        down.max_hp = 40;
        down.status = Status::from_record(Status::DOWN as u32);
        let mut zero_hp = Character::hero();
        zero_hp.max_hp = 40;
        zero_hp.hp = 0;
        assert!(down.status.is_down());
        assert!(down.hp > 0, "down while alive");
        assert!(!zero_hp.status.is_down());
        assert_eq!(zero_hp.hp, 0, "dead but the word is clear");
        // The pair is what `PartyField::step` takes, leader first.
        let flags = |members: &[Character]| -> Vec<bool> {
            members.iter().map(|m| m.status.is_down()).collect()
        };
        assert_ne!(flags(&[down]), flags(&[zero_hp]));
    }

    #[test]
    fn the_formation_walk_advances_and_ends_like_func_02038598() {
        // `0x02038598`: steps 0 to 2 walk the leader to the destination; past it the walk
        // goes to 4 (the snap), 4 ends into 5 and 5 clears the block (`func_02038508`). The
        // port's arrival already stands at the destination, so a walking formation advances
        // at its first update and the snap restores the inherited alpha to 31 before the
        // field branch resumes.
        use crate::collision::STAND_HEIGHT;
        use crate::testing::{floor, world};
        let w = world(&floor(30_000, 0));
        let start = [0, STAND_HEIGHT, 0];
        let mut field = PartyField::default();
        field.place(start, 0, 1);
        field.advance_formation();
        assert_eq!(
            field.formation(),
            SceneFormation::NONE,
            "nothing to advance"
        );
        field.set_formation(SceneFormation { mode: 1, step: 2 });
        field.advance_formation();
        assert_eq!(field.formation().step, 4);
        field.advance_formation();
        assert_eq!(field.formation().step, 5);
        field.advance_formation();
        assert_eq!(field.formation(), SceneFormation::NONE);
        // The snap that step 4 ran put the companion on the leader and its alpha back to 31.
        field.set_formation(SceneFormation { mode: 1, step: 4 });
        field.step(&w, start, false, 0, STATE_IDLE, &[], 2);
        assert_eq!(field.followers()[0].alpha(), SCENE_ALPHA);
        assert_eq!(field.followers()[0].hero().position_fx(), start);
    }
}
