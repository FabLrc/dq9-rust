//! The Krak Pot's Alchenomicon screen (`<RENKIN>`, overlay 6): the 448 listed recipes, a
//! recipe's ingredient counts and the craft.
//!
//! The tables, the craft rules and the save block are `dq9_formats::alchemy`,
//! `dq9_formats::save` and `dq9_core::alchemy`; the notes are `docs/re/alchemy.md` and the
//! screen's behaviour is in `docs/app/field-menu.md`.

use anyhow::{Context as _, Result};
use dq9_core::alchemy::{self, ChanceStats, CraftError};
use dq9_core::party::Party;
use dq9_formats::alchemy::RecipeTable;

use super::tables::archive_member;
use super::{Screen, Services, replace_tag};
use crate::talk::Button;

/// The screen's ROM tables, loaded once.
#[derive(Debug, Clone)]
pub(super) struct Data {
    pub recipes: RecipeTable,
    /// The listed recipe numbers in the Alchenomicon's By Name order (`rank_name`).
    pub order: Vec<u16>,
}

impl Data {
    pub(super) fn load(rom: &[u8]) -> Result<Self> {
        let bytes = archive_member(rom, "data/bin/recipe.gp2", "recipe_en.bin")?;
        let recipes = RecipeTable::parse(&bytes).context("parsing recipe_en.bin")?;
        let mut order: Vec<u16> = recipes.listed().map(|recipe| recipe.number).collect();
        order.sort_by_key(|&number| {
            recipes
                .recipe(number)
                .map_or((u16::MAX, u16::MAX), |recipe| {
                    (recipe.rank_name, recipe.number)
                })
        });
        Ok(Self { recipes, order })
    }
}

/// Where the Alchenomicon screen is: the recipe list or one recipe's detail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Stage {
    List,
    Detail(u16),
}

/// The screen's cursor, the selected recipe, the quantity and the last refusal/result line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct State {
    pub stage: Stage,
    pub cursor: usize,
    pub quantity: u8,
    pub message: Vec<u8>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            stage: Stage::List,
            cursor: 0,
            quantity: 1,
            message: Vec::new(),
        }
    }
}

impl Services {
    /// Loads the recipe table once.
    fn ensure_alchemy(&mut self, rom: &[u8]) -> Result<()> {
        if self.alchemy_data.is_none() {
            self.alchemy_data = Some(Data::load(rom)?);
        }
        Ok(())
    }

    /// Opens the Alchenomicon (the `<RENKIN>` facility).
    pub(super) fn open_alchemy(&mut self, rom: &[u8]) -> Result<()> {
        self.ensure_alchemy(rom)?;
        self.alchemy_view = Some(State::default());
        self.screen = Screen::Alchemy;
        Ok(())
    }

    fn recipe_name(&self, item: u16) -> Vec<u8> {
        let mut name = self.item_name(item);
        replace_tag(&mut name, b"<1>", b"'");
        replace_tag(&mut name, b"<,>", b",");
        name
    }

    fn close_alchemy(&mut self) {
        self.alchemy_view = None;
        self.close();
    }

    /// The recipe list's rows: `NNN  result name`, in the book's By Name order.
    pub(super) fn alchemy_rows(&self) -> Vec<(Vec<u8>, bool)> {
        let Some(data) = &self.alchemy_data else {
            return Vec::new();
        };
        data.order
            .iter()
            .filter_map(|&number| data.recipes.recipe(number))
            .map(|recipe| {
                let name = self.recipe_name(recipe.result);
                let mut label = format!("{:03}  ", recipe.number).into_bytes();
                label.extend_from_slice(&name);
                if self.alchemy.progress(recipe.number).made {
                    label.extend_from_slice(b"  [made]");
                }
                (label, true)
            })
            .collect()
    }

    /// The detail rows of `number`: the result, then every ingredient as `need x name (have n)`.
    pub(super) fn alchemy_detail_rows(&self, party: &Party, number: u16) -> Vec<(Vec<u8>, bool)> {
        let Some(data) = &self.alchemy_data else {
            return Vec::new();
        };
        let Some(recipe) = data.recipes.recipe(number) else {
            return Vec::new();
        };
        let quantity = self.alchemy_view.as_ref().map_or(1, |view| view.quantity);
        let mut rows = Vec::new();
        let mut result = format!("Result: x{quantity} ").into_bytes();
        result.extend_from_slice(&self.recipe_name(recipe.result));
        rows.push((result, true));
        for ingredient in recipe.ingredients.iter().filter(|slot| slot.item != 0) {
            let need = u16::from(ingredient.count) * u16::from(quantity);
            let have = alchemy::available(party, ingredient.item);
            let mut row = format!("{need} x ").into_bytes();
            row.extend_from_slice(&self.recipe_name(ingredient.item));
            row.extend_from_slice(format!("  (have {have})").as_bytes());
            rows.push((row, have >= u32::from(need)));
        }
        rows
    }

