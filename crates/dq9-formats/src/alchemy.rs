//! The alchemy recipe table: `data/bin/recipe.gp2`, member `recipe_<lg>.bin` (`docs/re/alchemy.md`).
//!
//! The file is a Level-5 record table ([`Table`]): a `0x66` record holding the record count and
//! `count` `0x67` records of twenty integers. Overlay 6 converts each `0x67` record into a
//! 32-byte internal record (`func_02071874`, EU `0x02071884`) and looks recipes up by their
//! number (`func_02071d60`, `0x02071d70`). The layout of those twenty values is read in
//! `docs/re/alchemy.md`.

use crate::table::{Table, Value};
use nds_rom::{Error, Result};

/// Recipe numbers are 1 to 471 (the retail table has 470 records: 359 is absent).
pub const MAX_RECIPE_NUMBER: usize = 471;
/// Fields of one `0x67` recipe record.
const RECIPE_FIELDS: usize = 20;
const KIND_COUNT: u16 = 0x66;
const KIND_RECIPE: u16 = 0x67;

/// One ingredient slot of a recipe (`+4`/`+6`/`+8` item, count nibble in the internal record).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Ingredient {
    /// Item id; 0 for an absent slot.
    pub item: u16,
    /// Copies needed, 0 for an absent slot.
    pub count: u8,
}

/// One recipe: the twenty values of `recipe_<lg>.bin` decoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Recipe {
    /// Recipe number (field 0, the lookup key, 1 to 471).
    pub number: u16,
    /// Item the recipe makes (field 1).
    pub result: u16,
    /// Up to three ingredient slots (fields 2 to 7), absent slots have item 0 and count 0.
    pub ingredients: [Ingredient; 3],
    /// Character stat the chance scales with (field 8): 0 none, 1 strength, 2 resilience,
    /// 3 agility, 4 deftness, 5 charm, 6 magical mending, 7 magical might, 8 max HP,
    /// 9 max MP (`ov_006::02153f24`'s switch).
    pub stat: u8,
    /// Minimum success per cent (field 9; 100 on the ordinary recipes).
    pub min_chance: u8,
    /// Maximum success per cent (field 10).
    pub max_chance: u8,
    /// Stat value reaching `min_chance` (field 11).
    pub stat_min: u16,
    /// Stat value reaching `max_chance` (field 12).
    pub stat_max: u16,
    /// Field 13 (0 or 1 on the retail table); read on the recipe record, not interpreted.
    pub field13: u8,
    /// Result item category (field 14; the Alchenomicon's grouping, EU only).
    pub category: u8,
    /// Result item subtype (field 15; the Alchenomicon's By Type grouping, EU only).
    pub subtype: u8,
    /// The better recipe an alchemiracle reaches (field 16), `None` when `-1`.
    pub better: Option<u16>,
    /// The recipe an alchemiracle falls back to / that only comes out by alchemiracle
    /// (field 17), `None` when `-1`.
    pub fallback: Option<u16>,
    /// By Type display rank (field 18).
    pub rank_type: u16,
    /// By Name display rank (field 19).
    pub rank_name: u16,
}

impl Recipe {
    /// Number of present ingredient slots.
    pub fn ingredient_count(&self) -> usize {
        self.ingredients
            .iter()
            .filter(|slot| slot.item != 0)
            .count()
    }

    /// Whether the Alchenomicon lists the recipe itself: `func_0207200c`/`func_0207218c` skip
    /// records whose fallback (field 17) is positive, the 22 superior-only halves.
    pub fn listed(&self) -> bool {
        self.fallback.is_none()
    }
}

/// The recipe table: `data/bin/recipe.gp2` member `recipe_<lg>.bin`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecipeTable {
    recipes: Vec<Recipe>,
}

impl RecipeTable {
    /// Parses `recipe_<lg>.bin`.
    ///
    /// # Errors
    /// [`Error::Malformed`] when the table is not a record table, the declared count does not
    /// match the `0x67` records, a record lacks its twenty integers, a number repeats or is
    /// outside 1..=471, an ingredient/count pair disagrees, a chance range is inconsistent,
    /// the stat selector is above 9, or a `better`/`fallback` names an absent recipe.
    pub fn parse(data: &[u8]) -> Result<Self> {
        let table = Table::parse(data)?;
        let mut declared = None;
        let mut recipes = Vec::new();
        let mut seen = vec![false; MAX_RECIPE_NUMBER + 1];
        for record in &table.records {
            match record.kind {
                KIND_COUNT => {
                    let count = int(record.values.first())
                        .ok_or(Error::Malformed("alchemy count record without a value"))?;
                    declared = Some(count);
                }
                KIND_RECIPE => {
                    let recipe = parse_recipe(&record.values, &mut seen)?;
                    recipes.push(recipe);
                }
                _ => {}
            }
        }
        let declared = declared.ok_or(Error::Malformed("alchemy table without a count record"))?;
        if declared != recipes.len() {
            return Err(Error::Malformed(
                "alchemy count does not match the recipe records",
            ));
        }
        if recipes.is_empty() {
            return Err(Error::Malformed("alchemy table without recipes"));
        }
        for recipe in &recipes {
            for link in [recipe.better, recipe.fallback].into_iter().flatten() {
                if usize::from(link) > MAX_RECIPE_NUMBER || !seen[usize::from(link)] {
                    return Err(Error::Malformed("alchemy recipe link names no recipe"));
                }
            }
        }
        Ok(Self { recipes })
    }

