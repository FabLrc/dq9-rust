//! How a monster chooses its way and its targets, and how an action's targets are settled just
//! before it resolves.
//!
//! Every function names the game's own (`docs/re/battle.md`, "Monster AI"; EU addresses, the
//! overlay ones equal the USA's). The draws are made on the battle's generator in the order the
//! code makes them. What is not modelled is refused with [`Unsupported`], before anything is
//! kept: [`Battle::round`](super::Battle::round) works on a copy.
//!
//! Nothing here is marked as ported: these are partial models (no status, no tension, no grotto,
//! no co-op), not reimplementations of the functions they cite.

use super::model::Unsupported;
use super::round::{Battle, Who};
use super::setup::Skill;
use crate::party::Tactic;

/// The four weight tables of `monsterActionWeights` (EU `0x020e8cba`, USA `0x020e8caa`; the
/// bytes were read on the European ROM).
pub const WAY_WEIGHTS: [[u8; 6]; 4] = [
    [43, 42, 43, 43, 42, 43],
    [68, 58, 48, 38, 27, 17],
    [210, 29, 10, 4, 2, 1],
    [70, 70, 70, 16, 15, 15],
];

/// What `func_ov000_0215fbe0` returns by hit code, apart from the two codes that draw (3 and
/// 11): EU `0x02182a85`, read on the European ROM.
const HIT_TABLE: [u8; 12] = [0, 0, 0, 0, 2, 4, 0, 7, 3, 0, 1, 0];

/// The stat kinds 4 and 5 move (`+0x58` bits 3–5 defence, 6–8 agility).
#[derive(Clone, Copy)]
enum Stat {
    Defence,
    Agility,
}

impl Battle {
    /// `func_0208a91c` (EU `0x0208a92c`): the monster's way by its rule, then the targets of the
    /// way's action. Returns the action's number and its targets.
    ///
    /// When no way is usable the monster attacks with action 2 through the default pick
    /// (`func_ov000_02154a04`).
    pub(super) fn choose_way(&mut self, j: usize) -> Result<(u16, Vec<Who>), Unsupported> {
        let mode = self.monsters[j].ai_mode;
        if mode > 1 {
            return Err(Unsupported::AiMode(mode));
        }
        let found = match self.monsters[j].selector {
            0 => self.rule_weighted(j, 0)?,
            1 => self.rule_weighted(j, 1)?,
            2 => self.rule_weighted(j, 2)?,
            4 => self.rule_weighted(j, 3)?,
            3 => self.rule_in_turn(j)?,
            5 => self.rule_pair(j)?,
            6 => self.rule_first_then_rest(j)?,
            other => return Err(Unsupported::WaySelector(other)),
        };
        match found {
            Some(way) => Ok(way),
            None => {
                let skill = self.skill(2)?;
                let targets = self.generic_pick(Who::Monster(j), &skill)?;
                Ok((2, targets))
            }
        }
    }

    /// Rules 0, 1, 2 and 4 (`func_0208a370`, EU `0x0208a380`): `NextRandomMax(256) + 1` walked
    /// down the table's six weights, then the way tried, the ways before it down to the first,
    /// then those after it.
    fn rule_weighted(
        &mut self,
        j: usize,
        table: usize,
    ) -> Result<Option<(u16, Vec<Who>)>, Unsupported> {
        let mut roll = self.rng.next_max(256) + 1;
        let weights = &WAY_WEIGHTS[table];
        let mut slot = 0;
        while slot < 6 && i32::from(weights[slot]) < roll {
            roll -= i32::from(weights[slot]);
            slot += 1;
        }
        let slot = slot.min(5);
        let order = std::iter::once(slot)
            .chain((0..slot).rev())
            .chain(slot + 1..6);
        for s in order {
            if let Some(targets) = self.way_usable(j, s)? {
                return Ok(Some((self.monsters[j].ways[s], targets)));
            }
        }
        Ok(None)
    }

    /// Rule 3 (`func_0208a52c`, EU `0x0208a53c`): in turn, the way the count names, the count
    /// then `(count + 1) mod 6`; six tries.
    fn rule_in_turn(&mut self, j: usize) -> Result<Option<(u16, Vec<Who>)>, Unsupported> {
        for _ in 0..6 {
            let slot = usize::from(self.way_counts[j]);
            self.way_counts[j] = ((slot + 1) % 6) as u8;
            if let Some(targets) = self.way_usable(j, slot)? {
                return Ok(Some((self.monsters[j].ways[slot], targets)));
            }
        }
        Ok(None)
    }

