//! A battle as the original plays it, round after round, headless and deterministic.
//!
//! [`Battle`] holds the fighters, the battle's generator and the little the flow keeps from one
//! round to the next (the round counter, the flight attempts, the once-a-battle ways, the combo
//! counter, the monsters beaten). [`Battle::round`] takes the party's commands, the **world's**
//! generator (the flight draws from it, like a monster's HP) and plays one round:
//!
//! 1. **Flight** (`func_ov026_021dd3dc` → `func_ov000_0215f7a8`, EU same address): the members
//!    that chose Flee; success ends the battle with no round.
//! 2. **Initiative** (`ProcessCombatTurn`, `ov_000::0215d63c`): every standing combatant, the
//!    party first then the monsters group by group, is scored `agility × NextRandomFloatBetween(
//!    0.51, 1.0)`; the surprise round leaves some out; the scores are sorted, highest first.
//! 3. **Commands**, in that order: a monster chooses its way and targets
//!    ([`ai`](super::ai)), then draws `NextRandomMax(2)` for its extra actions
//!    (`func_ov000_0215f57c`); a party member's command is the caller's.
//! 4. **Turn classes** (`func_ov000_0215f1ac`): classes 1, 5 and 10 move to the front, class 32
//!    to the back.
//! 5. **Execution**, record by record: `NextRandomMax(100)` (`func_ov000_0215833c`, the actor's
//!    status roll), the targets settled ([`ai`](super::ai)), [`resolve_action`], the end test
//!    (`func_ov000_02157d3c`) and, while the battle goes on, `NextRandomMax(100)` again
//!    (`func_ov000_0215858c`, the actor's status tick).
//!
//! Every step that is not modelled returns [`BattleError::Unsupported`] and leaves the battle
//! exactly as it was before the round, generator included. What is a **[hypothesis]** is marked
//! where it is made and in `docs/re/battle.md`.
//!
//! Nothing here is marked as ported: `ProcessCombatTurn` is translated for a battle with the
//! chapter 2 statuses and tension (whose rise is Psyche Up's kind 15, applied by the kernel),
//! no guard command beyond the stance, no co-op action and no grotto.

use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

use super::ai::TacticKit;
use super::end::{BattleResult, Kind};
use super::model::{Fighter, Side, Unsupported, WeaponReach};
use super::random::Random;
use super::resolve::{
    ResolveOptions, TargetOutcome, resolve_action_with_attack, resolve_action_with_options,
    roll_critical_draw,
};
use super::setup::{BattleSetup, MAX_GROUPS, Monster, SetupError, Skill};
use crate::party::PARTY_MAX;

/// A combatant: a party slot or a monster's index in [`Battle::monsters`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    /// A party member by slot (0 to 3).
    Party(usize),
    /// A monster by index.
    Monster(usize),
}

/// How the fight opens (`[battle + 0xe49]`, `func_ov000_0215d414`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surprise {
    /// An even start.
    None,
    /// 1: the party has the jump: the monsters sit the first round out.
    Party,
    /// 2: the monsters have the jump: the party sits it out.
    Monsters,
}

/// A party member in the battle.
#[derive(Clone, Debug, PartialEq)]
pub struct PartyMember {
    /// The battle numbers (built by the caller: `party::Character::fighter`).
    pub fighter: Fighter,
    /// The Back Line (`base + 0x3c` bit 30): weighs 1 in a monster's pick instead of 2.
    pub back_line: bool,
    /// Their weapon grants the first move to an action that carries `+0x10` bit 19
    /// (`func_02085180`, `0x02085190`: bit 6 of the weapon's `itembtlprm` word). **[unknown]**
    /// which weapons; false unless the caller knows.
    pub weapon_acts_first: bool,
    /// The current vocation's level when the live record carries bit `0xA4` of its flag block
    /// (`func_02083b00(live, 0xA4)`: `live + 0x900` bit 4, read at `0x021f4694`), the item-finding
    /// flag that grants the battle's extra drop passes (`ov_023::021f454c`). `None` draws no extra
    /// pass. The level (`func_0202053c`, read at `0x021f46ac`) scales that pass's odds by
    /// `level / 100`: an extra roll of `1/N` becomes `1/(N × 100 ÷ level)` for the drops, and a
    /// treasure-map percentage `p` becomes `p × level ÷ 100`. What grants the flag is
    /// **[unknown]** (no item-to-flag table is read); false unless the caller knows it.
    pub item_finder: Option<u8>,
}

impl PartyMember {
    /// A front-line member with no special weapon and no item-finding flag.
    pub fn new(fighter: Fighter) -> Self {
        Self {
            fighter,
            back_line: false,
            weapon_acts_first: false,
            item_finder: None,
        }
    }
}

/// Whom a party command aims at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// A monster by index; a group or everyone reach widens it to its group or all.
    Monster(usize),
    /// A party member by slot.
    Party(usize),
}

/// One party member's command for a round.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// An action: the Attack, a spell (an item is an action of the action table, see
    /// [`Command::Item`]).
    Act {
        /// The action (from [`ActionTables::skill`](super::setup::ActionTables::skill)).
        skill: Skill,
        /// Whom it aims at.
        target: Target,
    },
    /// Use an item: its action table entry, resolved like any action. The engine reports it
    /// ([`Event::ItemUsed`]); taking it out of the bag is the caller's (`dq9_core::party`).
    Item {
        /// The item's action (from the item table, through the caller).
        skill: Skill,
        /// Whom it aims at.
        target: Target,
    },
    /// Defend: the guard level goes to 1 for the round (`func_ov024_021e57c0`), cleared at the
    /// round's end (`func_ov000_0215e6e8`).
    Defend,
    /// The member acts under a tactic (0 to 4, or 6 and above): the engine chooses the action
    /// and its target at the member's turn, with the draws of `func_ov024_021f8f20`
    /// ([`ai`](super::ai)). Follow Orders members take [`Command::Act`] and the like.
    Tactic(Box<TacticKit>),
    /// Flee.
    Flee,
    /// For a member who is down.
    Skip,
}

/// Why a round was not played. Nothing changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BattleError {
    /// A rule that is not modelled or not established.
    Unsupported(Unsupported),
    /// The caller's commands do not fit the battle.
    Invalid(&'static str),
    /// The battle is over already.
    Over,
    /// Flight from a set battle: the setup forbids it and never lets go
    /// (`func_ov000_0215f7a8`, `[setup + 0x0C]` not negative).
    FleeForbidden,
}

impl fmt::Display for BattleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported(u) => write!(f, "{u}"),
            Self::Invalid(why) => write!(f, "invalid command: {why}"),
            Self::Over => write!(f, "the battle is over"),
            Self::FleeForbidden => write!(f, "the party cannot flee from a set battle"),
        }
    }
}

impl Error for BattleError {}

impl From<Unsupported> for BattleError {
    fn from(u: Unsupported) -> Self {
        Self::Unsupported(u)
    }
}

/// What happened in a round, in order.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// The party tried to flee: the percentage drawn against, if there was a draw.
    Flee {
        /// Whether they got away.
        success: bool,
        /// The percentage the world's `NextRandomMax(100)` was held under.
        percent: Option<i32>,
    },
    /// The order of the round with each combatant's score.
    Initiative(Vec<(Who, f32)>),
    /// A monster chose its way.
    Chose {
        /// The monster.
        who: Who,
        /// The action's number.
        action: u16,
        /// Its targets as chosen at the command.
        targets: Vec<Who>,
    },
    /// An action resolved.
    Acted {
        /// The actor.
        who: Who,
        /// The action's number.
        action: u16,
        /// What happened to each target, in order.
        outcomes: Vec<(Who, TargetOutcome)>,
    },
    /// A party member defended: its guard level is 1 until the round's end.
    Defended(Who),
    /// An item's action resolved; the caller takes one of it out of the bag.
    ItemUsed {
        /// The user.
        who: Who,
        /// The item's action number.
        action: u16,
    },
    /// A monster called for backup (`func_ov024_021dc2a0`): another of its kind joined.
    Summoned {
        /// The caller.
        who: Who,
        /// The monster number that joined.
        number: u16,
    },
    /// A combatant did not act: fallen before its turn, or its flight failed.
    Skipped(Who),
    /// The battle ended.
    End(BattleResult),
}

/// One round's log.
#[derive(Clone, Debug, PartialEq)]
pub struct RoundReport {
    /// The round's number, 0 for the first.
    pub round: u32,
    /// What happened.
    pub events: Vec<Event>,
}

/// What a turn record does.
#[derive(Clone, Debug)]
enum Plan {
    Party {
        skill: Skill,
        target: Target,
        item: bool,
    },
    Monster {
        action: u16,
        targets: Vec<Who>,
    },
    Idle,
    /// A tactic's turn: the action is chosen when the record executes.
    Tactic(Box<TacticKit>),
}

/// The two poisons of status `+0x14` bit 1 with `+0x22`'s low two bits
/// (`func_02088624` / `func_02088560`, EU `0x02088634` / `0x02088570`): `1` plain poison,
/// `2` envenomation. Only envenomation is tolled at a round's end
/// (`func_ov000_0215a23c`); plain poison is a marker for cures and damage handlers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Poison {
    /// `+0x14` bit 1 clear, `+0x22` bits 0–1 at 0.
    #[default]
    None,
    /// `+0x14` bit 1 set, `+0x22` bits 0–1 at 1 (`func_02088624`).
    Poison,
    /// `+0x14` bit 1 set, `+0x22` bits 0–1 at 2 (`func_02088560`).
    Envenomated,
}

