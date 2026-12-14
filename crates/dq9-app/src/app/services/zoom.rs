//! Zoom in the field menu: the Spells screen's Zoom row, the destination list and the cast
//! (`docs/re/spells.md`, `ov_002::02157d40`, `ov_002::02165b44`).
//!
//! The destination list is the places of `data/map/loola.gp2` whose game-wide flag
//! `0x200 + place` is set; the current map's kind (`0` fails, `1` ceiling, `2` travels) and
//! the guessed cast outcome are `dq9_core::spell`. A successful cast leaves a [`MapChange`]
//! for the application's next fixed step (`App::step_service_changes`), which loads the
//! destination through the existing map change path. The flight animation and the ship
//! move are not modelled (`docs/app/field-menu.md`).

use super::Notice;
use super::NoticeNext;
use super::Screen;
use super::Services;
use super::tables::archive_member;
use crate::app::status;
use crate::talk::Button;
use anyhow::Result;
use dq9_core::field::MapChange;
use dq9_core::party::Party;
use dq9_core::spell::{self, ZoomCast, ZoomRefusal};
use dq9_formats::battle::text::Language;
use dq9_formats::battle::text::MessageTable;
use dq9_formats::zoom as formats_zoom;
use dq9_formats::zoom::ZoomTable;

/// `str_tm` message numbers of the Zoom screen.
pub(super) mod zoom_line {
    /// The list window's title (`ov_002::0215f224`): "To where?".
    pub const TITLE: u16 = 1400;
    /// "Not enough MP!" (the cast's refusal line).
    pub const NOT_ENOUGH_MP: u16 = 9007;
    /// "But the spell fails." (empty list, kind 0, or flag `0x113a`).
    pub const FAILS: u16 = 9016;
}

/// `strstd` 57, the ceiling line (`ov_017::021acdf4` state 10).
const CEILING_STD: u16 = 57;

/// The Zoom words and place table, loaded once when the field menu opens.
#[derive(Debug, Clone, Default)]
pub(super) struct ZoomState {
    pub(super) table: ZoomTable,
    pub(super) ceiling: Vec<u8>,
}

impl Services {
    /// Loads the place table (`data/map/loola.gp2/loola_en.bin`) and `strstd` 57 once.
    pub(super) fn ensure_zoom(&mut self, rom: &[u8]) -> Result<()> {
        if self.zoom.is_none() {
            let member = formats_zoom::member(Language::English);
            let bytes = archive_member(rom, formats_zoom::ARCHIVE, &member)?;
            let table = ZoomTable::parse(&bytes)?;
            let std_bytes = archive_member(rom, "data/bin/strstd.gp2", "strstd_en.nat")?;
            let std = MessageTable::parse(&std_bytes)?;
            let ceiling = std.message(CEILING_STD).unwrap_or_default().to_vec();
            self.zoom = Some(ZoomState { table, ceiling });
        }
        Ok(())
    }

    /// The application's view of the Zoom world: bit `n` of `known` is flag `0x200 + n`, and
    /// `kind` is the current map's Zoom kind after flag `0x113a`.
    pub(crate) fn set_zoom_world(&mut self, known: u32, kind: u8) {
        self.zoom_known = known;
        self.zoom_kind = kind;
    }

    /// Takes the map change a successful Zoom cast left for the application.
    pub(crate) fn take_zoom_change(&mut self) -> Option<MapChange> {
        self.zoom_change.take()
    }

    /// Whether the leader knows spell place 60 (`record +0x111` bit 60, `func_02083bc0`).
    fn zoom_learned(&self, party: &Party) -> bool {
        party
            .members
            .first()
            .is_some_and(|member| spell::learned(&member.record.0, spell::ZOOM_PLACE))
    }

    /// Zoom's action and MP cost from `spelltable.bin` and the action record (fallback: action
    /// `0xca`, cost 0).
    fn zoom_action_cost(&self) -> (u16, u8) {
        let action = self
            .data
            .as_ref()
            .and_then(|data| data.spells.at(spell::ZOOM_PLACE))
            .map_or(spell::ZOOM_ACTION, |entry| entry.action);
        let cost = self
            .data
            .as_ref()
            .and_then(|data| data.lines.get(&action))
            .map_or(0, |line| line.mp_cost);
        (action, cost)
    }

    /// The Spells screen's Zoom row when the leader knows the spell: `(action, MP cost, usable)`.
    /// Unusable for a fallen leader or less MP than the cost demands.
    pub(super) fn zoom_row(&self, party: &Party) -> Option<(u16, u8, bool)> {
        if !self.zoom_learned(party) {
            return None;
        }
        let (action, cost) = self.zoom_action_cost();
        let usable = party
            .members
            .first()
            .is_some_and(|member| member.hp > 0 && member.mp >= u16::from(cost));
        Some((action, cost, usable))
    }

    /// The known places in the original's order (ascending place number): `(name, place)`.
    pub(super) fn zoom_rows(&self) -> Vec<(Vec<u8>, u16)> {
        let Some(zoom) = &self.zoom else {
            return Vec::new();
        };
        let known = self.zoom_known;
        spell::known_destinations(&zoom.table, |place| {
            usize::from(place) < u32::BITS as usize && known & (1u32 << place) != 0
        })
        .into_iter()
        .map(|place| (place.name.clone(), place.number))
        .collect()
    }

