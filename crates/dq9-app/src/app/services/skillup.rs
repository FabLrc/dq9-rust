//! The field menu's Misc. → Allocate Skill Points screen: a member's free points are added to
//! the five skill trees of the current vocation, and the panels they reach are learned.
//!
//! The rules are `dq9_core::skillup`; the screen follows overlay 13 (`ov_013::021847c4`,
//! `ov_013::02186160`): up and down pick one of the vocation's five trees
//! (`func_020dd11c`), right adds a point to it and left takes one back (only points not yet
//! committed), a tree stops at 100 and the pool at 0, and the totals are written back once
//! (`ov_013::02184c8c`) before the walk (`func_0209a678`) names the panels now owned. The
//! words are `str_su_<lang>.nat` (tree names 101 to 126, title 10008, confirm 1001) and
//! `str_gskl` (the line said for each learned panel), the panel names `sta_skl`.
//!
//! **Not modelled**: the original's touch input and its Yes/No questions (messages 1000 and
//! 1001: leaving with points added asks first; here Confirm commits and X discards), the
//! member picker (the leader is allocated), the row layout and the stylus bar. Confirm with
//! nothing added is a port convenience: it adds the points the tree's next panel needs. The
//! learned line resolves `<ACTOR>`, `<val_1>`, `<str_2>` (the panel's name for an ability, else
//! message `100 + tree`) and `<str_3>` (the attribute, `0xCA`/`0xCE..`) **[hypothesis]**; any
//! other tag stays visible. No save is written: the menu changes the live party, as every other
//! field menu screen does.

use std::collections::BTreeMap;

use anyhow::{Context as _, Result};
use dq9_core::party::Party;
use dq9_core::skillup::{self, Refusal, VOCATION_TREE_SLOTS};
use dq9_formats::battle::skill::Panel;
use dq9_formats::battle::text::{BattleResult, Language, MessageTable};
use dq9_formats::save::SKILL_TREE_MAX;
use nds_rom::Rom;

use super::tables::{archive_member, copy_messages};
use super::{Effect, Notice, NoticeNext, Screen, Services};
use crate::app::status;
use crate::talk::Button;

/// `str_su` message numbers (`ov_013::02185424`, `ov_013::02185be0`).
mod line {
    /// The screen's title: "Allocate Skill Points".
    pub const TITLE: u16 = 10008;
    /// Tree `t` is named by `TREE_BASE + t` (`func_020e0434(.., tree + 100)`).
    pub const TREE_BASE: u16 = 100;
}

/// The words and the vocation table the screen reads, loaded once.
#[derive(Debug)]
pub(super) struct Words {
    /// `str_su`: tree names and the title.
    su: BTreeMap<u16, Vec<u8>>,
    /// `str_gskl`: the line said for a learned panel, by the panel's value 8.
    gskl: BTreeMap<u16, Vec<u8>>,
    /// `sta_skl`: panel names by panel id.
    names: BTreeMap<u16, Vec<u8>>,
    /// The five trees of each vocation (`func_020dd11c`).
    vocations: [[u8; VOCATION_TREE_SLOTS]; dq9_formats::level::VOCATION_COUNT],
}

impl Words {
    pub(super) fn load(rom: &[u8]) -> Result<Self> {
        let su = archive_member(rom, "data/bin/menu/str_su.gp2", "str_su_en.nat")?;
        let su = MessageTable::parse(&su).context("str_su")?;
        let suffix = Language::English.suffix();
        let gskl = archive_member(
            rom,
            "data/prm/str_gskl.gp2",
            &format!("str_gskl_{suffix}.bin"),
        )?;
        let gskl = BattleResult::parse(&gskl).context("str_gskl")?;
        let names = archive_member(
            rom,
            "data/bin/menu/sta_skl.gp2",
            &format!("sta_skl_{suffix}.bin"),
        )?;
        let names = BattleResult::parse(&names).context("sta_skl")?;
        let image = Rom::parse(rom).context("parsing the ROM")?;
        let arm9 = image.arm9().context("the ARM9")?;
        Ok(Self {
            su: copy_messages(su.numbers(), |id| su.message(id)),
            gskl: copy_messages(0..0x200, |id| gskl.message(id)),
            names: copy_messages(0..287, |id| names.message(id)),
            vocations: skillup::vocation_trees(&arm9.data, arm9.load_addr)
                .context("the vocation tree table")?,
        })
    }
}

/// The screen's state: a snapshot of the leader's pool and tree totals, and the points added to
/// each of the five trees since.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct State {
    /// The tree numbers of the vocation's slots, 0 for none.
    trees: [u8; VOCATION_TREE_SLOTS],
    /// The tree totals when the screen opened or last committed.
    base: [u8; VOCATION_TREE_SLOTS],
    /// Points added to each slot, not committed.
    pending: [u16; VOCATION_TREE_SLOTS],
    pool: u16,
}