    /// Rule 5 (`func_0208a5d8`, EU `0x0208a5e8`): the count taken mod 3; three times, `NextRandom`'s
    /// low bit `b` picks within the pair `2c`, `2c + 1`: way `2c + b` first, then `2c + (b xor 1)`.
    fn rule_pair(&mut self, j: usize) -> Result<Option<(u16, Vec<Who>)>, Unsupported> {
        self.way_counts[j] %= 3;
        for _ in 0..3 {
            let draw = self.rng.next_u32();
            let pair = usize::from(self.way_counts[j] & 0x7f) * 2;
            let first = pair + (draw & 1) as usize;
            let second = pair + ((draw & 1) ^ 1) as usize;
            self.way_counts[j] = (self.way_counts[j] + 1) % 3;
            for slot in [first, second] {
                if let Some(targets) = self.way_usable(j, slot)? {
                    return Ok(Some((self.monsters[j].ways[slot], targets)));
                }
            }
        }
        Ok(None)
    }

    /// Rule 6 (`func_0208a700`, EU `0x0208a710`): the count's low bit; twice, at 0 the first way
    /// alone, at 1 a start drawn by `NextRandomMax(5)` among ways 1 to 5 and on round them; the
    /// count flips.
    fn rule_first_then_rest(&mut self, j: usize) -> Result<Option<(u16, Vec<Who>)>, Unsupported> {
        self.way_counts[j] &= 1;
        for _ in 0..2 {
            let base = usize::from(self.way_counts[j] != 0);
            let span = if base == 1 { 5 } else { 1 };
            let mut start = self.rng.next_max(span as i32) as usize;
            self.way_counts[j] = (self.way_counts[j] + 1) & 1;
            for _ in 0..span {
                let slot = (base + start) & 0xff;
                if let Some(targets) = self.way_usable(j, slot)? {
                    return Ok(Some((self.monsters[j].ways[slot], targets)));
                }
                start = (start + 1) % span;
            }
        }
        Ok(None)
    }

    /// `func_0208a03c` (EU `0x0208a04c`) for AI modes 0 and 1: a way the monster's group may use
    /// once and has, or the flee way in the surprise round, is not usable; otherwise the way's
    /// targeting handler decides, and a usable way marks itself used in the group.
    ///
    /// The MP test of AI mode 2 and the legacy-boss test are not modelled (mode 2 is refused
    /// upstream).
    fn way_usable(&mut self, j: usize, slot: usize) -> Result<Option<Vec<Who>>, Unsupported> {
        let monster = &self.monsters[j];
        let way = monster.ways[slot];
        let (group, mode) = (monster.group, monster.ai_mode);
        if self.round == 0 && self.surprise == super::round::Surprise::Monsters && way == 0xE1 {
            return Ok(None);
        }
        let bit = 1u8 << slot;
        if monster.once_mask & bit != 0 && self.once_used[group] & bit != 0 {
            return Ok(None);
        }
        let skill = self.skill(way)?;
        let handler = match mode {
            1 => skill.handlers[0],
            _ => 0,
        };
        let handler = if handler > 0xa0 { 0 } else { handler };
        let targets = match handler {
            0 => self.generic_pick(Who::Monster(j), &skill)?,
            18 => match self.stat_target(j, Stat::Defence) {
                Some(targets) => targets,
                None => return Ok(None),
            },
            26 => match self.stat_target(j, Stat::Agility) {
                Some(targets) => targets,
                None => return Ok(None),
            },
            54 => match self.dazzle_targets() {
                Some(targets) => targets,
                None => return Ok(None),
            },
            66 => match self.herb_target(j) {
                Some(targets) => targets,
                None => return Ok(None),
            },
            112 => match self.flee_handler(j) {
                Some(targets) => targets,
                None => return Ok(None),
            },
            116 => match self.backup_target(j) {
                Some(targets) => targets,
                None => return Ok(None),
            },
            117 => match self.weird_dance_target(j, &skill)? {
                Some(targets) => targets,
                None => return Ok(None),
            },
            other => return Err(Unsupported::TargetHandler(other)),
        };
        if skill.kind != 0x22 {
            self.once_used[group] |= bit;
        }
        Ok(Some(targets))
    }

    /// Targeting handler 112, Flee (`func_ov024_021f418c`): usable only when the mean of the
    /// party's attack and defence (all its members present, the fallen too, summed in a `short`)
    /// is at least three times the monster's own. The target is the monster itself.
    fn flee_handler(&self, j: usize) -> Option<Vec<Who>> {
        let present = self.party.len() as i32;
        if present < 1 {
            return None;
        }
        let sum = self.party.iter().fold(0i16, |acc, p| {
            acc.wrapping_add((p.fighter.attack + p.fighter.defence) as i16)
        });
        let mean = i32::from(sum) / present;
        let own = &self.monsters[j].fighter;
        let own = i32::from(((own.attack + own.defence) & 0xffff) as u16);
        (mean >= own * 3).then(|| vec![Who::Monster(j)])
    }

