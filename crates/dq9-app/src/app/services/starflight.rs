//! The Starflight Express conductors' list in the facility screen
//! (`ov_017::021a8614`, `ov_017::021a86d0`: overlay 17's conductor table, `str_ark` words,
//! trigger actions 215/216) and the travel state it leaves for the application
//! (`docs/re/starflight.md`).

use super::NoticeNext;
use super::Screen;
use super::Services;
use super::tables::archive_member;
use crate::app::status;
use crate::talk::Button;
use anyhow::Result;
use dq9_core::starflight::ConductorTable;
use dq9_core::starflight::{
    self, Arrival, Choice, Gates, Mode, Refusal, StationCall, Stop, Travel,
};
use dq9_formats::battle::text::MessageTable;
use dq9_formats::starflight as formats;
use std::collections::BTreeMap;

/// The state the application refreshes before keys and map changes: current stop (global
/// `+0x27b4`), story point and the flags the special arrival scenes read.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct World {
    pub current: Option<Stop>,
    pub story: (u8, u8, u8),
    pub gates: Gates,
}

/// The ROM tables the Starflight screen reads, loaded once when it first opens.
#[derive(Debug, Clone)]
pub(super) struct Data {
    table: ConductorTable,
    words: BTreeMap<u16, Vec<u8>>,
}

/// The open conductor's list.
#[derive(Debug, Clone)]
pub(super) struct State {
    mode: Mode,
    stops: Vec<Stop>,
    current: Option<Stop>,
    story: (u8, u8, u8),
    gates: Gates,
    /// The same-stop target while the Yes/No question is up.
    target: Option<Stop>,
    /// The same-stop arrival waiting for line 102's dismissal.
    pending: Option<Pending>,
}

/// What a confirmed choice leaves for the application: the stop becomes the current one and
/// the map changes to its own place. `leaving` and `arrival_scene` are the ROM's scenes; the
/// application records them (the cutscenes themselves are not played).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Pending {
    pub stop: Stop,
    pub arrival: Arrival,
    pub leaving: Option<u16>,
    pub arrival_scene: Option<u16>,
    /// Whether the choice was a ride (another stop) rather than the same-stop travel.
    pub ride: bool,
}

impl Services {
    /// Loads `str_ark` and overlay 17's conductor table once.
    fn ensure_starflight(&mut self, rom: &[u8]) -> Result<()> {
        if self.starflight_data.is_some() {
            return Ok(());
        }
        let member = formats::member("en");
        let bytes = archive_member(rom, formats::ARCHIVE, &member)?;
        let table = MessageTable::parse(&bytes)?;
        let mut words = BTreeMap::new();
        for number in table.numbers() {
            if let Some(text) = table.message(number) {
                words.insert(number, text.to_vec());
            }
        }
        let image = nds_rom::Rom::parse(rom)?;
        let overlays = image.overlays()?;
        let overlay = overlays
            .iter()
            .find(|overlay| overlay.id == formats::OVERLAY_ID)
            .ok_or_else(|| anyhow::anyhow!("overlay {} is missing", formats::OVERLAY_ID))?;
        let overlay_bytes = image.overlay_data(overlay)?;
        let table = formats::read(&overlay_bytes, overlay.ram_addr)
            .ok_or_else(|| anyhow::anyhow!("the Starflight table is past the overlay"))?;
        self.starflight_data = Some(Data { table, words });
        Ok(())
    }

    pub(crate) fn set_starflight_world(&mut self, world: World) {
        self.starflight_world = world;
    }

    /// Opens the conductors' list from trigger action 215.
    pub(crate) fn open_starflight(&mut self, rom: &[u8], call: StationCall) -> Result<()> {
        self.ensure_starflight(rom)?;
        let world = self.starflight_world;
        self.starflight = Some(State {
            mode: call.mode,
            stops: call.stops,
            current: world.current,
            story: world.story,
            gates: world.gates,
            target: None,
            pending: None,
        });
        self.cursor = 0;
        self.screen = Screen::Starflight;
        Ok(())
    }

    pub(super) fn starflight_word(&self, number: u16, fallback: &str) -> Vec<u8> {
        self.starflight_data
            .as_ref()
            .and_then(|data| data.words.get(&number))
            .cloned()
            .filter(|text| !text.is_empty())
            .unwrap_or_else(|| fallback.as_bytes().to_vec())
    }

    pub(super) fn starflight_title(&self) -> Vec<u8> {
        let Some(state) = &self.starflight else {
            return Vec::new();
        };
        self.starflight_word(state.mode.intro_line(), "Starflight Express")
    }