/// What a combatant's battle status holds of the chapter 2 actions (`[combatant + 0x138]` in the
/// original; `docs/re/battle.md`, "Statuses"). Levels are held to two either way; a count is the
/// passes the status still holds, a second count the wear-off rolls once it has run out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Status {
    /// Attack level, `+0x58` bits 0–2, and its counts `+0x6e` and `+0x91` (Oomph, Blunt,
    /// contenders' Weakening Wave, Double Up and Gritty Ditty).
    pub attack_level: i8,
    /// Passes the attack level still holds (`+0x6e`, five at the write, `func_020877c0`).
    pub attack_count: u8,
    /// Wear-off rolls left at attack (`+0x91`).
    pub attack_second: u8,
    /// Defence level, `+0x58` bits 3–5, and its counts `+0x6f` and `+0x92` (Buff, Sap, Kasap).
    pub defence_level: i8,
    /// Passes the defence level still holds (`+0x6f`).
    pub defence_count: u8,
    /// Wear-off rolls left at defence (`+0x92`).
    pub defence_second: u8,
    /// Agility level, `+0x58` bits 6–8, and its counts `+0x70` and `+0x93` (Accelerate,
    /// Deceleratle).
    pub agility_level: i8,
    /// Passes the agility level still holds (`+0x70`).
    pub agility_count: u8,
    /// Wear-off rolls left at agility (`+0x93`).
    pub agility_second: u8,
    /// Passes the dazzle still holds (`+0x5f`), its wear-off `+0x82` (`func_02088854`).
    pub dazzle_count: u8,
    /// Wear-off rolls left at dazzle (`+0x82`).
    pub dazzle_second: u8,
    /// The `+0x21` byte: 0 to 3 are the damage-reducing guard levels (1 Defend / Blockenspiel,
    /// 2 Defending Champion, 3 action 237); 4, 5 and 9 are the queued counter categories
    /// (Counter Wait, Back Atcha, action 329) that arm the acting-unit redirect; 6 to 8 are
    /// Whipping Boy, Selflessness and Forbearance. Written at command entry by
    /// `func_ov000_021537b8` (`0x02182e24`) and cleared at the round's end
    /// (`func_ov000_0215e6e8`).
    pub guard: u8,
    /// Tension level 0 to 4 (`+0x24`; 4 is the maximum the game shows as 100 and marks with the
    /// `0x1000000` status bit, 1 to 3 with `0x800000`). The resolver multiplies the damage by
    /// it, adds its flat bonus and halves a kind-1 blow on a target at 4
    /// ([`super::model::Fighter::tension_level`]); a kind-15 action raises it through
    /// `ov_024::021dc93c` (a die of two on the step to 4), and an action carrying `+0x10` bit 13
    /// clears it, whatever it came to (`0x021ed48c`).
    pub tension_level: u8,
    /// Poison or envenomation (`+0x14` bit 1, `+0x22` bits 0–1).
    pub poison: Poison,
    /// Passes the sleep still holds (`+0x5d`, one at the write, `func_02088338`).
    pub sleep_count: u8,
    /// Wear-off rolls left at sleep (`+0x80`).
    pub sleep_second: u8,
    /// Passes the paralysis still holds (`+0x5c`, three at the write, `func_0208826c`).
    pub paralysis_count: u8,
    /// Wear-off rolls left at paralysis (`+0x7f`).
    pub paralysis_second: u8,
    /// Passes the confusion still holds (`+0x5e`, three at the write, `func_020883cc`).
    pub confusion_count: u8,
    /// Wear-off rolls left at confusion (`+0x81`).
    pub confusion_second: u8,
    /// A lost turn's source kind (`+0x14` bit 19, `+0x22` bits 2–5, `func_02088474`); `None`
    /// while the bit is clear.
    pub lost_turn: Option<u8>,
}

impl Status {
    /// Whether the sleep bit (`+0x14` bit 4) is set.
    pub fn asleep(&self) -> bool {
        self.sleep_count > 0 || self.sleep_second > 0
    }

    /// Whether the paralysis bit (`+0x14` bit 3) is set.
    pub fn paralysed(&self) -> bool {
        self.paralysis_count > 0 || self.paralysis_second > 0
    }

    /// Whether the confusion bit (`+0x14` bit 5) is set.
    pub fn confused(&self) -> bool {
        self.confusion_count > 0 || self.confusion_second > 0
    }

    /// Whether the lost-turn bit (`+0x14` bit 19) is set.
    pub fn losing_turn(&self) -> bool {
        self.lost_turn.is_some()
    }

    /// Clear the sleep state (both counts, `func_02088390`).
    fn clear_sleep(&mut self) {
        self.sleep_count = 0;
        self.sleep_second = 0;
    }

    /// Clear the paralysis state (both counts, `func_020882dc`).
    fn clear_paralysis(&mut self) {
        self.paralysis_count = 0;
        self.paralysis_second = 0;
    }

    /// Clear the confusion state (both counts, `func_020883fc`).
    fn clear_confusion(&mut self) {
        self.confusion_count = 0;
        self.confusion_second = 0;
    }
    /// The attack multiplier of a level (`CalculateAttackBuffMultiplier`, `0x020745fc`):
    /// `1.0 + 0.25 × level`, linear both ways — 1.25 and 1.5 up, 0.75 and 0.5 down. The routine
    /// has no arm by the sign (`_fmul(0x3e800000 = 0.25)` then `_fadd(1.0)`), unlike defence and
    /// agility's, which is why the second level is 1.5 and not 1.5625.
    fn attack_multiplier(&self) -> f32 {
        1.0f32 + 0.25f32 * f32::from(self.attack_level)
    }

    /// The defence multiplier of a level (`CalculateDefenseBuffMultiplier`): 1 + 0.5 a level up,
    /// 0.5 at −1 and 0.25 at −2.
    fn defence_multiplier(&self) -> f32 {
        Self::level_multiplier(self.defence_level)
    }

    fn agility_multiplier(&self) -> f32 {
        Self::level_multiplier(self.agility_level)
    }

    fn level_multiplier(level: i8) -> f32 {
        if level >= 0 {
            1.0f32 + 0.5f32 * f32::from(level)
        } else {
            1.0f32 + (f32::from(level + 1) * 0.25f32 - 0.5f32)
        }
    }
}

/// Defence and agility's wear-off chances (`0x02182ad4`, reached through the pointer at
/// `0x02158d68`): 1.0, 0.875, 0.75, 0.625, indexed by the **decremented** second count. The four
/// rolls therefore clear 62.5 %, 75 %, 87.5 % and 100 % of the time (`func_ov000_0215858c`).
const WEAR_OFF_CHANCE: [f32; 4] = [1.0, 0.875, 0.75, 0.625];

/// Dazzle's own wear-off chances (`0x02182bd4`, through the pointer at `0x02158d6c`): 1.0, 0.875,
/// 0.625, 0.375 — the four rolls are 37.5 %, 62.5 %, 87.5 % and 100 %, read on the ROM.
const DAZZLE_WEAR_OFF_CHANCE: [f32; 4] = [1.0, 0.875, 0.625, 0.375];

/// The chance a wear-off roll clears a status whose second count is now `second`. The original
/// decrements its byte *before* it indexes the table (`func_ov000_0215858c`), so the first of the
/// four rolls reads index 3 and the last index 0.
fn wear_off_chance(table: [f32; 4], second: u8) -> f32 {
    table[usize::from(second).min(table.len() - 1)]
}

/// The attack `GetAttackBaseDamage` reads for an action carrying `+0x10` bit 9, as
/// `UpdateCombatantAttack` stores it (`ov_000::02155a50`): `(u32)(base × multiplier)`, truncated
/// by `_ffixu` (`0x0200c630`, no rounding), stored as a `u16` and compared with the party's 999
/// (`iRam02155af0`) or a monster's 65535 (`iRam02155aec`). The 16-bit store happens first, so a
/// product above 65535 would wrap rather than meet the cap.
fn buffed_attack(base: i32, multiplier: f32, side: Side) -> i32 {
    let cap = if side == Side::Party { 999 } else { 65535 };
    let stored = (base as f32 * multiplier) as u32 & 0xffff;
    (stored as i32).min(cap)
}

#[derive(Clone, Debug)]
struct Record {
    who: Who,
    plan: Plan,
}

/// The combo counter (`[battle + 0x8e82]`…`+0x8e83`): the side, action and target of the last
/// blow, the turn record it came from and the count.
#[derive(Clone, Debug, Default)]
struct Combo {
    side: Option<Side>,
    action: Option<u16>,
    target: Option<Who>,
    turn: Option<usize>,
    count: u8,
}

/// The resolution context's per-action redirect state (`[ctx + 0x20]`, `+0x28`, `+0x38`,
/// `+0x3c`): the cached Back Atcha / action-329 target per target index, and the Counter Wait
/// state byte (0 untested, 1 redirected, 2 refused).
#[derive(Clone, Debug)]
struct RedirectState {
    party_target: [Option<Who>; 4],
    monster_target: Vec<Option<Who>>,
    party_state: [u8; 4],
    monster_state: Vec<u8>,
}

impl RedirectState {
    fn new(monsters: usize) -> Self {
        Self {
            party_target: [None; 4],
            monster_target: vec![None; monsters],
            party_state: [0; 4],
            monster_state: vec![0; monsters],
        }
    }
}

/// What `func_ov024_021e9f68` did to the acting and target units for one target pass.
struct Redirected {
    actor: Who,
    target: Who,
    action: super::model::Action,
    /// The original returned 1: the caller resolves action 1 (the plain Attack) instead.
    returned_one: bool,
    /// `[ctx + 0x77] = 1`: Back Atcha or action 329 redirected the action.
    redirected: bool,
    /// `*param_5 = 1`: Bounce or the reflect trait swapped the caster and target.
    reflected: bool,
    /// `[ctx + 0x76]`: tension is applied (cleared by every swap).
    tension_allowed: bool,
}

/// `func_ov000_02156558`'s vocation chance table (`0x02182ab8`, EU): `NextRandomMax(table) == 1`.
const COUNTER_CHANCE: [u8; 13] = [0, 32, 64, 128, 32, 64, 64, 16, 32, 32, 64, 64, 32];

/// A battle in progress.
#[derive(Clone, Debug)]
pub struct Battle {
    pub(super) rng: Random,
    pub(super) party: Vec<PartyMember>,
    pub(super) monsters: Vec<Monster>,
    pub(super) party_status: Vec<Status>,
    pub(super) monster_status: Vec<Status>,
    /// The monsters that left through action `0xE1` (`func_ov000_021554f4`'s reason 2): gone, and
    /// worth no experience.
    pub(super) fled: Vec<bool>,
    /// The last two party slots that struck each monster, most recent first: the record's
    /// `+0x32` and `+0x34`, shifted by `func_0208978c` (EU `0x0208979c`) from
    /// `func_ov024_021eb5d0`'s target pass, and read by `Battle::target_weights`. `None` stands
    /// for the original's `0xFFFF` (`ResetBattleStatus`), which no party slot equals.
    pub(super) last_attackers: Vec<[Option<usize>; 2]>,
    pub(super) skills: BTreeMap<u16, Skill>,
    pub(super) set_battle: bool,
    pub(super) surprise: Surprise,
    pub(super) round: u32,
    flee_attempts: usize,
    pub(super) once_used: [u8; MAX_GROUPS],
    pub(super) way_counts: Vec<u8>,
    extras_called: Vec<bool>,
    combo: Combo,
    pub(super) kills: Vec<Kind>,
    pub(super) experience: u32,
    pub(super) gold: u32,
    /// The battle's counter per party slot (`PartyMember_AddBattleCounter`, `0x02053de0`): the
    /// second factor of the experience share (`0x02053e0c`, read by `ov_023::021f4098`).
    pub(super) passes: [u32; PARTY_MAX],
    pub(super) result: Option<BattleResult>,
}

/// The party's flight floors by attempt (`0x02182c04`, read on the European ROM): the fifth
/// always gets away.
const FLEE_FLOOR: [i32; 5] = [25, 50, 75, 100, 65535];

/// Species 38, 39 and 40 refuse flight outright (`func_ov000_0215f7a8`: `species - 0x26 < 3`).
const NO_FLIGHT_SPECIES: std::ops::RangeInclusive<u16> = 38..=40;

/// What the world's generator is held under by the surprise-round roll of a monster after the
/// first (`NextRandomMax(100) < 67`).
const SURPRISE_ROLL: i32 = 0x42;

/// The most targets a party command's list holds: `func_ov000_021540fc` passes `8` to both
/// builders (`func_ov000_02153e78` and `func_ov000_0215eb1c`, `0x0215eb1c`'s `if (iVar8 ==
/// param_3) return iVar8;`), the size of the eight-`u16` list it fills.
const TARGET_LIST_MAX: usize = 8;

