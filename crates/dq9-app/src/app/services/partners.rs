//! Patty's Party Planning Place: the screen a talk line's `<LUIDA>` opens.
//!
//! The tag is code 5 of `func_0206f550`'s table (`0x020f0afc`); `func_0206f6cc` case 5 calls
//! `ov_017::021b65e0(?, 0)`, which queues service record `0x17` (mode 0). Its dispatcher
//! `ov_017::021b688c` builds overlay 3's party screens, whose top menu is `bm_lui` window `0x1E`
//! — or `0x1D`, without "Drop Off a Friend", when the party is the Hero alone
//! (`ov_003::0216201c`). The words are `data/bin/menu/str_lui.gp2` (`str_lui_en.nat`) and
//! `data/bin/menu/bm_lui.gp2` (`bm_lui_en.bin`). The rules are
//! [`Party::recruit`](dq9_core::party::Party::recruit) and
//! [`Party::leave`](dq9_core::party::Party::leave): a party of four is full, the character list
//! holds at most twelve records (`func_ov003_02160c58`), a fallen member cannot be left, and a
//! dropped-off member's held items go into the bag. **The visit costs nothing**: no step of the
//! flow reads or writes the purse (`docs/re/party.md`).
//!
//! **Not modelled**: "Recruit a Friend" (overlay 9's character-creation screens), "Part With a
//! Friend" (a permanent goodbye that deletes the record), the multi-player guest lists, the
//! story bits that hand out Egg On, and the original's layout (this window is the port's, like
//! every facility screen). Keys: Up/Down move, Enter picks, X backs out.

use std::collections::BTreeMap;

use anyhow::{Context as _, Result, ensure};
use dq9_core::party::{Party, PartyRefusal};
use dq9_formats::Font;
use dq9_formats::battle::text::MessageTable;
use dq9_formats::table::{Table, Value};
use dq9_render::ui::{Atlas, Quad};

use super::draw::{atlas_text, draw_rows, glyph_lines};
use super::tables::{archive_member, copy_messages};
use super::{GREY, MARGIN, ROW, Screen, Services, VISIBLE_ROWS, WHITE, WINDOW, replace_tag};
use crate::app::status;
use crate::talk::Button;

#[cfg(test)]
mod tests;

/// `str_lui`'s archive and member.
pub(super) const ARCHIVE: &str = "data/bin/menu/str_lui.gp2";
pub(super) const MEMBER: &str = "str_lui_en.nat";
/// `bm_lui`'s archive and member.
pub(super) const LABELS_ARCHIVE: &str = "data/bin/menu/bm_lui.gp2";
pub(super) const LABELS_MEMBER: &str = "bm_lui_en.bin";

/// `str_lui`'s numbers the screen reads.
pub(super) mod line {
    /// The greeting that ends `<ADD>`, then the menu (`ov_003::0216201c` state 1).
    pub const GREETING: u16 = 0;
    /// "You've got a whole bunch of people with you already": the party is full.
    pub const PARTY_FULL: u16 = 6;
    /// "I hear ya! Hey, <TARGET>! You're up!"
    pub const CALL_UP_DONE: u16 = 8;
    /// "You wanna leave <TARGET> with me in that state!?" (a fallen member).
    pub const FALLEN: u16 = 12;
    /// "Your list's full already, so I can't take anyone from your party."
    pub const LIST_FULL: u16 = 69;
    /// "Looks like you don't have any party members kept with me."
    pub const STANDBY_EMPTY: u16 = 72;
    /// "Let's see who we've got waiting in the wings."
    pub const CALL_UP_ASK: u16 = 76;
    /// "<TARGET> joins the party!"
    pub const JOINED: u16 = 80;
    /// "<TARGET> leaves the party!"
    pub const LEFT: u16 = 81;
    /// "...you can't do that!": the Hero cannot be left with Patty.
    pub const HERO_REFUSED: u16 = 87;
    /// "Thanks for dropping by."
    pub const FAREWELL: u16 = 68;
}

/// `bm_lui`'s labels the top menu reads: the item ids of window `0x1E`, which the step
/// switch of `ov_003::0216201c` tests (`0xb9` to `0xbc`).
pub(super) mod label {
    /// Call Up a Friend (`0xb9`).
    pub const CALL_UP: u16 = 0xb9;
    /// Drop Off a Friend (`0xba`).
    pub const DROP_OFF: u16 = 0xba;
    /// Cancel (`0xbc`).
    pub const LEAVE: u16 = 0xbc;
}

/// Where the visit is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Stage {
    /// The top menu (`bm_lui` window `0x1E`).
    Menu,
    /// "Call Up a Friend": the characters kept at the inn.
    CallUp,
    /// "Drop Off a Friend": the party.
    DropOff,
}