    pub fn recipes(&self) -> &[Recipe] {
        &self.recipes
    }

    pub fn recipe(&self, number: u16) -> Option<&Recipe> {
        self.recipes.iter().find(|recipe| recipe.number == number)
    }

    /// The recipes the Alchenomicon lists (448: the 470 minus the 22 superior-only halves).
    pub fn listed(&self) -> impl Iterator<Item = &Recipe> {
        self.recipes.iter().filter(|recipe| recipe.listed())
    }

    /// Try Your Luck's matcher (`func_02071da4`, `0x02071db4` on the EU ROM): the first
    /// recipe whose present ingredient slots match the chosen items' quantities exactly, as
    /// the same positive multiple of its own counts. Returns the recipe number and that
    /// multiplier (the number of dishes the ingredients make).
    pub fn match_ingredients(&self, selected: &[(u16, u8)]) -> Option<(u16, u8)> {
        let selected: Vec<(u16, u8)> = selected
            .iter()
            .copied()
            .filter(|&(item, count)| item != 0 && count != 0)
            .collect();
        if selected.is_empty() || selected.len() > 3 {
            return None;
        }
        for recipe in &self.recipes {
            let slots: Vec<Ingredient> = recipe
                .ingredients
                .iter()
                .copied()
                .filter(|slot| slot.item != 0)
                .collect();
            if slots.len() != selected.len() {
                continue;
            }
            let mut multiplier = None;
            let mut ok = true;
            for &(item, count) in &selected {
                let Some(slot) = slots.iter().find(|slot| slot.item == item) else {
                    ok = false;
                    break;
                };
                if count % slot.count != 0 {
                    ok = false;
                    break;
                }
                let times = count / slot.count;
                match multiplier {
                    None if times > 0 => multiplier = Some(times),
                    Some(expected) if expected == times => {}
                    _ => {
                        ok = false;
                        break;
                    }
                }
            }
            if ok && let Some(times) = multiplier {
                return Some((recipe.number, times));
            }
        }
        None
    }
}

fn int(value: Option<&Value<'_>>) -> Option<usize> {
    match value? {
        Value::Int(v) => Some(*v as usize),
        _ => None,
    }
}