    /// Handlers 18 and 26 (`func_ov024_021eee68`, `021ef7b8`): Buff and Accelerate, one of the
    /// caller's own side whose stat is below the ceiling (`0xffff` for defence, 999 for agility)
    /// and whose level is below two, drawn evenly by `NextRandomMax` (`func_ov024_021ed890`).
    fn stat_target(&mut self, _j: usize, stat: Stat) -> Option<Vec<Who>> {
        let candidates: Vec<usize> = self
            .monsters_standing()
            .into_iter()
            .filter(|&i| {
                let fighter = &self.monsters[i].fighter;
                let status = self.status(Who::Monster(i));
                match stat {
                    Stat::Defence => {
                        u32::from(fighter.defence as u16) < 0xffff && status.defence_level < 2
                    }
                    Stat::Agility => fighter.agility < 999 && status.agility_level < 2,
                }
            })
            .collect();
        if candidates.is_empty() {
            return None;
        }
        let k = self.rng.next_max(candidates.len() as i32) as usize;
        Some(vec![Who::Monster(candidates[k])])
    }

    /// Handler 54 (`func_ov024_021f1198`): Dazzle, the whole party, usable while one of them is
    /// not dazzled yet (`func_ov024_021df6ec` tests `+0x14` bit 6).
    fn dazzle_targets(&mut self) -> Option<Vec<Who>> {
        let party = self.party_standing();
        let any_clear = party
            .iter()
            .any(|&i| self.status(Who::Party(i)).dazzle_count == 0);
        any_clear.then(|| party.into_iter().map(Who::Party).collect())
    }

    /// Handler 66 (`func_ov024_021f1c64`): the medicinal herb on one of the caller's own side
    /// below half its HP (`func_ov024_021db358`), drawn evenly.
    fn herb_target(&mut self, _j: usize) -> Option<Vec<Who>> {
        let candidates: Vec<usize> = self
            .monsters_standing()
            .into_iter()
            .filter(|&i| {
                let fighter = &self.monsters[i].fighter;
                fighter.hp > 0 && fighter.hp * 2 < fighter.max_hp
            })
            .collect();
        if candidates.is_empty() {
            return None;
        }
        let k = self.rng.next_max(candidates.len() as i32) as usize;
        Some(vec![Who::Monster(candidates[k])])
    }

    /// Handler 116 (`func_ov024_021f45c8`): a call for backup, on the caller itself, while the
    /// battle holds fewer than five monsters (eight for monster 266, `0x021f4764`).
    fn backup_target(&mut self, j: usize) -> Option<Vec<Who>> {
        let limit = if self.monsters[j].number == 266 { 8 } else { 5 };
        (self.monsters.len() < limit).then(|| vec![Who::Monster(j)])
    }

    /// Handler 117 (`func_ov024_021f4768`): Weird Dance, a party member with MP left, by the
    /// weighted pick (`func_ov000_02154f30`, reached through `func_ov024_021ed8c0`). Its picks
    /// are one for hit code 0 or 10; the codes that pick several are refused.
    fn weird_dance_target(
        &mut self,
        j: usize,
        skill: &Skill,
    ) -> Result<Option<Vec<Who>>, Unsupported> {
        let picks = match skill.hit_code {
            0 | 10 => 1,
            other => return Err(Unsupported::HitCode(other)),
        };
        let candidates: Vec<usize> = self
            .party_standing()
            .into_iter()
            .filter(|&i| self.party[i].fighter.mp > 0)
            .collect();
        if candidates.is_empty() {
            return Ok(None);
        }
        let mut targets = Vec::new();
        for _ in 0..picks {
            let Some(picked) = self.weighted_pick(j, &candidates) else {
                return Ok(None);
            };
            targets.push(Who::Party(picked));
        }
        Ok(Some(targets))
    }

