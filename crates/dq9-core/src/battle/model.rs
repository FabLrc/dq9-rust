//! Plain inputs of the resolver: a fighter's battle numbers and an action's numbers.
//!
//! These structs belong to this module on purpose: the readers of `dq9-formats` (monster battle
//! data, action tables, equipment) are written elsewhere and map **onto** these fields. Each
//! field names the field of the game's data it mirrors (wiki pages `Monsters`, `Actions`,
//! `Battle-Resolution`; `docs/re/battle.md`). Offsets `+0xNN` of an action are those of a record of
//! `actdt_a_<lang>.nat` / `actdt_b_<lang>.nat`, bits counted from 0 at the least significant.
//!
//! Everything the resolver does not model is refused up front with [`Unsupported`], never
//! guessed: see [`validate`].

use std::error::Error;
use std::fmt;

/// The side a fighter fights on. It picks the party's or the monster's arm of every formula.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// A member of the player's party.
    Party,
    /// A monster.
    Monster,
}

/// What a party member's plain Attack (action 1) reaches with the worn weapon, from the
/// `itembtlprm` record's `+0x00` bits 0–1 ([`BattleParam::weapon_reach`]). A reach-5 action
/// (`Reach::Attack`) takes it in the command's target list (`func_ov000_021540fc`) and in the
/// effect records (`func_ov024_021fb490`); it is also what arms the several-target falloff on
/// actions 1 and 2 (`ResolveAction`, `0x021ec6b0`–`0x021ec6c8`). A monster never has one.
///
/// [`BattleParam::weapon_reach`]: dq9_formats::battle::equipment::BattleParam::weapon_reach
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WeaponReach {
    /// 2: one target (the record's bits 0 and 1 clear, or no weapon).
    #[default]
    One,
    /// 4: a group (bit 0): the whips 20300–20317.
    Group,
    /// 3: everyone (bit 1): the Gringham whips 20318–20321 and the boomerangs 20700–20719.
    All,
}

/// Bytes of a fighter's resistance array (`ResetBattleStatus`, `0x020891cc`): 22, elements 1 to
/// 21 being reachable (`GetResistance`, `ov_000::02156b38`).
pub const ELEMENTS: usize = 22;

/// The evasion / block grades of a monster record through the table `0, 2, 4, 8, 25`
/// (USA `0x020e88e4`): the rate a grade stands for.
pub const GRADE_RATES: [f32; 5] = [0.0, 2.0, 4.0, 8.0, 25.0];

/// The rate of a monster's evasion or block grade, `None` for a grade past the table.
pub fn grade_rate(grade: u8) -> Option<f32> {
    GRADE_RATES.get(usize::from(grade)).copied()
}