    /// The rows: the offered stops in the trigger record's order, then Cancel (message 6).
    pub(super) fn starflight_rows(&self) -> Vec<Vec<u8>> {
        let Some(state) = &self.starflight else {
            return Vec::new();
        };
        let mut rows: Vec<Vec<u8>> = state
            .stops
            .iter()
            .map(|stop| self.starflight_word(u16::from(stop.code()), "Stop"))
            .collect();
        rows.push(self.starflight_word(formats::CANCEL, "Cancel"));
        rows
    }

    fn starflight_choice(&self, target: Stop) -> Result<Choice, Refusal> {
        let (Some(data), Some(state)) = (&self.starflight_data, &self.starflight) else {
            return Err(Refusal::NotOffered(target));
        };
        let call = StationCall {
            mode: state.mode,
            stops: state.stops.clone(),
        };
        starflight::choose(
            &data.table,
            &call,
            state.current,
            target,
            state.story,
            state.gates,
        )
    }

    fn starflight_notice(&mut self, line: u16, next: NoticeNext, return_screen: Screen) {
        let text = self.starflight_word(line, "");
        self.notice = Some(super::Notice {
            text,
            values: Vec::new(),
            target: None,
            vocation: None,
            next,
            return_screen,
        });
        self.screen = Screen::Notice;
    }

    /// One key on the conductors' list or its question.
    pub(super) fn press_starflight(&mut self, button: Button) -> super::Effect {
        let Some((mode, stops_len, target)) = self.starflight.as_ref().map(|state| {
            (
                state.mode,
                state.stops.len(),
                state.stops.get(self.cursor).copied(),
            )
        }) else {
            self.close();
            return super::Effect::None;
        };
        let rows = stops_len + 1;
        match button {
            Button::Up => self.cursor = (self.cursor + rows - 1) % rows,
            Button::Down => self.cursor = (self.cursor + 1) % rows,
            Button::Cancel => self.close(),
            Button::Confirm => {
                let Some(target) = target else {
                    self.close();
                    return super::Effect::None;
                };
                match self.starflight_choice(target) {
                    Ok(Choice::SameStop { stop, .. }) => {
                        if let Some(state) = &mut self.starflight {
                            state.target = Some(stop);
                        }
                        let line = mode.same_stop_line();
                        self.starflight_notice(
                            line,
                            NoticeNext::StarflightQuestion,
                            Screen::Starflight,
                        );
                    }
                    Ok(Choice::Ride(travel)) => {
                        self.start_starflight_ride(travel);
                    }
                    Err(refusal) => {
                        let Refusal::NotOffered(stop) = refusal;
                        status(&format!("starflight: stop {} is not offered", stop.code()));
                    }
                }
            }
        }
        super::Effect::None
    }

    fn start_starflight_ride(&mut self, travel: Travel) {
        status(&format!(
            "starflight: ride {:?} -> {:?}, scenes {:?}/{} to map {} at {:?} facing {}",
            travel.from,
            travel.target,
            travel.leaving,
            travel.arrival_scene,
            travel.arrival.map,
            travel.arrival.position_f32(),
            travel.arrival.angle()
        ));
        self.starflight_travel = Some(Pending {
            stop: travel.target,
            arrival: travel.arrival,
            leaving: travel.leaving,
            arrival_scene: Some(travel.arrival_scene),
            ride: true,
        });
        self.close();
    }

    /// The same-stop question: Yes says line 102 then travels to the stop's own place; No
    /// says line 103 and returns to the list.
    pub(super) fn starflight_answer(&mut self, yes: bool) {
        let Some(state) = &self.starflight else {
            return;
        };
        let mode = state.mode;
        let target = state.target;
        if yes {
            let Some(target) = target else {
                return;
            };
            if let Ok(Choice::SameStop { stop, arrival }) = self.starflight_choice(target) {
                if let Some(state) = &mut self.starflight {
                    state.pending = Some(Pending {
                        stop,
                        arrival,
                        leaving: None,
                        arrival_scene: None,
                        ride: false,
                    });
                }
                self.starflight_notice(
                    mode.line(102),
                    NoticeNext::StarflightDepart,
                    Screen::Starflight,
                );
            }
        } else {
            self.starflight_notice(mode.line(103), NoticeNext::Return, Screen::Starflight);
        }
    }

    /// Line 102 was dismissed: leave the same-stop travel for the application.
    pub(super) fn finish_starflight_depart(&mut self) {
        let pending = self
            .starflight
            .as_mut()
            .and_then(|state| state.pending.take());
        if let Some(pending) = pending {
            status(&format!(
                "starflight: same stop {} to map {} at {:?} facing {}",
                pending.stop.code(),
                pending.arrival.map,
                pending.arrival.position_f32(),
                pending.arrival.angle()
            ));
            self.starflight_travel = Some(pending);
        }
        self.close();
    }

    /// Takes the travel a confirmed choice left for the application's next fixed step.
    pub(crate) fn take_starflight_travel(&mut self) -> Option<Pending> {
        self.starflight_travel.take()
    }
}