/// What a run of pages leads to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum After {
    Menu,
    CallUp,
    DropOff,
    Close,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Step {
    /// A line, a page at a time.
    Pages {
        pages: Vec<Vec<u8>>,
        page: usize,
        after: After,
    },
    /// The top menu, the call-up list or the drop-off list.
    List(Stage),
}

/// The screen's state: the file's lines and labels, and where the visit is.
#[derive(Debug, Clone)]
pub(super) struct State {
    messages: BTreeMap<u16, Vec<u8>>,
    labels: BTreeMap<u16, Vec<u8>>,
    /// The display name of every member the screen opened with, keyed by the record's glyph
    /// name: a list index shifts after a move, the character does not.
    names: Vec<(Vec<u8>, Vec<u8>)>,
    step: Step,
}

/// Splits a message at its `<PAGE>` marks, dropping the empty rest after the last one.
fn split_pages(text: &[u8]) -> Vec<Vec<u8>> {
    const PAGE: &[u8] = b"<PAGE>";
    let mut pages = Vec::new();
    let mut start = 0;
    let mut at = 0;
    while at < text.len() {
        if text[at..].starts_with(PAGE) {
            pages.push(text[start..at].to_vec());
            at += PAGE.len();
            start = at;
        } else {
            at += 1;
        }
    }
    pages.push(text[start..].to_vec());
    pages.retain(|page| !page.is_empty());
    pages
}

/// The display bytes of a record name, through the game font's glyph table.
fn record_name(font: &Font<'_>, member: &dq9_core::party::Character, fallback: usize) -> Vec<u8> {
    let name = member.name();
    if name.is_empty() {
        return format!("Member {}", fallback + 1).into_bytes();
    }
    let mut out = Vec::new();
    for &glyph in name {
        match font.glyphs.get(usize::from(glyph)) {
            Some(glyph) => out.extend_from_slice(glyph.text),
            None => out.push(b'?'),
        }
    }
    out
}

impl Services {
    /// Opens Patty's counter (`<LUIDA>`): reads `str_lui` and `bm_lui`, shows the greeting and
    /// the menu.
    ///
    /// # Errors
    /// An archive, member or line the screen says is missing or malformed.
    pub(super) fn open_partners(&mut self, rom: &[u8], party: &mut Party) -> Result<()> {
        let bytes = archive_member(rom, ARCHIVE, MEMBER)?;
        let table = MessageTable::parse(&bytes).with_context(|| format!("parsing {MEMBER}"))?;
        let messages = copy_messages(table.numbers(), |number| table.message(number));
        for number in [
            line::GREETING,
            line::PARTY_FULL,
            line::CALL_UP_ASK,
            line::JOINED,
            line::LEFT,
            line::FALLEN,
            line::LIST_FULL,
            line::STANDBY_EMPTY,
            line::HERO_REFUSED,
            line::FAREWELL,
        ] {
            ensure!(
                messages.get(&number).is_some_and(|text| !text.is_empty()),
                "{MEMBER} lacks line {number}"
            );
        }
        let bytes = archive_member(rom, LABELS_ARCHIVE, LABELS_MEMBER)?;
        let labels = Table::parse(&bytes).with_context(|| format!("parsing {LABELS_MEMBER}"))?;
        let mut by_index = BTreeMap::new();
        for record in &labels.records {
            if record.kind != 0x67 || record.values.len() < 2 {
                continue;
            }
            let Value::Int(index) = record.values[0] else {
                continue;
            };
            let Some(text) = record.values[1].str() else {
                continue;
            };
            by_index.insert(index as u16, text.to_vec());
        }
        for index in [label::CALL_UP, label::DROP_OFF, label::LEAVE] {
            ensure!(
                by_index.get(&index).is_some_and(|text| !text.is_empty()),
                "{LABELS_MEMBER} lacks label {index}"
            );
        }
        self.apply_levels(party);
        let names = party
            .members
            .iter()
            .enumerate()
            .filter(|(_, member)| !member.name().is_empty())
            .map(|(index, member)| (member.name().to_vec(), self.name(index)))
            .collect();
        self.partners = Some(State {
            messages,
            labels: by_index,
            names,
            step: Step::List(Stage::Menu),
        });
        self.screen = Screen::Party;
        self.cursor = 0;
        self.partners_say(&[line::GREETING], None, After::Menu);
        Ok(())
    }