/// Internal actions the flow substitutes or draws for statuses: the skipped turn `0x1F7` (503,
/// `func_ov000_0215767c`), the wear-off lines 900/901/938 (`func_ov000_0215833c`) and the
/// confused-turn choices 219 `0xDB`, 221 `0xDD`, 222 `0xDE`, 915 `0x393`, 916 `0x394`, 917
/// `0x395`, 918 `0x396` (`func_ov000_0215f67c`). Loaded into the skills map by `BattleSetup`.
pub(crate) const FLOW_ACTIONS: [u16; 11] =
    [0x1F7, 900, 901, 938, 219, 221, 222, 915, 918, 916, 917];

impl Battle {
    /// A battle of `setup` against `party` (one to four members), the battle's generator seeded
    /// with `seed`.
    ///
    /// # Errors
    /// [`SetupError::Shape`] for a party of none or of more than four.
    pub fn new(
        setup: BattleSetup,
        party: Vec<PartyMember>,
        surprise: Surprise,
        seed: u64,
    ) -> Result<Self, SetupError> {
        if party.is_empty() || party.len() > 4 {
            return Err(SetupError::Shape);
        }
        let n = setup.monsters.len();
        Ok(Self {
            rng: Random::new(seed),
            party_status: vec![Status::default(); party.len()],
            monster_status: vec![Status::default(); n],
            fled: vec![false; n],
            last_attackers: vec![[None; 2]; n],
            party,
            monsters: setup.monsters,
            skills: setup.skills,
            set_battle: setup.set_battle,
            surprise,
            round: 0,
            flee_attempts: 0,
            once_used: [0; MAX_GROUPS],
            way_counts: vec![0; n],
            extras_called: vec![false; n],
            combo: Combo::default(),
            kills: Vec::new(),
            experience: 0,
            gold: 0,
            passes: [0; PARTY_MAX],
            result: None,
        })
    }

    /// The party.
    pub fn party(&self) -> &[PartyMember] {
        &self.party
    }

    /// The monsters, group by group.
    pub fn monsters(&self) -> &[Monster] {
        &self.monsters
    }

    /// The number of rounds played.
    pub fn round_number(&self) -> u32 {
        self.round
    }

    /// The battle's counter for each party slot, in party order
    /// (`PartyMember_GetBattleCounter`, `0x02053e0c`): the second factor
    /// `func_ov023_021f4098` weighs each member's experience share by
    /// ([`Share::rounds`](crate::party::Share::rounds)).
    ///
    /// The original adds one to it for **every** member the battle holds
    /// (`PartyMember_AddBattleCounter`, `0x02053de0`, whose only call site is
    /// `ov_026::021dacb0`, the block that closes the command entry of one round), so every member
    /// present from the start carries the same count, the dead included, and the counter cancels
    /// in the share. Only a member that joins the battle late, or whose `live + 0xA8` bit 0 holds
    /// the counter, carries fewer; neither is modelled here, so the count is the rounds played.
    pub fn passes(&self) -> [u32; PARTY_MAX] {
        self.passes
    }

    /// How the battle ended, `None` while it goes on.
    pub fn result(&self) -> Option<BattleResult> {
        self.result
    }

    /// The battle generator's state (for chaining and for tests).
    pub fn generator_state(&self) -> u64 {
        self.rng.state()
    }

    /// Whether `who` is out of the fight: the original's two filter bits, `func_02010088`
    /// (the live record's `+0x14` bit 0) and `func_ov000_02153c0c` (`+0x18` bit 0x2000,
    /// `ov_000.c:285`). Both are written by the game's end-of-fight paths: `func_02088f68`
    /// sets `+0x14 = 0` and `+0x18 = 0x2000` for a death or a flight (`ov_024.c:1738`, `5587`,
    /// `5887`), `func_02088e80` sets `+0x14 = 1` and clears `+0x18` when a fallen monster is
    /// removed and paid for (`ov_000.c:4930`, `func_ov000_02155184` next). The port keeps one
    /// state per case — HP 0 for both end-of-fight paths, and [`Battle::has_fled`] for the
    /// flight one — so a fled monster is gone even where a caller restored its HP.
    pub fn gone(&self, who: Who) -> bool {
        match who {
            Who::Party(i) => self.party[i].fighter.hp <= 0,
            Who::Monster(i) => self.monsters[i].fighter.hp <= 0 || self.fled[i],
        }
    }

    /// Whether `who` is standing: not [`Battle::gone`]. A target list, a re-pick and the round's
    /// actor test all read this (`func_ov000_0215e9fc`/`0215eb1c` with `param_4` bit 0,
    /// `func_ov000_02153aa4`, `func_ov024_021eb5d0`'s loop head).
    pub fn alive(&self, who: Who) -> bool {
        !self.gone(who)
    }

    pub(super) fn party_standing(&self) -> Vec<usize> {
        (0..self.party.len())
            .filter(|&i| self.alive(Who::Party(i)))
            .collect()
    }

    pub(super) fn monsters_standing(&self) -> Vec<usize> {
        (0..self.monsters.len())
            .filter(|&i| self.alive(Who::Monster(i)))
            .collect()
    }

    fn fighter(&self, who: Who) -> &Fighter {
        match who {
            Who::Party(i) => &self.party[i].fighter,
            Who::Monster(i) => &self.monsters[i].fighter,
        }
    }

    /// The status of `who`.
    pub fn status(&self, who: Who) -> &Status {
        match who {
            Who::Party(i) => &self.party_status[i],
            Who::Monster(i) => &self.monster_status[i],
        }
    }

    fn status_mut(&mut self, who: Who) -> &mut Status {
        match who {
            Who::Party(i) => &mut self.party_status[i],
            Who::Monster(i) => &mut self.monster_status[i],
        }
    }

    /// Whether `who` left the battle through the monsters' flight.
    pub fn has_fled(&self, who: Who) -> bool {
        match who {
            Who::Party(_) => false,
            Who::Monster(i) => self.fled[i],
        }
    }

    /// The numbers the resolver reads for `who`: its base numbers with the defence and agility
    /// levels applied and `RoundUp`-ed (`UpdateCombatantDefence`, `…Agility`), its guard level
    /// and its dazzle. The attack level is **not** applied here: `GetAttackBaseDamage` reads it
    /// only for an action carrying `+0x10` bit 9, which [`Battle::resolve`] handles.
    fn fighter_snapshot(&self, who: Who) -> Fighter {
        let mut fighter = self.fighter(who).clone();
        let status = self.status(who);
        // `+0x21` is the stance/category byte; only values below 4 are guard levels
        // (`CalculateFinalDamage` tests `if guard < 4`).
        fighter.guard_level = if status.guard < 4 { status.guard } else { 0 };
        fighter.dazzled = status.dazzle_count > 0;
        fighter.tension_level = status.tension_level;
        fighter.asleep = status.asleep();
        fighter.confused = status.confused();
        if status.defence_level != 0 {
            fighter.defence =
                super::damage::round_up(fighter.defence as f32 * status.defence_multiplier());
        }
        if status.agility_level != 0 {
            fighter.agility =
                super::damage::round_up(fighter.agility as f32 * status.agility_multiplier());
        }
        fighter
    }

    fn fighter_mut(&mut self, who: Who) -> &mut Fighter {
        match who {
            Who::Party(i) => &mut self.party[i].fighter,
            Who::Monster(i) => &mut self.monsters[i].fighter,
        }
    }

    /// Plays one round: `commands` holds one command per party slot ([`Command::Skip`] for a
    /// member who is down), `world` is the world's generator (the flight draws from it).
    ///
    /// # Errors
    /// [`BattleError`]; the battle is left exactly as it was.
    pub fn round(
        &mut self,
        commands: &[Command],
        world: &mut Random,
    ) -> Result<RoundReport, BattleError> {
        if self.result.is_some() {
            return Err(BattleError::Over);
        }
        if commands.len() != self.party.len() {
            return Err(BattleError::Invalid("one command per party slot"));
        }
        for (i, command) in commands.iter().enumerate() {
            let standing = self.alive(Who::Party(i));
            match command {
                Command::Skip if standing => {
                    return Err(BattleError::Invalid(
                        "a standing member must give a command",
                    ));
                }
                Command::Skip => {}
                _ if !standing => {
                    return Err(BattleError::Invalid("a fallen member can only be skipped"));
                }
                Command::Defend => {}
                Command::Tactic(_) => {}
                Command::Act { skill, .. } | Command::Item { skill, .. } => {
                    let cost = skill.action.as_ref().map_or(0, |a| i32::from(a.mp_cost));
                    if cost < 255 && self.party[i].fighter.mp < cost {
                        return Err(BattleError::Invalid("not enough MP"));
                    }
                }
                Command::Flee => {}
            }
        }
        let mut attempt = self.clone();
        let mut world_attempt = world.clone();
        let report = attempt.play_round(commands, &mut world_attempt)?;
        *self = attempt;
        *world = world_attempt;
        Ok(report)
    }

