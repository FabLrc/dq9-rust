//! The Krak Pot's rules (overlay 6, `ov_006::021536e0`…): the recipe table lookups, the
//! success chance and alchemiracle roll, the ingredient consumption and the recipe book the
//! save's `Alchemy` block holds (`docs/re/alchemy.md`).
//!
//! Pure and deterministic: the caller supplies the ROM recipe table, the party whose bag and
//! held items are used, the save's `Records` counters and the world's [`Random`] generator (the
//! original draws from `GetBTRandom`). Refusals change nothing: the unknown recipe, missing
//! ingredients and a full bag are checked before the roll, the ingredients and the progress.

use core::ops::Range;
use std::collections::BTreeMap;

use dq9_formats::alchemy::{Recipe, RecipeTable};
use dq9_formats::save::{ALCHEMY_ENTRY_COUNT, Slot, SlotMut};

use crate::battle::Random;
use crate::party::{Bag, Character, HELD_ITEMS, Party};
use crate::records::Records;

/// Cap of the "times alchemy performed" counter (`uRam02153e50`, 99,999, `ov_006::02153cbc`).
pub const ALCHEMY_MAX_PERFORMED: u32 = 99_999;
/// Most dishes one confirmation cooks (`ov_006::021599c0`: the count stays in 1..=9).
pub const ALCHEMY_MAX_QUANTITY: u8 = 9;
/// Alchemy entries found cap (`func_020a0434`, the records field's 9 bits and cap 500).
const MAX_ALCHENOMICON_FOUND: u16 = 500;

/// A recipe's two flags in the save's `Alchemy` block, as the original's 4-byte entry
/// (`func_020ac234`): bit 0 "made" (counted in the 448-recipe Alchenomicon total) and bit 1
/// "discovered".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Progress {
    pub made: bool,
    pub discovered: bool,
}

impl Progress {
    fn any(self) -> bool {
        self.made || self.discovered
    }
}

/// The save's `Alchemy` block entries (`GameState+0x7ac4`, 471 words of `u16`, stored first
/// empty slot, as `func_020ac104` does). Word layout: recipe number in bits 2–15, bit 0
/// discovered, bit 1 made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alchemy {
    words: Vec<u16>,
}

impl Default for Alchemy {
    fn default() -> Self {
        Self {
            words: vec![0; ALCHEMY_ENTRY_COUNT],
        }
    }
}

impl Alchemy {
    /// Reads the 471 entries of a save slot.
    pub fn from_slot(slot: &Slot<'_>) -> Self {
        let words = (0..ALCHEMY_ENTRY_COUNT)
            .map(|index| slot.alchemy_entry(index).unwrap_or(0))
            .collect();
        Self { words }
    }

    /// The raw entries as stored in the save.
    pub fn words(&self) -> &[u16] {
        &self.words
    }

    /// Writes the 471 entries back into the slot's `Alchemy` block.
    pub fn write_into(&self, slot: &mut SlotMut<'_>) -> Vec<Range<usize>> {
        slot.set_alchemy_entries(&self.words).into_iter().collect()
    }

    /// The flags recorded for recipe `number`, or the absent default.
    pub fn progress(&self, number: u16) -> Progress {
        self.words
            .iter()
            .map(|&word| decode(word))
            .find_map(|(id, progress)| (id == number).then_some(progress))
            .unwrap_or_default()
    }

    /// Whether any entry names recipe `number` (either flag).
    pub fn contains(&self, number: u16) -> bool {
        self.words
            .iter()
            .any(|&word| decode(word).0 == number && decode(word).0 != 0)
    }

    /// Number of entries recorded (non-empty words).
    pub fn entry_count(&self) -> usize {
        self.words
            .iter()
            .filter(|&&word| decode(word).0 != 0)
            .count()
    }

    /// How many of the 448 listed recipes are recorded as made (`ov_006::02154138`: entries with
    /// bit 0 set whose recipe has no fallback; written to `Records+0x10` bits 23–31).
    pub fn alchenomicon_found(&self, recipes: &RecipeTable) -> u16 {
        let mut count = 0u16;
        for recipe in recipes.listed() {
            let progress = self.progress(recipe.number);
            if progress.made {
                count = count.saturating_add(1);
            }
        }
        count.min(MAX_ALCHENOMICON_FOUND)
    }