    /// `func_ov000_02154a04`: the default targets of an action by its side and reach, then the
    /// two draws of `func_ov000_0215fbe0` (see [`Battle::hit_draws`]).
    ///
    /// Aimed at the opponents: one of the standing party for reach 2 and 5 (the weighted pick),
    /// all of them for 3 and 4. Aimed at its own side: one standing monster by `NextRandomMax`
    /// for reach 2, **one other than the caster** for reach 8 (the caster itself when no other
    /// stands), the caster's group for 4, all for 3. Reach 1 is the caster.
    pub(super) fn generic_pick(
        &mut self,
        caster: Who,
        skill: &Skill,
    ) -> Result<Vec<Who>, Unsupported> {
        let party = self.party_standing();
        let monsters = self.monsters_standing();
        let targets = if skill.reach == 1 {
            vec![caster]
        } else {
            match (skill.aims, skill.reach) {
                (1, 2 | 5) => {
                    let Who::Monster(j) = caster else {
                        return Err(Unsupported::PartyReach(skill.reach));
                    };
                    self.weighted_pick(j, &party)
                        .map(Who::Party)
                        .into_iter()
                        .collect()
                }
                (1, 3 | 4) => party.iter().map(|&i| Who::Party(i)).collect(),
                (2, 2) => {
                    let n = monsters.len() as i32;
                    let k = self.rng.next_max(n) as usize;
                    monsters
                        .get(k)
                        .map(|&i| Who::Monster(i))
                        .into_iter()
                        .collect()
                }
                // `func_ov000_02153d78`: one standing monster other than the caster, by
                // `NextRandomMax` over that filtered list; alone, the caster with no draw.
                (2, 8) => {
                    let Who::Monster(j) = caster else {
                        return Err(Unsupported::PartyReach(skill.reach));
                    };
                    let others: Vec<usize> = monsters.iter().copied().filter(|&i| i != j).collect();
                    if others.is_empty() {
                        vec![caster]
                    } else {
                        let k = self.rng.next_max(others.len() as i32) as usize;
                        others
                            .get(k)
                            .map(|&i| Who::Monster(i))
                            .into_iter()
                            .collect()
                    }
                }
                (2, 4) => {
                    let Who::Monster(j) = caster else {
                        return Err(Unsupported::PartyReach(skill.reach));
                    };
                    let group = self.monsters[j].group;
                    monsters
                        .iter()
                        .filter(|&&i| self.monsters[i].group == group)
                        .map(|&i| Who::Monster(i))
                        .collect()
                }
                (2, 3) => monsters.iter().map(|&i| Who::Monster(i)).collect(),
                (_, reach) => return Err(Unsupported::Reach(reach)),
            }
        };
        self.hit_draws(skill.hit_code)?;
        Ok(targets)
    }

    /// `func_ov000_02154f30`: a monster's weighted pick among `candidates` (the standing party),
    /// `NextRandomMax(total) + 1` walked down [`Battle::target_weights`], a second draw
    /// `NextRandomMax(count)` should the walk end unspent.
    fn weighted_pick(&mut self, j: usize, candidates: &[usize]) -> Option<usize> {
        if candidates.is_empty() {
            return None;
        }
        let weights = self.target_weights(j, candidates);
        let total: i32 = weights.iter().sum();
        let mut roll = self.rng.next_max(total) + 1;
        for (&candidate, &weight) in candidates.iter().zip(&weights) {
            if roll <= weight {
                return Some(candidate);
            }
            roll -= weight;
        }
        let k = self.rng.next_max(candidates.len() as i32) as usize;
        Some(candidates[k])
    }

    /// The weights `func_ov000_02154f30` walks: 2 for a front-line member and 1 for a back-line
    /// one (`+0x3c` bit 30), and, on a monster whose record `+0x10` bit 26 is set, +2 for the
    /// slot in the record's `+0x32` and +1 for the one in `+0x34` (the last two that struck it,
    /// `func_0208978c`). A member held in both slots takes both additions.
    pub(super) fn target_weights(&self, j: usize, candidates: &[usize]) -> Vec<i32> {
        let memory = self.last_attackers[j];
        candidates
            .iter()
            .map(|&i| {
                let mut weight = if self.party[i].back_line { 1 } else { 2 };
                if self.monsters[j].remembers {
                    if memory[0] == Some(i) {
                        weight += 2;
                    }
                    if memory[1] == Some(i) {
                        weight += 1;
                    }
                }
                weight
            })
            .collect()
    }

    /// `func_ov000_0215fbe0`: **two draws every time** (`NextRandomBetween(3, 4)` and
    /// `NextRandomBetween(6, 8)`), then the table by hit code. A hit code that makes the action
    /// strike several times at random targets is refused.
    pub(super) fn hit_draws(&mut self, hit_code: u8) -> Result<(), Unsupported> {
        let three_or_four = self.rng.next_between(3, 4);
        let six_to_eight = self.rng.next_between(6, 8);
        let hits = match hit_code {
            3 => three_or_four,
            11 => six_to_eight,
            code => i32::from(HIT_TABLE.get(usize::from(code)).copied().unwrap_or(0)),
        };
        if hits > 0 {
            return Err(Unsupported::HitCode(hit_code));
        }
        Ok(())
    }