impl State {
    fn new(party: &Party, words: &Words) -> Self {
        let member = party.members.first();
        let vocation = member.map_or(0, |m| usize::from(m.vocation));
        let trees = words.vocations.get(vocation).copied().unwrap_or_default();
        Self {
            trees,
            base: core::array::from_fn(|slot| {
                member.map_or(0, |m| {
                    m.skill_trees
                        .get(usize::from(trees[slot]))
                        .copied()
                        .unwrap_or(0)
                })
            }),
            pending: [0; VOCATION_TREE_SLOTS],
            pool: member.map_or(0, |m| m.skill_points),
        }
    }

    /// The pool minus what has been added (`ui+0x66c`).
    fn left(&self) -> u16 {
        self.pool - self.pending.iter().sum::<u16>()
    }

    fn total(&self, slot: usize) -> u16 {
        u16::from(self.base[slot]) + self.pending[slot]
    }

    /// Adds a point to `slot` when the tree is open, below 100 and the pool is not empty.
    fn add(&mut self, slot: usize) {
        if self.trees[slot] != 0 && self.left() > 0 && self.total(slot) < u16::from(SKILL_TREE_MAX)
        {
            self.pending[slot] += 1;
        }
    }

    fn remove(&mut self, slot: usize) {
        self.pending[slot] = self.pending[slot].saturating_sub(1);
    }
}

/// What the window draws.
pub(super) struct View {
    pub title: Vec<u8>,
    /// Label and whether the row is open.
    pub rows: Vec<(Vec<u8>, bool)>,
    pub cursor: usize,
    pub footer: Vec<u8>,
}

impl Services {
    /// Loads the screen's words once (the field menu's open).
    pub(super) fn ensure_skillup(&mut self, rom: &[u8]) -> Result<()> {
        if self.skillup_words.is_none() {
            self.skillup_words = Some(Box::new(Words::load(rom)?));
        }
        Ok(())
    }

    /// Misc. entry 2: opens the screen on the leader.
    pub(super) fn open_skillup(&mut self, party: &Party) {
        let Some(words) = &self.skillup_words else {
            self.show_text("The skill tables did not load.");
            return;
        };
        self.skillup = Some(State::new(party, words));
        self.screen = Screen::SkillUp;
        self.cursor = 0;
    }

    /// Left and right on the screen: takes back or adds one point on the selected tree.
    pub(super) fn skillup_side(&mut self, right: bool) {
        let slot = self.cursor.min(VOCATION_TREE_SLOTS - 1);
        if let Some(state) = &mut self.skillup {
            if right {
                state.add(slot);
            } else {
                state.remove(slot);
            }
        }
    }

    /// A command key on the screen.
    pub(super) fn press_skillup(&mut self, button: Button, party: &mut Party) -> Effect {
        let rows = VOCATION_TREE_SLOTS;
        match button {
            Button::Up => self.cursor = (self.cursor + rows - 1) % rows,
            Button::Down => self.cursor = (self.cursor + 1) % rows,
            Button::Cancel => {
                self.skillup = None;
                self.cursor = super::misc_line::ALLOCATE_ROW;
                self.screen = Screen::Misc;
            }
            Button::Confirm => self.skillup_confirm(party),
        }
        Effect::None
    }

    fn skillup_confirm(&mut self, party: &mut Party) {
        let slot = self.cursor.min(VOCATION_TREE_SLOTS - 1);
        let Some(state) = self.skillup.as_mut() else {
            return;
        };
        let (Some(data), Some(words)) = (&self.data, &self.skillup_words) else {
            return;
        };
        if state.pending.iter().all(|&points| points == 0) {
            // Nothing added: stage what the next panel of the tree needs, if the pool pays it.
            let tree = state.trees[slot];
            if let Some(cost) = skillup::next_cost(&data.skills, tree, state.base[slot]) {
                let need = u16::from(cost) - u16::from(state.base[slot]);
                if tree != 0 && need <= state.left() {
                    state.pending[slot] = need;
                }
            }
            return;
        }
        let table = data.skills.clone();
        let Some(member) = party.members.first_mut() else {
            return;
        };
        let mut unlocked = Vec::new();
        let mut refused = None;
        for (slot, &points) in state.pending.iter().enumerate() {
            if points == 0 {
                continue;
            }
            match skillup::invest(member, &table, state.trees[slot], points) {
                Ok(spend) => {
                    status(&format!(
                        "skill points: tree {} +{} -> {}, pool {}, learned {:?}",
                        spend.tree,
                        spend.points,
                        spend.total,
                        member.skill_points,
                        spend.unlocked.iter().map(|u| u.panel).collect::<Vec<_>>()
                    ));
                    unlocked.extend(spend.unlocked);
                }
                Err(reason) => refused = Some(reason),
            }
        }
        let first = unlocked
            .first()
            .and_then(|u| table.at(u.panel))
            .map(|panel| self.learned_line(panel, &self.name(0), unlocked.len()));
        // The snapshot follows the committed totals.
        let fresh = State::new(party, words);
        self.skillup = Some(fresh);
        if let Some(reason) = refused {
            self.show_text(match reason {
                Refusal::PoolShort => "Not enough skill points.",
                Refusal::TreeFull => "That skill tree is full.",
                Refusal::NoPoints | Refusal::InvalidTree => "That tree cannot take points.",
            });
        } else if let Some(text) = first {
            self.notice = Some(Notice {
                text,
                values: Vec::new(),
                target: None,
                vocation: None,
                next: NoticeNext::Return,
                return_screen: Screen::SkillUp,
            });
            self.screen = Screen::Notice;
        }
    }