/// A fighter's battle numbers, as the resolver reads them. All of them are the numbers **at the
/// time of the action**: defence and agility buffs already applied and `RoundUp`-ed; the attack
/// level is not applied here but chosen by [`Battle::resolve`](super::round::Battle) per the
/// action's `+0x10` bit 9 (`docs/re/battle.md`). No other status modelled (a status refuses the
/// action upstream or is not represented here).
#[derive(Clone, Debug, PartialEq)]
pub struct Fighter {
    /// Party or monster.
    pub side: Side,
    /// Current HP (the combatant's status).
    pub hp: i32,
    /// Maximum HP. A monster's is its drawn HP ([`init_monster_hp`](super::init_monster_hp)).
    pub max_hp: i32,
    /// Current MP (not read by the resolver; the caller checks the cost).
    pub mp: i32,
    /// Attack power: a monster's `mon_btldata` `+0x60`; a party member's from level, vocation,
    /// equipment.
    pub attack: i32,
    /// Defence: a monster's `mon_btldata` `+0x62`.
    pub defence: i32,
    /// Agility: a monster's `mon_btldata` `+0x64`. Only initiative reads it; the resolver does
    /// not, it is carried so that the next wave maps one record onto one struct.
    pub agility: i32,
    /// Deftness: a party member's character record `[obj + 0x150] + 0x04` bits 0–9. Only the
    /// party's critical rate reads it.
    pub deftness: i32,
    /// Magical might, the number a damage spell scales by (action `+0x10` bit 14).
    pub magical_might: i32,
    /// Magical mending, the number a healing spell scales by (action `+0x10` bit 15).
    pub magical_mending: i32,
    /// What `GetEvasionRate` returns (`ov_000::02156270`): a party member's `2.0` plus what they
    /// wear; a monster's grade through [`GRADE_RATES`]. The roll truncates it.
    pub evasion_rate: f32,
    /// What `GetBlockRate` returns (`ov_000::02156118`): a party member's shield sum and trait
    /// bonus (0 with no shield); a monster's second grade, record bits 16–18 of the word the
    /// grades share, through [`GRADE_RATES`]. The roll does **not** truncate it.
    pub block_rate: f32,
    /// Accessory's addition to the critical rate (`CalculateCritRate`'s `accessoryBonus`).
    pub crit_accessory_bonus: f32,
    /// Book's addition to the critical rate (`bookBonus`).
    pub crit_book_bonus: f32,
    /// Set for a character with trait `0x11d`, whose critical rate may double under a condition
    /// not established: the resolver refuses it ([`Unsupported::CriticalTrait`]).
    pub crit_trait_11d: bool,
    /// What the fighter takes of each element, in hundredths: a monster's record `+0x6C`, a party
    /// member's sum over what they wear (status `+0x3E + element − 1`). Element 8 is the plain
    /// Attack's.
    pub resistances: [u8; ELEMENTS],
    /// Metal body (monster data `+0x0A` bit 12, `func_ov000_02156068(battle, index, 0, 1)`; never a
    /// party member). An action that does not work on one misses it, and the actions that do deal
    /// 0 or 1 (`docs/re/battle.md`, "The metal body").
    pub metal_body: bool,
    /// The monster family the killer bonus is keyed by: the name record's `+0x0A` bits 7–10
    /// (`mon_data_<lang>.nat`, `func_ov000_02156068` with 1 to 12; 0 = none, and a party index
    /// never answers). Read only against a party blow carrying [`Action::weapon_element`]
    /// (`CalculateFinalDamage`, `ov_024::021e6a90`); a party fighter keeps 0.
    pub family: u8,
    /// The worn weapon's killer bonus by family 1 to 12, in tenths — the `itembtlprm` record's
    /// twelve signed six-bit fields (`+0x08` to `+0x10`, `docs/re/battle-data.md`). 10 is none;
    /// the multiplication is by `tenths / 10.0` in the game's single precision, and only for the
    /// target's own family. Filled from the equipped weapon by
    /// [`Character::fighter`](crate::party::Character::fighter); an empty weapon keeps ten
    /// everywhere, because every accessor returns `movle r0, #0x3f800000` (1.0) when the slot's
    /// id is not positive (`0x02085984`–`0x0208598C`), which ten tenths reproduce bit for bit.
    pub family_bonus: [i8; 12],
    /// Guard level, 0 to 3 (`[status + 0x138] + 0x21`): the party's Defend command sets 1
    /// (`func_ov024_021e57c0`), the round's end clears it (`func_ov000_0215e6e8`). An action
    /// carrying `+0x10` bit 4 is multiplied by `[1.0, 0.5, 0.1, 0.0][level]` in the final damage
    /// (`0x020e88c0` in USA, `0x020e88d0` in EU). Refused above 3 ([`Unsupported::Guard`]).
    pub guard_level: u8,
    /// Dazzled: status `+0x14` bit 6 (`func_02088854`). A dazzled striker throws a die of eight
    /// on an action carrying `+0x10` bit 3 and misses on 0 to 4 (`func_ov000_02156648`).
    pub dazzled: bool,
    /// Tension level, 0 to 4 (`[status + 0x24]`, `docs/re/battle.md`, "Tension"): 1 to 3 carry
    /// the status word's `0x800000` (`func_02088220`), 4 is the maximum and carries `0x1000000`
    /// (`func_02088150`). The level multiplies the damage and adds a flat bonus at the head of
    /// `CalculateFinalDamage` (`ov_024::021e6a90`, `0x021e6b9c`–`0x021e6d18`) for an action
    /// carrying `+0x10` bit 13 ([`Action::tension_applies`]), and a target at 4 has a landed
    /// kind-1 amount halved (`0x021e7a58`). A level above 4 is not one the code holds
    /// ([`Unsupported::Tension`]).
    pub tension_level: u8,
    /// The dealer's level, read by the tension flat bonus
    /// ([`CalculateTensionBonus`](super::resolve)): a party member's in their current vocation
    /// (the table at `+0x16c` indexed by `+0x950`, `0x021e6d0c`) or a monster's (`mon_data`
    /// `+0x0A` bits 0–6 through `func_ov000_02159dbc`). `Character::fighter` fills a party
    /// fighter's from the member's live level (the save's level byte), and `BattleSetup` a
    /// monster's from its name record (`docs/re/battle.md`, "Tension").
    pub level: i32,
    /// The element of the weapon a party member wields (0: none; bits 23–25 of the weapon's
    /// record, `func_02085748`, which `CalculateFinalDamage` (`ov_024::021e6a90`) maps through
    /// the table at `0x021fe798`). An elemental weapon (1 to 7) on an action with
    /// [`Action::weapon_element`] multiplies the damage by the target's resistance to that
    /// element (`0x021e6f30`–`0x021e6f88`, before the killer bonus), and the same element is the
    /// coin's second resistance (`0x021e78a8`). Filled from the equipped weapon by
    /// [`Character::fighter`](crate::party::Character::fighter).
    pub weapon_element: u8,
    /// Set for a character with the trait behind `+0x10` bit 16 (a die of four in the accuracy
    /// roll, which is **[unknown]**): the resolver refuses an action that carries the bit
    /// ([`Unsupported::AccuracyTrait`]).
    pub accuracy_die_trait: bool,
    /// What the worn weapon makes a plain Attack reach: the `itembtlprm` record's `+0x00`
    /// bits 0–1 (see [`WeaponReach`]). It arms the several-target falloff on actions 1 and 2 —
    /// `ResolveAction` (`0x021ec644`–`0x021ec730`) reads the weapon record's `+0x00`, keeps the
    /// factor on when bit 1 is set and otherwise only when bit 0 is set; a monster never gets it
    /// — and it decides the target list a reach-5 party Attack gets
    /// (`func_ov000_021540fc`): one target, the chosen monster's group, or every monster. It
    /// also moves a plain Attack's critical to the damage arm
    /// ([`Action::critical_uses_attack_power`]).
    /// [`Character::fighter`](crate::party::Character::fighter) fills it from the equipped
    /// weapon; an empty slot keeps [`WeaponReach::One`].
    pub weapon_reach: WeaponReach,
    /// The worn weapon's "+1 against metal": `func_02085128` tests bit 4 of the `itembtlprm`
    /// record `func_ov017_021b3780` copies into the character object (its `+0x150` word, the
    /// records at `+0x2F4`; the weapon's is the first), and `CalculateFinalDamage` adds 1.0 to a
    /// metal body's damage when the action carries `+0x10` bit 18. Filled from the equipped
    /// weapon by [`Character::fighter`](crate::party::Character::fighter).
    pub metal_bonus: bool,
    /// The worn weapon that forces the damage to exactly 1 and cancels the target's dodge and
    /// block: `func_020851d8` tests bit 10 of the same copied `itembtlprm` record
    /// (`docs/re/item.md`, "The weapon words"). Read only for a party attacker on an action
    /// carrying `+0x10` bit 18, and there it also **auto-hits** before the spoilt die of eight
    /// (`RollAccuracy`, `ov_000::02156648`).
    pub poison_needle: bool,
    /// The instant-death resistance the rider 20 reads (`[status + 0x48]`, in hundredths: 0
    /// immune, 100 whole). `func_02089630` copies the monster's `mon_btldata +0x40` block (22
    /// bytes) to `[status + 0x3E]`, so the byte is `mon_btldata +0x4A`; it is 0 on every record
    /// of this ROM. A party fighter keeps 0.
    pub instant_death_resistance: u8,
    /// `[status + 0x14]` bit 22 (`0x400000`): the instant-death rider leaves the target at 1 HP
    /// instead of defeating it and clears the bit (`func_02088b14` sets it, `func_02088b34`
    /// clears it). What sets it is **[unknown]**; the kernel reads it as an input and does not
    /// write the cleared bit back (the resolver reads its fighters).
    pub instant_death_guard: bool,
    /// Asleep (status `+0x14` bit 4, `func_020882f8`): read only by the wake roll
    /// (`func_ov000_02157288`), which rouses a party member with probability 1 and a monster
    /// with 0.5 (`func_02074968`). The battle copies it from its [`Status`](super::Status).
    pub asleep: bool,
    /// Confused (status `+0x14` bit 5, `func_ov000_021543f4`): read only by the wake roll,
    /// probability 0.5 for the party and 0.25 for a monster (`func_02074978`).
    pub confused: bool,
    /// Any worn equipment's `itembtlprm` `+0x00` bit 18 (`func_02085474`, the 1-in-4 spell
    /// reflect trait; armours 13020, 13172, 13173 and 13506 on the EU ROM). Filled by
    /// [`Character::fighter`](crate::party::Character::fighter).
    pub reflect_trait: bool,
    /// Current vocation 0 to 12 (`live + 0x950`), for the passive counter's vocation chance
    /// table (`func_ov000_02156558`, `0x02182ab8`). Filled by
    /// [`Character::fighter`](crate::party::Character::fighter); a monster keeps 0.
    pub vocation: u8,
    /// Skill panel 0x36 (54) learned (`func_02083b00(live, 0x36)`): the passive counter chance
    /// (`func_ov000_02156558`). Filled by
    /// [`Character::fighter`](crate::party::Character::fighter).
    pub counter_panel: bool,
}