    fn play_round(
        &mut self,
        commands: &[Command],
        world: &mut Random,
    ) -> Result<RoundReport, BattleError> {
        let mut report = RoundReport {
            round: self.round,
            events: Vec::new(),
        };

        // The battle's counter (`PartyMember_AddBattleCounter`, `0x02053de0`): the block at
        // `ov_026::021dacb0` that closes the command entry of one round gives every member the
        // battle holds one increment, dead or standing (the call site tests the slot's presence
        // in the battle's mask, not its HP). A round the party gets away from still closes a
        // command entry, so it counts here too.
        for counter in self.passes.iter_mut().take(self.party.len()) {
            *counter += 1;
        }

        // 1. Flight, at the command phase.
        let fleeing: Vec<usize> = commands
            .iter()
            .enumerate()
            .filter(|(_, c)| matches!(c, Command::Flee))
            .map(|(i, _)| i)
            .collect();
        let mut failed_flee = Vec::new();
        if !fleeing.is_empty() {
            if self.set_battle {
                return Err(BattleError::FleeForbidden);
            }
            let (success, percent) = self.try_flee(world, &fleeing);
            report.events.push(Event::Flee { success, percent });
            if success {
                self.result = Some(BattleResult::Fled);
                report.events.push(Event::End(BattleResult::Fled));
                self.round += 1;
                return Ok(report);
            }
            // [hypothesis]: a failed flight costs the fleeing members their turn and the round
            // goes on (the original shows the failure in the flight state, `ov_026::021d8ba0`
            // state 0xb, and what follows was not read).
            failed_flee = fleeing;
        }

        // 2. Initiative.
        let order = self.initiative();
        report.events.push(Event::Initiative(order.clone()));

        // 3. Commands, in the order of the round.
        let mut records = Vec::new();
        for &(who, _) in &order {
            match who {
                Who::Party(i) => {
                    let plan = match &commands[i] {
                        Command::Act { skill, target } => {
                            self.set_command_category(who, skill);
                            Plan::Party {
                                skill: skill.clone(),
                                target: *target,
                                item: false,
                            }
                        }
                        Command::Item { skill, target } => {
                            self.set_command_category(who, skill);
                            Plan::Party {
                                skill: skill.clone(),
                                target: *target,
                                item: true,
                            }
                        }
                        Command::Tactic(kit) => Plan::Tactic(kit.clone()),
                        Command::Defend => {
                            // `func_ov024_021e57c0`: Defend is a stance taken up as the round
                            // begins; its guard level lasts until the round's end. No turn
                            // record, so no draw ([hypothesis] for the absence of draws: the
                            // command code was not read).
                            self.status_mut(who).guard = 1;
                            report.events.push(Event::Defended(who));
                            Plan::Idle
                        }
                        _ => Plan::Idle,
                    };
                    if failed_flee.contains(&i) {
                        report.events.push(Event::Skipped(who));
                    }
                    records.push(Record { who, plan });
                }
                Who::Monster(j) => {
                    let (action, targets) = self.choose_way(j)?;
                    self.set_monster_category(who, action);
                    report.events.push(Event::Chose {
                        who,
                        action,
                        targets: targets.clone(),
                    });
                    records.push(Record {
                        who,
                        plan: Plan::Monster { action, targets },
                    });
                    for _ in 0..self.extra_actions(j)? {
                        let (action, targets) = self.choose_way(j)?;
                        self.set_monster_category(who, action);
                        report.events.push(Event::Chose {
                            who,
                            action,
                            targets: targets.clone(),
                        });
                        records.push(Record {
                            who,
                            plan: Plan::Monster { action, targets },
                        });
                    }
                }
            }
        }

        // 4. Turn classes.
        self.reorder(&mut records);

        // 5. Execution.
        for (turn, record) in records.iter().enumerate() {
            if self.result.is_some() {
                break;
            }
            if !self.alive(record.who) {
                report.events.push(Event::Skipped(record.who));
                continue;
            }
            // `func_ov000_0215833c`: the actor's turn-start status die, `NextRandomMax(100)`,
            // drawn whatever its state. A party member under a tactic draws its wants first
            // (`func_ov000_0215767c` runs `func_ov024_021f8f20` before this roll).
            let mut tactic_turn: Option<(Target, Skill)> = None;
            if let Plan::Tactic(kit) = &record.plan {
                let Who::Party(member) = record.who else {
                    unreachable!()
                };
                let choice = self.tactic_turn(member, kit)?;
                let skill = if choice.action == kit.attack.number {
                    kit.attack.clone()
                } else {
                    kit.spells
                        .iter()
                        .find(|s| s.number == choice.action)
                        .cloned()
                        .ok_or(BattleError::Invalid("the tactic chose an action it lacks"))?
                };
                report.events.push(Event::Chose {
                    who: record.who,
                    action: choice.action,
                    targets: vec![match choice.target {
                        Target::Party(a) => Who::Party(a),
                        Target::Monster(j) => Who::Monster(j),
                    }],
                });
                tactic_turn = Some((choice.target, skill));
            }
            let status_draw = self.rng.next_max(100) as f32 / 100.0;
            // `func_ov000_0215833c`: a paralysis, sleep or confusion whose second count runs
            // takes one off it; the chance by the decremented count against the turn-start draw
            // clears it and spends the turn on the status's own line (900/901/938).
            if let Some(number) = self.turn_start_status(record.who, status_draw) {
                let skill = self.skill(number)?;
                let targets = self.status_action_targets(record.who, &skill)?;
                self.resolve(record.who, &skill, targets, turn, &mut report, world)?;
                continue;
            }
            // `func_ov000_02155f9c`: paralysis, sleep and a lost turn take the turn away.
            if self.cannot_act(record.who) {
                let skill = self.skill(0x1F7)?;
                let targets = self.status_action_targets(record.who, &skill)?;
                self.resolve(record.who, &skill, targets, turn, &mut report, world)?;
                continue;
            }
            // `func_ov000_0215767c` -> `func_ov000_0215f67c`: a confused actor's action is drawn.
            if self.status(record.who).confused() {
                let number = self.confused_action(record.who);
                let skill = self.skill(number)?;
                let targets = self.status_action_targets(record.who, &skill)?;
                self.resolve(record.who, &skill, targets, turn, &mut report, world)?;
                continue;
            }
            let (skill, targets, item) = match &record.plan {
                Plan::Idle => continue,
                Plan::Party {
                    skill,
                    target,
                    item,
                } => (
                    skill.clone(),
                    self.party_targets(record.who, skill, *target)?,
                    *item,
                ),
                Plan::Tactic(_) => {
                    let (target, skill) = tactic_turn.expect("a tactic's turn was chosen above");
                    let targets = self.party_targets(record.who, &skill, target)?;
                    (skill, targets, false)
                }
                Plan::Monster { action, targets } => {
                    let Who::Monster(j) = record.who else {
                        unreachable!()
                    };
                    let skill = self.skill(*action)?;
                    let settled = self.monster_targets(j, &skill, targets)?;
                    (skill, settled, false)
                }
            };
            if item {
                report.events.push(Event::ItemUsed {
                    who: record.who,
                    action: skill.number,
                });
            }
            self.resolve(record.who, &skill, targets, turn, &mut report, world)?;
        }
        // `func_ov000_0215e6e8`: the round's end clears the guard level for everyone, then
        // `func_ov000_0215a23c` tolls envenomation and the end is checked.
        for status in self.party_status.iter_mut().chain(&mut self.monster_status) {
            status.guard = 0;
        }
        if self.result.is_none() {
            self.round_end_poison(&mut report);
        }
        self.round += 1;
        Ok(report)
    }

    /// `func_ov000_0215833c`: the turn-start status roll. The die was drawn before; the first
    /// active of paralysis (`+0x7f`), sleep (`+0x80`) and confusion (`+0x81`) whose second count
    /// runs takes one off, and clears the status (and returns the action number of its line, 900,
    /// 901 or 938, which spends the turn) where the chance by the decremented count is above the
    /// draw. Paralysis and confusion read `0x02182ad4`, sleep reads `0x02182bd4`.
    fn turn_start_status(&mut self, who: Who, draw: f32) -> Option<u16> {
        let mut status = *self.status(who);
        if status.paralysed() {
            if status.paralysis_second > 0 {
                status.paralysis_second -= 1;
                if wear_off_chance(WEAR_OFF_CHANCE, status.paralysis_second) > draw {
                    status.clear_paralysis();
                    *self.status_mut(who) = status;
                    return Some(900);
                }
            }
            *self.status_mut(who) = status;
        } else if status.asleep() {
            if status.sleep_second > 0 {
                status.sleep_second -= 1;
                if wear_off_chance(DAZZLE_WEAR_OFF_CHANCE, status.sleep_second) > draw {
                    status.clear_sleep();
                    *self.status_mut(who) = status;
                    return Some(901);
                }
            }
            *self.status_mut(who) = status;
        } else if status.confused() {
            if status.confusion_second > 0 {
                status.confusion_second -= 1;
                if wear_off_chance(WEAR_OFF_CHANCE, status.confusion_second) > draw {
                    status.clear_confusion();
                    *self.status_mut(who) = status;
                    return Some(938);
                }
            }
            *self.status_mut(who) = status;
        }
        None
    }

    /// `func_ov000_02155f9c` with its third argument 0: dead/gone, paralysis, sleep and a lost
    /// turn take the actor's action away (the command becomes `0x1F7`, 503). Confusion is not
    /// here; it picks the action in [`Battle::confused_action`].
    fn cannot_act(&self, who: Who) -> bool {
        let status = self.status(who);
        status.paralysed() || status.asleep() || status.losing_turn()
    }

    /// `func_ov000_0215f67c`: a confused actor's action. One `NextRandomMax(2)`; when it is 0
    /// and at least two of the actor's side stand, action 219 `0xDB` (an Attack at another
    /// standing ally). Otherwise one draw among 221/915/222/918 (`+0xDD`, `0x393`, `0xDE`,
    /// `0x396`) for the party, or 221/915/222/916 (`0x394`) plus 917 (`0x395`, Flee) for a
    /// monster where the battle allows flight (`!set_battle`, `func_020a3694`).
    fn confused_action(&mut self, who: Who) -> u16 {
        let first = self.rng.next_max(2);
        let party = matches!(who, Who::Party(_));
        let standing = if party {
            self.party_standing().len()
        } else {
            self.monsters_standing().len()
        };
        if first == 0 && standing >= 2 {
            return 0xDB;
        }
        let choices: &[u16] = if party {
            &[0xDD, 0x393, 0xDE, 0x396]
        } else if self.set_battle {
            &[0xDD, 0x393, 0xDE, 0x394]
        } else {
            &[0xDD, 0x393, 0xDE, 0x394, 0x395]
        };
        let index = self.rng.next_max(choices.len() as i32) as usize;
        choices.get(index).copied().unwrap_or(0xDD)
    }

    /// The targets of an internal or confused action (503, the wear-off lines, the confused
    /// choices): the normal targeting of its side, with the confused party's pick of
    /// `func_ov000_02153f98` in [`Battle::party_targets`] and the monster's `0215d78` in
    /// [`Battle::monster_targets`]'s default pick.
    fn status_action_targets(&mut self, who: Who, skill: &Skill) -> Result<Vec<Who>, BattleError> {
        match who {
            Who::Party(i) => self.party_targets(who, skill, Target::Party(i)),
            Who::Monster(j) => Ok(self.monster_targets(j, skill, &[])?),
        }
    }

    /// `func_ov000_0215a23c`'s toll at the round's end: every standing combatant with
    /// envenomation loses `max_hp >> 4`, held to 1..=999 (`iRam0215a888` = 999), and the battle's
    /// end is checked again. Plain poison has no toll in the battle code.
    fn round_end_poison(&mut self, report: &mut RoundReport) {
        for i in 0..self.party.len() {
            if self.alive(Who::Party(i)) && self.status(Who::Party(i)).poison == Poison::Envenomated
            {
                let toll = (self.party[i].fighter.max_hp >> 4).clamp(1, 999);
                let hp = &mut self.party[i].fighter.hp;
                *hp = (*hp - toll).max(0);
            }
        }
        let mut killed = Vec::new();
        for j in 0..self.monsters.len() {
            if self.alive(Who::Monster(j))
                && self.status(Who::Monster(j)).poison == Poison::Envenomated
            {
                let toll = (self.monsters[j].fighter.max_hp >> 4).clamp(1, 999);
                let hp = &mut self.monsters[j].fighter.hp;
                let before = *hp;
                *hp = (*hp - toll).max(0);
                if before > 0 && *hp <= 0 {
                    killed.push(j);
                }
            }
        }
        for j in killed {
            self.register_kill(j);
        }
        if self.party_standing().is_empty() {
            self.result = Some(BattleResult::Lost);
            report.events.push(Event::End(BattleResult::Lost));
        } else if self.monsters_standing().is_empty() {
            self.result = Some(BattleResult::Won);
            report.events.push(Event::End(BattleResult::Won));
        }
    }

