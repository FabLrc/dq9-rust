//! The Starflight Express: the conductors' stop list, ride scenes and arrival destinations.
//!
//! Source: the EU overlay 17 conductor task (`ov_017::021a8614`, `021a86d0`), trigger actions
//! 215 (`0xd7`, start) and 216 (`0xd8`, set the stop the train is at), and the overlay 17
//! table read by [`dq9_formats::starflight`]. The task's state 99 starts either the arrival
//! scene of a ride (a leaving scene with the arriving scene parked behind it, `021bbbf8`,
//! chained by native 810), the same-stop question, or the special arrival scenes 28800
//! (Stella, Observatory, 10.8.1, flags 4..=10) and 29210 (Sterling, Realm, 17.1.1, flag
//! 21). Flow and evidence: `docs/re/starflight.md`.

pub use dq9_formats::starflight::ConductorTable;
use dq9_formats::starflight::{CANCEL, INTRO_LINE, SAME_STOP_LINE};
use dq9_formats::trigger::{Op, Trigger};

use crate::trigger::{Raw, State, Unsupported, first_match};

/// Trigger action 215 (`0xd7`): start the conductors' list with a mode and up to four stops.
pub const START_ACTION: u16 = 0xd7;
/// Trigger action 216 (`0xd8`): set global `+0x27b4` (the stop the train is at, condition
/// `0x5f`) to the argument.
pub const SET_STOP_ACTION: u16 = 0xd8;

/// The stop number 0..=5: 0 is none.
pub const STOP_NONE: u8 = 0;

/// One of the five stops (`ov_017::021a86d0` table at `0x021a91e8`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Stop {
    Observatory = 1,
    AlltradesAbbey = 2,
    RealmOfAlmighty = 3,
    GittinghamPalace = 4,
    RealmBeyond = 5,
}

impl Stop {
    pub const ALL: [Self; 5] = [
        Self::Observatory,
        Self::AlltradesAbbey,
        Self::RealmOfAlmighty,
        Self::GittinghamPalace,
        Self::RealmBeyond,
    ];

    pub fn code(self) -> u8 {
        self as u8
    }

    pub fn from_code(code: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|stop| stop.code() == code)
    }

    /// The Stop from a stop message number (`str_ark` 1..=5); `None` for Cancel (6).
    pub fn from_message(number: u16) -> Option<Self> {
        u8::try_from(number).ok().and_then(Self::from_code)
    }
}

/// Who conducts the train: mode 0 is Stella, mode 1 Sterling (`?mode` of action 215).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Stella,
    Sterling,
}

impl Mode {
    pub fn from_code(code: u8) -> Option<Self> {
        match code {
            0 => Some(Self::Stella),
            1 => Some(Self::Sterling),
            _ => None,
        }
    }

    /// `func_ov017_021a933c`: Sterling's lines are the Stella line number plus 100
    /// (`100`..`104` → `200`..`204`).
    pub fn line(self, base: u16) -> u16 {
        match self {
            Self::Stella => base,
            Self::Sterling => base.saturating_add(100),
        }
    }

    pub fn intro_line(self) -> u16 {
        self.line(INTRO_LINE)
    }

    pub fn same_stop_line(self) -> u16 {
        self.line(SAME_STOP_LINE)
    }
}

/// Action 215's parsed operands: the conductor mode and the stops the list offers, in the
/// order the compiled halfwords carry them (`Operand 0 high, low; operand 1 high, low`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StationCall {
    pub mode: Mode,
    pub stops: Vec<Stop>,
}

/// Parses a trigger action 215 (`0xd7`) into its mode and non-zero stops.
pub fn station_call(op: &Op<'_>) -> Option<StationCall> {
    if op.code != START_ACTION || op.operands.len() < 2 {
        return None;
    }
    let mode = Mode::from_code(op.arg as u8)?;
    let mut stops = Vec::new();
    for operand in &op.operands[..2] {
        let value = operand.int();
        for half in [(value >> 16) as u16, value as u16] {
            if let Some(stop) = u8::try_from(half).ok().and_then(Stop::from_code) {
                stops.push(stop);
            }
        }
    }
    Some(StationCall { mode, stops })
}