    /// The targets of a monster's action at the moment it resolves (`func_ov000_0215440c`): the
    /// ones chosen at the command, those still standing (a group or an everyone reach is rebuilt
    /// from the whole side); none left, a fresh default pick; otherwise the draws of
    /// [`Battle::hit_draws`].
    pub(super) fn monster_targets(
        &mut self,
        j: usize,
        skill: &Skill,
        stored: &[Who],
    ) -> Result<Vec<Who>, Unsupported> {
        let alive: Vec<Who> = if matches!(skill.reach, 3 | 4) {
            match skill.aims {
                1 => self.party_standing().into_iter().map(Who::Party).collect(),
                2 if skill.reach == 4 => {
                    let group = match stored.first() {
                        Some(Who::Monster(i)) => self.monsters[*i].group,
                        _ => self.monsters[j].group,
                    };
                    self.monsters_standing()
                        .into_iter()
                        .filter(|&i| self.monsters[i].group == group)
                        .map(Who::Monster)
                        .collect()
                }
                2 => self
                    .monsters_standing()
                    .into_iter()
                    .map(Who::Monster)
                    .collect(),
                _ => Vec::new(),
            }
        } else {
            stored.iter().copied().filter(|&w| self.alive(w)).collect()
        };
        if alive.is_empty() {
            return self.generic_pick(Who::Monster(j), skill);
        }
        self.hit_draws(skill.hit_code)?;
        Ok(alive)
    }

    /// The skill of a way (always loaded at setup); a number the setup did not load is refused.
    pub(super) fn skill(&self, number: u16) -> Result<Skill, Unsupported> {
        self.skills
            .get(&number)
            .cloned()
            .ok_or(Unsupported::ActionNumber(number))
    }
}

// ---- The companions' tactics (`func_ov024_021f8f20`) -------------------------------------------

/// Wants a tactic rolls each turn (`func_ov024_021f7478`: the 21 bytes at `+0x10` and `+0x54`).
pub const WANTS: usize = 21;

/// Where the four want tables start in overlay 24 (EU `0x021ff084`, USA the same: overlays are
/// identical): 21 rows of four bytes each, one table per row of [`WantTables::TABLE_OF`].
pub const WANT_TABLES_ADDRESS: u32 = 0x021f_f084;

/// A row of a want table: the chance in a hundred that the want is rolled, the least battle
/// length in tenths it needs, and the bounds of the weight it is given in hundredths.
pub type WantRow = [u8; 4];

/// The four want tables of overlay 24, read by the application from the ROM (the repository
/// holds no copy of them). `func_ov024_021f7478` picks one from the tactic: 1 and 4 share the
/// second, 2 and 3 take the third and fourth, everything else the first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WantTables([[WantRow; WANTS]; 4]);

impl WantTables {
    /// The table each tactic reads, by its value (`func_ov024_021f7478`, `0x021f7498`–`0x021f7500`).
    pub const TABLE_OF: [usize; 5] = [0, 1, 2, 3, 1];

    /// Reads the four tables from the bytes of overlay 24, loaded at `load_address`.
    pub fn from_overlay(overlay: &[u8], load_address: u32) -> Option<Self> {
        let start = WANT_TABLES_ADDRESS.checked_sub(load_address)? as usize;
        let bytes = overlay.get(start..start + 4 * WANTS * 4)?;
        let mut tables = [[[0; 4]; WANTS]; 4];
        for (t, table) in tables.iter_mut().enumerate() {
            for (k, row) in table.iter_mut().enumerate() {
                row.copy_from_slice(&bytes[(t * WANTS + k) * 4..][..4]);
            }
        }
        Some(Self(tables))
    }

    /// Tables built by hand (a test).
    pub fn new(tables: [[WantRow; WANTS]; 4]) -> Self {
        Self(tables)
    }

    /// The table `tactic` reads; `None` for Follow Orders.
    pub fn table(&self, tactic: Tactic) -> Option<&[WantRow; WANTS]> {
        Some(&self.0[*Self::TABLE_OF.get(tactic as usize)?])
    }
}

/// What a party member under a tactic may do: the plain Attack and the spells the battle can
/// model. The original reads the member's learned actions, the weapon's skills and the MP
/// (`func_ov024_021f7478`, `func_ov024_021f9660`); actions of kinds this battle does not model
/// are absent here, which `docs/re/battle.md` lists as the divergence.
#[derive(Clone, Debug, PartialEq)]
pub struct TacticKit {
    /// The tactic: `None` stands for a stored value of 6 or more, which the original sends
    /// straight to `func_ov024_021f8628` (no want rolled, the weakest monster attacked).
    pub tactic: Option<Tactic>,
    /// The tactic's want table ([`WantTables::table`]); unused when `tactic` is `None`.
    pub wants: [WantRow; WANTS],
    /// The plain Attack (action 1).
    pub attack: Skill,
    /// The spells the member knows and the battle models.
    pub spells: Vec<Skill>,
}

/// What a tactic decided: the action and its mark, with the wants it rolled.
#[derive(Clone, Debug, PartialEq)]
pub struct TacticChoice {
    /// The action's number.
    pub action: u16,
    /// Whom it aims at.
    pub target: super::round::Target,
    /// Which wants came out this turn (`+0x10 + k`).
    pub wants: [bool; WANTS],
    /// The weight each want drew, in hundredths (`+0x54 + k`).
    pub weights: [u8; WANTS],
    /// The battle length the estimate gave.
    pub length: i32,
    /// Which slot of the original's handler the choice came from.
    pub slot: TacticSlot,
}