    /// The pages of `lines`, with `<ADD>` dropped, `<LEADER>` and `<TARGET>` filled.
    fn partners_pages(&self, lines: &[u16], target: Option<&[u8]>) -> Vec<Vec<u8>> {
        let Some(state) = &self.partners else {
            return Vec::new();
        };
        lines
            .iter()
            .flat_map(|line| {
                let mut text = state.messages.get(line).cloned().unwrap_or_default();
                replace_tag(&mut text, b"<ADD>", b"");
                replace_tag(&mut text, b"<LEADER>", &self.name(0));
                if let Some(target) = target {
                    replace_tag(&mut text, b"<TARGET>", target);
                }
                split_pages(&text)
            })
            .collect()
    }

    /// The name a line prints for `member`, from the screen's own snapshot: the party list's
    /// indices shift after a move, a record's glyph name does not.
    fn character_name(&self, member: &dq9_core::party::Character, fallback: usize) -> Vec<u8> {
        if let Some(name) = self.partners.as_ref().and_then(|state| {
            state
                .names
                .iter()
                .find(|(glyphs, _)| glyphs.as_slice() == member.name())
                .map(|(_, name)| name.clone())
        }) {
            return name;
        }
        if member.name().is_empty() && fallback == 0 {
            return self.name(0);
        }
        format!("Member {}", fallback + 1).into_bytes()
    }

    /// Shows `lines`, then the screen `after` names.
    fn partners_say(&mut self, lines: &[u16], target: Option<&[u8]>, after: After) {
        let pages = self.partners_pages(lines, target);
        if let Some(state) = &mut self.partners {
            state.step = Step::Pages {
                pages,
                page: 0,
                after,
            };
        }
    }

    /// After a run of pages.
    fn partners_after(&mut self, after: After) {
        match after {
            After::Close => self.close(),
            After::Menu => self.partners_set(Stage::Menu),
            After::CallUp => self.partners_set(Stage::CallUp),
            After::DropOff => self.partners_set(Stage::DropOff),
        }
    }

    fn partners_set(&mut self, stage: Stage) {
        self.cursor = 0;
        if let Some(state) = &mut self.partners {
            state.step = Step::List(stage);
        }
    }

    /// A command key on Patty's screen.
    pub(super) fn press_partners(&mut self, button: Button, party: &mut Party) {
        let Some(step) = self.partners.as_ref().map(|state| state.step.clone()) else {
            self.close();
            return;
        };
        match step {
            Step::Pages { pages, page, after } => {
                if !matches!(button, Button::Confirm | Button::Cancel) {
                    return;
                }
                if page + 1 < pages.len() {
                    if let Some(State {
                        step: Step::Pages { page: shown, .. },
                        ..
                    }) = &mut self.partners
                    {
                        *shown = page + 1;
                    }
                } else {
                    self.partners_after(after);
                }
            }
            Step::List(Stage::Menu) => match button {
                Button::Up => self.cursor = (self.cursor + 2) % 3,
                Button::Down => self.cursor = (self.cursor + 1) % 3,
                Button::Cancel => self.partners_say(&[line::FAREWELL], None, After::Close),
                Button::Confirm => match self.cursor {
                    0 => {
                        if party.standby.is_empty() {
                            self.partners_say(&[line::STANDBY_EMPTY], None, After::Menu);
                        } else {
                            self.partners_set(Stage::CallUp);
                        }
                    }
                    1 => {
                        if party.members.len() <= 1 {
                            self.partners_say(&[line::HERO_REFUSED], None, After::Menu);
                        } else {
                            self.partners_set(Stage::DropOff);
                        }
                    }
                    _ => self.partners_say(&[line::FAREWELL], None, After::Close),
                },
            },
            Step::List(Stage::CallUp) => {
                let rows = party.standby.len().max(1);
                match button {
                    Button::Up => self.cursor = (self.cursor + rows - 1) % rows,
                    Button::Down => self.cursor = (self.cursor + 1) % rows,
                    Button::Cancel => self.partners_set(Stage::Menu),
                    Button::Confirm => {
                        let index = self.cursor;
                        let Some(member) = party.standby.get(index) else {
                            self.partners_say(&[line::STANDBY_EMPTY], None, After::Menu);
                            return;
                        };
                        let name = self.character_name(member, index);
                        match party.recruit(index) {
                            Ok(()) => {
                                status(&format!(
                                    "party: standby {index} joins, {} members, order {:?}",
                                    party.members.len(),
                                    party.party_order()
                                ));
                                self.partners_say(
                                    &[line::CALL_UP_DONE, line::JOINED],
                                    Some(&name),
                                    After::Menu,
                                );
                            }
                            Err(PartyRefusal::PartyFull) => {
                                self.partners_say(&[line::PARTY_FULL], None, After::CallUp);
                            }
                            Err(PartyRefusal::NoSuchStandby) => {
                                self.partners_say(&[line::STANDBY_EMPTY], None, After::Menu);
                            }
                            Err(refusal) => self.partners_port(&format!("{refusal}.")),
                        }
                    }
                }
            }
            Step::List(Stage::DropOff) => {
                let rows = party.members.len().max(1);
                match button {
                    Button::Up => self.cursor = (self.cursor + rows - 1) % rows,
                    Button::Down => self.cursor = (self.cursor + 1) % rows,
                    Button::Cancel => self.partners_set(Stage::Menu),
                    Button::Confirm => {
                        let index = self.cursor;
                        let Some(member) = party.members.get(index) else {
                            self.partners_set(Stage::Menu);
                            return;
                        };
                        let name = self.character_name(member, index);
                        match party.leave(index) {
                            Ok(()) => {
                                status(&format!(
                                    "party: member {index} leaves, {} members, order {:?}",
                                    party.members.len(),
                                    party.party_order()
                                ));
                                self.partners_say(&[line::LEFT], Some(&name), After::Menu);
                            }
                            Err(PartyRefusal::Leader | PartyRefusal::LastMember) => {
                                self.partners_say(&[line::HERO_REFUSED], None, After::DropOff);
                            }
                            Err(PartyRefusal::Fallen) => {
                                self.partners_say(&[line::FALLEN], None, After::DropOff);
                            }
                            Err(PartyRefusal::RosterFull) => {
                                self.partners_say(&[line::LIST_FULL], None, After::DropOff);
                            }
                            Err(refusal) => self.partners_port(&format!("{refusal}.")),
                        }
                    }
                }
            }
        }
    }