    /// Marks recipe `number` with the given flags, merging into an existing entry or taking
    /// the first empty slot (`func_020ac104`). Returns the previous flags and whether it
    /// newly became "made" (the increment `func_020ac104` passes to `func_020a0434`).
    pub fn mark(&mut self, number: u16, made: bool, discovered: bool) -> (Progress, bool) {
        if number == 0 || usize::from(number) > 0x3fff {
            return (Progress::default(), false);
        }
        let mut slot = None;
        let mut first_empty = None;
        for (index, &word) in self.words.iter().enumerate() {
            let (id, progress) = decode(word);
            if id == number {
                slot = Some((index, progress));
                break;
            }
            if id == 0 && first_empty.is_none() {
                first_empty = Some(index);
            }
        }
        let (index, old) = slot
            .or_else(|| first_empty.map(|index| (index, Progress::default())))
            .unwrap_or((usize::MAX, Progress::default()));
        if index == usize::MAX {
            return (old, false);
        }
        let new = Progress {
            made: old.made || made,
            discovered: old.discovered || discovered,
        };
        self.words[index] = encode(number, new);
        (old, !old.made && new.made)
    }
}

fn decode(word: u16) -> (u16, Progress) {
    let number = (word >> 2) & 0x3fff;
    if number == 0 {
        return (0, Progress::default());
    }
    (
        number,
        Progress {
            made: word & 2 != 0,
            discovered: word & 1 != 0,
        },
    )
}

fn encode(number: u16, progress: Progress) -> u16 {
    debug_assert!(progress.any() || number == 0);
    (number << 2) | u16::from(progress.discovered) | (u16::from(progress.made) << 1)
}

/// The protagonist stats `ov_006::02153f24` reads for a stat-scaled recipe. Cases 1 to 7 are
/// the live member object's stat fields in order (strength, resilience, agility, deftness,
/// charm, magical mending, magical might; `docs/re/party.md` § "The character record"), 8 max
/// HP and 9 max MP.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ChanceStats {
    pub strength: u16,
    pub resilience: u16,
    pub agility: u16,
    pub deftness: u16,
    pub charm: u16,
    pub magical_mending: u16,
    pub magical_might: u16,
    pub max_hp: u16,
    pub max_mp: u16,
}

impl From<&Character> for ChanceStats {
    fn from(member: &Character) -> Self {
        Self {
            strength: member.stats.strength,
            resilience: member.stats.resilience,
            agility: member.stats.agility,
            deftness: member.stats.deftness,
            charm: member.stats.charm,
            magical_mending: member.stats.magical_mending,
            magical_might: member.stats.magical_might,
            max_hp: member.max_hp,
            max_mp: member.max_mp,
        }
    }
}

impl ChanceStats {
    fn at(&self, selector: u8) -> u16 {
        match selector {
            1 => self.strength,
            2 => self.resilience,
            3 => self.agility,
            4 => self.deftness,
            5 => self.charm,
            6 => self.magical_mending,
            7 => self.magical_might,
            8 => self.max_hp,
            9 => self.max_mp,
            _ => 0,
        }
    }
}

/// Success per cent of `recipe` for `stats` (`ov_006::02153f24`, EU `0x02153f44`). A recipe
/// with stat selector 0 is always 100; otherwise the chance interpolates in `f32` from
/// `min_chance` at `stat_min` to `max_chance` at `stat_max`, truncated, held to 0–100 and
/// then clamped to `[min_chance, max_chance]`.
pub fn success_chance(recipe: &Recipe, stats: &ChanceStats) -> u8 {
    if recipe.stat == 0 {
        return 100;
    }
    let span = f32::from(recipe.stat_max) - f32::from(recipe.stat_min);
    if span <= 0.0 {
        return recipe.min_chance;
    }
    let min = f32::from(recipe.min_chance);
    let max = f32::from(recipe.max_chance);
    let value = f32::from(stats.at(recipe.stat)) - f32::from(recipe.stat_min);
    let scaled = ((value * ((max - min) / span)) as i32 + i32::from(recipe.min_chance)) as i16;
    let mut chance = i32::from(scaled).clamp(0, 100);
    if chance <= i32::from(recipe.min_chance) {
        chance = i32::from(recipe.min_chance);
    }
    if i32::from(recipe.max_chance) <= chance {
        chance = i32::from(recipe.max_chance);
    }
    chance.clamp(0, 100) as u8
}

/// Copies of `item` the alchemy screen sees: the bag plus every party member's held items
/// (`ov_006::02158de0`; `func_02086afc` counts bag and held copies too).
pub fn available(party: &Party, item: u16) -> u32 {
    let held: u32 = party
        .members
        .iter()
        .flat_map(|member| member.held_items.iter().flatten())
        .filter(|&&held| held == item)
        .count() as u32;
    party.bag.count(item).saturating_add(held)
}