    /// `func_ov000_0215f7a8`: whether the members in `fleeing` get away, and the percentage the
    /// world's draw was held under. Steps in the code's order: species 38–40 refuse flight, the
    /// surprise round, no monster left to act, the party at least three times as strong, then a
    /// percentage.
    fn try_flee(&mut self, world: &mut Random, fleeing: &[usize]) -> (bool, Option<i32>) {
        // `func_ov000_0215f7a8` enumerates the battle's groups (`func_ov000_0215ed34`, the species
        // word at `+0x81b4` stride 0x18) and returns "no" on `species - 0x26 < 3`: cannibox, mimic
        // and Pandora's box refuse flight before the surprise round and before any draw.
        if self
            .monsters
            .iter()
            .any(|m| NO_FLIGHT_SPECIES.contains(&m.number))
        {
            return (false, None);
        }
        if self.round == 0 && self.surprise == Surprise::Party {
            return (true, None);
        }
        let monsters = self.monsters_standing();
        if monsters.is_empty() {
            return (true, None);
        }
        let strength = |f: &Fighter| (f.attack + f.defence) & 0xffff;
        let monster_sum: i32 = monsters
            .iter()
            .map(|&j| strength(&self.monsters[j].fighter))
            .sum();
        let monster_mean = monster_sum / monsters.len() as i32;
        let party = self.party_standing();
        let party_sum: i32 = party
            .iter()
            .map(|&i| strength(&self.party[i].fighter))
            .sum();
        let party_mean = party_sum / party.len() as i32;
        if party_mean >= monster_mean * 3 {
            return (true, None);
        }
        let mut percent = 0;
        for &i in fleeing {
            let deftness = self.party[i].fighter.deftness & 0x3ff;
            percent = percent.max((deftness as f32 * 0.05f32) as i32 + 10);
        }
        let floor = FLEE_FLOOR[self.flee_attempts.min(FLEE_FLOOR.len() - 1)];
        percent = percent.max(floor);
        self.flee_attempts += 1;
        (world.next_max(100) < percent, Some(percent))
    }

    /// Initiative (`ProcessCombatTurn`, `ov_000::0215d63c`): the party then the monsters, each
    /// standing combatant scored `agility × NextRandomFloatBetween(0.51, 1.0)`, sorted highest
    /// first. In the first round a surprise leaves some out **without a draw**: the party sits
    /// out when the monsters have the jump and every monster after the first then rolls
    /// `NextRandomMax(100)` and sits out above 66; the monsters sit out when the party has it.
    /// Ties are broken by order **[hypothesis]**: the game's quicksort (`func_020749ac`) is not
    /// stable, but a tie needs two equal products of 32-bit draws.
    fn initiative(&mut self) -> Vec<(Who, f32)> {
        let everyone = self
            .party_standing()
            .into_iter()
            .map(Who::Party)
            .chain(self.monsters_standing().into_iter().map(Who::Monster));
        let everyone: Vec<Who> = everyone.collect();
        let mut scored: Vec<(Who, f32)> = Vec::new();
        for who in everyone {
            if self.round == 0 {
                let party = matches!(who, Who::Party(_));
                match self.surprise {
                    Surprise::Monsters => {
                        if party || (!scored.is_empty() && self.rng.next_max(100) > SURPRISE_ROLL) {
                            continue;
                        }
                    }
                    Surprise::Party if !party => continue,
                    _ => {}
                }
            }
            let agility = self.fighter_snapshot(who).agility.clamp(0, 999) as f32;
            let draw = self.rng.next_float_between(0.51, 1.0);
            scored.push((who, agility * draw));
        }
        scored.sort_by(|a, b| b.1.total_cmp(&a.1));
        scored
    }

    /// `func_ov000_0215f57c`: a monster's extra actions this round. It always draws
    /// `NextRandomMax(2)`; the class (`+0x10` bits 8–10) indexes `[0, coin, 1, 2, b, …]`
    /// (the bytes `0, 0, 1, 2` are the ROM's, EU `0x02182a6c`; `b` is the flag the function sets
    /// on its first call).
    fn extra_actions(&mut self, j: usize) -> Result<usize, Unsupported> {
        let coin = self.rng.next_max(2);
        let called = std::mem::replace(&mut self.extras_called[j], true);
        let table = [
            0,
            u8::from(coin != 0),
            1,
            2,
            u8::from(called),
            if called { 2 } else { 0 },
            u8::from(!called),
            if called { 0 } else { 2 },
        ];
        Ok(usize::from(
            table[usize::from(self.monsters[j].extra_class & 7)],
        ))
    }

    /// `func_ov000_0215f1ac`: a party member's action with `+0x10` bit 19 and a weapon that
    /// grants it goes to the front; then the classes 10, 5 and 1 each move to the front in that
    /// order (so 1 leads), each pass keeping the order inside the class; class 32 goes to the
    /// back, in order.
    fn reorder(&self, records: &mut Vec<Record>) {
        let class = |r: &Record| match &r.plan {
            Plan::Party { skill, .. } => skill.turn_class,
            Plan::Monster { action, .. } => self.skills.get(action).map_or(0, |s| s.turn_class),
            Plan::Idle => 0,
            Plan::Tactic(_) => 0,
        };
        let first = |r: &Record| match (&r.plan, r.who) {
            (Plan::Party { skill, .. }, Who::Party(i)) => {
                skill.acts_first && self.party[i].weapon_acts_first
            }
            _ => false,
        };
        let to_front = |records: &mut Vec<Record>, keep: &dyn Fn(&Record) -> bool| {
            let (mut front, rest): (Vec<Record>, Vec<Record>) =
                records.drain(..).partition(|r| keep(r));
            front.extend(rest);
            *records = front;
        };
        to_front(records, &first);
        for c in [10u8, 5, 1] {
            to_front(records, &|r| class(r) == c);
        }
        let (back, mut rest): (Vec<Record>, Vec<Record>) =
            records.drain(..).partition(|r| class(r) == 32);
        rest.extend(back);
        *records = rest;
    }

    /// A party command's targets at the moment it resolves (`func_ov000_021540fc`): by the
    /// action's side and reach, one chosen target (re-chosen when it has fallen: another group if
    /// its group is empty, then a member of the group), a group, everyone, or the actor; then the
    /// draws of [`Battle::hit_draws`]. A reach-5 action (`Reach::Attack`, the plain Attack) takes
    /// the worn weapon's reach instead (`0x021541a0`–`0x021541cc`): one target with no group
    /// weapon, the chosen monster's group with bit 0, every monster with bit 1.
    fn party_targets(
        &mut self,
        who: Who,
        skill: &Skill,
        target: Target,
    ) -> Result<Vec<Who>, BattleError> {
        let Who::Party(actor) = who else {
            unreachable!()
        };
        // `func_ov000_021540fc` -> `func_ov000_02153f98`: a confused party actor ignores the
        // chosen target. Reach 2 picks a standing party member by `NextRandomMax`; reach 8 one
        // other than the actor (the actor itself when alone); every other reach is the actor.
        if self.status(who).confused() {
            let targets: Vec<Who> = match skill.reach {
                2 => {
                    let standing = self.party_standing();
                    let k = self.rng.next_max(standing.len() as i32) as usize;
                    standing
                        .get(k)
                        .copied()
                        .map(Who::Party)
                        .into_iter()
                        .collect()
                }
                8 => {
                    let others: Vec<usize> = self
                        .party_standing()
                        .into_iter()
                        .filter(|&i| i != actor)
                        .collect();
                    if others.is_empty() {
                        vec![who]
                    } else {
                        let k = self.rng.next_max(others.len() as i32) as usize;
                        others.get(k).copied().map(Who::Party).into_iter().collect()
                    }
                }
                _ => vec![who],
            };
            self.hit_draws(skill.hit_code)?;
            return Ok(targets);
        }
        let fighter = &self.party[actor].fighter;
        let reach = match (skill.reach, fighter.weapon_reach) {
            (5, WeaponReach::All) => 3,
            (5, WeaponReach::Group) => 4,
            _ => skill.reach,
        };
        let targets: Vec<Who> = match (skill.aims, reach) {
            (_, 1) => vec![who],
            (1, 2 | 5) => {
                let Target::Monster(chosen) = target else {
                    return Err(BattleError::Invalid("an attack aims at a monster"));
                };
                vec![Who::Monster(self.rechoose_monster(chosen))]
            }
            (1, 4) => {
                let Target::Monster(chosen) = target else {
                    return Err(BattleError::Invalid("an attack aims at a monster"));
                };
                let group = self.rechoose_group(self.monsters[chosen].group);
                self.monsters_standing()
                    .into_iter()
                    .filter(|&j| self.monsters[j].group == group)
                    .take(TARGET_LIST_MAX)
                    .map(Who::Monster)
                    .collect()
            }
            (1, 3) => self
                .monsters_standing()
                .into_iter()
                .take(TARGET_LIST_MAX)
                .map(Who::Monster)
                .collect(),
            (2, 2 | 7 | 8) => {
                let Target::Party(chosen) = target else {
                    return Err(BattleError::Invalid("a heal aims at a party member"));
                };
                // `func_ov000_02153cc0`: a fallen target becomes the actor.
                vec![if self.alive(Who::Party(chosen)) {
                    Who::Party(chosen)
                } else {
                    who
                }]
            }
            (2, 3 | 4) => self.party_standing().into_iter().map(Who::Party).collect(),
            (_, reach) => return Err(Unsupported::PartyReach(reach).into()),
        };
        self.hit_draws(skill.hit_code)?;
        Ok(targets)
    }

    /// `func_ov000_02153aa4` (EU same): a chosen monster that has fallen is replaced. When its
    /// group has none standing a group that has one is drawn by `NextRandomMax`; then a standing
    /// member of the group is drawn by `NextRandomMax`.
    fn rechoose_monster(&mut self, chosen: usize) -> usize {
        if self.alive(Who::Monster(chosen)) {
            return chosen;
        }
        let group = self.rechoose_group_if_empty(self.monsters[chosen].group);
        let members: Vec<usize> = self
            .monsters_standing()
            .into_iter()
            .filter(|&j| self.monsters[j].group == group)
            .collect();
        let k = self.rng.next_max(members.len() as i32) as usize;
        members.get(k).copied().unwrap_or(chosen)
    }

    /// `func_ov000_02153c24`: a group with none standing is replaced by a drawn one that has.
    fn rechoose_group(&mut self, group: usize) -> usize {
        self.rechoose_group_if_empty(group)
    }

    fn rechoose_group_if_empty(&mut self, group: usize) -> usize {
        let standing = |b: &Self, g: usize| {
            b.monsters_standing()
                .iter()
                .any(|&j| b.monsters[j].group == g)
        };
        if standing(self, group) {
            return group;
        }
        let groups: Vec<usize> = (0..MAX_GROUPS).filter(|&g| standing(self, g)).collect();
        let k = self.rng.next_max(groups.len() as i32) as usize;
        groups.get(k).copied().unwrap_or(group)
    }

    /// `func_ov000_021537b8` (`0x02182e24`): an action carrying `+0x10` bit 28 writes its
    /// command category to the actor's `+0x21` at command entry.
    fn set_command_category(&mut self, who: Who, skill: &Skill) {
        if let Ok(action) = &skill.action
            && let Some(category) = action.command_category()
        {
            self.status_mut(who).guard = category;
        }
    }

    fn set_monster_category(&mut self, who: Who, number: u16) {
        let category = self
            .skills
            .get(&number)
            .and_then(|skill| skill.action.as_ref().ok())
            .and_then(|action| action.command_category());
        if let Some(category) = category {
            self.status_mut(who).guard = category;
        }
    }