/// The slots `func_ov024_021f8144`..`021f8300` try, as far as this model fills them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TacticSlot {
    /// `+0x4c8`: heal the most wounded ally.
    Heal,
    /// `+0x3a8`/`+0x408`: the best damaging action, spells included.
    Damage,
    /// `+0x438`: the plain attack.
    Attack,
    /// `func_ov024_021f8628`: the plain attack on the monster with the lowest share of its HP.
    Weakest,
}

/// The heal threshold each tactic sets at `[ai + 0x124]` (`func_ov024_021f8144` 0.08 = `0x3da3d70a`,
/// `021f81dc` 0.4, `021f84f0` 0.25 = `0x3e800000`, `021f83f8` 0.6, `021f8300` 0.4; the pool words
/// at `0x021f81d8`, `0x021f82fc`, `0x021f84ec`, `0x021f83f4`).
const HEAL_BELOW: [f32; 5] = [0.08, 0.4, 0.25, 0.6, 0.4];

/// `func_ov024_021db358`'s fraction as the model holds it: current over maximum HP.
fn hp_share(fighter: &super::model::Fighter) -> f32 {
    if fighter.max_hp <= 0 {
        return 1.0;
    }
    fighter.hp.max(0) as f32 / fighter.max_hp as f32
}

impl Battle {
    /// The estimate of how many attacks the party needs to beat every monster standing
    /// (`[ai + 0x0c]`, `func_ov024_021f7478`'s second pass). **[hypothesis]**: the original adds
    /// up a per-monster HP over a divisor built from the party's levels and agility through
    /// double-precision helpers that were not followed; this model counts, per monster, the
    /// blows of the party's strongest attack it takes to empty it (a blow is `(A - D/2)/2`, held
    /// at one).
    fn battle_length(&self) -> i32 {
        let attack = self
            .party_standing()
            .into_iter()
            .map(|i| self.party[i].fighter.attack)
            .max()
            .unwrap_or(0);
        self.monsters_standing()
            .into_iter()
            .map(|j| {
                let fighter = &self.monsters[j].fighter;
                let blow = ((attack - fighter.defence / 2) / 2).max(1);
                (fighter.hp + blow - 1) / blow
            })
            .sum()
    }

    /// The least and the most `skill` deals to monster `j` for party member `i`: the blow's
    /// `(A - D/2)/2` with its sixteenth and one either way, or the range record's amount along
    /// the user's number, times the target's resistance. **[hypothesis]** as an estimate of the
    /// original's `func_ov024_021fa7ec` (which also weighs tension, families, metal, status):
    /// the encyclopedia's rule of 60 % of the least and 40 % of the most is applied by the
    /// caller.
    fn estimate(&self, i: usize, skill: &Skill, j: usize) -> Option<(f32, f32)> {
        use super::model::{Amount, ScaleStat};
        let action = skill.action.as_ref().ok()?;
        let user = &self.party[i].fighter;
        let target = &self.monsters[j].fighter;
        let (mut least, mut most) = match action.amount {
            Amount::Blow { multiplier } => {
                let attack = user.attack as f32 * multiplier;
                let base = (attack - target.defence as f32 / 2.0) / 2.0;
                if base <= 0.0 {
                    (0.0, 0.0)
                } else if base <= attack / 16.0 {
                    (0.0, attack / 16.0)
                } else {
                    (base - base / 16.0 - 1.0, base + base / 16.0 + 1.0)
                }
            }
            Amount::Range(range) => match range.scaling {
                Some(stat) => {
                    let number = match stat {
                        ScaleStat::Might => user.magical_might,
                        ScaleStat::Mending => user.magical_mending,
                    } as f32;
                    let span = (f32::from(range.hi) - f32::from(range.lo)).max(1.0);
                    let along = ((number - f32::from(range.lo)) / span).clamp(0.0, 1.0);
                    let least = f32::from(range.party_min);
                    let amount = least + along * (f32::from(range.party_max) - least);
                    (amount, amount)
                }
                None => (f32::from(range.party_min), f32::from(range.party_max)),
            },
        };
        if (1..=21).contains(&action.element) && action.element != 8 {
            let resistance = f32::from(target.resistances[usize::from(action.element) - 1]) / 100.0;
            least *= resistance;
            most *= resistance;
        }
        if action.max_damage > 0 {
            let cap = f32::from(action.max_damage);
            least = least.min(cap);
            most = most.min(cap);
        }
        Some((least, most))
    }

