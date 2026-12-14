//! Alltrades Abbey's vocation screen: the party's members, the twelve vocations and a
//! revocation.
//!
//! The original is a facility like the shop, the inn and the church: the talk tag `<DAMA>`
//! (code 9 of `func_0206f550`'s table) makes `func_0206f6cc` call `ov_017::021c12fc`, which
//! queues service record `0x2E`; `ov_017::021c1404` runs overlay 3's step dispatcher
//! `ov_003::02154af4`. Its seven steps are `ov_003::021560e4` (greeting), `02156ad4` (Change
//! Vocation / Revocate), `02156d40` (who), `0215704c` (the vocation list, the confirmation and
//! the change), `021575dc` (revocation), `02158184` (tear-down) and `02158214` (a wireless
//! guest). The words are `data/bin/menu/str_dam.gp2` (`str_dam_en.nat`) and
//! `data/bin/menu/bm_dama.gp2` (`bm_dama_en.bin`: the vocation names, Yes, No, Change
//! Vocation, Revocate, "Lv. ", "Vocation", and the `<tc1>`…`<tc10>` revocation marks).
//!
//! The rules are `dq9_core::party::Character::change_vocation` and
//! [`Character::revoke`](dq9_core::party::Character::revoke): a change resets nothing (the
//! thirteen levels, experiences and revocation counts and the seeds stay) and takes the
//! member's own level in the new vocation; a revocation needs level 99 in the vocation held
//! and resets only that one to level 1, no experience, one more mark held to ten. The screen
//! writes the **live** member, like every field-menu screen: it writes no save.
//!
//! The gates are read in `VocationVisit` when the talk line ends and modelled here
//! (`dq9_core::state::abbey`): flag `0x799` clear ends the visit at step 0 (mode 1 skips that
//! test), flag `0x796` chooses the Change Vocation/Revocate menu or the member list directly,
//! and `ov_003::02156054` adds each advanced vocation `v` only when `0x113F + v` is set.
//! Mode 1 (`<DAMA_SATORI>`, code 10) skips the menu and, for a party of one, the member list;
//! no talk line of the European ROM carries it.
//!
//! **Not modelled**: the lines (this screen says port text, not `str_dam`), curses (the live
//! status word has no model), the per-vocation equipment blocks and the bag moves of a change,
//! the Priest spell 26 / Mage spell 0 taught by it, the first revocation's medal (18043 to
//! 18054), the `0x118B + v` flag and the titles at ten marks. The vocation list is the Abbey's
//! own order, 1 to 6 then 7, 9, 8, 12, 10, 11.

use anyhow::{Context as _, Result};
use dq9_core::party::{Party, REVOCATION_LEVEL, VocationError};
use dq9_core::state::abbey;
use dq9_formats::table::{Table, Value};

use super::skillup::View;
use super::tables::archive_member;
use super::{Effect, Screen, Services};
use crate::talk::{Button, VocationVisit};

/// The Abbey's order of the twelve vocations (`0x0217f304`'s table for the gated six, after
/// the ungated 1 to 6).
pub(super) const ORDER: [u8; 12] = [1, 2, 3, 4, 5, 6, 7, 9, 8, 12, 10, 11];

/// `bm_dama`'s label numbers the screen reads.
pub(super) mod line {
    /// `bm_dama` index of the first vocation name (index `v − 1` names vocation `v`).
    pub const FIRST_VOCATION: u16 = 0;
    /// `bm_dama` 12: Yes.
    pub const YES: u16 = 12;
    /// `bm_dama` 13: No.
    pub const NO: u16 = 13;
    /// `bm_dama` 14: Change Vocation.
    pub const CHANGE: u16 = 14;
    /// `bm_dama` 15: Revocate.
    pub const REVOCATE: u16 = 15;
    /// `bm_dama` 16: "Lv. ".
    pub const LEVEL: u16 = 16;
    /// `bm_dama` 18: "Vocation".
    pub const TITLE: u16 = 18;
}

/// The words the screen reads, loaded once.
#[derive(Debug)]
pub(super) struct Words {
    /// `bm_dama`'s labels, by their index.
    dama: std::collections::BTreeMap<u16, Vec<u8>>,
}

impl Words {
    #[cfg_attr(not(all(test, windows)), allow(dead_code))]
    pub(super) fn load(rom: &[u8]) -> Result<Self> {
        let dama = archive_member(rom, "data/bin/menu/bm_dama.gp2", "bm_dama_en.bin")?;
        let dama = Table::parse(&dama).context("bm_dama")?;
        let mut labels = std::collections::BTreeMap::new();
        for record in &dama.records {
            if record.kind != 0x67 || record.values.len() < 2 {
                continue;
            }
            let Value::Int(index) = record.values[0] else {
                continue;
            };
            let Some(text) = record.values[1].str() else {
                continue;
            };
            labels.insert(index as u16, text.to_vec());
        }
        Ok(Self { dama: labels })
    }
}