    /// Whether one pass of this action can reach `func_ov024_021e9f68`'s redirect body for any
    /// target: the reflect trait (spells only), or a physical blow against a target that is not
    /// gone and cannot act (`func_ov000_02155f9c`) and whose `+0x21` holds a counter category
    /// (4, 5, 9) or, for a party target, whose armor carries the passive counter (`+0x18` bit
    /// 18). Bounce and Reverse Cycle would also arm the head, but their kinds 31 and 32 are
    /// refused, so no action carries them. The lone-target limit of the redirect caller is left
    /// to the per-target path below; action 0x61 keeps the plain resolver (its second pass).
    fn may_redirect(&self, who: Who, action: &super::model::Action, targets: &[Who]) -> bool {
        if action.number == 0x61 {
            return false;
        }
        let physical = action.physical_blow;
        let reflect_candidate = action.spell_flag && action.aims_at_opponents;
        if !physical && !reflect_candidate {
            return false;
        }
        let action_one_excluded = action.number == 1
            && matches!(who, Who::Party(i) if self.party[i].fighter.weapon_reach != WeaponReach::One);
        for &target in targets {
            if self.gone(target) {
                continue;
            }
            if reflect_candidate
                && target != who
                && let Who::Party(i) = target
                && self.party[i].fighter.reflect_trait
            {
                return true;
            }
            if !physical || action_one_excluded || self.cannot_act(target) {
                continue;
            }
            if matches!(self.status(target).guard, 4 | 5 | 9) {
                return true;
            }
            if let Who::Party(i) = target
                && self.party[i].fighter.counter_panel
            {
                return true;
            }
        }
        false
    }

    fn action_by_number(&self, number: u16) -> Option<super::model::Action> {
        self.skills
            .get(&number)
            .and_then(|skill| skill.action.as_ref().ok())
            .cloned()
    }

    /// The target list of a side for category 5 and action 329 (`func_ov000_0215e9fc`).
    fn standing_side(&self, party: bool) -> Vec<Who> {
        if party {
            self.party_standing().into_iter().map(Who::Party).collect()
        } else {
            self.monsters_standing()
                .into_iter()
                .map(Who::Monster)
                .collect()
        }
    }

    /// `func_ov024_021e9f68`: decide for one target pass whether the acting or target unit is
    /// swapped. The head checks the target is alive (`func_ov024_021e7ba8`'s `+0x18` bit 11 is
    /// always clear: no modelled status or action sets it), the reflect trait (a spell aimed at
    /// opponents, target not the actor, `NextRandomMax(4) == 0`), and the two status gates of
    /// Bounce and Reverse Cycle whose kinds are refused. A physical blow then runs
    /// `func_ov000_02155f9c`, the `+0x21` category switch and the passive counter fallback.
    #[allow(clippy::too_many_arguments)]
    fn redirect_target(
        &mut self,
        state: &mut RedirectState,
        rng: &mut Random,
        actor: Who,
        target: Who,
        action: &super::model::Action,
        action_one: Option<&super::model::Action>,
    ) -> Result<Redirected, Unsupported> {
        let plain = |actor, target, action: &super::model::Action| Redirected {
            actor,
            target,
            action: action.clone(),
            returned_one: false,
            redirected: false,
            reflected: false,
            tension_allowed: true,
        };
        if self.gone(target) {
            return Ok(plain(actor, target, action));
        }
        if action.spell_flag
            && action.aims_at_opponents
            && actor != target
            && let Who::Party(i) = target
            && self.party[i].fighter.reflect_trait
            && rng.next_max(4) == 0
        {
            return Ok(Redirected {
                actor: target,
                target: actor,
                action: action.clone(),
                returned_one: false,
                redirected: false,
                reflected: true,
                tension_allowed: false,
            });
        }
        if !action.physical_blow {
            return Ok(plain(actor, target, action));
        }
        let excluded = action.number == 1
            && matches!(actor, Who::Party(i) if self.party[i].fighter.weapon_reach != WeaponReach::One);
        if excluded || self.cannot_act(target) {
            return Ok(plain(actor, target, action));
        }
        let swap_to_action_one = |action_one: Option<&super::model::Action>| {
            action_one.cloned().ok_or(Unsupported::ActionNumber(1))
        };
        match self.status(target).guard {
            4 => {
                let (party, index) = match target {
                    Who::Party(i) => (true, i),
                    Who::Monster(j) => (false, j),
                };
                if party {
                    state.party_state[index] = 1;
                } else {
                    state.monster_state[index] = 1;
                }
                Ok(Redirected {
                    actor: target,
                    target: actor,
                    action: swap_to_action_one(action_one)?,
                    returned_one: true,
                    redirected: false,
                    reflected: false,
                    tension_allowed: false,
                })
            }
            5 => {
                let (party, index) = match target {
                    Who::Party(i) => (true, i),
                    Who::Monster(j) => (false, j),
                };
                let cached = if party {
                    state.party_target[index]
                } else {
                    state.monster_target[index]
                };
                let picked = match cached {
                    Some(who) => who,
                    None => {
                        // Back Atcha lists the target's opponents (`021e9bd4`): the party
                        // target lists monsters, a monster target lists party slots.
                        let list = self.standing_side(!party);
                        if list.is_empty() {
                            return Ok(plain(actor, target, action));
                        }
                        let r = rng.next_max(list.len() as i32) as usize;
                        let who = list[r];
                        if party {
                            state.party_target[index] = Some(who);
                        } else {
                            state.monster_target[index] = Some(who);
                        }
                        who
                    }
                };
                Ok(Redirected {
                    actor: target,
                    target: picked,
                    action: action.clone(),
                    returned_one: false,
                    redirected: true,
                    reflected: false,
                    tension_allowed: false,
                })
            }
            9 => {
                let (party, index) = match target {
                    Who::Party(i) => (true, i),
                    Who::Monster(j) => (false, j),
                };
                let cached = if party {
                    state.party_target[index]
                } else {
                    state.monster_target[index]
                };
                let picked = match cached {
                    Some(who) => who,
                    None => {
                        // Action 329 (`021e9c64`): a die of five; below 2 lists the
                        // target's own side (`0215e9fc` party slots for a party target,
                        // `0215eb1c` monsters for a monster target), otherwise the other
                        // side; the target itself is not excluded.
                        let draw = rng.next_max(5);
                        let list_party = if draw < 2 { party } else { !party };
                        let list = self.standing_side(list_party);
                        if list.is_empty() {
                            return Ok(plain(actor, target, action));
                        }
                        let r = rng.next_max(list.len() as i32) as usize;
                        let who = list[r];
                        if party {
                            state.party_target[index] = Some(who);
                        } else {
                            state.monster_target[index] = Some(who);
                        }
                        who
                    }
                };
                if picked == target {
                    // Event 10 (`021e9cb4`): the target stays the target; the caller's
                    // `+0x76` is left untouched, so tension still applies.
                    return Ok(plain(actor, target, action));
                }
                Ok(Redirected {
                    actor: target,
                    target: picked,
                    action: action.clone(),
                    returned_one: false,
                    redirected: true,
                    reflected: false,
                    tension_allowed: false,
                })
            }
            _ => {
                let Who::Party(slot) = target else {
                    return Ok(plain(actor, target, action));
                };
                match state.party_state[slot] {
                    0 => {
                        let success = if self.party[slot].fighter.counter_panel {
                            let vocation = self.party[slot].fighter.vocation as usize;
                            let chance = COUNTER_CHANCE.get(vocation).copied().unwrap_or(0);
                            rng.next_max(i32::from(chance)) == 1
                        } else {
                            false
                        };
                        if !success {
                            state.party_state[slot] = 2;
                            return Ok(plain(actor, target, action));
                        }
                        state.party_state[slot] = 1;
                        Ok(Redirected {
                            actor: target,
                            target: actor,
                            action: swap_to_action_one(action_one)?,
                            returned_one: true,
                            redirected: false,
                            reflected: false,
                            tension_allowed: false,
                        })
                    }
                    1 => Ok(Redirected {
                        actor: target,
                        target: actor,
                        action: swap_to_action_one(action_one)?,
                        returned_one: true,
                        redirected: false,
                        reflected: false,
                        tension_allowed: false,
                    }),
                    _ => Ok(plain(actor, target, action)),
                }
            }
        }
    }

    /// The redirected resolution path of `func_ov024_021eb5d0` (`0x021ebf28`–`0x021ec018`):
    /// every target draws its die of 100, goes through [`Self::redirect_target`], and settles
    /// its own pass with the acting action or action 1. The original's extra critical draws
    /// before the redirected pass and the combo reset on a counter/Back Atcha/action-329
    /// redirect are reproduced. Bounce, Reverse Cycle, Whipping Boy, Selflessness, Forbearance,
    /// action 0x70/0x48 random targets and action 0x61's double pass remain refused or plain.
    #[allow(clippy::too_many_arguments)]
    fn resolve_redirected(
        &mut self,
        who: Who,
        skill: &Skill,
        action: &super::model::Action,
        targets: &[Who],
        turn: usize,
        report: &mut RoundReport,
        world: &mut Random,
        rng: &mut Random,
    ) -> Result<(), BattleError> {
        if action.chains_combo && targets.len() > 1 {
            return Err(Unsupported::ComboMultiTarget.into());
        }
        let actor_orig = self.fighter_snapshot(who);
        let pre_shared = action
            .critical_is_shared()
            .then(|| roll_critical_draw(rng, &actor_orig, action));
        let action_one = self.action_by_number(1);
        let mut state = RedirectState::new(self.monsters.len());
        let mut outcomes = Vec::with_capacity(targets.len());
        let mut tension_spent = false;
        for &original in targets {
            // The target-pass die of 100 (`0x021ebf28`) is drawn first, even for a gone
            // target; the settlement then starts one draw in.
            rng.next_max(100);
            if self.gone(original) {
                let hp = self.fighter(original).hp;
                outcomes.push((
                    original,
                    TargetOutcome {
                        landed: false,
                        dodged: false,
                        blocked: false,
                        critical: false,
                        amount: 0,
                        mp_damage: 0,
                        fled: false,
                        hp_before: hp,
                        hp_after: hp,
                    },
                ));
                continue;
            }
            let red = self
                .redirect_target(&mut state, rng, who, original, action, action_one.as_ref())
                .map_err(BattleError::from)?;
            let actual_actor = red.actor;
            let actual_target = red.target;
            let actual_action = &red.action;
            if self.gone(actual_target) {
                let hp = self.fighter(original).hp;
                outcomes.push((
                    original,
                    TargetOutcome {
                        landed: false,
                        dodged: false,
                        blocked: false,
                        critical: false,
                        amount: 0,
                        mp_damage: 0,
                        fled: false,
                        hp_before: hp,
                        hp_after: hp,
                    },
                ));
                continue;
            }
            let switched = red.returned_one || red.redirected || red.reflected;
            if switched {
                // `bVar3 = !(action.critical_is_shared() || party action 1 with a weapon
                // whose reach is not 1)`: the redirected pass rolls the new actor's critical
                // again; actions 0x70 and 0x48 draw their random-target die of two instead.
                let excluded_shared = actual_action.critical_is_shared()
                    || (actual_action.number == 1
                        && matches!(who, Who::Party(i) if self.party[i].fighter.weapon_reach != WeaponReach::One));
                if !excluded_shared {
                    if matches!(actual_action.number, 0x70 | 0x48) {
                        rng.next_max(2);
                    } else {
                        roll_critical_draw(rng, &actor_orig, action);
                    }
                }
            }
            let shared_override = if switched { None } else { pre_shared.map(Some) };
            let combo_count = if red.returned_one || red.redirected {
                // `func_ov000_0215cd80` resets the combo counter before the redirected
                // resolution: the target is kept, the count goes to 0.
                self.combo = Combo {
                    target: self.combo.target,
                    ..Combo::default()
                };
                0
            } else {
                self.step_combo(
                    actual_actor,
                    actual_action,
                    std::slice::from_ref(&actual_target),
                    turn,
                )?
            };
            let actor = self.fighter_snapshot(actual_actor);
            let victim = self.fighter_snapshot(actual_target);
            let amount_attack = actual_action.attack_buff_applies.then(|| {
                buffed_attack(
                    actor.attack,
                    self.status(actual_actor).attack_multiplier(),
                    actor.side,
                )
            });
            let tension_allowed = red.tension_allowed;
            if tension_allowed && actual_action.tension_applies && actor.tension_level > 0 {
                tension_spent = true;
            }
            let outcome = resolve_action_with_options(
                rng,
                &actor,
                actual_action,
                std::slice::from_ref(&victim),
                Some(&[false]),
                combo_count,
                amount_attack,
                ResolveOptions {
                    first_die_drawn: true,
                    tension_allowed,
                    shared_override,
                },
            )?;
            let o = &outcome.targets[0];
            let before = self.fighter(actual_target).hp;
            if o.fled {
                self.fighter_mut(actual_target).hp = 0;
                if let Who::Monster(j) = actual_target {
                    self.fled[j] = true;
                }
            } else {
                self.fighter_mut(actual_target).hp = o.hp_after;
                if o.mp_damage > 0 {
                    let mp = &mut self.fighter_mut(actual_target).mp;
                    *mp = (*mp - o.mp_damage).max(0);
                }
                if let Some(Some(level)) = outcome.tension_rises.first() {
                    let status = self.status_mut(actual_target);
                    status.tension_level = *level;
                    if *level == 4 {
                        status.poison = Poison::None;
                    }
                }
                if outcome.roused.first().copied().unwrap_or(false) {
                    let status = self.status_mut(actual_target);
                    status.clear_sleep();
                    status.clear_confusion();
                }
                self.apply_kind(
                    actual_target,
                    actual_action,
                    o.landed && !o.dodged && !o.blocked,
                    world,
                    report,
                )?;
            }
            if before > 0
                && o.hp_after <= 0
                && !o.fled
                && let Who::Monster(j) = actual_target
            {
                self.register_kill(j);
            }
            if let (Who::Party(slot), Who::Monster(j)) = (who, actual_target) {
                let memory = &mut self.last_attackers[j];
                memory[1] = memory[0];
                memory[0] = Some(slot);
            }
            if !o.landed || o.dodged || o.blocked || o.amount < 1 {
                self.combo = Combo {
                    target: self.combo.target,
                    ..Combo::default()
                };
            }
            outcomes.push((actual_target, o.clone()));
        }
        if tension_spent {
            self.status_mut(who).tension_level = 0;
        }
        let mp = &mut self.fighter_mut(who).mp;
        *mp = (*mp - i32::from(action.mp_cost)).max(0);
        report.events.push(Event::Acted {
            who,
            action: skill.number,
            outcomes,
        });
        Ok(())
    }