/// Parses a trigger action 216 (`0xd8`): the stop code it writes, or `None` for 0/unknown.
pub fn stop_action(op: &Op<'_>) -> Option<u8> {
    if op.code != SET_STOP_ACTION {
        return None;
    }
    Stop::from_code(op.arg as u8).map(Stop::code)
}

/// Raw trigger value global `+0x27b4`: the stop the train stands at (condition `0x5f`).
pub const STOP_RAW: Raw = Raw::Global27b4;

pub fn current_stop(state: &State) -> Option<Stop> {
    let value = state.raw.get(&STOP_RAW).copied().unwrap_or(0) as u16;
    Stop::from_code(value as u8)
}

pub fn set_stop(state: &mut State, stop: Option<Stop>) {
    match stop {
        Some(stop) => {
            state.raw.insert(STOP_RAW, u32::from(stop.code()));
        }
        None => {
            state.raw.insert(STOP_RAW, 0);
        }
    }
}

/// The flags the special arrival scenes read at state 99.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Gates {
    /// Game-wide flags 4..=10 set (the end of each story thread): Stella's Observatory scene
    /// 28800 replaces the ordinary arrival at story 10.8.1.
    pub stella_threads: bool,
    /// Game-wide flag 21 set: Sterling's Realm scene 29210 replaces the arrival at story
    /// 17.1.1.
    pub sterling_realm: bool,
}

impl Gates {
    pub fn read(flag: impl Fn(i32) -> bool) -> Self {
        Self {
            stella_threads: (4..=10).all(&flag),
            sterling_realm: flag(21),
        }
    }
}

/// Where a stop's own place is: map, `fx32` position and `fx32` facing (`Save_Warp+0x10`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Arrival {
    pub map: u16,
    pub position: [i32; 3],
    pub facing: i16,
}

impl Arrival {
    pub fn position_f32(self) -> [f32; 3] {
        self.position.map(|v| v as f32 / 4096.0)
    }

    pub fn angle(self) -> f32 {
        f32::from(self.facing) / 4096.0
    }
}

/// What choosing a stop does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice {
    /// The stop the train already stands at: line 101 asks Yes/No; Yes goes to the stop's
    /// own place with no scene.
    SameStop { stop: Stop, arrival: Arrival },
    /// Another stop: a leaving scene (if any) and an arriving scene, then the destination.
    Ride(Travel),
}

/// A ride: the scenes the conductor task starts and the stop it leads to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Travel {
    pub mode: Mode,
    pub from: Option<Stop>,
    pub target: Stop,
    /// Leaving scene (`None` when there is no stop the train is at).
    pub leaving: Option<u16>,
    /// Arriving scene, possibly the story's special replacement (28800/29210).
    pub arrival_scene: u16,
    /// The [Arrival] the travel ends at.
    pub arrival: Arrival,
}

/// Why a chosen stop did not start a journey (`ov_017::021a86d0`: only the offered stops
/// have a row; anything else is not selectable).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// The stop is not in the call's offered list (a closed destination).
    NotOffered(Stop),
}

/// The stop's own place from the overlay table.
pub fn place(table: &ConductorTable, stop: Stop) -> Arrival {
    let place = table.places[usize::from(stop.code() - 1)];
    Arrival {
        map: place.map,
        position: place.position,
        facing: place.facing,
    }
}