/// Whether the bag can take `copies` of `item` without losing any (`Bag::add_copies` clamps
/// an existing stack at 99 and starts no second stack).
fn can_store(bag: &Bag, item: u16, copies: u8) -> bool {
    if copies == 0 || item == 0 {
        return false;
    }
    if let Some(stack) = bag.slots().iter().find(|stack| stack.item == Some(item)) {
        return u16::from(stack.quantity) + u16::from(copies) <= u16::from(crate::party::BAG_STACK);
    }
    bag.slots().iter().any(|stack| stack.item.is_none())
}

fn take_held(party: &mut Party, item: u16, mut amount: u16) -> u16 {
    let mut removed = 0u16;
    'members: for member in &mut party.members {
        let mut slot = 0;
        while slot < HELD_ITEMS && amount > 0 {
            if member.held_items[slot] == Some(item) {
                // `HeldItem_ClearSlot` (`func_0208386c`): the slot empties and every later
                // slot shifts one rank down.
                for index in slot..HELD_ITEMS - 1 {
                    member.held_items[index] = member.held_items[index + 1];
                }
                member.held_items[HELD_ITEMS - 1] = None;
                amount -= 1;
                removed += 1;
                if amount == 0 {
                    break 'members;
                }
            } else {
                slot += 1;
            }
        }
    }
    removed
}

/// Consumes `amount` copies of `item`: the bag first, then held items (`Party_TakeItem`,
/// `0x02086d98`; the port has no separate equipment bags). Returns how many went.
fn consume(party: &mut Party, item: u16, amount: u16) -> u16 {
    let from_bag = u16::from(amount.min(u16::from(u8::MAX)) as u8);
    let removed = party.bag.remove(item, from_bag as u8) as u16;
    let left = amount.saturating_sub(removed);
    if left == 0 {
        return removed;
    }
    removed + take_held(party, item, left)
}

/// Why a craft was refused. Every refusal leaves the party, the progress and the records
/// untouched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CraftError {
    /// No recipe has that number (or its better recipe link names none).
    UnknownRecipe(u16),
    /// A craft needs 1 to 9 dishes.
    InvalidQuantity(u8),
    /// The party holds fewer copies of an ingredient than the craft needs.
    MissingIngredients { item: u16, need: u16, have: u32 },
    /// The bag cannot take all the produced copies without clamping or losing them.
    BagFull { item: u16, quantity: u8 },
}

impl core::fmt::Display for CraftError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::UnknownRecipe(number) => write!(f, "unknown alchemy recipe {number}"),
            Self::InvalidQuantity(quantity) => {
                write!(f, "alchemy quantity {quantity} is not 1 to 9")
            }
            Self::MissingIngredients { item, need, have } => {
                write!(f, "item {item}: need {need}, have {have}")
            }
            Self::BagFull { item, quantity } => {
                write!(f, "the bag cannot hold {quantity} of item {item}")
            }
        }
    }
}

impl std::error::Error for CraftError {}

/// What a successful craft did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CraftResult {
    /// The recipe that was attempted.
    pub recipe: u16,
    /// The item the pot produced (the better recipe's result on an alchemiracle).
    pub produced: u16,
    /// Dishes cooked.
    pub quantity: u8,
    /// Whether the alchemiracle rolled.
    pub alchemiracle: bool,
    /// Success chance the roll used (or the recipe's fixed chance; the better recipe's own
    /// record supplies an alchemiracle's chance).
    pub chance: u8,
    /// Total copies of each ingredient consumed, by item id.
    pub consumed: BTreeMap<u16, u16>,
}