impl Fighter {
    /// A fighter with no stat, no evasion, whole resistances and no status.
    pub fn new(side: Side) -> Self {
        Self {
            side,
            hp: 1,
            max_hp: 1,
            mp: 0,
            attack: 0,
            defence: 0,
            agility: 0,
            deftness: 0,
            magical_might: 0,
            magical_mending: 0,
            evasion_rate: 0.0,
            block_rate: 0.0,
            crit_accessory_bonus: 0.0,
            crit_book_bonus: 0.0,
            crit_trait_11d: false,
            resistances: [100; ELEMENTS],
            metal_body: false,
            family: 0,
            family_bonus: [10; 12],
            guard_level: 0,
            dazzled: false,
            tension_level: 0,
            level: 0,
            weapon_element: 0,
            accuracy_die_trait: false,
            weapon_reach: WeaponReach::One,
            metal_bonus: false,
            poison_needle: false,
            instant_death_resistance: 0,
            instant_death_guard: false,
            asleep: false,
            confused: false,
            reflect_trait: false,
            vocation: 0,
            counter_panel: false,
        }
    }

    /// `GetResistance` (`ov_000::02156b38`) with no ward and no status modifier: the byte over
    /// `100.0f`, 1.0 for an element outside 1 to 21.
    pub fn resistance(&self, element: u8) -> f32 {
        match usize::from(element) {
            e @ 1..=21 => f32::from(self.resistances[e - 1]) / 100.0,
            _ => 1.0,
        }
    }
}