/// The leaving scene of `from` for `target` (`ov_017::021a86d0` state 99, `switch` on the
/// current stop). `None` when the train has no stop (0) or the switch has no case.
pub fn leaving_scene(table: &ConductorTable, from: Option<Stop>, target: Stop) -> Option<u16> {
    let scene = match from? {
        Stop::Observatory => table.leave_observatory,
        Stop::AlltradesAbbey if target == Stop::GittinghamPalace => table.leave_abbey_gittingham,
        Stop::AlltradesAbbey => table.leave_abbey_other,
        Stop::RealmOfAlmighty => table.leave_realm,
        Stop::GittinghamPalace if target == Stop::AlltradesAbbey => table.leave_gittingham_abbey,
        Stop::GittinghamPalace => table.leave_gittingham_other,
        Stop::RealmBeyond => table.leave_realm_beyond,
    };
    (scene != 0).then_some(scene)
}

/// The arriving scene for `target`, the story's replacement when its gates hold.
pub fn arrival_scene(
    table: &ConductorTable,
    mode: Mode,
    target: Stop,
    story: (u8, u8, u8),
    gates: Gates,
) -> u16 {
    if story == (10, 8, 1)
        && mode == Mode::Stella
        && target == Stop::Observatory
        && gates.stella_threads
    {
        return table.stella_observatory;
    }
    if story == (17, 1, 1)
        && mode == Mode::Sterling
        && target == Stop::RealmOfAlmighty
        && gates.sterling_realm
    {
        return table.sterling_realm;
    }
    table.arrive[usize::from(target.code() - 1)]
}

/// Chooses `target` from the conductor's list. A stop not offered by the call is refused.
pub fn choose(
    table: &ConductorTable,
    call: &StationCall,
    current: Option<Stop>,
    target: Stop,
    story: (u8, u8, u8),
    gates: Gates,
) -> Result<Choice, Refusal> {
    if !call.stops.contains(&target) {
        return Err(Refusal::NotOffered(target));
    }
    let arrival = place(table, target);
    if current == Some(target) {
        return Ok(Choice::SameStop {
            stop: target,
            arrival,
        });
    }
    let leaving = leaving_scene(table, current, target);
    let arrival_scene = arrival_scene(table, call.mode, target, story, gates);
    // When no leaving scene exists (no current stop), the state starts the arrival scene as
    // the event itself (`if uVar18 == 0 { uVar18 = uVar19; uVar20 = 0 }`).
    let (leaving, arrival_scene) = match leaving {
        Some(scene) => (Some(scene), arrival_scene),
        None => (None, arrival_scene),
    };
    Ok(Choice::Ride(Travel {
        mode: call.mode,
        from: current,
        target,
        leaving,
        arrival_scene,
        arrival,
    }))
}

/// Finds the trigger that answers a conversation with `npc`/`context` and returns a pure
/// action 215 record. The triggers are filtered by `room` and the story track's
/// chapter/step, the event words are set to the talk event's, and the state restored.
/// `Ok(None)` when no action 215 trigger matches or the matching trigger has other actions
/// (the caller keeps the ordinary conversation path).
pub fn talk_call<'t, 'a>(
    triggers: &'t [Trigger<'a>],
    room: i32,
    state: &mut State,
    npc: u16,
    context: u16,
) -> Result<Option<StationCall>, Unsupported> {
    let track = &state.tracks[state.track];
    let (chapter, step) = (i32::from(track.chapter), i32::from(track.step));
    let loaded: Vec<Trigger<'a>> = triggers
        .iter()
        .filter(|trigger| trigger.loaded(room, chapter, step))
        .cloned()
        .collect();
    let saved = state.event;
    state.event = [0; 12];
    state.event[0] = u32::from(npc);
    state.event[5] = u32::from(context);
    let matched = first_match(&loaded, 0, state);
    state.event = saved;
    let trigger = matched?;
    let Some(trigger) = trigger else {
        return Ok(None);
    };
    if trigger.actions.len() != 1 {
        return Ok(None);
    }
    Ok(station_call(&trigger.actions[0]))
}

/// The stop message number of a row: the stop code 1..=5, or [`CANCEL`] (6) for the cancel
/// row. `None` past the end of a conductor's list.
pub fn row_message(stops: &[Stop], cursor: usize) -> Option<u16> {
    match stops.get(cursor) {
        Some(stop) => Some(u16::from(stop.code())),
        None if cursor == stops.len() => Some(CANCEL),
        None => None,
    }
}