    /// The line said for the first learned panel (`str_gskl`, by the panel's value 8), with the
    /// member's name and the panel's words; `count` panels learned adds how many more.
    fn learned_line(&self, panel: &Panel, actor: &[u8], count: usize) -> Vec<u8> {
        let Some(words) = &self.skillup_words else {
            return Vec::new();
        };
        let mut text = words
            .gskl
            .get(&u16::from(panel.message))
            .cloned()
            .unwrap_or_else(|| format!("{} learns panel {}!", "<ACTOR>", panel.place).into_bytes());
        let ability = words.names.get(&panel.place).cloned().unwrap_or_default();
        let noun = if panel.effect == 1 {
            ability
        } else {
            words
                .gskl
                .get(&(100 + u16::from(panel.tree)))
                .cloned()
                .unwrap_or_default()
        };
        let attribute = match panel.effect {
            2 => Some(0xca),
            6..=10 => Some(0xce + u16::from(panel.effect - 6)),
            _ => None,
        };
        super::replace_tag(&mut text, b"<Cap>", b"");
        super::replace_tag(&mut text, b"<ACTOR>", actor);
        super::replace_tag(&mut text, b"<1>", b"'");
        super::replace_tag(&mut text, b"<val_1>", panel.amount.to_string().as_bytes());
        if !noun.is_empty() {
            super::replace_tag(&mut text, b"<str_2>", &noun);
        }
        if let Some(name) = attribute.and_then(|id| words.gskl.get(&id)) {
            super::replace_tag(&mut text, b"<str_3>", name);
        }
        if count > 1 {
            text.extend_from_slice(format!("  (+{} more)", count - 1).as_bytes());
        }
        text
    }

    /// The window's title, rows, selected row and footer.
    pub(super) fn skillup_view(&self) -> View {
        let (Some(state), Some(words), Some(data)) =
            (&self.skillup, &self.skillup_words, &self.data)
        else {
            return View {
                title: b"Allocate Skill Points".to_vec(),
                rows: Vec::new(),
                cursor: 0,
                footer: Vec::new(),
            };
        };
        let mut title = words
            .su
            .get(&line::TITLE)
            .cloned()
            .unwrap_or_else(|| b"Allocate Skill Points".to_vec());
        title.extend_from_slice(format!("   Points: {}", state.left()).as_bytes());
        let mut rows = Vec::new();
        for slot in 0..VOCATION_TREE_SLOTS {
            let tree = state.trees[slot];
            if tree == 0 {
                rows.push((b"(no skill tree)".to_vec(), false));
                continue;
            }
            let mut label = words
                .su
                .get(&(line::TREE_BASE + u16::from(tree)))
                .cloned()
                .unwrap_or_else(|| format!("Tree {tree}").into_bytes());
            label.extend_from_slice(format!("  {}", state.base[slot]).as_bytes());
            if state.pending[slot] > 0 {
                label.extend_from_slice(
                    format!("+{}={}", state.pending[slot], state.total(slot)).as_bytes(),
                );
            }
            match skillup::next_cost(
                &data.skills,
                tree,
                u8::try_from(state.total(slot)).unwrap_or(SKILL_TREE_MAX),
            ) {
                Some(cost) => label.extend_from_slice(format!("  next {cost}").as_bytes()),
                None => label.extend_from_slice(b"  complete"),
            }
            rows.push((label, true));
        }
        let cursor = self.cursor.min(VOCATION_TREE_SLOTS - 1);
        let mut footer = b"L/R: points  Enter: confirm  X: back".to_vec();
        if let Some(panel) = next_panel(
            &data.skills.panels,
            state.trees[cursor],
            state.total(cursor),
        ) && let Some(name) = words.names.get(&panel.place)
        {
            footer = [
                b"Next: ".as_slice(),
                name.as_slice(),
                b"  ",
                footer.as_slice(),
            ]
            .concat();
        }
        super::replace_tag(&mut footer, b"<1>", b"'");
        super::replace_tag(&mut footer, b"<u_arrow>", b"^");
        View {
            title,
            rows,
            cursor,
            footer,
        }
    }
}

/// The first panel of `tree` whose cost is above `points` (the one the bar reaches next).
fn next_panel(panels: &[Panel], tree: u8, points: u16) -> Option<&Panel> {
    panels
        .iter()
        .filter(|p| p.tree == tree && u16::from(p.cost) > points)
        .min_by_key(|p| p.cost)
}

#[cfg(all(test, windows))]
mod tests;