    /// Runs the kernel for one action and everything the original does around it: the combo
    /// counter, [`resolve_action`], the HP, MP, statuses and flight applied, the kills
    /// registered, the end test and the actor's status tick.
    #[allow(clippy::too_many_arguments)]
    fn resolve(
        &mut self,
        who: Who,
        skill: &Skill,
        targets: Vec<Who>,
        turn: usize,
        report: &mut RoundReport,
        world: &mut Random,
    ) -> Result<(), BattleError> {
        let action = skill.action.clone().map_err(BattleError::from)?;
        if self.may_redirect(who, &action, &targets) {
            let actor = self.fighter_snapshot(who);
            let victims: Vec<Fighter> = targets.iter().map(|&w| self.fighter_snapshot(w)).collect();
            super::model::validate(&actor, &action, &victims)?;
            let mut rng = std::mem::replace(&mut self.rng, Random::new(0));
            let result = self
                .resolve_redirected(who, skill, &action, &targets, turn, report, world, &mut rng);
            self.rng = rng;
            result?;
            self.finish_action(who, report);
            return Ok(());
        }
        let actor = self.fighter_snapshot(who);
        // `GetAttackBaseDamage` (`ov_024::021e7bc0`) reads the base attack (`+0x134` `+0x34`)
        // unless the action carries `+0x10` bit 9 (`0x200`); then it reads the buffed word
        // `+0x8` `UpdateCombatantAttack` (`ov_000::02155a50`) wrote from the attack level. The
        // buff therefore multiplies the stat *before* the physical damage, the weapon's
        // element and family, the guard, the combo and the critical's `1.2 × damage`; the
        // critical's own attack term still reads the base word.
        let amount_attack = action.attack_buff_applies.then(|| {
            buffed_attack(
                actor.attack,
                self.status(who).attack_multiplier(),
                actor.side,
            )
        });
        let victims: Vec<Fighter> = targets.iter().map(|&w| self.fighter_snapshot(w)).collect();
        // `func_ov024_021eb5d0`'s per-target guard (`0x021ebf28`–`0x021ec018`): the die of 100,
        // then the target re-check; a gone one jumps to the loop's increment (`0x021ed0f8`).
        let gone: Vec<bool> = targets.iter().map(|&w| self.gone(w)).collect();
        let combo = self.step_combo(who, &action, &targets, turn)?;
        let outcome = resolve_action_with_attack(
            &mut self.rng,
            &actor,
            &action,
            &victims,
            Some(&gone),
            combo,
            amount_attack,
        )?;
        // The tension spend (`ResolveAction`'s tail, `0x021ed48c`–`0x021ed564`): once the
        // action's targets are done, an action carrying `+0x10` bit 13 clears the actor's level
        // and both status bits — `func_020881ac` and `func_02088234` — whatever it came to, even
        // for an actor that fell. The port keeps the level alone, so it goes to 0.
        if outcome.tension_spent {
            self.status_mut(who).tension_level = 0;
        }
        let mut outcomes = Vec::new();
        for (index, (&victim, o)) in targets.iter().zip(&outcome.targets).enumerate() {
            // `func_ov024_021eb5d0`'s guard skipped this target's pass whole: no HP, MP, status,
            // kind, kill, `func_0208978c` memory (`0x021ed0d4`) nor combo reset
            // (`func_ov000_0215cd80`). Reachable only when a list still holds a target that
            // went down since its settlement — the multi-blow hit codes, which the port
            // refuses — so a modelled action never takes this arm.
            if self.gone(victim) {
                outcomes.push((victim, o.clone()));
                continue;
            }
            let before = self.fighter(victim).hp;
            if o.fled {
                self.fighter_mut(victim).hp = 0;
                if let Who::Monster(j) = victim {
                    self.fled[j] = true;
                }
            } else {
                self.fighter_mut(victim).hp = o.hp_after;
                if o.mp_damage > 0 {
                    let mp = &mut self.fighter_mut(victim).mp;
                    *mp = (*mp - o.mp_damage).max(0);
                }
                // The kind-15 rise (`ov_024::021dc93c`): a landed Psyche Up (or the other
                // kind-15 records) writes the level its handler read from the target's
                // `[status + 0x24]`; the next action that uses tension spends it below.
                if let Some(Some(level)) = outcome.tension_rises.get(index) {
                    let status = self.status_mut(victim);
                    status.tension_level = *level;
                    // `func_02088150` at the maximum also clears both poisons (`+0x14` bit 1 and
                    // `+0x22` bits 0–1).
                    if *level == 4 {
                        status.poison = Poison::None;
                    }
                }
                if outcome.roused.get(index).copied().unwrap_or(false) {
                    // `func_ov000_02157288`: roused, sleep and confusion are both cleared.
                    let status = self.status_mut(victim);
                    status.clear_sleep();
                    status.clear_confusion();
                }
                self.apply_kind(
                    victim,
                    &action,
                    o.landed && !o.dodged && !o.blocked,
                    world,
                    report,
                )?;
            }
            if before > 0
                && o.hp_after <= 0
                && !o.fled
                && let Who::Monster(j) = victim
            {
                self.register_kill(j);
            }
            // `func_0208978c` (EU `0x0208979c`), called for every target of a party member's
            // action in `func_ov024_021eb5d0`'s pass: the previous attacker becomes the second,
            // the new one the first. It is written even on a miss.
            if let (Who::Party(slot), Who::Monster(j)) = (who, victim) {
                let memory = &mut self.last_attackers[j];
                memory[1] = memory[0];
                memory[0] = Some(slot);
            }
            // `func_ov000_0215cd80`: a miss, a dodge, a block or a blow of less than 1 resets
            // the combo counter.
            if !o.landed || o.dodged || o.blocked || o.amount < 1 {
                self.combo = Combo {
                    target: self.combo.target,
                    ..Combo::default()
                };
            }
            outcomes.push((victim, o.clone()));
        }
        let mp = &mut self.fighter_mut(who).mp;
        *mp = (*mp - outcome.mp_spent).max(0);
        report.events.push(Event::Acted {
            who,
            action: skill.number,
            outcomes,
        });

        self.finish_action(who, report);
        Ok(())
    }

    /// `func_ov000_02157d3c`'s end test and the actor's status tick (`func_ov000_0215858c`,
    /// `func_ov000_021599f4`).
    fn finish_action(&mut self, who: Who, report: &mut RoundReport) {
        if self.party_standing().is_empty() {
            self.result = Some(BattleResult::Lost);
        } else if self.monsters_standing().is_empty() {
            self.result = Some(BattleResult::Won);
        }
        match self.result {
            Some(result) => report.events.push(Event::End(result)),
            None => {
                self.rng.next_max(100);
                self.tick_status(who);
                self.decrement_status(who);
            }
        }
    }