/// Whom an action reaches: `actdt` `+0x17` high nibble, equal to `+0x14` bits 28–31.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    /// 1: the actor (Defend, Psyche Up).
    Actor,
    /// 2: one target (Heal, Frizz, Crack, Zam); 8 has the same shape on the caster's own side
    /// (Egg On 168/330, `0xDB`), the caster excluded when the pick is made.
    One,
    /// 3: everyone (Multiheal, Bang, the breaths). The critical is rolled once for the action.
    All,
    /// 4: a group (Crackle, Woosh, Snooze). The critical is rolled once for the action.
    Group,
    /// 5: "the attack's alone" (wiki, not established). Resolved like one target.
    Attack,
}

impl Reach {
    /// The reach of a nibble; 0, 6, 7 and 9 and above are not established or not battle reaches.
    ///
    /// 8 is a **target class**, not a distance: one creature on the caster's side, the caster
    /// excluded when the pick is made (`func_ov000_02153d78`, `0x02153d78`, reached from
    /// `func_ov000_02154a04` and `func_ov000_02153f98`; a party command takes the chosen ally,
    /// `func_ov000_021540fc`). Its shape in the kernel is one target, so it maps to
    /// [`Reach::One`]; the side comes from the action's aim (`+0x08` bits 8–9), and the critical
    /// is rolled per target as on reach 2 (`ov_024::021ea4d0` tests 3 and 4 alone).
    pub fn from_nibble(nibble: u8) -> Result<Self, Unsupported> {
        match nibble {
            1 => Ok(Self::Actor),
            2 | 8 => Ok(Self::One),
            3 => Ok(Self::All),
            4 => Ok(Self::Group),
            5 => Ok(Self::Attack),
            other => Err(Unsupported::Reach(other)),
        }
    }
}

/// The number an amount scales by (action `+0x10` bits 14 and 15).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScaleStat {
    /// Bit 14: magical might (attacking spells).
    Might,
    /// Bit 15: magical mending (heals).
    Mending,
}

/// An entry of the range table (`actdamage_a.nat` / `actdamage_b.nat`, 8-byte records) with the
/// action's scaling fields: where the amount of a spell, a heal or an item comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActionRange {
    /// Range `+0x00` bits 8–17: the spread, a draw between ∓ this is added last.
    pub spread: u16,
    /// Range `+0x04` bits 0–9: a monster's amount.
    pub monster_amount: u16,
    /// Range `+0x04` bits 10–19: a party member's least amount.
    pub party_min: u16,
    /// Range `+0x04` bits 20–29: a party member's most amount.
    pub party_max: u16,
    /// Action `+0x04` bits 12–21: the user's number at which the amount leaves its least.
    pub lo: u16,
    /// Action `+0x04` bits 22–31: the user's number at which the amount reaches its most.
    pub hi: u16,
    /// `Some` when the action scales its amount (`+0x18` bits 16–17 at 2) **by a number it names**
    /// (`+0x10` bit 14 or 15). `None`: a party member's amount is *drawn* between the least and
    /// the most, one more draw.
    pub scaling: Option<ScaleStat>,
}

/// Where an action's damage or healing comes from (`GetAttackBaseDamage`, `0x021e7bc0`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Amount {
    /// No range (action `+0x08` bits 14–21 at 0): a blow through `CalculatePhysicalDamage`.
    Blow {
        /// What the attacker's attack power is multiplied by before `RoundUp`: 1.0 on the plain
        /// Attack. **[unknown]** which field of the action holds it; no chapter-2 action but the
        /// plain Attack is a blow.
        multiplier: f32,
    },
    /// A range-table entry: spells, heals, items, monsters' moves.
    Range(ActionRange),
}