/// Which list is showing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Stage {
    /// Change Vocation or Revocate (`ov_003::02156ad4`, window 2).
    Menu,
    /// The party, in order (`ov_003::02156d40` / `ov_003::021575dc` step 0).
    Members { revoke: bool },
    /// The twelve vocations of a member (`ov_003::0215704c` step 3).
    Vocations { member: usize },
    /// The revocation's Yes or No, cursor on No (`ov_003::021575dc` step 3).
    Revoke { member: usize },
}

/// The screen's state: the list and its cursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct State {
    pub(super) stage: Stage,
    pub(super) cursor: usize,
    /// The gates step 0 read once; `ov_003::02156054` builds the list from them and the
    /// visit does not re-read them.
    pub(super) gates: abbey::Gates,
    /// Whether step 0 entered the Change Vocation/Revocate menu: only mode 0 with flag
    /// `0x796`. Without it the member list's Back ends the visit (step 2's line 3).
    pub(super) menu: bool,
}

/// The work of `ov_003::02156054`: the Abbey's order, the advanced six kept only when their
/// own flag is set (1 to 6 are written straight in).
fn offered(gates: abbey::Gates) -> impl Iterator<Item = u8> {
    ORDER
        .into_iter()
        .filter(move |&vocation| gates.offers(vocation))
}

/// The cursor step 0 puts on the member's vocation, or 0 when the list cannot hold it (a
/// held advanced vocation whose flag is clear).
fn vocation_cursor(gates: abbey::Gates, vocation: u8) -> usize {
    offered(gates)
        .position(|offered| offered == vocation)
        .unwrap_or(0)
}

impl Services {
    /// Loads the screen's words once.
    #[cfg_attr(not(all(test, windows)), allow(dead_code))]
    pub(super) fn ensure_vocation(&mut self, rom: &[u8]) -> Result<()> {
        if self.vocation_words.is_none() {
            self.vocation_words = Some(Box::new(Words::load(rom)?));
        }
        Ok(())
    }

    /// Opens the Abbey at step 0's decision (`ov_003::021560e4`): the visit ends on its
    /// refusal line when flag `0x799` is clear (mode 1 takes its own branch before that test),
    /// the menu appears only with flag `0x796`, and mode 1 skips the menu and, for a solo
    /// party, the member list (`+0x1fb` is set when the party has more than one member).
    #[cfg_attr(not(all(test, windows)), allow(dead_code))]
    pub(super) fn open_vocation(
        &mut self,
        rom: &[u8],
        party: &mut Party,
        visit: VocationVisit,
    ) -> Result<()> {
        self.ensure_data(rom)?;
        self.ensure_vocation(rom)?;
        self.apply_levels(party);
        self.cursor = 0;
        if !visit.master && !visit.gates.open {
            // Step 0 substep 2 reads `0x799`; clear, it sets the line and the done step. The
            // task still starts: a refusal line, not a hidden service.
            self.show_notice(
                "Alltrades Abbey is not open yet.".into(),
                super::NoticeNext::Close,
            );
            return Ok(());
        }
        let stage = if visit.master {
            if party.members.len() > 1 {
                Stage::Members { revoke: false }
            } else {
                Stage::Vocations { member: 0 }
            }
        } else if visit.gates.revocation {
            Stage::Menu
        } else {
            Stage::Members { revoke: false }
        };
        let cursor = match stage {
            Stage::Vocations { member } => {
                let vocation = party.members.get(member).map(|m| m.vocation).unwrap_or(0);
                vocation_cursor(visit.gates, vocation)
            }
            _ => 0,
        };
        self.vocation = Some(State {
            stage,
            cursor,
            gates: visit.gates,
            menu: !visit.master && visit.gates.revocation,
        });
        self.screen = Screen::Vocation;
        Ok(())
    }

    /// One label of `bm_dama`, empty when the ROM table has no such record.
    pub(super) fn label(&self, index: u16) -> Vec<u8> {
        self.vocation_words
            .as_ref()
            .and_then(|words| words.dama.get(&index))
            .cloned()
            .unwrap_or_default()
    }

    /// The name of vocation `v` (1 to 12), from `bm_dama`'s index `v − 1`.
    pub(super) fn vocation_name(&self, vocation: u8) -> Vec<u8> {
        if (1..=12).contains(&vocation) {
            self.label(line::FIRST_VOCATION + u16::from(vocation) - 1)
        } else {
            Vec::new()
        }
    }