    /// The kind handlers of the chapter 2 actions, once one target's pass is settled: 3 attack
    /// (`func_ov024_021db5ec`), 4 defence (`func_ov024_021db7c0`), 5 agility (`021db994`), 19
    /// dazzle (`021dd534`), 12 a call for backup (`021dc2a0`). No draw of their own
    /// (`docs/re/battle.md`).
    fn apply_kind(
        &mut self,
        victim: Who,
        action: &super::model::Action,
        landed: bool,
        world: &mut Random,
        report: &mut RoundReport,
    ) -> Result<(), BattleError> {
        if !landed {
            return Ok(());
        }
        let step = action.stat_step.clamp(-2, 2) as i8;
        let standing = self.alive(victim);
        match action.kind {
            3 if standing => {
                // `func_0208776c` refuses a level already at the action's bound; `func_020877c0`
                // stores `clamp(level + step, -2, 2)`, a count of **5** at `+0x6e`, clears the
                // second count and sets `+0x14` bit 10 (0x400); a level of 0 clears it through
                // `func_02087838`. The sign comes from the action's `+0x30` short, so one kind
                // holds Oomph and Blunt alike.
                let status = self.status_mut(victim);
                let movable = if step < 0 {
                    status.attack_level > -2
                } else {
                    status.attack_level < 2
                };
                if movable {
                    status.attack_level = (status.attack_level + step).clamp(-2, 2);
                    if status.attack_level == 0 {
                        status.attack_count = 0;
                        status.attack_second = 0;
                    } else {
                        status.attack_count = 5;
                        status.attack_second = 0;
                    }
                }
            }
            4 if standing => {
                let status = self.status_mut(victim);
                // `func_02087860`: nothing moves a level already at the action's bound.
                let movable = if step < 0 {
                    status.defence_level > -2
                } else {
                    status.defence_level < 2
                };
                if movable {
                    status.defence_level = (status.defence_level + step).clamp(-2, 2);
                    if status.defence_level == 0 {
                        status.defence_count = 0;
                        status.defence_second = 0;
                    } else {
                        status.defence_count = 6;
                        status.defence_second = 0;
                    }
                }
            }
            5 if standing => {
                let status = self.status_mut(victim);
                let movable = if step < 0 {
                    status.agility_level > -2
                } else {
                    status.agility_level < 2
                };
                if movable {
                    status.agility_level = (status.agility_level + step).clamp(-2, 2);
                    if status.agility_level == 0 {
                        status.agility_count = 0;
                        status.agility_second = 0;
                    } else {
                        status.agility_count = 6;
                        status.agility_second = 0;
                    }
                }
            }
            19 if standing => {
                // `func_02088854`: the flag and a count of four.
                let status = self.status_mut(victim);
                status.dazzle_count = 4;
                status.dazzle_second = 0;
            }
            6 if standing => {
                // `ov_024::021dbaf4`: a weak action (`+0x30` under 1) poisons through
                // `func_020885e0` (dead, tension maximum and already envenomated refuse);
                // `+0x30` 1 or more envenomates through `func_02088540` (dead and maximum
                // refuse), overwriting any poison (`func_02088624` / `func_02088560`).
                let status = self.status_mut(victim);
                if status.tension_level == 4 {
                    return Ok(());
                }
                if action.stat_step < 1 {
                    if status.poison == Poison::Envenomated {
                        return Ok(());
                    }
                    status.poison = Poison::Poison;
                } else {
                    status.poison = Poison::Envenomated;
                }
            }
            7 if standing => {
                // `ov_024::021dbc64`: Squelch/the antidotal herb cure either poison on a landed
                // pass.
                let status = self.status_mut(victim);
                if status.poison != Poison::None {
                    status.poison = Poison::None;
                }
            }
            8 if standing => {
                // `ov_024::021dbd84`: `func_0208830c` refuses the dead, the paralysed and one
                // at the maximum of tension; `func_02088338` clears tension, the lost turn, the
                // guard and sets sleep count 1.
                let status = self.status_mut(victim);
                if status.paralysed() || status.tension_level == 4 {
                    return Ok(());
                }
                status.tension_level = 0;
                status.lost_turn = None;
                status.guard = 0;
                status.sleep_count = 1;
                status.sleep_second = 0;
            }
            9 if standing => {
                // `ov_024::021dbf18`: a sleeper woken (`func_02088390`).
                let status = self.status_mut(victim);
                if status.asleep() {
                    status.clear_sleep();
                }
            }
            10 if standing => {
                // `ov_024::021dc0b8` dispatches rider 1 on a landed pass; the lost-turn rider
                // (`ov_024::021e2bd0`) takes no chance on kind 10. `func_02088418` refuses the
                // maximum of tension (`+0x14` bit 24) except for actions 0x1FC Roaring Tirade
                // and 0x20F Disco Tech (its literals at 0x02088480 and 0x02088504 are 0x20F),
                // a paralysed target and the same source kind; `func_02088474` clears the
                // guard, the old lost turn and the tension (maximum too on those two actions)
                // and sets bit 19 with the source in `+0x22` bits 2–5.
                if action.rider != 1 {
                    return Ok(());
                }
                let status = self.status_mut(victim);
                if status.tension_level == 4 && !matches!(action.number, 0x1FC | 0x20F) {
                    return Ok(());
                }
                if status.paralysed() {
                    return Ok(());
                }
                let source = (action.stat_change_rider as u16 & 0x0f) as u8;
                if status.lost_turn == Some(source) {
                    return Ok(());
                }
                status.guard = 0;
                status.tension_level = 0;
                status.lost_turn = Some(source);
            }
            20 if standing => {
                // `ov_024::021dd6f0`: Tingle frees one paralysed (`func_020882dc`).
                let status = self.status_mut(victim);
                if status.paralysed() {
                    status.clear_paralysis();
                }
            }
            21 if standing => {
                // `ov_024::021dd828`: `func_020883ac` refuses the dead and the maximum of
                // tension; `func_020883cc` clears the guard and sets confusion count 3
                // (re-set on one already confused).
                let status = self.status_mut(victim);
                if status.tension_level == 4 {
                    return Ok(());
                }
                status.guard = 0;
                status.confusion_count = 3;
                status.confusion_second = 0;
            }
            24 if standing => {
                // `ov_024::021ddc80`: `func_0208824c` refuses the dead and the maximum of
                // tension; `func_0208826c` clears tension, sleep, confusion, the lost turn and
                // the guard and sets paralysis count 3.
                let status = self.status_mut(victim);
                if status.tension_level == 4 {
                    return Ok(());
                }
                status.tension_level = 0;
                status.lost_turn = None;
                status.clear_sleep();
                status.clear_confusion();
                status.guard = 0;
                status.paralysis_count = 3;
                status.paralysis_second = 0;
            }
            27 if standing => {
                // `ov_024::021de124`: the angel bell cures confusion (`func_020883fc`).
                let status = self.status_mut(victim);
                if status.confused() {
                    status.clear_confusion();
                }
            }
            12 => {
                // `func_ov024_021dc2a0`: the caller adds another of its kind while the battle
                // holds room for it (five monsters, eight for the one monster 266).
                let Who::Monster(j) = victim else {
                    return Ok(());
                };
                self.summon(j, world, report)?;
            }
            _ => {}
        }
        Ok(())
    }

    /// A call for backup (`func_ov024_021dc2a0`): another of the caller's kind joins its group,
    /// with its HP drawn from the world's generator (`func_02089630`). The count the handler
    /// tests is the battle's monsters, five, or eight for the one whose number is `0x10a`.
    fn summon(
        &mut self,
        caller: usize,
        world: &mut Random,
        report: &mut RoundReport,
    ) -> Result<(), BattleError> {
        let limit = if self.monsters[caller].number == 266 {
            8
        } else {
            5
        };
        if self.monsters.len() >= limit {
            return Ok(());
        }
        let template = self.monsters[caller].clone();
        let hp = super::init_monster_hp(world, template.table_hp, false);
        let mut monster = template.clone();
        monster.fighter.hp = hp;
        monster.fighter.max_hp = hp;
        let number = monster.number;
        self.monsters.push(monster);
        self.monster_status.push(Status::default());
        self.fled.push(false);
        self.last_attackers.push([None; 2]);
        self.way_counts.push(0);
        self.extras_called.push(false);
        report.events.push(Event::Summoned {
            who: Who::Monster(caller),
            number,
        });
        Ok(())
    }

    /// `func_ov000_0215858c`'s wear-off: one roll per status with a second count running, cleared
    /// where the chance by the decremented count is above the draw. Dazzle reads its own table.
    pub(super) fn tick_status(&mut self, who: Who) {
        let mut status = *self.status(who);
        // `func_ov000_0215858c`'s first block clears a lost turn (and its source) after the
        // lost-turn action (`+0x3b` bit 1, set when `func_ov000_02155f9c` took the action).
        status.lost_turn = None;
        // `func_ov000_0215858c`'s blocks run dazzle before defence and agility.
        if status.dazzle_second > 0 {
            status.dazzle_second -= 1;
            let draw = self.rng.next_max(100) as f32 / 100.0;
            if wear_off_chance(DAZZLE_WEAR_OFF_CHANCE, status.dazzle_second) > draw {
                status.dazzle_count = 0;
                status.dazzle_second = 0;
            }
        }
        for (second, level, count) in [
            (
                &mut status.attack_second,
                &mut status.attack_level,
                &mut status.attack_count,
            ),
            (
                &mut status.defence_second,
                &mut status.defence_level,
                &mut status.defence_count,
            ),
            (
                &mut status.agility_second,
                &mut status.agility_level,
                &mut status.agility_count,
            ),
        ] {
            if *second > 0 {
                *second -= 1;
                let draw = self.rng.next_max(100) as f32 / 100.0;
                if wear_off_chance(WEAR_OFF_CHANCE, *second) > draw {
                    *level = 0;
                    *count = 0;
                    *second = 0;
                }
            }
        }
        *self.status_mut(who) = status;
    }

    /// `func_ov000_021599f4`: a pass off every count the holder holds; at 0 the second count
    /// starts at four, from that function's pair table `0x02182efc` (the entries at count
    /// offsets `+0x12` to `+0x15` hold 4) — the literal `mov r1, #4` belongs to its first,
    /// three-status loop.
    pub(super) fn decrement_status(&mut self, who: Who) {
        let status = self.status_mut(who);
        // `func_ov000_021599f4`'s first loop holds the first active of paralysis, sleep and
        // confusion (in that order): one count less, and at 0 the second count at four.
        if status.paralysed() {
            if status.paralysis_count > 0 {
                status.paralysis_count -= 1;
                if status.paralysis_count == 0 {
                    status.paralysis_second = 4;
                }
            }
        } else if status.asleep() {
            if status.sleep_count > 0 {
                status.sleep_count -= 1;
                if status.sleep_count == 0 {
                    status.sleep_second = 4;
                }
            }
        } else if status.confused() && status.confusion_count > 0 {
            status.confusion_count -= 1;
            if status.confusion_count == 0 {
                status.confusion_second = 4;
            }
        }
        for (count, second) in [
            (&mut status.attack_count, &mut status.attack_second),
            (&mut status.defence_count, &mut status.defence_second),
            (&mut status.agility_count, &mut status.agility_second),
        ] {
            if *count > 0 {
                *count -= 1;
                if *count == 0 {
                    *second = 4;
                }
            }
        }
        if status.dazzle_count > 0 {
            status.dazzle_count -= 1;
            if status.dazzle_count == 0 {
                status.dazzle_second = 4;
            }
        }
    }

    /// `func_ov024_021ea584`: steps the combo counter for the action's target. An action that
    /// does not chain resets it; another side, action or target starts it again; the same
    /// from another turn record adds one. Several targets of a chaining action are refused (the
    /// kernel takes one counter).
    fn step_combo(
        &mut self,
        who: Who,
        action: &super::model::Action,
        targets: &[Who],
        turn: usize,
    ) -> Result<u8, Unsupported> {
        if !action.chains_combo {
            self.combo = Combo {
                target: self.combo.target,
                ..Combo::default()
            };
            return Ok(0);
        }
        if targets.len() > 1 {
            return Err(Unsupported::ComboMultiTarget);
        }
        let side = self.fighter(who).side;
        let target = targets.first().copied();
        let c = &mut self.combo;
        if c.side != Some(side) || c.action != Some(action.number) || c.target != target {
            *c = Combo {
                side: Some(side),
                action: Some(action.number),
                target,
                turn: Some(turn),
                count: 0,
            };
        } else if c.turn != Some(turn) {
            c.count = c.count.saturating_add(1);
            c.turn = Some(turn);
        }
        Ok(c.count.min(3))
    }
}