fn field(values: &[Value<'_>], index: usize) -> Result<usize> {
    int(values.get(index)).ok_or(Error::Malformed("alchemy recipe field is not an integer"))
}

fn u16_field(values: &[Value<'_>], index: usize) -> Result<u16> {
    u16::try_from(field(values, index)?).map_err(|_| Error::Malformed("alchemy recipe field range"))
}

fn u8_field(values: &[Value<'_>], index: usize) -> Result<u8> {
    u8::try_from(field(values, index)?).map_err(|_| Error::Malformed("alchemy recipe field range"))
}

fn parse_recipe(values: &[Value<'_>], seen: &mut [bool]) -> Result<Recipe> {
    if values.len() != RECIPE_FIELDS {
        return Err(Error::Malformed(
            "alchemy recipe record does not hold 20 values",
        ));
    }
    let number = u16_field(values, 0)?;
    if number == 0 || usize::from(number) > MAX_RECIPE_NUMBER {
        return Err(Error::Malformed("alchemy recipe number out of range"));
    }
    if core::mem::replace(&mut seen[usize::from(number)], true) {
        return Err(Error::Malformed("alchemy recipe number repeats"));
    }
    let result = u16_field(values, 1)?;
    if result == 0 {
        return Err(Error::Malformed("alchemy recipe without a result"));
    }
    let ingredients = [
        ingredient(values, 2, 3)?,
        ingredient(values, 4, 5)?,
        ingredient(values, 6, 7)?,
    ];
    if ingredients[0].item == 0 {
        return Err(Error::Malformed(
            "alchemy recipe without a first ingredient",
        ));
    }
    let stat = u8_field(values, 8)?;
    if stat > 9 {
        return Err(Error::Malformed(
            "alchemy recipe stat selector out of range",
        ));
    }
    let min_chance = u8_field(values, 9)?;
    let max_chance = u8_field(values, 10)?;
    if min_chance > max_chance || max_chance > 100 {
        return Err(Error::Malformed("alchemy recipe chance range"));
    }
    let stat_min = u16_field(values, 11)?;
    let stat_max = u16_field(values, 12)?;
    if stat != 0 && stat_max <= stat_min {
        return Err(Error::Malformed("alchemy recipe stat range"));
    }
    let link = |index: usize| -> Result<Option<u16>> {
        let value = field(values, index)?;
        if value == u32::MAX as usize || value == 0xffff {
            Ok(None)
        } else {
            let number = u16::try_from(value)
                .map_err(|_| Error::Malformed("alchemy recipe link out of range"))?;
            Ok(Some(number))
        }
    };
    Ok(Recipe {
        number,
        result,
        ingredients,
        stat,
        min_chance,
        max_chance,
        stat_min,
        stat_max,
        field13: u8_field(values, 13)?,
        category: u8_field(values, 14)?,
        subtype: u8_field(values, 15)?,
        better: link(16)?,
        fallback: link(17)?,
        rank_type: u16_field(values, 18)?,
        rank_name: u16_field(values, 19)?,
    })
}

fn ingredient(values: &[Value<'_>], item_index: usize, count_index: usize) -> Result<Ingredient> {
    let item = u16_field(values, item_index)?;
    let count = u8_field(values, count_index)?;
    if (item == 0) != (count == 0) {
        return Err(Error::Malformed(
            "alchemy ingredient item and count disagree",
        ));
    }
    Ok(Ingredient { item, count })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::table::Record;

    fn record(kind: u16, values: &[u32]) -> Record<'static> {
        Record {
            kind,
            values: values.iter().copied().map(Value::Int).collect(),
        }
    }

    fn table(records: &[Record<'static>]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&(records.len() as u32).to_le_bytes());
        let pool = 16
            + records
                .iter()
                .map(|r| {
                    let types = r.values.len().div_ceil(4);
                    (3 + types).next_multiple_of(4) + r.values.len() * 4
                })
                .sum::<usize>();
        out.extend_from_slice(&(pool as u32).to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        for record in records {
            out.extend_from_slice(&record.kind.to_le_bytes());
            out.push(record.values.len() as u8);
            let types = record.values.len().div_ceil(4);
            out.extend(std::iter::repeat_n(0x55u8, types));
            let header_len = (3 + types).next_multiple_of(4);
            out.resize(out.len() + header_len - (3 + types), 0xff);
            for value in &record.values {
                out.extend_from_slice(&value.int().to_le_bytes());
            }
        }
        out.resize(pool, 0xff);
        out
    }

    fn values() -> Vec<u32> {
        vec![
            1,
            20000,
            20001,
            1,
            20002,
            2,
            0,
            0,
            0,
            100,
            100,
            0,
            0,
            0,
            0,
            1,
            0xffff_ffff,
            0xffff_ffff,
            1,
            1,
        ]
    }

    #[test]
    fn parses_the_twenty_fields_and_the_lists() {
        let data = table(&[record(0x66, &[1]), record(0x67, &values())]);
        let recipes = RecipeTable::parse(&data).unwrap();
        assert_eq!(recipes.recipes().len(), 1);
        let recipe = recipes.recipe(1).unwrap();
        assert_eq!(recipe.result, 20000);
        assert_eq!(
            recipe.ingredients[0],
            Ingredient {
                item: 20001,
                count: 1
            }
        );
        assert_eq!(
            recipe.ingredients[1],
            Ingredient {
                item: 20002,
                count: 2
            }
        );
        assert_eq!(recipe.ingredients[2], Ingredient::default());
        assert!(recipe.listed());
        assert!(recipe.better.is_none() && recipe.fallback.is_none());
    }

    #[test]
    fn rejects_a_mismatched_count_or_field() {
        let mut bad = values();
        bad[3] = 0;
        let data = table(&[record(0x66, &[1]), record(0x67, &bad)]);
        assert!(RecipeTable::parse(&data).is_err());
        let data = table(&[record(0x66, &[2]), record(0x67, &values())]);
        assert!(RecipeTable::parse(&data).is_err());
        let data = table(&[record(0x66, &[1]), record(0x67, &values()[..19])]);
        assert!(RecipeTable::parse(&data).is_err());
    }

    #[test]
    fn matches_exact_multiples_like_try_your_luck() {
        let data = table(&[record(0x66, &[1]), record(0x67, &values())]);
        let recipes = RecipeTable::parse(&data).unwrap();
        assert_eq!(
            recipes.match_ingredients(&[(20001, 2), (20002, 4)]),
            Some((1, 2))
        );
        assert_eq!(recipes.match_ingredients(&[(20001, 1), (20002, 4)]), None);
    }
}