    fn show_port_text(&mut self, text: String) {
        self.show_notice(text, super::NoticeNext::Return);
    }

    /// A line of the Abbey's port text; `next` says where the key after it goes.
    fn show_notice(&mut self, text: String, next: super::NoticeNext) {
        self.notice = Some(super::Notice {
            text: text.into_bytes(),
            values: Vec::new(),
            target: None,
            vocation: None,
            next,
            return_screen: Screen::Vocation,
        });
        self.screen = Screen::Notice;
    }

    /// Whether any member has a vocation at level 99 (`ov_003::02156ad4`, step 1's loop).
    fn any_at_maximum(party: &Party) -> bool {
        party
            .members
            .iter()
            .any(|member| member.level() == REVOCATION_LEVEL)
    }

    pub(super) fn press_vocation(&mut self, button: Button, party: &mut Party) -> Effect {
        let Some(mut state) = self.vocation else {
            self.screen = Screen::Closed;
            return Effect::None;
        };
        match state.stage {
            Stage::Menu => match button {
                Button::Up => state.cursor = (state.cursor + 1) % 2,
                Button::Down => state.cursor = (state.cursor + 1) % 2,
                Button::Confirm if state.cursor == 0 => {
                    state = State {
                        stage: Stage::Members { revoke: false },
                        cursor: 0,
                        ..state
                    };
                }
                Button::Confirm => {
                    if Self::any_at_maximum(party) {
                        state = State {
                            stage: Stage::Members { revoke: true },
                            cursor: 0,
                            ..state
                        };
                    } else {
                        self.vocation = Some(state);
                        self.show_port_text(
                            "None among you has reached the top level of a vocation.".into(),
                        );
                        return Effect::None;
                    }
                }
                Button::Cancel => {
                    self.close();
                    return Effect::None;
                }
            },
            Stage::Members { revoke } => {
                let rows = party.members.len().max(1);
                match button {
                    Button::Up => state.cursor = (state.cursor + rows - 1) % rows,
                    Button::Down => state.cursor = (state.cursor + 1) % rows,
                    Button::Confirm => {
                        let Some(member) = party.members.get(state.cursor) else {
                            self.vocation = Some(state);
                            return Effect::None;
                        };
                        let fallen = member.hp == 0 && member.max_hp != 0;
                        if revoke {
                            if member.level() != REVOCATION_LEVEL {
                                self.vocation = Some(state);
                                self.show_port_text(format!(
                                    "{} has not reached the top level of the {}.",
                                    String::from_utf8_lossy(&self.name(state.cursor)),
                                    String::from_utf8_lossy(&self.vocation_name(member.vocation)),
                                ));
                                return Effect::None;
                            }
                            state = State {
                                stage: Stage::Revoke {
                                    member: state.cursor,
                                },
                                cursor: 1,
                                ..state
                            };
                        } else if fallen {
                            // The original ends the visit on line 49; the row is greyed and a
                            // key on it changes nothing here.
                        } else {
                            let cursor = vocation_cursor(state.gates, member.vocation);
                            state = State {
                                stage: Stage::Vocations {
                                    member: state.cursor,
                                },
                                cursor,
                                ..state
                            };
                        }
                    }
                    Button::Cancel => {
                        if state.menu {
                            state = State {
                                stage: Stage::Menu,
                                cursor: 0,
                                ..state
                            };
                        } else {
                            // Step 2's Back ends the visit (line 3, then the done step).
                            self.close();
                            return Effect::None;
                        }
                    }
                }
            }
            Stage::Vocations { member } => {
                let list: Vec<u8> = offered(state.gates).collect();
                let rows = list.len().max(1);
                match button {
                    Button::Up => state.cursor = (state.cursor + rows - 1) % rows,
                    Button::Down => state.cursor = (state.cursor + 1) % rows,
                    Button::Confirm => {
                        let Some(&vocation) = list.get(state.cursor.min(rows - 1)) else {
                            self.vocation = Some(state);
                            return Effect::None;
                        };
                        let Some(target) = party.members.get_mut(member) else {
                            self.vocation = Some(state);
                            return Effect::None;
                        };
                        let tables = match &self.data {
                            Some(data) => &data.levels,
                            None => {
                                self.vocation = Some(state);
                                return Effect::None;
                            }
                        };
                        match target.change_vocation(vocation, tables) {
                            Ok(()) => {
                                state = State {
                                    stage: Stage::Members { revoke: false },
                                    cursor: member,
                                    ..state
                                };
                                self.vocation = Some(state);
                                self.show_port_text(format!(
                                    "Vocation changed to the {}.",
                                    String::from_utf8_lossy(&self.vocation_name(vocation)),
                                ));
                                return Effect::None;
                            }
                            Err(VocationError::AlreadyThatVocation) => {
                                // The original refuses the vocation held (line 48): the row is
                                // greyed, so this is a defensive no-op.
                            }
                            Err(error) => {
                                self.vocation = Some(state);
                                self.show_port_text(error.to_string());
                                return Effect::None;
                            }
                        }
                    }
                    Button::Cancel => {
                        state = State {
                            stage: Stage::Members { revoke: false },
                            cursor: member,
                            ..state
                        };
                    }
                }
            }
            Stage::Revoke { member } => match button {
                Button::Up | Button::Down => state.cursor = (state.cursor + 1) % 2,
                Button::Confirm if state.cursor == 0 => {
                    let tables = match &self.data {
                        Some(data) => &data.levels,
                        None => {
                            self.vocation = Some(state);
                            return Effect::None;
                        }
                    };
                    let result = party
                        .members
                        .get_mut(member)
                        .map(|target| target.revoke(tables));
                    match result {
                        Some(Ok(())) => {
                            state = State {
                                stage: Stage::Members { revoke: true },
                                cursor: member,
                                ..state
                            };
                            self.vocation = Some(state);
                            self.show_port_text("Vocation revoked.".into());
                            return Effect::None;
                        }
                        Some(Err(error)) => {
                            self.vocation = Some(state);
                            self.show_port_text(error.to_string());
                            return Effect::None;
                        }
                        None => {}
                    }
                }
                Button::Confirm => {
                    state = State {
                        stage: Stage::Members { revoke: true },
                        cursor: member,
                        ..state
                    };
                }
                Button::Cancel => {
                    state = State {
                        stage: Stage::Members { revoke: true },
                        cursor: member,
                        ..state
                    };
                }
            },
        }
        self.vocation = Some(state);
        Effect::None
    }