    /// What `skill` is worth against `target`, summed over the monsters it reaches: 60 % of the
    /// least and 40 % of the most, the least alone for Show No Mercy.
    fn damage_score(&self, i: usize, skill: &Skill, target: usize, least_only: bool) -> f32 {
        let reached: Vec<usize> = match skill.reach {
            3 => self.monsters_standing(),
            4 => self
                .monsters_standing()
                .into_iter()
                .filter(|&j| self.monsters[j].group == self.monsters[target].group)
                .collect(),
            _ => vec![target],
        };
        reached
            .into_iter()
            .filter_map(|j| self.estimate(i, skill, j))
            .map(|(least, most)| {
                if least_only {
                    least
                } else {
                    0.6 * least + 0.4 * most
                }
            })
            .sum()
    }

    /// The monster `skill` should aim at: one it is sure to finish first, otherwise where it
    /// does the most, the more wounded winning a tie. **[hypothesis]** (the original keeps the
    /// per-target scores of `func_ov024_021fb490`; the encyclopedia says only that a monster it
    /// can kill comes first).
    fn best_target(&self, i: usize, skill: &Skill, least_only: bool) -> Option<(usize, f32)> {
        let mut best: Option<(usize, f32, bool)> = None;
        for j in self.monsters_standing() {
            let (least, _) = self.estimate(i, skill, j)?;
            let kills = least >= self.monsters[j].fighter.hp as f32;
            let score = self.damage_score(i, skill, j, least_only);
            let better =
                match best {
                    None => true,
                    Some((k, s, killed)) => {
                        (kills, score, std::cmp::Reverse(self.monsters[j].fighter.hp)).partial_cmp(
                            &(killed, s, std::cmp::Reverse(self.monsters[k].fighter.hp)),
                        ) == Some(std::cmp::Ordering::Greater)
                    }
                };
            if better {
                best = Some((j, score, kills));
            }
        }
        best.map(|(j, score, _)| (j, score))
    }

    /// `func_ov024_021f8628`: the plain Attack on the standing monster with the lowest share of
    /// its HP, one that is above `1.1` never being picked (`uRam021f8758` = `0x3f8ccccd`); the
    /// first of the lowest wins.
    fn weakest_monster(&self) -> Option<usize> {
        let mut best: Option<(usize, f32)> = None;
        for j in self.monsters_standing() {
            let share = hp_share(&self.monsters[j].fighter);
            if share < best.map_or(1.1, |(_, s)| s) {
                best = Some((j, share));
            }
        }
        best.map(|(j, _)| j)
    }

    /// The heal: the standing ally with the lowest HP share, if that is under the tactic's
    /// threshold, and the single-target heal the member can pay for that restores the most of
    /// what is missing (the cheaper one on a tie). **[hypothesis]** for the choice among several
    /// heals: the original scores each against the allies below the threshold
    /// (`func_ov024_021f9874`, the `local_d0` slot) with a cost term that was not decoded. A
    /// heal that reaches several allies is not modelled.
    fn heal_choice(&self, i: usize, kit: &TacticKit, below: f32) -> Option<(Skill, usize)> {
        let mut wounded: Option<(usize, f32)> = None;
        for a in self.party_standing() {
            let share = hp_share(&self.party[a].fighter);
            if wounded.is_none_or(|(_, s)| share < s) {
                wounded = Some((a, share));
            }
        }
        let (ally, share) = wounded?;
        if share >= below {
            return None;
        }
        let fighter = &self.party[ally].fighter;
        let missing = (fighter.max_hp - fighter.hp).max(0) as f32;
        let mut best: Option<(&Skill, f32, u8)> = None;
        for skill in &kit.spells {
            let Ok(action) = &skill.action else { continue };
            if action.kind != 2 || skill.aims != 2 || skill.reach != 2 {
                continue;
            }
            if i32::from(action.mp_cost) > self.party[i].fighter.mp {
                continue;
            }
            let amount = match action.amount {
                super::model::Amount::Range(range) => match range.scaling {
                    Some(_) => {
                        let user = &self.party[i].fighter;
                        let span = (f32::from(range.hi) - f32::from(range.lo)).max(1.0);
                        let along = ((user.magical_mending as f32 - f32::from(range.lo)) / span)
                            .clamp(0.0, 1.0);
                        f32::from(range.party_min)
                            + along * (f32::from(range.party_max) - f32::from(range.party_min))
                    }
                    None => (f32::from(range.party_min) + f32::from(range.party_max)) / 2.0,
                },
                super::model::Amount::Blow { .. } => continue,
            };
            let worth = amount.min(missing);
            if best.is_none_or(|(_, w, c)| worth > w || (worth == w && action.mp_cost < c)) {
                best = Some((skill, worth, action.mp_cost));
            }
        }
        best.map(|(skill, _, _)| (skill.clone(), ally))
    }