/// The message number of the yes/no question for the current stop (101 / 201).
pub fn same_stop_message(mode: Mode) -> u16 {
    mode.same_stop_line()
}

/// Action 216 (`0xd8`) writes the host's stop only; returns whether the action was one.
pub fn apply_stop_action(op: &Op<'_>, state: &mut State) -> bool {
    if let Some(code) = stop_action(op) {
        set_stop(state, Stop::from_code(code));
        true
    } else if op.code == SET_STOP_ACTION {
        set_stop(state, None);
        true
    } else {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dq9_formats::table::Value;

    fn op(code: u16, arg: u16, operands: &[u32]) -> Op<'static> {
        Op {
            code,
            arg,
            operands: operands.iter().copied().map(Value::Int).collect(),
        }
    }

    fn table() -> ConductorTable {
        use dq9_formats::starflight::StopPlace;
        ConductorTable {
            places: [
                StopPlace {
                    map: 4504,
                    position: [-0xd000, 0x4333, -0xd000],
                    facing: 0,
                },
                StopPlace {
                    map: 20007,
                    position: [-0x2b000, 0x14cc, -0x22000],
                    facing: 0,
                },
                StopPlace {
                    map: 4301,
                    position: [0, -0x6ccc, 0],
                    facing: 0x3244,
                },
                StopPlace {
                    map: 20034,
                    position: [0x4000, 0x14cc, 0x41000],
                    facing: 0,
                },
                StopPlace {
                    map: 4400,
                    position: [0, -0x5ccc, 0x1000],
                    facing: 0x3244,
                },
            ],
            leave_observatory: 29506,
            leave_abbey_gittingham: 29500,
            leave_abbey_other: 29515,
            leave_gittingham_abbey: 29503,
            leave_gittingham_other: 29516,
            leave_realm: 29509,
            leave_realm_beyond: 29512,
            arrive: [29507, 29501, 29510, 29504, 29513],
            stella_observatory: 28800,
            sterling_realm: 29210,
        }
    }

    #[test]
    fn action_215_reads_the_mode_and_halves_in_order() {
        let call = station_call(&op(0xd7, 0, &[0x0001_0002, 0x0004_0000])).unwrap();
        assert_eq!(call.mode, Mode::Stella);
        assert_eq!(
            call.stops,
            [
                Stop::Observatory,
                Stop::AlltradesAbbey,
                Stop::GittinghamPalace
            ]
        );
        let call = station_call(&op(0xd7, 1, &[0x0001_0002, 0x0005_0004])).unwrap();
        assert_eq!(call.mode, Mode::Sterling);
        assert_eq!(
            call.stops,
            [
                Stop::Observatory,
                Stop::AlltradesAbbey,
                Stop::RealmBeyond,
                Stop::GittinghamPalace
            ]
        );
        assert!(station_call(&op(0xd7, 2, &[0, 0])).is_none());
        assert!(station_call(&op(0xd8, 2, &[])).is_none());
    }

    #[test]
    fn action_216_sets_the_global_stop() {
        let mut state = State::default();
        assert_eq!(current_stop(&state), None);
        assert!(apply_stop_action(&op(0xd8, 2, &[]), &mut state));
        assert_eq!(current_stop(&state), Some(Stop::AlltradesAbbey));
        assert_eq!(state.raw.get(&STOP_RAW), Some(&2));
        assert!(apply_stop_action(&op(0xd8, 0, &[]), &mut state));
        assert_eq!(current_stop(&state), None);
        assert!(!apply_stop_action(&op(0xd7, 0, &[0, 0]), &mut state));
    }

    #[test]
    fn a_closed_destination_is_refused_and_a_ride_uses_the_scene_table() {
        let table = table();
        let call = StationCall {
            mode: Mode::Stella,
            stops: vec![Stop::Observatory, Stop::AlltradesAbbey],
        };
        assert_eq!(
            choose(
                &table,
                &call,
                Some(Stop::AlltradesAbbey),
                Stop::RealmOfAlmighty,
                (6, 1, 1),
                Gates::default()
            ),
            Err(Refusal::NotOffered(Stop::RealmOfAlmighty))
        );
        let Choice::Ride(travel) = choose(
            &table,
            &call,
            Some(Stop::AlltradesAbbey),
            Stop::Observatory,
            (6, 1, 1),
            Gates::default(),
        )
        .unwrap() else {
            panic!("a ride");
        };
        assert_eq!(travel.leaving, Some(29515));
        assert_eq!(travel.arrival_scene, 29507);
        assert_eq!(travel.arrival.map, 4504);
        assert_eq!(travel.arrival.position, [-0xd000, 0x4333, -0xd000]);
        let Choice::SameStop { stop, arrival } = choose(
            &table,
            &call,
            Some(Stop::Observatory),
            Stop::Observatory,
            (6, 1, 1),
            Gates::default(),
        )
        .unwrap() else {
            panic!("same stop");
        };
        assert_eq!(stop, Stop::Observatory);
        assert_eq!(arrival.map, 4504);
    }

    #[test]
    fn the_story_replacement_scenes_need_their_story_flags_and_mode() {
        let table = table();
        let stella = StationCall {
            mode: Mode::Stella,
            stops: vec![Stop::Observatory, Stop::AlltradesAbbey],
        };
        let gates = Gates {
            stella_threads: true,
            sterling_realm: false,
        };
        let Choice::Ride(travel) = choose(
            &table,
            &stella,
            Some(Stop::AlltradesAbbey),
            Stop::Observatory,
            (10, 8, 1),
            gates,
        )
        .unwrap() else {
            panic!("ride");
        };
        assert_eq!(travel.arrival_scene, 28800);
        let Choice::Ride(travel) = choose(
            &table,
            &stella,
            Some(Stop::AlltradesAbbey),
            Stop::Observatory,
            (10, 8, 2),
            gates,
        )
        .unwrap() else {
            panic!("ride");
        };
        assert_eq!(travel.arrival_scene, 29507, "step must be 10.8.1");

        let sterling = StationCall {
            mode: Mode::Sterling,
            stops: vec![Stop::RealmOfAlmighty],
        };
        let gates = Gates {
            stella_threads: false,
            sterling_realm: true,
        };
        let Choice::Ride(travel) = choose(
            &table,
            &sterling,
            Some(Stop::AlltradesAbbey),
            Stop::RealmOfAlmighty,
            (17, 1, 1),
            gates,
        )
        .unwrap() else {
            panic!("ride");
        };
        assert_eq!(travel.arrival_scene, 29210);
        assert_eq!(
            choose(
                &table,
                &sterling,
                Some(Stop::AlltradesAbbey),
                Stop::RealmOfAlmighty,
                (17, 1, 1),
                Gates::default(),
            )
            .unwrap(),
            Choice::Ride(Travel {
                mode: Mode::Sterling,
                from: Some(Stop::AlltradesAbbey),
                target: Stop::RealmOfAlmighty,
                leaving: Some(29515),
                arrival_scene: 29510,
                arrival: Arrival {
                    map: 4301,
                    position: [0, -0x6ccc, 0],
                    facing: 0x3244,
                },
            })
        );
    }

    #[test]
    fn mode_lines_shift_sterlings_by_a_hundred() {
        assert_eq!(Mode::Stella.line(101), 101);
        assert_eq!(Mode::Sterling.line(101), 201);
        assert_eq!(Mode::Sterling.intro_line(), 200);
        assert_eq!(same_stop_message(Mode::Sterling), 201);
        assert_eq!(row_message(&[Stop::Observatory], 0), Some(1));
        assert_eq!(row_message(&[Stop::Observatory], 1), Some(CANCEL));
        assert_eq!(row_message(&[Stop::Observatory], 2), None);
    }
}