/// An action's numbers, as `ResolveAction` and its helpers read them.
#[derive(Clone, Debug, PartialEq)]
pub struct Action {
    /// `+0x04` bits 0–11: the action's number (1 is the plain Attack). Actions the code singles
    /// out by number and that are not modelled are refused ([`Unsupported::ActionNumber`]).
    pub number: u16,
    /// `+0x08` low byte: MP cost. 255 (all the caster has) and 128 are refused.
    pub mp_cost: u8,
    /// `+0x17` high nibble.
    pub reach: Reach,
    /// `+0x18` bits 5–11: the kind. 1 deals damage, 2 heals, 3 moves the attack level; the
    /// others are refused unless modelled.
    pub kind: u8,
    /// `+0x08` bits 22–26: the element of what it deals; the target's resistance multiplies it.
    pub element: u8,
    /// `+0x18` bits 27–31: the element its landing is resisted by.
    pub landing_element: u8,
    /// `+0x08` bit 29: always a critical (no draw).
    pub always_critical: bool,
    /// `+0x10` bit 5: can be dodged.
    pub dodgeable: bool,
    /// `+0x10` bit 6: can be blocked.
    pub blockable: bool,
    /// `+0x10` bit 11 (`0x800`): a blow that lands and deals damage draws the wake roll after it.
    pub wakes_target: bool,
    /// `+0x10` bit 13 (`0x2000`): tension works on this action and is spent by it
    /// (`CalculateFinalDamage`'s head, `0x021e6b9c`; the spend, `0x021ed48c`). 223 of the 681
    /// EU records carry it — the plain Attack, the attack spells, the weapon skills, six heals —
    /// not Defend, Psyche Up nor the herbs. A blow the original redirected (`[ctx + 0x76]`) is
    /// skipped there; the redirected path clears `ResolveOptions::tension_allowed`.
    pub tension_applies: bool,
    /// `+0x14` bits 21–27: the critical chance's multiplier in hundredths (100 on the plain
    /// Attack, 50 on the spells, 0 on items).
    pub critical_percent: u8,
    /// `+0x1C` bits 14–18: where 0 and the reach is All or Group, the critical is rolled once
    /// for the whole action.
    pub shared_critical_bits: u8,
    /// `+0x1C` bits 0–13: the most it can deal; 0 is no limit.
    pub max_damage: u16,
    /// `+0x2C` bit 27: its blows chain into a combo (the counter multiplies damage of at least 1).
    /// Bit 26 is not a second gate: `CalculateFinalDamage` tests bit 27 alone
    /// (`ov_024::021e7a8c`–`0x021e7aa8`), and no record carries bit 26 (`docs/re/battle.md`,
    /// "The combo gate is bit 27 alone").
    pub chains_combo: bool,
    /// Where the amount comes from.
    pub amount: Amount,
    /// `+0x18` bits 0–4: what rides on its blow. Slot 20 (`0x14`) is the instant-death rider,
    /// modelled for kind 1; every other rider is refused.
    pub rider: u8,
    /// `+0x18` bits 18–26: its damage handler. Refused above 0.
    pub damage_handler: u16,
    /// `+0x18` bits 16–17 at 1: its accuracy scales. Modelled for a monster actor only: its
    /// `+0x14` bits 0–6 chance, multiplied by the target's resistance to
    /// [`Action::landing_element`] plus 0.5 and truncated. A party member's scaling accuracy
    /// (a stat-scaled or drawn value) is still refused.
    pub scales_accuracy: bool,
    /// `+0x14` bits 0–6: a monster's chance with the action, in a hundred (`func_ov000_02156648`).
    pub accuracy_monster: u8,
    /// `+0x14` bits 7–13: a party member's least accuracy with it, in a hundred (`func_ov000_02156648`).
    pub accuracy_party_low: u8,
    /// `+0x14` bits 14–20: a party member's most accuracy with it, in a hundred.
    pub accuracy_party_high: u8,
    /// `+0x04` bits 12–21: the user's number at which a scaling accuracy leaves its least
    /// (`func_ov000_02156648`).
    pub scaled_low: u16,
    /// `+0x04` bits 22–31: the user's number at which a scaling accuracy reaches its most.
    pub scaled_high: u16,
    /// `+0x10` bit 14: a party member's scaling accuracy uses magical might (`func_ov000_02156648`).
    pub scales_magical_might: bool,
    /// `+0x10` bit 15: a party member's scaling accuracy uses magical mending.
    pub scales_magical_mending: bool,
    /// `+0x10` bit 3: spoilt by a status on the attacker. While dazzled, a die of eight misses on
    /// 0 to 4 (`func_ov000_02156648`, `0x02156a90`).
    pub spoilt: bool,
    /// `+0x10` bit 4: the defender's guard level halves it (the table `0x020e88c0` in USA,
    /// `0x020e88d0` in EU).
    pub halved_by_defending: bool,
    /// `+0x30`: the levels the action moves a stat by, held to two either way (kinds 3, 4 and 5).
    /// On a kind-15 action it is the tension rise: the number of levels **added** (1 on Psyche Up
    /// 161, Egg On 168 and 567; 2 on 330), except on the two [`TENSION_ABSOLUTE_ACTIONS`], whose
    /// short is the level to **reach** (3 and 4). `docs/re/battle.md`, "Tension".
    pub stat_step: i16,
    /// `+0x32`: the rider's short (the source kind of a lost turn, 2 to 8, on a kind-10 action;
    /// the sort of dazzle on kind 19, cosmetic).
    pub stat_change_rider: i16,
    /// `+0x10` bit 17: strikes several, weakening as it goes. The action's targets are
    /// multiplied by the rank table `0x020e88e0` in the order of the resolution
    /// (`ResolveAction`, `ov_024::021eb5d0` `0x021ec6ec`): 1.0, 0.8, 0.6, 0.4, 0.2, the index
    /// held to the table's fifth entry. The twelve records that carry it are actions 1, 2, 86,
    /// 87, 91, 94, 113, 121, 123, 126, 223 and 224 of the EU tables; on 1 and 2 the factor is
    /// armed only through the attacker's weapon (see [`Fighter::weapon_reach`]) and never for a
    /// monster. `docs/re/battle.md`, "The several-target falloff".
    pub multi_target_falloff: bool,
    /// `+0x10` bit 9 (`0x200`): for a blow (no range record) `GetAttackBaseDamage` reads the
    /// **buffed** attack (`+0x8`, `UpdateCombatantAttack`) rather than the base word (`+0x134`
    /// `+0x34`); its range-record arm reads neither. The plain Attack carries the bit; 37 of the
    /// 141 blow records do not, so the attack level reaches a blow only through it. The
    /// critical's own attack term stays the base word whatever the bit.
    pub attack_buff_applies: bool,
    /// `+0x10` bit 18: an elemental weapon of a party attacker multiplies the damage by the
    /// target's resistance to its element (the plain Attack carries it), and an action carrying it
    /// auto-hits for a party attacker whose weapon has the needle bit — before the dazzle's die of
    /// eight (`RollAccuracy`, `ov_000::02156648`). See [`Fighter::weapon_element`] and
    /// [`Fighter::poison_needle`].
    pub weapon_element: bool,
    /// `+0x10` bit 16: a party member with a certain trait throws a die of four in the accuracy
    /// roll (the plain Attack carries it). See [`Fighter::accuracy_die_trait`].
    pub trait_accuracy_die: bool,
    /// `+0x10` bit 24 (`0x100_0000`): the action works on a metal body. Without it,
    /// `RollAccuracy` misses a metal body before any draw (`ov_000::02156648`); with it,
    /// `CalculateFinalDamage` zeroes the blow unless it is a critical or the number is `0x205`
    /// or `0x82`.
    pub works_on_metal: bool,
    /// `+0x08` bits 8–9 at 1: the action aims at the opponents (`func_ov000_02154a04`; 2 aims at
    /// its own side). The formats crate names this field `metal`: it is the aim, not a metal
    /// flag. The metal body's zeroing tests it.
    pub aims_at_opponents: bool,
    /// `+0x10` bit 10 (`0x400`): the spell flag the Bounce gate and the party reflect trait test
    /// (`func_ov024_021e9f68`); 74 EU records carry it.
    pub spell_flag: bool,
    /// `+0x10` bit 2 (`0x4`): the Reverse Cycle gate (`func_ov024_021e9f68`); 19 EU records,
    /// all breaths.
    pub reverse_cycle_flag: bool,
    /// `+0x10` bit 7 (`0x80`): the physical blow family the counter gates test; 78 EU records,
    /// all kind 1.
    pub physical_blow: bool,
    /// `+0x08` bit 28: the action enters the command-category table (`func_ov000_021537b8`);
    /// 12 EU records carry it.
    pub has_command_category: bool,
}