    /// The window's title, rows, selected row and footer.
    pub(super) fn vocation_view(&self, party: &Party) -> View {
        let state = self.vocation.unwrap_or(State {
            stage: Stage::Menu,
            cursor: 0,
            gates: abbey::Gates::default(),
            menu: false,
        });
        let title_label = self.label(line::TITLE);
        let mut title = if title_label.is_empty() {
            b"Vocation".to_vec()
        } else {
            title_label
        };
        let mut rows = Vec::new();
        let footer: &[u8] = match state.stage {
            Stage::Menu => {
                for label in [line::CHANGE, line::REVOCATE] {
                    let mut row = self.label(label);
                    if row.is_empty() {
                        row = match label {
                            line::CHANGE => b"Change Vocation".to_vec(),
                            _ => b"Revocate".to_vec(),
                        };
                    }
                    rows.push((row, true));
                }
                b"Enter: choose   X: close"
            }
            Stage::Members { revoke } => {
                for (index, member) in party.members.iter().enumerate() {
                    let mut label = self.name(index);
                    label.extend_from_slice(b"  ");
                    label.extend_from_slice(&self.label(line::LEVEL));
                    label.extend_from_slice(member.level().to_string().as_bytes());
                    label.push(b' ');
                    label.extend_from_slice(&self.vocation_name(member.vocation));
                    let enabled = if revoke {
                        member.level() == REVOCATION_LEVEL
                    } else {
                        member.hp != 0 || member.max_hp == 0
                    };
                    rows.push((label, enabled));
                }
                b"Enter: choose   X: back"
            }
            Stage::Vocations { member } => {
                let current = party
                    .members
                    .get(member)
                    .map(|target| target.vocation)
                    .unwrap_or(0);
                for vocation in offered(state.gates) {
                    let level = party
                        .members
                        .get(member)
                        .map(|target| target.level_in(vocation))
                        .unwrap_or(0);
                    let marks = party
                        .members
                        .get(member)
                        .map(|target| target.revocations_in(vocation))
                        .unwrap_or(0);
                    let mut label = self.vocation_name(vocation);
                    label.extend_from_slice(b"  ");
                    label.extend_from_slice(&self.label(line::LEVEL));
                    label.extend_from_slice(level.to_string().as_bytes());
                    for _ in 0..marks {
                        label.extend_from_slice(b" *");
                    }
                    rows.push((label, vocation != current));
                }
                b"Enter: choose   X: back"
            }
            Stage::Revoke { member } => {
                title.extend_from_slice(b"  ");
                title.extend_from_slice(&self.name(member));
                for label in [line::YES, line::NO] {
                    let row = self.label(label);
                    rows.push((
                        if row.is_empty() {
                            match label {
                                line::YES => b"Yes".to_vec(),
                                _ => b"No".to_vec(),
                            }
                        } else {
                            row
                        },
                        true,
                    ));
                }
                b"Enter: answer   X: back"
            }
        };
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