    /// What a party member under a tactic does at its turn (`func_ov000_0215767c` calls
    /// `func_ov024_021f8f20` before the status roll; EU = USA for overlays).
    ///
    /// The draws, in the original's order: `func_ov024_021f7478` rolls the wants once
    /// (`NextRandomFloat01`, whose value is dropped; 21 × `NextRandomMax(100)`, a want coming
    /// out below its chance; 21 × `NextRandomBetween(low, high)`, the weight; one
    /// `NextRandomFloatBetween(0, 0.9)`, kept at `[ai + 0x30]`), then the handler of the tactic
    /// chooses without drawing. Every want past the zeroth gates an action the battle does not
    /// model (status, death, buffs, protections, the Fources), so the flags are drawn and
    /// reported but decide nothing here.
    ///
    /// # Errors
    /// [`BattleError::Invalid`] for a Follow Orders kit (that member is the player's).
    pub(super) fn tactic_turn(
        &mut self,
        i: usize,
        kit: &TacticKit,
    ) -> Result<TacticChoice, super::round::BattleError> {
        use super::round::{BattleError, Target};
        let Some(tactic) = kit.tactic else {
            // `func_ov024_021f8f20`: a value of 6 or more goes to `func_ov024_021f8628` at once.
            let weakest = self
                .weakest_monster()
                .ok_or(BattleError::Invalid("no monster left to attack"))?;
            return Ok(TacticChoice {
                action: kit.attack.number,
                target: Target::Monster(weakest),
                wants: [false; WANTS],
                weights: [0; WANTS],
                length: 0,
                slot: TacticSlot::Weakest,
            });
        };
        if tactic == Tactic::FollowOrders {
            return Err(BattleError::Invalid(
                "Follow Orders takes the player's command",
            ));
        }
        let length = self.battle_length();
        let living = self.party_standing().len() as i32;
        self.rng.next_float01();
        let mut wants = [false; WANTS];
        for (k, row) in kit.wants.iter().enumerate() {
            wants[k] = self.rng.next_max(100) < i32::from(row[0]);
            if length < i32::from(row[1]) * living / 10 {
                wants[k] = false;
            }
        }
        let mut weights = [0u8; WANTS];
        for (k, row) in kit.wants.iter().enumerate() {
            weights[k] = self.rng.next_between(i32::from(row[2]), i32::from(row[3])) as u8;
        }
        self.rng.next_float_between(0.0, 0.9);

        let choice = |action: u16, target: Target, slot: TacticSlot| TacticChoice {
            action,
            target,
            wants,
            weights,
            length,
            slot,
        };
        // The handlers' order: the heal first (`Don't Use MP` has none: a heal costs MP), then
        // what the tactic and the battle's length allow.
        if tactic != Tactic::DontUseMp
            && let Some((skill, ally)) = self.heal_choice(i, kit, HEAL_BELOW[tactic as usize])
        {
            return Ok(choice(skill.number, Target::Party(ally), TacticSlot::Heal));
        }
        let least_only = tactic == Tactic::ShowNoMercy;
        let wants_damage_slot = match tactic {
            Tactic::ShowNoMercy => true,
            Tactic::FightWisely => length >= 4,
            Tactic::MixItUp => length >= 2,
            // Focus On Healing goes to the protections and then the plain attack; Don't Use MP
            // takes the best action that costs nothing, which is the plain attack.
            Tactic::FocusOnHealing | Tactic::DontUseMp | Tactic::FollowOrders => false,
        };
        if wants_damage_slot {
            let mut best: Option<(&Skill, usize, f32)> = None;
            let attackers = std::iter::once(&kit.attack).chain(kit.spells.iter());
            for skill in attackers {
                let Ok(action) = &skill.action else { continue };
                if action.kind != 1
                    || skill.aims != 1
                    || i32::from(action.mp_cost) > self.party[i].fighter.mp
                {
                    continue;
                }
                let Some((target, score)) = self.best_target(i, skill, least_only) else {
                    continue;
                };
                if score > 0.0 && best.is_none_or(|(_, _, s)| score > s) {
                    best = Some((skill, target, score));
                }
            }
            if let Some((skill, target, _)) = best {
                return Ok(choice(
                    skill.number,
                    Target::Monster(target),
                    TacticSlot::Damage,
                ));
            }
        } else if let Some((target, score)) = self.best_target(i, &kit.attack, least_only)
            && score > 0.0
        {
            return Ok(choice(
                kit.attack.number,
                Target::Monster(target),
                TacticSlot::Attack,
            ));
        }
        let weakest = self
            .weakest_monster()
            .ok_or(BattleError::Invalid("no monster left to attack"))?;
        Ok(choice(
            kit.attack.number,
            Target::Monster(weakest),
            TacticSlot::Weakest,
        ))
    }
}