impl Action {
    /// An action that deals nothing: kind 1, reach one, no flag. Tests and readers start from it.
    pub fn new(number: u16, kind: u8, amount: Amount) -> Self {
        Self {
            number,
            mp_cost: 0,
            reach: Reach::One,
            kind,
            element: 0,
            landing_element: 0,
            always_critical: false,
            dodgeable: false,
            blockable: false,
            wakes_target: false,
            tension_applies: false,
            critical_percent: 0,
            shared_critical_bits: 0,
            max_damage: 0,
            chains_combo: false,
            amount,
            rider: 0,
            damage_handler: 0,
            scales_accuracy: false,
            accuracy_monster: 0,
            accuracy_party_low: 0,
            accuracy_party_high: 0,
            scaled_low: 0,
            scaled_high: 0,
            scales_magical_might: false,
            scales_magical_mending: false,
            spoilt: false,
            halved_by_defending: false,
            stat_step: 0,
            stat_change_rider: 0,
            multi_target_falloff: false,
            attack_buff_applies: false,
            weapon_element: false,
            trait_accuracy_die: false,
            works_on_metal: false,
            aims_at_opponents: false,
            spell_flag: false,
            reverse_cycle_flag: false,
            physical_blow: false,
            has_command_category: false,
        }
    }

    /// `func_ov000_021537b8`'s command category (`0x02182e24`), or `None` when the action does
    /// not enter the table (`+0x08` bit 28 clear). The values 4, 5 and 9 arm the acting-unit
    /// redirect (`func_ov024_021e9f68`); 1 to 3 are the damage-reducing stances.
    pub fn command_category(&self) -> Option<u8> {
        if !self.has_command_category {
            return None;
        }
        Some(match self.number {
            3 | 134 => 1,
            135 => 2,
            237 => 3,
            96 => 4,
            138 => 5,
            146 | 929 => 6,
            185 => 7,
            182 => 8,
            329 => 9,
            _ => 0,
        })
    }