    fn partners_port(&mut self, text: &str) {
        self.partners_say(&[], None, After::Menu);
        self.notice = Some(super::Notice {
            text: text.as_bytes().to_vec(),
            values: Vec::new(),
            target: None,
            vocation: None,
            next: super::NoticeNext::Return,
            return_screen: Screen::Party,
        });
        self.screen = Screen::Notice;
    }

    /// The quads of Patty's screen: a page, the top menu or a list.
    pub(super) fn partners_quads(
        &self,
        atlas: &Atlas,
        font: &Font<'_>,
        party: &Party,
    ) -> Vec<Quad> {
        let Some(state) = &self.partners else {
            return Vec::new();
        };
        match &state.step {
            Step::Pages { pages, page, .. } => {
                let mut out = Vec::new();
                atlas.window(WINDOW, crate::talk::FILL, &mut out);
                let lines = pages
                    .get(*page)
                    .map(|text| glyph_lines(font, text, WINDOW[2] - 2 * MARGIN[0]))
                    .unwrap_or_default();
                for (index, line) in lines.iter().take(VISIBLE_ROWS).enumerate() {
                    let y = WINDOW[1] + MARGIN[1] + 20 + index as i32 * ROW;
                    atlas.text(line, WINDOW[0] + MARGIN[0], y, WHITE, &mut out);
                }
                atlas_text(
                    atlas,
                    font,
                    b"Enter: continue",
                    WINDOW[0] + MARGIN[0],
                    WINDOW[1] + WINDOW[3] - MARGIN[1] - 8,
                    GREY,
                    &mut out,
                );
                out
            }
            Step::List(stage) => {
                let (title, rows): (Vec<u8>, Vec<(Vec<u8>, bool)>) = match stage {
                    Stage::Menu => {
                        let label =
                            |index: u16| state.labels.get(&index).cloned().unwrap_or_default();
                        (
                            b"Party Planning".to_vec(),
                            vec![
                                (label(label::CALL_UP), !party.standby.is_empty()),
                                (label(label::DROP_OFF), party.members.len() > 1),
                                (label(label::LEAVE), true),
                            ],
                        )
                    }
                    Stage::CallUp => {
                        let rows = party
                            .standby
                            .iter()
                            .enumerate()
                            .map(|(index, member)| {
                                let mut row = record_name(font, member, index);
                                row.extend_from_slice(format!("  Lv{}", member.level()).as_bytes());
                                (row, true)
                            })
                            .collect();
                        (b"Call Up a Friend".to_vec(), rows)
                    }
                    Stage::DropOff => {
                        let rows = party
                            .members
                            .iter()
                            .enumerate()
                            .map(|(index, member)| {
                                let mut row = self.character_name(member, index);
                                row.extend_from_slice(format!("  Lv{}", member.level()).as_bytes());
                                (row, index != 0)
                            })
                            .collect();
                        (b"Drop Off a Friend".to_vec(), rows)
                    }
                };
                let cursor = (!rows.is_empty()).then_some(self.cursor.min(rows.len() - 1));
                draw_rows(
                    atlas,
                    font,
                    &title,
                    &rows,
                    cursor,
                    b"Enter: choose   X: back",
                )
            }
        }
    }
}
