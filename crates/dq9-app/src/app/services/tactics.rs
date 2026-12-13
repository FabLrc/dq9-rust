//! The field menu's Misc. → Tactics screen: the party's members, and for the one picked the six
//! tactics of `str_tm` (4252 to 4257: Show No Mercy, Fight Wisely, Mix It Up, Focus On Healing,
//! Don't Use MP, Follow Orders) with the title "Set Tactics" (4250).
//!
//! Misc. entry code 1 sets `ov_002`'s state to `0x18` (`ov_002::02166168`, case 1), a list of
//! three rows (**[hypothesis]**: the tactics, the formation and the colours of the entry's
//! description, 4021); state `0x19` is a list of six (`ov_002::02161cf0`, the row counts the
//! list reads), the tactics. This screen is that second list, reached directly. Confirm on a
//! tactic writes `Character::tactic` (the live member object's `+0x94C`, written back to the
//! record's `+0x13F` bits 3-7 by the next save, `func_020830cc`); X returns to the members, then
//! to the Misc. list.
//!
//! **[hypothesis]**: the hero's row is listed and greyed. `func_020a95a4` sets the hero's
//! `+0x94C` to 5 after every load, which a changeable tactic would make pointless. The
//! formation and colour screens, and the member's current tactic drawn beside its name in the
//! original's list, are not modelled.

use dq9_core::party::{Party, Tactic};

use super::skillup::View;
use super::{Effect, Screen, Services};
use crate::talk::Button;

/// `str_tm` message numbers of the screen.
pub(super) mod line {
    /// The list's title: "Set Tactics".
    pub const TITLE: u16 = 4250;
    /// Tactic `t` (0 to 5) reads `FIRST + t`.
    pub const FIRST: u16 = 4252;
}

/// Which list is showing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Stage {
    /// The members, one row each.
    Members,
    /// The six tactics of `member`.
    Choose { member: usize },
}

/// The screen's state: the list and its cursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct State {
    pub(super) stage: Stage,
    pub(super) cursor: usize,
}

impl Services {
    /// Opens the screen from the Misc. list on the first companion (the hero is greyed).
    pub(super) fn open_tactics(&mut self, party: &Party) {
        self.tactics = Some(State {
            stage: Stage::Members,
            cursor: usize::from(party.members.len() > 1),
        });
        self.screen = Screen::Tactics;
    }

    /// The label of tactic `value`, from the ROM; empty past 5 or without the table.
    pub(super) fn tactic_label(&self, value: u8) -> Vec<u8> {
        if usize::from(value) < Tactic::ALL.len() {
            self.misc_message(line::FIRST + u16::from(value))
        } else {
            Vec::new()
        }
    }

    pub(super) fn press_tactics(&mut self, button: Button, party: &mut Party) -> Effect {
        let Some(mut state) = self.tactics else {
            self.screen = Screen::Misc;
            return Effect::None;
        };
        match state.stage {
            Stage::Members => {
                let rows = party.members.len().max(1);
                match button {
                    Button::Up => state.cursor = (state.cursor + rows - 1) % rows,
                    Button::Down => state.cursor = (state.cursor + 1) % rows,
                    // The hero's row is greyed: Confirm on it does nothing.
                    Button::Confirm if state.cursor != 0 && state.cursor < party.members.len() => {
                        state = State {
                            stage: Stage::Choose {
                                member: state.cursor,
                            },
                            cursor: usize::from(party.members[state.cursor].tactic)
                                .min(Tactic::ALL.len() - 1),
                        };
                    }
                    Button::Confirm => {}
                    Button::Cancel => {
                        self.tactics = None;
                        self.cursor = super::misc_line::TACTICS_ROW;
                        self.screen = Screen::Misc;
                        return Effect::None;
                    }
                }
            }
            Stage::Choose { member } => {
                let rows = Tactic::ALL.len();
                match button {
                    Button::Up => state.cursor = (state.cursor + rows - 1) % rows,
                    Button::Down => state.cursor = (state.cursor + 1) % rows,
                    Button::Confirm => {
                        if let Some(target) = party.members.get_mut(member) {
                            target.tactic = state.cursor as u8;
                        }
                        state = State {
                            stage: Stage::Members,
                            cursor: member,
                        };
                    }
                    Button::Cancel => {
                        state = State {
                            stage: Stage::Members,
                            cursor: member,
                        };
                    }
                }
            }
        }
        self.tactics = Some(state);
        Effect::None
    }

    /// The window's title, rows, selected row and footer.
    pub(super) fn tactics_view(&self, party: &Party) -> View {
        let state = self.tactics.unwrap_or(State {
            stage: Stage::Members,
            cursor: 0,
        });
        let mut title = self.misc_message(line::TITLE);
        if title.is_empty() {
            title.extend_from_slice(b"Set Tactics");
        }
        let mut rows = Vec::new();
        let footer: &[u8] = match state.stage {
            Stage::Members => {
                for (index, member) in party.members.iter().enumerate() {
                    let mut label = self.name(index);
                    label.extend_from_slice(b"  ");
                    let mut tactic = self.tactic_label(member.tactic);
                    if tactic.is_empty() {
                        tactic = format!("({})", member.tactic).into_bytes();
                    }
                    label.extend_from_slice(&tactic);
                    rows.push((label, index != 0));
                }
                b"Enter: choose   X: back"
            }
            Stage::Choose { member } => {
                title.extend_from_slice(b"  ");
                title.extend_from_slice(&self.name(member));
                for value in 0..Tactic::ALL.len() as u8 {
                    rows.push((self.tactic_label(value), true));
                }
                b"Enter: set   X: back"
            }
        };
        for (label, _) in &mut rows {
            super::replace_tag(label, b"<1>", b"'");
        }
        View {
            title,
            rows,
            cursor: state.cursor,
            footer: footer.to_vec(),
        }
    }
}

#[cfg(test)]
mod tests;