    /// Whether the critical is rolled once for the whole action (reach All or Group with
    /// `+0x1C` bits 14–18 at 0; `ov_024::021ea4d0`) rather than once a target.
    pub fn critical_is_shared(&self) -> bool {
        matches!(self.reach, Reach::All | Reach::Group) && self.shared_critical_bits == 0
    }

    /// Whether a critical takes the attacker's attack power × `between(0.95, 1.05)` rather than
    /// the damage × `between(1.5, 2.0)`: the plain Attack (1) and actions `0xDB`, `0x1F9` — and
    /// only while the party member's worn weapon names no reach. `CalculateFinalDamage`
    /// (`0x021e6dfc`–`0x021e6e28`) switches those three to the damage arm when `+0x2F4`'s bits
    /// 0–1 are set, which is what [`Fighter::weapon_reach`] carries.
    pub fn critical_uses_attack_power(&self, actor: &Fighter) -> bool {
        matches!(self.number, 1 | 0xDB | 0x1F9)
            && !(actor.side == Side::Party && actor.weapon_reach != WeaponReach::One)
    }

    /// Whether this kind-15 action **sets** the tension level to its `+0x30` short instead of
    /// adding it: 0x151 and 0x152 (`ov_024::021dc93c`, `0x021dcec8`). Only the kind-15 handler
    /// reads it.
    pub fn tension_is_absolute(&self) -> bool {
        TENSION_ABSOLUTE_ACTIONS.contains(&self.number)
    }
}

/// What the resolver refuses to answer: part of the game's behaviour that is not modelled (or
/// not established) yet. The action is **not** resolved and no draw is spent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unsupported {
    /// No target was given.
    NoTargets,
    /// An action the code singles out by number and whose special rules are not modelled.
    ActionNumber(u16),
    /// A kind other than the ones the resolver models (see `MODELLED_KINDS`; 15 is the tension
    /// rise).
    Kind(u8),
    /// A reach that is not 1 to 5 or 8.
    Reach(u8),
    /// A damage handler (slots 1 to 66).
    DamageHandler(u16),
    /// A rider effect.
    Rider(u8),
    /// An accuracy that scales.
    AccuracyScaling,
    /// The trait behind the accuracy die of four.
    AccuracyTrait,
    /// An MP cost of 255 or 128.
    MpCost(u8),
    /// A critical trait whose condition is not established.
    CriticalTrait,
    /// A tension level above 4, which the code does not hold (0 to 4 at `[status + 0x24]`).
    Tension,
    /// A fighter with a guard level.
    Guard,
    /// A range with a scaling number but `lo >= hi`, or `party_max < party_min`.
    Range,
    /// An AI mode (record `+0x10` bits 3–4) other than 0 and 1: mode 2 chooses at the turn and
    /// spends MP, 3 is not established.
    AiMode(u8),
    /// A way selector (record `+0x10` bits 5–7) whose rule is not modelled (7, the group's
    /// count).
    WaySelector(u8),
    /// A targeting handler (`func_ov024_021f66cc`'s table) that is not modelled.
    TargetHandler(u16),
    /// A hit code (`+0x1C` bits 14–18) that makes an action strike several times or at random
    /// targets.
    HitCode(u8),
    /// A monster that acts more than once a round.
    ExtraActions(u8),
    /// The Defend command (the guard level).
    Defend,
    /// A reach the party's targeting does not cover.
    PartyReach(u8),
    /// A chaining action against several targets (one combo counter per target).
    ComboMultiTarget,
    /// A party action that goes before the others (record `+0x10` bit 19 with a weapon that
    /// grants it).
    TurnOrder,
}

impl fmt::Display for Unsupported {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoTargets => write!(f, "no target"),
            Self::ActionNumber(n) => write!(f, "action {n:#x} has rules that are not modelled"),
            Self::Kind(k) => write!(f, "action kind {k} is not modelled"),
            Self::Reach(r) => write!(f, "reach {r} is not a battle reach"),
            Self::DamageHandler(h) => write!(f, "damage handler {h} is not modelled"),
            Self::Rider(r) => write!(f, "rider effect {r} is not modelled"),
            Self::AccuracyScaling => write!(f, "a scaling accuracy is not modelled"),
            Self::AccuracyTrait => write!(f, "the accuracy die of four is not modelled"),
            Self::MpCost(c) => write!(f, "an MP cost of {c} is not modelled"),
            Self::CriticalTrait => write!(f, "trait 0x11d's critical rate is not established"),
            Self::Tension => write!(f, "a tension level above 4 is not modelled"),
            Self::Guard => write!(f, "a guard level above 3 is not modelled"),
            Self::Range => write!(f, "inconsistent amount range"),
            Self::AiMode(m) => write!(f, "AI mode {m} is not modelled"),
            Self::WaySelector(s) => write!(f, "way selector {s} is not modelled"),
            Self::TargetHandler(h) => write!(f, "targeting handler {h} is not modelled"),
            Self::HitCode(h) => write!(f, "hit code {h} (several hits) is not modelled"),
            Self::ExtraActions(n) => write!(f, "a monster acting {n} extra times is not modelled"),
            Self::Defend => write!(f, "Defend (the guard level) is not modelled"),
            Self::PartyReach(r) => write!(f, "party reach {r} is not modelled"),
            Self::ComboMultiTarget => write!(f, "a combo against several targets is not modelled"),
            Self::TurnOrder => write!(f, "an action that acts first is not modelled"),
        }
    }
}