/// Cooks `quantity` dishes of `recipe_number` (`ov_006::0215cc70` / `0215e69c` rules):
///
/// 1. the recipe and its ingredients must exist and the party must hold every ingredient
///    count times the quantity (`ov_006::02153a78`);
/// 2. the bag must be able to take every possible result;
/// 3. a recipe with a better recipe (`field16`) computes the chance from **that** recipe's
///    record, draws `GetBTRandom().next_max(10000) / 100` and succeeds when the draw is below
///    the chance; an ordinary recipe is deterministic with chance 100 and draws nothing;
/// 4. the ingredients are consumed (bag then held items), the produced item added to the
///    bag, the recipe flags recorded and `records.alchemy_performed` incremented, capped at
///    99,999.
pub fn craft(
    recipes: &RecipeTable,
    progress: &mut Alchemy,
    party: &mut Party,
    records: &mut Records,
    recipe_number: u16,
    quantity: u8,
    rng: &mut Random,
) -> Result<CraftResult, CraftError> {
    if quantity == 0 || quantity > ALCHEMY_MAX_QUANTITY {
        return Err(CraftError::InvalidQuantity(quantity));
    }
    let recipe = recipes
        .recipe(recipe_number)
        .ok_or(CraftError::UnknownRecipe(recipe_number))?;
    let better = match recipe.better {
        Some(number) => Some(
            recipes
                .recipe(number)
                .ok_or(CraftError::UnknownRecipe(number))?,
        ),
        None => None,
    };
    let mut needed = BTreeMap::new();
    for ingredient in recipe.ingredients.iter().filter(|slot| slot.count != 0) {
        let count = u16::from(ingredient.count) * u16::from(quantity);
        *needed.entry(ingredient.item).or_insert(0) += count;
    }
    for (&item, &need) in &needed {
        let have = available(party, item);
        if have < u32::from(need) {
            return Err(CraftError::MissingIngredients { item, need, have });
        }
    }
    if !can_store(&party.bag, recipe.result, quantity) {
        return Err(CraftError::BagFull {
            item: recipe.result,
            quantity,
        });
    }
    if let Some(better) = better
        && better.result != recipe.result
        && !can_store(&party.bag, better.result, quantity)
    {
        return Err(CraftError::BagFull {
            item: better.result,
            quantity,
        });
    }
    let stats = party
        .members
        .first()
        .map(ChanceStats::from)
        .unwrap_or_default();
    let chance = match better {
        Some(better) => success_chance(better, &stats),
        None => success_chance(recipe, &stats),
    };
    let alchemiracle = match better {
        Some(_) => {
            let draw = (rng.next_max(10_000) / 100) as u16;
            draw < u16::from(chance)
        }
        None => false,
    };
    let produced = match (alchemiracle, better) {
        (true, Some(better)) => better,
        _ => recipe,
    };
    let mut consumed = BTreeMap::new();
    for (&item, &need) in &needed {
        let taken = consume(party, item, need);
        debug_assert_eq!(taken, need, "preflight counted enough copies");
        consumed.insert(item, taken);
    }
    let added = party.bag.add_copies(produced.result, quantity);
    debug_assert!(added, "preflight checked the bag could take the result");
    let newly_made = if alchemiracle {
        if let Some(better) = better {
            progress.mark(better.number, true, true);
        }
        // The selected recipe is recorded as discovered only; `02154138` then recomputes the
        // alchenomicon count over the 448 listed recipes.
        progress.mark(recipe.number, false, true);
        records.alchenomicon_found = progress.alchenomicon_found(recipes);
        false
    } else {
        progress.mark(recipe.number, true, true).1
    };
    if newly_made {
        records.alchenomicon_found = records
            .alchenomicon_found
            .saturating_add(1)
            .min(MAX_ALCHENOMICON_FOUND);
    }
    records.alchemy_performed = records
        .alchemy_performed
        .saturating_add(1)
        .min(ALCHEMY_MAX_PERFORMED);
    Ok(CraftResult {
        recipe: recipe.number,
        produced: produced.result,
        quantity,
        alchemiracle,
        chance,
        consumed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_encode_and_decode_the_two_flags() {
        let mut alchemy = Alchemy::default();
        let (old, newly) = alchemy.mark(17, true, true);
        assert_eq!(old, Progress::default());
        assert!(newly);
        assert_eq!(
            alchemy.words()[0],
            (17 << 2) | 0b01 | (0b1 << 1),
            "number, discovered bit 0, made bit 1"
        );
        assert_eq!(
            alchemy.progress(17),
            Progress {
                made: true,
                discovered: true
            }
        );
        // Marking again merges and does not report a new made flag.
        let (old, newly) = alchemy.mark(17, true, false);
        assert!(old.made && !newly);
        // A second recipe takes the next empty slot.
        alchemy.mark(2, false, true);
        assert_eq!(alchemy.words()[1], (2 << 2) | 0b01);
        assert!(alchemy.contains(2));
        assert_eq!(alchemy.entry_count(), 2);
    }

    #[test]
    fn the_chance_interpolates_and_clamps() {
        let recipe = Recipe {
            number: 1,
            result: 1,
            ingredients: Default::default(),
            stat: 1,
            min_chance: 10,
            max_chance: 40,
            stat_min: 300,
            stat_max: 900,
            field13: 0,
            category: 0,
            subtype: 0,
            better: None,
            fallback: None,
            rank_type: 0,
            rank_name: 0,
        };
        let stats = |strength| ChanceStats {
            strength,
            ..Default::default()
        };
        assert_eq!(success_chance(&recipe, &stats(0)), 10);
        assert_eq!(success_chance(&recipe, &stats(300)), 10);
        assert_eq!(success_chance(&recipe, &stats(600)), 25);
        assert_eq!(success_chance(&recipe, &stats(900)), 40);
        assert_eq!(success_chance(&recipe, &stats(999)), 40);
    }
}