    /// The Zoom list's title: `str_tm` 1400 "To where?".
    pub(super) fn zoom_title(&self) -> Vec<u8> {
        self.zoom_text(zoom_line::TITLE, "To where?")
    }

    fn zoom_text(&self, line: u16, fallback: &str) -> Vec<u8> {
        let text = self.misc_message(line);
        if text.is_empty() {
            fallback.as_bytes().to_vec()
        } else {
            text
        }
    }

    fn zoom_ceiling_text(&self) -> Vec<u8> {
        self.zoom
            .as_ref()
            .map(|zoom| zoom.ceiling.clone())
            .filter(|text| !text.is_empty())
            .unwrap_or_else(|| b"The party bangs its head on the ceiling!".to_vec())
    }

    fn zoom_row_index(&self, party: &Party) -> usize {
        self.spells(party).len()
    }

    /// Shows a notice in the port window and returns to `return_screen` on the next key.
    fn zoom_notice(&mut self, text: Vec<u8>, return_screen: Screen) {
        self.notice = Some(Notice {
            text,
            values: Vec::new(),
            target: None,
            vocation: None,
            next: NoticeNext::Return,
            return_screen,
        });
        self.screen = Screen::Notice;
    }

    /// Confirm on the Spells screen's Zoom row: an empty destination list is the failed spell
    /// (`str_tm` 9005 then 9016); otherwise the "To where?" list opens.
    pub(super) fn start_zoom(&mut self) {
        let rows = self.zoom_rows();
        if rows.is_empty() {
            status("zoom: no destination learned");
            let text = self.zoom_text(zoom_line::FAILS, "But the spell fails.");
            self.zoom_notice(text, Screen::Spells);
            return;
        }
        // The list is built once, as `ov_002::02157d40` builds it before the window opens.
        self.zoom_list = rows;
        self.cursor = 0;
        self.screen = Screen::Zoom;
    }

    /// Confirm on a Zoom row that is not usable because the leader's MP is below the cost.
    pub(super) fn zoom_not_enough_mp(&mut self) {
        let text = self.zoom_text(zoom_line::NOT_ENOUGH_MP, "Not enough MP!");
        self.zoom_notice(text, Screen::Spells);
    }

    /// One key on the destination list.
    pub(super) fn press_zoom(&mut self, button: Button, party: &mut Party) -> super::Effect {
        let rows = self.zoom_list.len().max(1);
        match button {
            Button::Up => self.cursor = (self.cursor + rows - 1) % rows,
            Button::Down => self.cursor = (self.cursor + 1) % rows,
            Button::Cancel => {
                self.cursor = self.zoom_row_index(party);
                self.screen = Screen::Spells;
            }
            Button::Confirm => {
                if let Some((_, place)) = self.zoom_list.get(self.cursor).cloned() {
                    self.cast_zoom(place, party);
                }
            }
        }
        super::Effect::None
    }

    /// Casts Zoom at `place` through `dq9_core::spell` and either leaves the map change for
    /// the application or shows the refusal.
    fn cast_zoom(&mut self, place: u16, party: &mut Party) {
        let (action, cost) = self.zoom_action_cost();
        let fallen = party.members.first().is_none_or(|member| member.hp == 0);
        let mp = party.members.first().map_or(0, |member| member.mp);
        let outcome = {
            let Some(zoom) = &self.zoom else {
                return;
            };
            let known = self.zoom_known;
            spell::cast_zoom(
                &zoom.table,
                place,
                |place| usize::from(place) < u32::BITS as usize && known & (1u32 << place) != 0,
                self.zoom_kind,
                fallen,
                mp,
                cost,
            )
        };
        match outcome {
            ZoomCast::Arrival(arrival) => {
                if let Some(member) = party.members.first_mut() {
                    member.set_mp(member.mp.saturating_sub(u16::from(arrival.mp_spent)));
                }
                status(&format!(
                    "zoom {} (action {action}): map {} at {:?} facing {}, MP {}",
                    arrival.place,
                    arrival.map,
                    arrival.position,
                    arrival.angle,
                    party.members.first().map_or(0, |member| member.mp)
                ));
                self.zoom_change = Some(arrival.map_change());
                self.close();
            }
            ZoomCast::Refused(refusal) => {
                status(&format!(
                    "zoom on place {place} (action {action}): refused ({refusal:?})"
                ));
                let text = match refusal {
                    ZoomRefusal::Fallen => b"You cannot act.".to_vec(),
                    ZoomRefusal::NotEnoughMp => {
                        self.zoom_text(zoom_line::NOT_ENOUGH_MP, "Not enough MP!")
                    }
                    ZoomRefusal::UnknownDestination(_) | ZoomRefusal::SpellFails => {
                        self.zoom_text(zoom_line::FAILS, "But the spell fails.")
                    }
                    ZoomRefusal::Ceiling => self.zoom_ceiling_text(),
                };
                self.cursor = self.zoom_row_index(party);
                self.zoom_notice(text, Screen::Spells);
            }
        }
    }
}