impl Error for Unsupported {}

/// Actions the code singles out by number whose rules are not modelled: Kamikazee `0x1B`, Thunder
/// Thrust `0x48`, Hatchet Man `0x70`, Double-Edged Slash `0xAF`, `0x79` (four fifths) and the
/// four that draw before any target (`0x1FF`, `0x200`, `0x20B`, `0x20C`).
///
/// Metal Slash `0x40`, Metalicker `0x7E`, Needle Shot `0x82` and Quadraslash `0x205` left this
/// list with the metal rules (`docs/re/battle.md`). Metal Slash, Metalicker and Quadraslash are
/// still refused on the damage handler they carry (`2` on 64 and 126, `66` on 517); Needle Shot
/// is modelled, its rider `20` being the instant-death rider the kind-1 handler dispatches.
/// `0x395` (917, the monsters' second flight, also a confused monster's choice) is modelled as
/// the kind-0 removal like `0xE1`.
const SPECIAL_ACTIONS: [u16; 9] = [0x1B, 0x48, 0x70, 0xAF, 0x79, 0x1FF, 0x200, 0x20B, 0x20C];

/// The rider slot the kind-1 handler (`ov_024::021da9e0`) dispatches only on a clean hit:
/// slot 20 (`0x14`) is the instant-death effect (`func_ov024_021e4604`), whose chance the
/// resolver models in `resolve::roll_instant_death`. Every other rider stays refused.
pub(crate) const RIDER_INSTANT_DEATH: u8 = 20;

/// The actions whose kind 15 sets the tension level outright rather than adding to it: 0x151 and
/// 0x152 (`ov_024::021dc93c`, `0x021dcec8`/`0x021dcecc`). Their `+0x30` short is the level to
/// reach (3 and 4 on the EU records), not a count of levels to add.
pub const TENSION_ABSOLUTE_ACTIONS: [u16; 2] = [0x151, 0x152];

/// The kinds the resolver and the battle apply: 0 nothing (and the monsters' flight), 1 damage,
/// 2 heal, 3 attack level, 4 defence, 5 agility, 6 poison/envenomation, 7 cure poison, 8 sleep,
/// 9 wake, 10 a lost turn (its rider 1), 12 a call for backup, 15 the tension rise, 19 dazzle,
/// 20 cure paralysis, 21 confusion, 24 paralysis, 27 cure confusion, 57 damage to MP.
const MODELLED_KINDS: [u8; 19] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 12, 15, 19, 20, 21, 24, 27, 57,
];

/// Checks everything the resolver cannot answer, before any draw.
pub fn validate(actor: &Fighter, action: &Action, targets: &[Fighter]) -> Result<(), Unsupported> {
    if targets.is_empty() {
        return Err(Unsupported::NoTargets);
    }
    if SPECIAL_ACTIONS.contains(&action.number) {
        return Err(Unsupported::ActionNumber(action.number));
    }
    if !MODELLED_KINDS.contains(&action.kind) {
        return Err(Unsupported::Kind(action.kind));
    }
    if action.damage_handler != 0 {
        return Err(Unsupported::DamageHandler(action.damage_handler));
    }
    let lost_turn_rider = action.kind == 10 && action.rider == 1;
    if action.rider != 0 && action.rider != RIDER_INSTANT_DEATH && !lost_turn_rider {
        return Err(Unsupported::Rider(action.rider));
    }
    if action.trait_accuracy_die && actor.side == Side::Party && actor.accuracy_die_trait {
        return Err(Unsupported::AccuracyTrait);
    }
    if matches!(action.mp_cost, 128 | 255) {
        return Err(Unsupported::MpCost(action.mp_cost));
    }
    if let Amount::Range(range) = action.amount {
        let inverted =
            range.party_max < range.party_min || (range.scaling.is_some() && range.hi <= range.lo);
        if inverted {
            return Err(Unsupported::Range);
        }
    }
    if actor.crit_trait_11d {
        return Err(Unsupported::CriticalTrait);
    }
    for fighter in std::iter::once(actor).chain(targets) {
        if fighter.tension_level > 4 {
            return Err(Unsupported::Tension);
        }
        if fighter.guard_level > 3 {
            return Err(Unsupported::Guard);
        }
    }
    Ok(())
}