    /// The craft's success chance as the screen shows it: an alchemiracle recipe shows the
    /// better recipe's chance (the one the roll uses), an ordinary recipe 100.
    pub(super) fn alchemy_chance(&self, party: &Party, number: u16) -> u8 {
        let Some(data) = &self.alchemy_data else {
            return 0;
        };
        let Some(recipe) = data.recipes.recipe(number) else {
            return 0;
        };
        let stats = party
            .members
            .first()
            .map(ChanceStats::from)
            .unwrap_or_default();
        match recipe.better.and_then(|better| data.recipes.recipe(better)) {
            Some(better) => alchemy::success_chance(better, &stats),
            None => alchemy::success_chance(recipe, &stats),
        }
    }

    /// The detail screen's title and footer.
    pub(super) fn alchemy_detail_title(&self, number: u16) -> Vec<u8> {
        let Some(data) = &self.alchemy_data else {
            return b"Alchenomicon".to_vec();
        };
        let Some(recipe) = data.recipes.recipe(number) else {
            return b"Alchenomicon".to_vec();
        };
        let mut title = format!("Alchenomicon {number:03}: ").into_bytes();
        title.extend_from_slice(&self.recipe_name(recipe.result));
        title
    }

    pub(super) fn alchemy_detail_footer(&self, party: &Party, number: u16) -> Vec<u8> {
        let view = self.alchemy_view.as_ref();
        let quantity = view.map_or(1, |view| view.quantity);
        let message = view.map_or(&[][..], |view| view.message.as_slice());
        if !message.is_empty() {
            return message.to_vec();
        }
        let chance = self.alchemy_chance(party, number);
        format!("x{quantity}  chance {chance}%  Left/Right: qty  Enter: craft  X: back")
            .into_bytes()
    }

    pub(super) fn press_alchemy_list(&mut self, button: Button, party: &mut Party) {
        let Some(data) = &self.alchemy_data else {
            return;
        };
        let rows = data.order.len().max(1);
        let view = self.alchemy_view.get_or_insert_with(State::default);
        match button {
            Button::Up => view.cursor = (view.cursor + rows - 1) % rows,
            Button::Down => view.cursor = (view.cursor + 1) % rows,
            Button::Confirm => {
                if let Some(&number) = data.order.get(view.cursor) {
                    view.stage = Stage::Detail(number);
                    view.quantity = 1;
                    view.message.clear();
                }
            }
            Button::Cancel => self.close_alchemy(),
        }
        let _ = party;
    }

    pub(super) fn press_alchemy_detail(
        &mut self,
        button: Button,
        party: &mut Party,
        rng: &mut dq9_core::battle::Random,
    ) {
        let Some(view) = self.alchemy_view.clone() else {
            return;
        };
        let Stage::Detail(number) = view.stage else {
            return;
        };
        match button {
            Button::Confirm => {
                let Some(data) = self.alchemy_data.clone() else {
                    return;
                };
                let outcome = alchemy::craft(
                    &data.recipes,
                    &mut self.alchemy,
                    party,
                    &mut self.records,
                    number,
                    view.quantity,
                    rng,
                );
                let message = match outcome {
                    Ok(result) => {
                        self.progress_dirty = true;
                        let name = self.recipe_name(result.produced);
                        let mut line = if result.alchemiracle {
                            b"Alchemiracle! Made x".to_vec()
                        } else {
                            b"Made x".to_vec()
                        };
                        line.extend_from_slice(result.quantity.to_string().as_bytes());
                        line.push(b' ');
                        line.extend_from_slice(&name);
                        line
                    }
                    Err(CraftError::MissingIngredients { item, need, have }) => {
                        let mut line = b"Not enough: need ".to_vec();
                        line.extend_from_slice(need.to_string().as_bytes());
                        line.extend_from_slice(b" of ");
                        line.extend_from_slice(&self.recipe_name(item));
                        line.extend_from_slice(format!(", have {have}").as_bytes());
                        line
                    }
                    Err(CraftError::BagFull { .. }) => {
                        b"The bag is full - nothing was used.".to_vec()
                    }
                    Err(CraftError::UnknownRecipe(number)) => {
                        format!("Unknown recipe {number}.").into_bytes()
                    }
                    Err(CraftError::InvalidQuantity(quantity)) => {
                        format!("Cannot cook x{quantity}.").into_bytes()
                    }
                };
                if let Some(view) = &mut self.alchemy_view {
                    view.message = message;
                }
            }
            Button::Cancel => {
                if let Some(view) = &mut self.alchemy_view {
                    view.stage = Stage::List;
                    view.message.clear();
                }
            }
            Button::Up | Button::Down => {}
        }
    }

    /// Left/right on the detail screen changes the quantity 1 to 9.
    pub(super) fn alchemy_side(&mut self, right: bool) {
        if let Some(view) = &mut self.alchemy_view
            && matches!(view.stage, Stage::Detail(_))
        {
            view.quantity = if right {
                (view.quantity + 1).min(alchemy::ALCHEMY_MAX_QUANTITY)
            } else {
                view.quantity.saturating_sub(1).max(1)
            };
            view.message.clear();
        }
    }
}
