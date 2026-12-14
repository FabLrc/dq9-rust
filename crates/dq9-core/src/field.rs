//! Field regions: what the game does each frame with the leader's position and the regions
//! of the map's `.bmbl` (`docs/re/map-archive.md`, "Doors, zones and map changes",
//! `docs/re/trigger.md`, "Zones"). No I/O: the caller supplies the parsed regions
//! (`dq9_formats::map::Regions`) and the bytes of the scenario trigger file.
//!
//! [`Field::step`] runs, for one map and one leader pose, the checks of the field task
//! (`ov_017::0219755c`): doorways (`ov_017::02197a64`, `02198f84`), areas of the map
//! (`ov_017::0219814c`), areas added by triggers (`ov_017::02198e30`) and map-changing warps
//! (`ov_017::0219ca88`). It returns [`Event`]s: map changes the application carries out, and
//! trigger requests (`dq9_core::trigger::Request`) it cannot honour yet.
//!
//! Positions are fixed point (`fx32`, 4096 = 1.0) inside the tests, like the game; the
//! public pose is in world units (`f32`).
//!
//! port: 0x020321f0, 0x02031128, 0x02032158, 0x02094bac, 0x02064b08
//! port: ov_017::0219814c, ov_017::02198e30

use std::collections::VecDeque;
use std::f32::consts::PI;

use dq9_formats::map::{
    FLAG_SIDE, FLAG_WARP, Regions, Warp, WarpVolume, ZONE_AREA, ZONE_DOORWAY, Zone, ZoneVolume,
    fix32_cos, fix32_sin, reduce_angle,
};
use dq9_formats::table::Table;
use dq9_formats::trigger::{Op, Trigger};
use glam::Vec3;
use nds_rom::Result;

use crate::fx;
use crate::trigger::{
    Flow, Raw, Request, State, TRACKS, Unsupported, degrees_to_angle, first_match, fixed, high,
    run_action, run_deferred, track_of_room,
};

/// One turn as `fx32` (`0x6488`).
const TWO_PI: i32 = fx::TWO_PI;
/// Events of `docs/re/trigger.md`.
const EVENT_TALK: i32 = 0;
const EVENT_TALK_END: i32 = 1;
const EVENT_END: i32 = 11;
const EVENT_ENTER_AREA: i32 = 2;
const EVENT_ARRIVAL: i32 = 3;
const EVENT_LEAVE_AREA: i32 = 5;
const EVENT_WARP: i32 = 6;
const EVENT_BATTLE_WON: i32 = 15;
const EVENT_BATTLE_LOST: i32 = 16;
const EVENT_DOORWAY: i32 = 17;
const EVENT_LOADED: i32 = 20;
/// Global flag `0x33e + 9` written by `func_020ae4ec(9, on)` at the end of trigger action
/// `0xa9` (`func_020ae7d4`): set while the map's gate pair stands open. `func_020ae53c`
/// reads it back with `func_020ae7d4(Flags_Test(0x347))` whenever the map loads.
pub const GATE_FLAG: i32 = 0x347;
/// The gate pair `func_020ae7d4` acts on: the block-0 objects `0xd` and `0xf`, whose hidden
/// bit it writes in opposite directions (`func_0201b600` looks them up by placement id).
pub fn gate_pair(open: bool) -> [Request; 2] {
    // A hidden parent hides its collision children (D01M01: 14 under 13, 16 under 15).
    let hidden = if open { [true, false] } else { [false, true] };
    [
        Request::SetPlacementHidden {
            block: 0,
            placement: 13,
            hidden: hidden[0],
        },
        Request::SetPlacementHidden {
            block: 0,
            placement: 15,
            hidden: hidden[1],
        },
    ]
}
/// Dot-product band of the doorway approach test (`0x170 - 0xccc`, `ov_017::02197a64`):
/// the hero must walk or look within about 45 degrees of the door's axis.
const APPROACH_BAND: i32 = 0xccc - 0x170;
/// Consecutive frames walking into a doorway before it reacts (`+0x42ec` counts to 3).
const APPROACH_FRAMES: i16 = 3;
/// Doorway flag set by trigger actions 0x6c/0x88 ("already opened"): the doorway is
/// skipped (`ov_017::02197a64` tests bits 0 and 2).
const DOORWAY_USED: u16 = 0x4;
const DOORWAY_DISABLED: u16 = 0x1;

pub use crate::fx::Fx3;

/// `fx32` of a world coordinate (`_ffix` of `4096 * x`, truncating).
pub fn to_fx(position: Vec3) -> Fx3 {
    position.to_array().map(|v| (v * 4096.0) as i32)
}

fn from_fx(v: Fx3) -> Vec3 {
    Vec3::from_array(v.map(|c| c as f32 / 4096.0))
}

/// The game's object angle (0 faces +z, `(sin a, cos a)` is the direction) as the yaw of
/// [`crate::Hero`] and the application camera (0 faces -z).
pub fn yaw_of_angle(angle: f32) -> f32 {
    PI - angle
}

/// Inverse of [`yaw_of_angle`].
pub fn angle_of_yaw(yaw: f32) -> f32 {
    PI - yaw
}

/// `(a * a + 0x800) >> 12`, the handlers' fixed-point square.
fn square(a: i32) -> i32 {
    fx::mul(a, a)
}

/// `func_02031118` (`0x02031128`): whether `p` is inside the box `[high x y z, low x y z]`,
/// edges included.
fn in_box(p: Fx3, b: &[i32; 6]) -> bool {
    !(b[0] < p[0] || b[1] < p[1] || b[2] < p[2] || p[0] < b[3] || p[1] < b[4]) && b[5] <= p[2]
}

/// `func_020321e0` (`0x020321f0`): the box test with a rotation about Y. A rotated box first
/// refuses a point further across the ground from `center` than `radius_sq` allows, then
/// turns the point back about the center by `-angle` (`RotationMatrixY`,
/// `MTX_MultVec43`: `x' = x cos a - z sin a`, `z' = x sin a + z cos a`).
fn in_rotated_box(p: Fx3, b: &[i32; 6], angle: i32, center: Fx3, radius_sq: i32) -> bool {
    let mut q = p;
    if angle != 0 {
        let d = [p[0] - center[0], p[1] - center[1], p[2] - center[2]];
        if radius_sq < square(d[0]).wrapping_add(square(d[2])) {
            return false;
        }
        // `RotationMatrixY(fix32ReduceAngle0To2Pi(-angle))`: the matrix of `MTX_RotY43_`
        // is `[c 0 -s; 0 1 0; s 0 c]` applied to a row vector.
        let turn = reduce_angle(angle.wrapping_neg());
        let (sin, cos) = (i64::from(fix32_sin(turn)), i64::from(fix32_cos(turn)));
        let x = ((i64::from(d[0]) * cos + i64::from(d[2]) * sin) >> 12) as i32;
        let z = ((-i64::from(d[0]) * sin + i64::from(d[2]) * cos) >> 12) as i32;
        q = [
            x.wrapping_add(center[0]),
            d[1].wrapping_add(center[1]),
            z.wrapping_add(center[2]),
        ];
    }
    in_box(q, b)
}

/// `func_02032148` (`0x02032158`): the vertical cylinder from `center` up by `height`, of
/// radius `radius`.
fn in_cylinder(p: Fx3, center: Fx3, radius: i32, height: i32) -> bool {
    if p[1] < center[1] || center[1].wrapping_add(height) < p[1] {
        return false;
    }
    square(p[2].wrapping_sub(center[2])).wrapping_add(square(p[0].wrapping_sub(center[0])))
        <= square(radius)
}

/// Region bit: the zone holds once, then never again (`+0x28 & 1`).
const ONCE: u32 = 1;
/// Region bit: the hero has been inside a once-only zone.
const ENTERED: u32 = 2;
/// Region bit: a once-only zone was entered and left.
const SPENT: u32 = 4;
/// Region bit: the zone never holds.
const OFF: u32 = 8;

/// A zone of the map and its runtime bits (`+0x28`, and `+0x2e >> 4` of a doorway).
#[derive(Debug, Clone)]
struct Slot {
    zone: Zone,
    /// `+0x28`: [`ONCE`], [`ENTERED`], [`SPENT`], [`OFF`]. No record sets any at load.
    bits: u32,
    /// The doorway's flags with their runtime bits.
    flags: u16,
}

impl Slot {
    fn new(zone: &Zone) -> Self {
        Self {
            flags: zone.flags,
            zone: zone.clone(),
            bits: 0,
        }
    }

    /// `func_02094b9c` (`0x02094bac`): whether the zone holds the point; may update its
    /// once-only bits. A depth below 1 makes a cylinder of radius width and height `height`.
    fn holds(&mut self, p: Fx3) -> bool {
        if self.bits & OFF != 0 {
            return false;
        }
        let inside = zone_volume_holds(&self.zone.volume, p);
        let mut holds = inside;
        if inside {
            if self.bits & ONCE != 0 {
                let live = self.bits & SPENT == 0;
                if live {
                    self.bits |= ENTERED;
                }
                holds = live;
            }
        } else if self.bits & ONCE != 0 && self.bits & ENTERED != 0 {
            self.bits |= SPENT;
        }
        holds
    }
}

/// An area added by a trigger's action 0x8f (`Trig_RunAction` case `0x2b`, struct of 0x30
/// bytes, appended by `Trig_AddArea`, `0x02064b08`).
#[derive(Debug, Clone, PartialEq, Eq)]
struct AddedArea {
    id: u16,
    angle: i32,
    center: Fx3,
    radius_sq: i32,
    /// Upper then lower corner.
    bounds: [i32; 6],
}

impl AddedArea {
    /// Action 0x8f: area `arg`, upper corner, lower corner, angle in degrees. The squared
    /// radius is made from the box's width and **height** (`docs/re/trigger.md`).
    fn new(op: &Op<'_>) -> Option<Self> {
        let v = op.operands.get(..7)?;
        let high = [0, 1, 2].map(|i| fixed(&v[i]));
        let low = [0, 1, 2].map(|i| fixed(&v[3 + i]));
        // degrees * pi / 180 * 4096 in `f32`, truncated, then folded into one turn.
        let degrees = v[6].int() as i32 as f32;
        let mut angle = i32::from(((degrees * PI) / 180.0 * 4096.0) as i16);
        if angle > TWO_PI {
            angle -= TWO_PI;
        } else if angle < 0 {
            angle += TWO_PI;
        }
        let size = [0, 1, 2].map(|i| high[i].wrapping_sub(low[i]));
        Some(Self {
            id: op.arg,
            angle,
            center: [0, 1, 2].map(|i| high[i].wrapping_add(low[i]) >> 1),
            radius_sq: square(size[0] / 2).wrapping_add(square(size[1] / 2)),
            bounds: [high[0], high[1], high[2], low[0], low[1], low[2]],
        })
    }

    fn holds(&self, p: Fx3) -> bool {
        in_rotated_box(p, &self.bounds, self.angle, self.center, self.radius_sq)
    }
}

/// Whether `p` is inside the box of a `0x72` warp (`ov_017::0219ca88`'s test).
fn warp_volume_holds(v: &WarpVolume, p: Fx3) -> bool {
    let b = [
        v.high[0], v.high[1], v.high[2], v.low[0], v.low[1], v.low[2],
    ];
    in_rotated_box(p, &b, i32::from(v.angle), v.center, v.radius_sq)
}

/// Whether `p` is inside the volume of a zone: a cylinder when its depth is below 1, else
/// a rotated box (`0x02094bac`, without the once-only bits).
fn zone_volume_holds(v: &ZoneVolume, p: Fx3) -> bool {
    if v.size[2] < 1 {
        return in_cylinder(p, v.center, v.size[0], v.size[1]);
    }
    let half = v.size.map(|s| s >> 1);
    let high = [0, 1, 2].map(|i| v.center[i].wrapping_add(half[i]));
    let low = [0, 1, 2].map(|i| v.center[i].wrapping_sub(half[i]));
    let b = [high[0], high[1], high[2], low[0], low[1], low[2]];
    in_rotated_box(p, &b, i32::from(v.angle), v.center, v.radius_sq)
}

/// Whether `position` is inside the box of a `0x72` warp (`ov_017::0219ca88`'s test).
pub fn warp_contains(warp: &Warp, position: Vec3) -> bool {
    warp_volume_holds(&warp.volume, to_fx(position))
}

/// Whether `position` is inside a zone, without its once-only bits (`0x02094bac`).
pub fn zone_contains(zone: &Zone, position: Vec3) -> bool {
    zone_volume_holds(&zone.volume, to_fx(position))
}

/// `iRam02197a60`, `-0xccc` (0.8 in `fx12`): `Field_CheckType9Zones` counts a walking frame
/// only while the zone's axis and the direction tested against it point the same way past
/// `±0xccc`.
const TYPE9_AXIS: i32 = 0x0ccc;

/// A type-9 zone of a map (`0x73` kind 9) with the ids its `0x74` action carries
/// (`ov_017::021975e4`): `+0x2c` its own id (value 0), `+0x2e` the id of the zone it links
/// to (value 1), and `+0x31` bit 0 (`against`) selects the side of the axis the hero must
/// face. The `.bmbl` record pair is read by [`type9_zones`].
#[derive(Debug, Clone, PartialEq)]
pub struct Type9Zone {
    pub zone: Zone,
    pub id: u16,
    pub link: u16,
    /// `+0x31` bit 0: true when the hero must face **against** the zone's direction.
    pub against: bool,
}

/// Reads the type-9 zones of a `.bmbl` table: every `0x73` takes the `0x74` that follows and
/// completes the last zone read (`0x0201d648`); the zones pair with [`Regions::zones`] in
/// file order, and only kind 9 keeps its action's values 0, 1 and 3.
pub fn type9_zones(table: &Table<'_>, regions: &Regions) -> Vec<Type9Zone> {
    let mut actions: Vec<Option<(u16, u16, bool)>> = Vec::new();
    for record in &table.records {
        match record.kind {
            0x73 => actions.push(None),
            0x74 => {
                let values = &record.values;
                if values.len() >= 4
                    && let Some(slot) = actions.last_mut()
                {
                    *slot = Some((
                        values[0].int() as u16,
                        values[1].int() as u16,
                        values[3].int() & 1 != 0,
                    ));
                }
            }
            _ => {}
        }
    }
    regions
        .zones
        .iter()
        .zip(actions)
        .filter(|(zone, _)| zone.kind == 9)
        .filter_map(|(zone, action)| {
            let (id, link, against) = action?;
            Some(Type9Zone {
                zone: zone.clone(),
                id,
                link,
                against,
            })
        })
        .collect()
}

/// The leader: position, facing and requested direction.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Leader {
    pub position: Vec3,
    /// Facing as a [`crate::Hero`] yaw.
    pub yaw: f32,
    /// World direction the player asks for (horizontal), zero when idle.
    pub input: Vec3,
}

/// Where a map change comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cause {
    /// A `0x72` warp (`kind`: 1 for the doors whose approach the game animates).
    Warp { index: usize, kind: i32 },
    /// A doorway touched, by its class and number.
    Doorway { class: u8, number: u8 },
    /// A trigger action asked for it.
    Trigger,
    /// A Zoom cast (`ov_002::02165b44`): the place whose table row chose the map, position
    /// and facing.
    Zoom { place: u16 },
}

/// Leave for another map.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MapChange {
    /// Map id (`maplist9.bin`).
    pub destination: u16,
    /// Arrival position, `None` when the cause gives none (the application picks one).
    pub position: Option<Vec3>,
    /// Arrival orientation as the game's object angle; see [`yaw_of_angle`].
    pub angle: Option<f32>,
    /// Entry point of the destination (`0x72` value 15, trigger action 0x85…) **[unknown]**.
    pub entry: Option<i32>,
    pub cause: Cause,
}

/// Fade-out ticks of the map entry (`ov_017::0219e384` state 0: `SetBrightness(-16, 15)`).
/// Brightness transitions run on every VBlank (60 Hz), so this is 15 fixed steps.
pub const DOOR_FADE_OUT_TICKS: u16 = 15;
/// Fade-in ticks after the destination map is loaded: `ov_017::0219e384` state 9 fades the
/// **main** engine only (`SetMainBrightness(0, 15)`); the capture
/// `build/evidence/v2-door-task/door-phases.jsonl` shows 20 frames from -16 to 0, the sub
/// engine returning separately (map/bottom-screen transition). A timing model, not a
/// decomp constant.
pub const DOOR_FADE_IN_TICKS: u16 = 20;

/// Phase of a confirmed type-1 door (`0x72` value 7 = 1): the screen fades out, the map
/// changes once at black, then fades in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DoorPhase {
    FadeOut,
    FadeIn,
}

/// The warp door task the field queue runs for a type-1 warp (`ov_017::0219cd98`, task 8:
/// `Field_WarpFromRegion` then `Save_Warp+2`), followed by the map entry (`ov_017::0219e384`).
#[derive(Debug, Clone)]
pub struct DoorTask {
    change: MapChange,
    phase: DoorPhase,
    ticks: u16,
}

impl DoorTask {
    pub fn phase(&self) -> DoorPhase {
        self.phase
    }

    /// Ticks spent in [`DoorTask::phase`].
    pub fn ticks(&self) -> u16 {
        self.ticks
    }

    /// The map change the task carries.
    pub fn change(&self) -> MapChange {
        self.change
    }
}

/// How [`Field::step_inner`] treats a type-1 (`door`) warp.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WarpMode {
    /// Change map at once (region tests, the camera crossings, the trigger simulator).
    Immediate,
    /// Arm task 8 on a confirm edge, then fade and change map at black.
    Confirm(bool),
}

fn map_change_of(warp: &Warp, index: usize) -> MapChange {
    MapChange {
        destination: warp.destination,
        position: Some(from_fx(warp.arrival)),
        angle: Some(f32::from(warp.arrival_angle) / 4096.0),
        entry: (warp.entry >= 0).then_some(warp.entry),
        cause: Cause::Warp {
            index,
            kind: warp.kind,
        },
    }
}

/// What the talk event (event 0) did, see [`Field::talk`].
#[derive(Debug, Clone, PartialEq)]
pub enum TalkTrigger {
    /// No trigger holds: the conversation starts with the zone's context.
    NoTrigger,
    /// A trigger ran; its requests replace the conversation (a [`Request::Talk`] starts it with
    /// the context the trigger gives).
    Fired(Vec<Event>),
    /// The trigger reached a condition that is not modelled and was not evaluated.
    Unsupported(u16),
}

/// What [`Field`] asks of the application.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    MapChange(MapChange),
    /// A request of a fired trigger the engine cannot carry out before J3 (conversations,
    /// scripted events, removals…).
    Request(Request),
    /// A trigger reached a condition that is not modelled and was not evaluated.
    Unsupported(u16),
}

/// A way out of a map (see [`Field::exits`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Exit {
    /// The map it leads to by itself; `None` for a doorway only a trigger sends somewhere.
    pub destination: Option<u16>,
    /// A point inside its volume.
    pub position: Vec3,
    /// Direction to walk into a doorway, against its facing (zero for a warp).
    pub heading: Vec3,
    /// The `0x72` volume of a warp, when this exit is one.
    pub warp: Option<WarpVolume>,
    /// The `0x73` volume of a doorway, when this exit is one.
    pub door: Option<ZoneVolume>,
    /// Class and number of a doorway (native 584 names the placement `number` of block entry
    /// `class`); both zero for a warp.
    pub class: u8,
    pub number: u8,
}

/// Whether `position` is inside the trigger volume of `exit`: standing or walking there is
/// what makes the warp or doorway fire (`ov_017::0219ca88`, `ov_017::02197a64`).
pub fn exit_contains(exit: &Exit, position: Vec3) -> bool {
    let p = to_fx(position);
    if let Some(v) = &exit.warp {
        return warp_volume_holds(v, p);
    }
    if let Some(v) = &exit.door {
        return zone_volume_holds(v, p);
    }
    false
}

/// Map state of the field: regions with their runtime bits, the area the leader stands in,
/// the areas triggers added, and the trigger file of the map.
#[derive(Debug, Clone)]
pub struct Field {
    room: u16,
    warps: Vec<Warp>,
    /// Newest first, like the game's lists.
    doorways: Vec<Slot>,
    areas: Vec<Slot>,
    added: Vec<AddedArea>,
    trigger_file: Option<Vec<u8>>,
    /// Index in `areas` of the area holding the leader (stored on the leader object).
    area: Option<usize>,
    /// Id of the added area holding the leader (`+0x491` of the trigger object).
    added_area: Option<u16>,
    /// Field manager `+0x4446`: id of the added area the leader last entered.
    pub entered_area: Option<u16>,
    /// `+0x42ec`: frames spent walking into a doorway.
    approach: i16,
    /// Task 8 of the field queue: the confirm edge armed this type-1 warp and its change.
    armed: Option<MapChange>,
    /// Set by the application's door step before the gameplay field step: the type-1 gate
    /// (confirm) then applies instead of the immediate path the region tests use.
    gameplay_step: bool,
    /// An action-key edge seen by the door step, consumed by the next gameplay field step.
    wants_confirm: bool,
    /// The type-1 door task once `Save_Warp+2` was consumed (fade out, change, fade in).
    door_task: Option<DoorTask>,
    /// The map's type-9 zones with their `0x74` action ids (`Field_CheckType9Zones`,
    /// `ov_017::021975e4`); empty unless [`Field::set_type9_zones`] filled it.
    type9: Vec<Type9Zone>,
    /// `+0x42ee`: the frames spent walking into a type-9 zone, 0 to 2.
    type9_counter: i16,
}

/// `data/scenario/trigger<xxx>.bin` of a map code (`Trig_LoadMap`, `0x0206462c`): the first
/// three characters, or `F` alone for the field maps.
pub fn trigger_path(code: &str) -> Option<String> {
    let prefix = if code.starts_with('F') {
        "F"
    } else {
        code.get(..3)?
    };
    Some(format!("data/scenario/trigger{prefix}.bin"))
}

/// Trigger state of a new game at `story`: flags, quests and the same progress on every
/// scenario track (the real game keeps one per track; a single story point is all the
/// application is given). The time of day is a nonzero value by day **[hypothesis]**.
pub fn initial_state(story: &dq9_formats::cast::Story) -> State {
    let mut state = State {
        flags: story.flags.clone(),
        quests: story.quests.clone(),
        time_of_day: if story.daytime { 2 } else { 0 },
        ..State::default()
    };
    for track in &mut state.tracks[..TRACKS] {
        (track.chapter, track.step, track.substep) = (story.chapter, story.step, story.substep);
    }
    state
}
/// Restores the quest manager state saved by `Save_UnpackProgress` (`0x020aaf94`).
pub fn saved_state(game: &crate::state::GameState) -> State {
    fn bits(bytes: &[u8]) -> std::collections::BTreeSet<i32> {
        bytes
            .iter()
            .enumerate()
            .flat_map(|(byte, &value)| {
                (0..8).filter_map(move |bit| {
                    (value & (1 << bit) != 0).then_some((byte * 8 + bit) as i32)
                })
            })
            .collect()
    }

    let saved = game.events();
    let mut state = State {
        flags: bits(saved.global_flags()),
        track: saved.current_track().min(TRACKS - 1),
        time_of_day: game.clock.phase().index(),
        ..State::default()
    };
    for (index, track) in state.tracks.iter_mut().enumerate() {
        if let Some(saved) = saved.track(index) {
            (track.chapter, track.step, track.substep) =
                (saved.chapter(), saved.step(), saved.substep());
            track.flags = [bits(saved.chapter_flags()), bits(saved.step_flags())];
        }
    }
    for quest in 0..0xcc {
        let value = saved.quest(quest);
        if value != 0 {
            state.quests.insert(quest, value);
        }
    }
    state
}

impl Field {
    /// The field of map `room`: its regions and the bytes of its trigger file, if any.
    /// Errors when the trigger file is not a record table.
    pub fn new(room: u16, regions: &Regions, trigger_file: Option<Vec<u8>>) -> Result<Self> {
        if let Some(bytes) = &trigger_file {
            dq9_formats::trigger::parse(&Table::parse(bytes)?)?;
        }
        Ok(Self {
            room,
            warps: regions.warps.clone(),
            doorways: regions.zones_of(ZONE_DOORWAY).map(Slot::new).collect(),
            areas: regions.zones_of(ZONE_AREA).map(Slot::new).collect(),
            added: Vec::new(),
            trigger_file,
            area: None,
            added_area: None,
            entered_area: None,
            approach: 0,
            armed: None,
            gameplay_step: false,
            wants_confirm: false,
            door_task: None,
            type9: Vec::new(),
            type9_counter: 0,
        })
    }

    pub fn room(&self) -> u16 {
        self.room
    }

    /// The type-9 zones read from the map's `.bmbl` ([`type9_zones`]); no zone by default.
    pub fn set_type9_zones(&mut self, zones: Vec<Type9Zone>) {
        self.type9 = zones;
    }

    /// `Field_CheckType9Zones` (`ov_017::021975e4`), one per field update: returns true on the
    /// frame the leader's walk into a type-9 zone starts the traversal walk.
    ///
    /// A type-9 zone counts when the leader stands inside it, its `+0x2e` link names a zone
    /// of the same list (`func_0201e6e4` looks the linked zone up by `+0x2c`), the leader is
    /// walking (`+0xbe` = 1), and the zone's axis and the leader's model angle (`+0xae`)
    /// point the same way (bit 0 of `+0x31` flips the side), past `±0xccc` (0.8). Three such
    /// walking frames in a row (`+0x42ee`) return true and reset the counter. The original's
    /// second direction is the d-pad vector (`GameResources+0x4438`, `ov_017::0218d8cc`);
    /// this model tests the leader's facing instead, which follows the same pad while
    /// walking.
    pub fn check_type9(&mut self, leader: Vec3, angle: i32, walking: bool) -> bool {
        let mut matched = false;
        if walking {
            let p = to_fx(leader);
            for zone in &self.type9 {
                if !zone_volume_holds(&zone.zone.volume, p) {
                    continue;
                }
                if !self.type9.iter().any(|other| other.id == zone.link) {
                    continue;
                }
                let facing = i32::from(zone.zone.volume.facing);
                let axis = [fix32_sin(facing), fix32_cos(facing)];
                let hero = [fix32_sin(angle), fix32_cos(angle)];
                let dot = (axis[0].wrapping_mul(hero[0]) + axis[1].wrapping_mul(hero[1])) >> 12;
                let side = if zone.against { dot < 0 } else { dot > 0 };
                if side && dot.abs() > TYPE9_AXIS {
                    matched = true;
                    break;
                }
            }
        }
        if matched && self.type9_counter > 1 {
            self.type9_counter = 0;
            return true;
        }
        self.type9_counter = if matched {
            (self.type9_counter + 1).min(2)
        } else {
            0
        };
        false
    }

    /// The map is loaded: selects the scenario track of the room (`FUN_02064ba8`), then
    /// runs event 20 (the trigger table was loaded: where triggers add their areas) and,
    /// after a transition, event 3 (arrival).
    pub fn enter(&mut self, state: &mut State, after_transition: bool) -> Vec<Event> {
        state.track = track_of_room(i32::from(self.room));
        let mut events = Vec::new();
        let loaded = self.fire(EVENT_LOADED, &[(3, u32::from(self.room))], state);
        self.collect(loaded, None, &mut events, state);
        if after_transition {
            let arrival = self.fire(EVENT_ARRIVAL, &[(3, u32::from(self.room))], state);
            self.collect(arrival, None, &mut events, state);
        }
        events
    }

    /// One fixed step of the field task with the leader's pose after movement. Kept for the
    /// callers that only test the regions (camera crossings, trigger simulations): a type-1
    /// warp changes map at once, as the port did before the door task was read. The
    /// application uses [`Field::step_with_confirm`].
    pub fn step(&mut self, leader: &Leader, state: &mut State) -> Vec<Event> {
        // The application's `step_doors` marks the gameplay field step: only then does the
        // action-key gate apply; the region tests, the camera crossings and the trigger
        // simulator keep the immediate path.
        let mode = if std::mem::take(&mut self.gameplay_step) {
            WarpMode::Confirm(std::mem::take(&mut self.wants_confirm))
        } else {
            WarpMode::Immediate
        };
        self.step_inner(leader, state, mode)
    }

    /// The next field step is the application's gameplay step (called each 60 Hz tick by
    /// `step_doors`): a type-1 warp then needs the action key and runs the door task.
    pub fn enable_gameplay_step(&mut self) {
        self.gameplay_step = true;
    }

    /// An action-key edge the door step saw (`ov_017::0219aa7c`'s `TestKeysPressed`); it is
    /// consumed by the next gameplay field step so a press on an even VBlank is not lost.
    pub fn note_confirm(&mut self) {
        self.wants_confirm = true;
    }

    /// One fixed step of the field task, with the action key's edge (`func_02039820`'s gate
    /// is the task dispatcher's key press, `ov_017::0219aa7c`): a type-1 `0x72` warp is only
    /// armed when `confirm` is set and the leader stands inside it, then the door task fades
    /// and changes map (`ov_017::0219cd98`, `ov_017::0219e384`).
    pub fn step_with_confirm(
        &mut self,
        leader: &Leader,
        confirm: bool,
        state: &mut State,
    ) -> Vec<Event> {
        self.step_inner(leader, state, WarpMode::Confirm(confirm))
    }

    fn step_inner(&mut self, leader: &Leader, state: &mut State, mode: WarpMode) -> Vec<Event> {
        let mut events = Vec::new();
        // The pad is ignored while the door task runs; the application already feeds it none.
        if self.door_task.is_some() {
            return events;
        }
        // Task 8 ran on the confirm frame: `Save_Warp+2` is consumed on the next field step
        // (`ov_017::0219ca88`), which fires event 6 and starts the map entry's fade-out.
        if let Some(change) = self.armed.take() {
            let fired = self.fire(EVENT_WARP, &[(3, u32::from(self.room))], state);
            let mut pending = Vec::new();
            self.collect(fired, Some(change), &mut pending, state);
            let mut change = change;
            for event in pending {
                match event {
                    Event::MapChange(next) => change = next,
                    other => events.push(other),
                }
            }
            self.door_task = Some(DoorTask {
                change,
                phase: DoorPhase::FadeOut,
                ticks: 0,
            });
            return events;
        }
        let p = to_fx(leader.position);
        if self.step_doorways(leader, p, state, &mut events) {
            return events;
        }
        self.step_areas(p, state, &mut events);
        self.step_added_areas(p, state, &mut events);
        self.step_warps(p, state, &mut events, mode);
        events
    }

    /// The door task's current phase, `None` when no type-1 door runs.
    pub fn door_task(&self) -> Option<&DoorTask> {
        self.door_task.as_ref()
    }

    /// Puts the door task back after the map load replaced [`Field`]: the fade-in belongs to
    /// the map entry, not to the map that was left (`ov_017::0219e384` states 9/10).
    pub fn set_door_task(&mut self, task: DoorTask) {
        self.door_task = Some(task);
    }

    /// One 60 Hz tick of the door task. The map change is returned once, when the fade-out
    /// reaches black (`ov_017::0219e384` state 0 waits for the transition, then loads the
    /// destination map); the fade-in then runs `DOOR_FADE_IN_TICKS` ticks.
    pub fn step_door(&mut self) -> Option<Event> {
        let task = self.door_task.as_mut()?;
        task.ticks += 1;
        match task.phase {
            DoorPhase::FadeOut if task.ticks >= DOOR_FADE_OUT_TICKS => {
                let change = task.change;
                task.phase = DoorPhase::FadeIn;
                task.ticks = 0;
                Some(Event::MapChange(change))
            }
            DoorPhase::FadeIn if task.ticks >= DOOR_FADE_IN_TICKS => {
                self.door_task = None;
                None
            }
            _ => None,
        }
    }

    /// An event ended (`EventTask_Update`, `ov_017::021bc77c`): fires trigger event 11 with
    /// the event number in word 2, and returns what its actions ask for (typically the next
    /// event or a map change).
    pub fn event_ended(&mut self, event: u16, state: &mut State) -> Vec<Event> {
        let mut events = Vec::new();
        let ended = self.fire(EVENT_END, &[(2, u32::from(event))], state);
        self.collect(ended, None, &mut events, state);
        events
    }

    /// A conversation ended (`TalkTask_Update`, `ov_017::021b8e8c`, closing states): fires trigger
    /// event 1 with the NPC in word 0 and the conversation's context in word 5; the answer to
    /// the last prompt (0 first choice, 1 second; 0 without a prompt: the message window sets
    /// it to 0 as it opens) is what condition 0x10 reads. The actions are what a reply sets in
    /// motion: an event, an item, the story's progress.
    pub fn talk_ended(
        &mut self,
        npc: u16,
        context: u16,
        answer: Option<u8>,
        state: &mut State,
    ) -> Vec<Event> {
        state
            .raw
            .insert(Raw::Field954, u32::from(answer.unwrap_or(0)));
        let words = [(0, u32::from(npc)), (5, u32::from(context))];
        let mut events = Vec::new();
        let ended = self.fire(EVENT_TALK_END, &words, state);
        self.collect(ended, None, &mut events, state);
        events
    }

    /// A scripted battle ended (`BattleTask_Update`, `ov_017::021b790c`, `Trig_FireBattleEnd` and
    /// `ov_017::021b7c3c`): fires trigger event 15 (won) or 16 (lost) with the battle number in
    /// word 6, and returns what its actions ask for (the event that follows the fight).
    pub fn battle_ended(&mut self, battle: u16, won: bool, state: &mut State) -> Vec<Event> {
        let kind = if won {
            EVENT_BATTLE_WON
        } else {
            EVENT_BATTLE_LOST
        };
        let mut events = Vec::new();
        let ended = self.fire(kind, &[(6, u32::from(battle))], state);
        self.collect(ended, None, &mut events, state);
        events
    }

    /// The ways out of the map: the `0x72` warps and the doorways, with a point inside each and,
    /// for a doorway, the direction to walk to touch it. For an autopilot that has to leave a
    /// room; the game only has the hero walk into them.
    pub fn exits(&self) -> Vec<Exit> {
        let warps = self.warps.iter().map(|w| Exit {
            destination: Some(w.destination),
            position: from_fx(w.volume.center),
            heading: Vec3::ZERO,
            warp: Some(w.volume),
            door: None,
            class: 0,
            number: 0,
        });
        let doorways = self.doorways.iter().map(|slot| {
            let facing = direction(i32::from(slot.zone.volume.facing));
            Exit {
                destination: slot
                    .zone
                    .warp
                    .filter(|_| slot.flags & FLAG_WARP != 0)
                    .map(|w| w.destination),
                position: from_fx(slot.zone.volume.center),
                // The game accepts a doorway when the hero walks **against** its facing
                // (`docs/re/map-archive.md`): the heading is the way into it.
                heading: Vec3::new(-facing[0], 0.0, -facing[1]),
                warp: None,
                door: Some(slot.zone.volume),
                class: slot.zone.class,
                number: slot.zone.number,
            }
        });
        warps.chain(doorways).collect()
    }

    /// A point inside each area of the map and each area a trigger added (event 2 fires when the
    /// leader gets into one). For an autopilot; the game has the hero walk in.
    pub fn area_points(&self) -> Vec<Vec3> {
        let map = self.areas.iter().map(|s| s.zone.volume.center);
        let added = self.added.iter().map(|a| a.center);
        map.chain(added).map(from_fx).collect()
    }

    /// Whether `position` is inside the area of `index` (the order of [`Field::area_points`]:
    /// the map's areas, then the areas triggers added), ignoring its once-only bits. For an
    /// autopilot that looks for a walkable point inside the area.
    pub fn area_contains(&self, index: usize, position: Vec3) -> bool {
        if let Some(slot) = self.areas.get(index) {
            return zone_contains(&slot.zone, position);
        }
        self.added
            .get(index - self.areas.len())
            .is_some_and(|area| area.holds(to_fx(position)))
    }

    /// The sound a doorway plays when it opens (`g_DoorSeTable`, base effects 200 to 204):
    /// the low quartet of the zone's `0x74` value 3. `None` when the map has no such doorway.
    pub fn door_sound(&self, class: u8, number: u8) -> Option<u8> {
        self.doorways
            .iter()
            .find(|slot| slot.zone.class == class && slot.zone.number == number)
            .map(|slot| slot.zone.sound)
    }

    /// Whether any map change is among `events`.
    pub fn changes_map(events: &[Event]) -> bool {
        events.iter().any(|e| matches!(e, Event::MapChange(_)))
    }

    /// `ov_017::02197a64`, then `02198f84` once the hero has walked into a doorway long
    /// enough: event 17, then the doorway's own destination unless a trigger replaced it.
    /// Returns whether the map changes.
    fn step_doorways(
        &mut self,
        leader: &Leader,
        p: Fx3,
        state: &mut State,
        events: &mut Vec<Event>,
    ) -> bool {
        let facing = fx_angle(angle_of_yaw(leader.yaw));
        let look = direction(facing);
        let walk = [leader.input.x, leader.input.z];
        let moving = walk != [0.0, 0.0];
        let mut touched: Vec<usize> = Vec::new();
        let mut counted = false;
        let mut process = false;
        for index in 0..self.doorways.len() {
            if touched.len() > 1 {
                break;
            }
            let slot = &mut self.doorways[index];
            if slot.flags & (DOORWAY_DISABLED | DOORWAY_USED) != 0 || !slot.holds(p) {
                continue;
            }
            let door = direction(i32::from(slot.zone.volume.facing));
            // Where he looks, or where he asks to go when he asks for a direction.
            let toward = dot(door, walk);
            let aligned = if moving { toward } else { dot(door, look) };
            let accepted = if slot.flags & FLAG_SIDE == 0 {
                aligned < 1
            } else {
                let to_hero = normalized([
                    (p[0] - slot.zone.volume.center[0]) as f32,
                    (p[2] - slot.zone.volume.center[2]) as f32,
                ]);
                let side = dot(door, to_hero);
                if side < 1 { aligned > 0 } else { aligned < 0 }
            };
            if !accepted {
                continue;
            }
            touched.push(index);
            if self.approach < APPROACH_FRAMES {
                let straight = toward.abs() > APPROACH_BAND || aligned.abs() > APPROACH_BAND;
                if moving && straight {
                    if !counted {
                        counted = true;
                        self.approach += 1;
                    }
                } else {
                    self.approach = 0;
                }
            } else if !counted {
                process = true;
            }
        }
        if !process {
            return false;
        }
        for index in touched {
            if self.touch_doorway(index, state, events) {
                return true;
            }
        }
        false
    }

    /// `ov_017::02198f84` for one queued doorway.
    fn touch_doorway(&mut self, index: usize, state: &mut State, events: &mut Vec<Event>) -> bool {
        let slot = &self.doorways[index];
        let (class, number, facing) = (slot.zone.class, slot.zone.number, slot.zone.volume.facing);
        let words = [
            (7, u32::from(class) | u32::from(number) << 16),
            (10, u32::from(facing as u16)),
        ];
        let fired = self.fire(EVENT_DOORWAY, &words, state);
        let slot = &mut self.doorways[index];
        if slot.flags & DOORWAY_USED != 0 {
            // Already opened: forget it and start over.
            slot.flags &= !DOORWAY_USED;
            self.approach = 0;
            self.collect(fired, None, events, state);
            return false;
        }
        let own = slot.zone.warp.filter(|_| slot.flags & FLAG_WARP != 0);
        let cause = Cause::Doorway { class, number };
        let fallback = own.map(|w| MapChange {
            destination: w.destination,
            position: Some(from_fx(w.arrival)),
            angle: Some(f32::from(w.arrival_angle) / 4096.0),
            entry: None,
            cause,
        });
        let changed = self.collect(fired, fallback, events, state);
        if own.is_none() {
            // A doorway with no destination only opens (native 584, `0x02018b44`).
            events.push(Event::Request(Request::OpenDoor {
                block: u16::from(class),
                placement: u16::from(number),
            }));
            self.approach = 0;
        }
        changed
    }

    /// Native 584 fires trigger event 3 once the door has finished opening (the arrival
    /// event, as after a map load). Returns what its actions ask for.
    pub fn door_opened(&mut self, state: &mut State) -> Vec<Event> {
        let mut events = Vec::new();
        let fired = self.fire(EVENT_ARRIVAL, &[(3, u32::from(self.room))], state);
        self.collect(fired, None, &mut events, state);
        events
    }

    /// `ov_017::0219814c`: events 5 and 2 as the leader moves between the areas of the map.
    fn step_areas(&mut self, p: Fx3, state: &mut State, events: &mut Vec<Event>) {
        let now = self.areas.iter_mut().position(|slot| slot.holds(p));
        let previous = self.area;
        if previous != now {
            if let Some(left) = previous {
                let number = u32::from(self.areas[left].zone.class);
                let fired = self.fire(EVENT_LEAVE_AREA, &[(1, number)], state);
                self.collect(fired, None, events, state);
            }
            if let Some(entered) = now {
                let number = u32::from(self.areas[entered].zone.class);
                let fired = self.fire(EVENT_ENTER_AREA, &[(1, number)], state);
                self.collect(fired, None, events, state);
            }
        }
        self.area = now;
    }

    /// `ov_017::02198e30`: the same for the areas triggers added with action 0x8f.
    fn step_added_areas(&mut self, p: Fx3, state: &mut State, events: &mut Vec<Event>) {
        let now = self.added.iter().find(|area| area.holds(p)).map(|a| a.id);
        let previous = self.added_area;
        match (previous, now) {
            (None, None) => {}
            (Some(left), None) => {
                let fired = self.fire(EVENT_LEAVE_AREA, &[(1, u32::from(left))], state);
                self.collect(fired, None, events, state);
                self.added_area = None;
            }
            (previous, Some(entered)) => {
                if previous != Some(entered) {
                    if let Some(left) = previous {
                        let fired = self.fire(EVENT_LEAVE_AREA, &[(1, u32::from(left))], state);
                        self.collect(fired, None, events, state);
                    }
                    self.entered_area = Some(entered);
                    let fired = self.fire(EVENT_ENTER_AREA, &[(1, u32::from(entered))], state);
                    self.collect(fired, None, events, state);
                    self.added_area = Some(entered);
                }
            }
        }
    }

    /// `ov_017::0219ca88`: the leader inside the box of a `0x72` warp changes map; event 6
    /// runs first with the room. Kind 1 (a door) is immediate in [`WarpMode::Immediate`];
    /// with a confirm edge it is armed for task 8 instead, and [`Field::step_door`] then
    /// fades and changes map.
    fn step_warps(&mut self, p: Fx3, state: &mut State, events: &mut Vec<Event>, mode: WarpMode) {
        let Some((index, warp)) = self
            .warps
            .iter()
            .enumerate()
            .find(|(_, w)| warp_volume_holds(&w.volume, p))
        else {
            return;
        };
        let warp = warp.clone();
        if warp.kind == 1 {
            if mode == WarpMode::Confirm(true) && self.armed.is_none() {
                // Field_CheckWarps copies the warp into Save_Warp (`Field_WarpFromRegion`)
                // and the task queue's dispatcher runs task 8 on the key press
                // (`ov_017::0219aa7c`, `ov_017::0219cd98`).
                self.armed = Some(map_change_of(&warp, index));
            }
            if mode != WarpMode::Immediate {
                return;
            }
        }
        let fired = self.fire(EVENT_WARP, &[(3, u32::from(self.room))], state);
        self.collect(fired, Some(map_change_of(&warp, index)), events, state);
    }

    /// The doorways in the game's list order as `(class, number, flags)`, flags with their
    /// runtime bits.
    pub fn doorway_flags(&self) -> Vec<(u8, u8, u16)> {
        self.doorways
            .iter()
            .map(|s| (s.zone.class, s.zone.number, s.flags))
            .collect()
    }

    /// Fires `event` with parameter words `words` (index, value): the first matching
    /// trigger's actions run until one stops the list, adding the areas of action 0x8f as
    /// they come; the deferred actions of a list that ran to its end are then applied.
    /// `Trig_Fire` (`0x020649c0`) and `Trig_RunDeferred` (`0x0206f82c`).
    fn fire(
        &mut self,
        event: i32,
        words: &[(usize, u32)],
        state: &mut State,
    ) -> std::result::Result<Vec<Request>, Unsupported> {
        self.fire_matched(event, words, state)
            .map(Option::unwrap_or_default)
    }

    /// [`Field::fire`], telling whether a trigger matched at all: `None` when none did (what
    /// `Trig_Fire` reports as 0), `Some(requests)` when one ran, possibly without a request
    /// (its action list stopped, or it only changed progress).
    fn fire_matched(
        &mut self,
        event: i32,
        words: &[(usize, u32)],
        state: &mut State,
    ) -> std::result::Result<Option<Vec<Request>>, Unsupported> {
        let Some(bytes) = self.trigger_file.as_deref() else {
            return Ok(None);
        };
        let Ok(table) = Table::parse(bytes) else {
            return Ok(None);
        };
        let Ok(all) = dq9_formats::trigger::parse(&table) else {
            return Ok(None);
        };
        let track = &state.tracks[state.track];
        let (chapter, step) = (i32::from(track.chapter), i32::from(track.step));
        let triggers: Vec<Trigger<'_>> = all
            .into_iter()
            .filter(|t| t.loaded(i32::from(self.room), chapter, step))
            .collect();
        state.event = [0; 12];
        for &(index, value) in words {
            state.event[index] = value;
        }
        let matched = first_match(&triggers, event, &*state);
        let result = match matched {
            Err(e) => Err(e),
            Ok(None) => Ok(None),
            Ok(Some(trigger)) => {
                // Requests of immediate actions (0x95/0x96), in list order; the deferred
                // list runs after the whole list, as `Trig_RunActions` then `Trig_RunDeferred`.
                let mut immediate = Vec::new();
                let mut deferred = Vec::new();
                let mut completed = true;
                for action in &trigger.actions {
                    match action.code {
                        0x8f => {
                            if let Some(area) = AddedArea::new(action) {
                                self.added.push(area);
                            }
                            continue;
                        }
                        0x6c | 0x88 => {
                            mark_doorways(&mut self.doorways, action, action.code == 0x6c);
                            continue;
                        }
                        // `Trig_RunAction` cases 0x31/0x32 (`0x02061c14`): in the loaded map
                        // the placement is found and hidden/shown at once. A placement absent
                        // from the loaded map would be kept as pending by the game
                        // (`func_0206ea8c`); the runtime reports it as unhandled instead of
                        // faking success.
                        // `Trig_RunAction` case 0x45 (action 0xa9, `func_020ae7d4`): the
                        // map's gate pair. The sub-type test is the action's argument (only
                        // 0 acts); the *value* is the high half of operand 0, the halfword
                        // `0x95`/`0x96` pass as a placement id. `func_020ae7d4` then sets the
                        // second object's hidden bit (placement `+2` bit 2, `assemble.rs`)
                        // and clears the first's, or the opposite for a zero value, and ends
                        // with `func_020ae4ec(9, value != 0)`, which writes global flag
                        // `0x33e + 9` = `0x347`; `func_020ae53c` re-applies that flag on every
                        // load of the map. A value of 0 closes the pair, anything else opens
                        // it (the D01M01 rule passes 65536, whose high half is 1).
                        0xa9 => {
                            if action.arg == 0 {
                                let open = high(action, 0) != 0;
                                if open {
                                    state.flags.insert(GATE_FLAG);
                                } else {
                                    state.flags.remove(&GATE_FLAG);
                                }
                                immediate.extend(gate_pair(open));
                            }
                            continue;
                        }
                        0x95 | 0x96 => {
                            if !action.operands.is_empty() {
                                immediate.push(Request::SetPlacementHidden {
                                    block: action.arg & 0xff,
                                    placement: high(action, 0),
                                    hidden: action.code == 0x95,
                                });
                            }
                            continue;
                        }
                        _ => {}
                    }
                    match run_action(action, state) {
                        Flow::Next => {}
                        Flow::Defer(op) => deferred.push(op),
                        Flow::Stop => {
                            completed = false;
                            break;
                        }
                    }
                }
                if completed {
                    immediate.extend(run_deferred(&deferred, state));
                }
                Ok(Some(immediate))
            }
        };
        state.event = [0; 12];
        result
    }

    /// Event 0 of the map's triggers: the hero talks to NPC `npc`, standing in its talk zone
    /// `context` (0 outside any), after `Talk_Start` (`ov_017::021a4cf0`). The event words
    /// are 0 = NPC and 5 = zone; conditions on the hero's zone read `state.zones`
    /// (`crate::talk::zones_containing`).
    pub fn talk(&mut self, npc: u16, context: u16, state: &mut State) -> TalkTrigger {
        let words = [(0, u32::from(npc)), (5, u32::from(context))];
        match self.fire_matched(EVENT_TALK, &words, state) {
            Ok(None) => TalkTrigger::NoTrigger,
            Ok(Some(requests)) => {
                let mut events = Vec::new();
                self.collect(Ok(requests), None, &mut events, state);
                TalkTrigger::Fired(events)
            }
            Err(Unsupported(code)) => TalkTrigger::Unsupported(code),
        }
    }

    /// Turns the outcome of a fired event into events. A warp request replaces `fallback`,
    /// the map change the region would make by itself; without a request `fallback` is
    /// returned as is. Returns whether a map change was pushed.
    ///
    /// A trigger reload (`Request::ReloadTriggers`) is carried out here, as
    /// `Trig_RunDeferred` calls `Trig_LoadMap` (`0x0206462c`) itself: the areas actions
    /// 0x8f added are dropped (`+0x494` cleared; `+0x491`, the area the leader stands in,
    /// stays) and `Trig_LoadTable` (`0x02064584`) fires event 20 with the room in word 3;
    /// what that event asks for comes next, before the rest of the list. The triggers
    /// themselves are read at each event with the track's story point, so they need no
    /// rebuild.
    fn collect(
        &mut self,
        fired: std::result::Result<Vec<Request>, Unsupported>,
        fallback: Option<MapChange>,
        events: &mut Vec<Event>,
        state: &mut State,
    ) -> bool {
        /// Nested reloads one list may cause: a trigger of event 20 that advances the track
        /// reloads again (rooms 7400 and 20034 do it once; their condition then fails).
        const MAX_RELOADS: u8 = 8;
        let mut requests = match fired {
            Ok(requests) => VecDeque::from(requests),
            Err(Unsupported(code)) => {
                events.push(Event::Unsupported(code));
                VecDeque::new()
            }
        };
        let mut reloads = 0;
        let mut change = fallback;
        while let Some(request) = requests.pop_front() {
            match request {
                Request::Warp {
                    room,
                    entry,
                    position,
                    direction,
                } => {
                    let own = change.filter(|c| c.destination == room);
                    change = Some(MapChange {
                        destination: room,
                        position: position.map(from_fx).or(own.and_then(|c| c.position)),
                        angle: direction
                            .map(|d| f32::from(d) / 4096.0)
                            .or(own.and_then(|c| c.angle)),
                        entry: entry.map(i32::from).or(own.and_then(|c| c.entry)),
                        cause: Cause::Trigger,
                    });
                }
                Request::ReloadTriggers if reloads < MAX_RELOADS => {
                    reloads += 1;
                    self.added.clear();
                    match self.fire(EVENT_LOADED, &[(3, u32::from(self.room))], state) {
                        Ok(loaded) => {
                            for request in loaded.into_iter().rev() {
                                requests.push_front(request);
                            }
                        }
                        Err(Unsupported(code)) => events.push(Event::Unsupported(code)),
                    }
                }
                Request::ReloadTriggers => {}
                other => events.push(Event::Request(other)),
            }
        }
        let changed = change.is_some();
        if let Some(change) = change {
            events.push(Event::MapChange(change));
        }
        changed
    }
}

/// Actions 0x6c and 0x88 (`Trig_RunAction` cases 8 and `0x24`): set or clear the "used"
/// bit of the doorways of class `arg`, number operand 0 and facing operand 1 (degrees).
/// A used doorway is skipped; setting it leaves a doorway with the runtime bit 0 alone.
fn mark_doorways(doorways: &mut [Slot], op: &Op<'_>, used: bool) {
    let (Some(number), Some(angle)) = (op.operands.first(), op.operands.get(1)) else {
        return;
    };
    let number = number.int() as u16;
    let angle = degrees_to_angle(angle.int() as i32);
    for slot in doorways {
        let zone = &slot.zone;
        if u16::from(zone.class) != op.arg
            || u16::from(zone.number) != number
            || zone.volume.facing as u16 != angle
        {
            continue;
        }
        if !used {
            slot.flags &= !DOORWAY_USED;
        } else if slot.flags & DOORWAY_DISABLED == 0 {
            slot.flags |= DOORWAY_USED;
        }
    }
}

/// `fx32` of an angle in radians, as 16 bits kept in a `fix32sin` argument.
fn fx_angle(radians: f32) -> i32 {
    reduce_angle((radians * 4096.0) as i32)
}

/// Horizontal unit vector `(sin a, cos a)` of an `fx32` angle (`ov_017::02197a64`).
fn direction(angle: i32) -> [f32; 2] {
    normalized([
        fix32_sin(angle) as f32 / 4096.0,
        fix32_cos(angle) as f32 / 4096.0,
    ])
}

fn normalized(v: [f32; 2]) -> [f32; 2] {
    let length = (v[0] * v[0] + v[1] * v[1]).sqrt();
    if length == 0.0 {
        [0.0, 0.0]
    } else {
        [v[0] / length, v[1] / length]
    }
}

/// `VEC_DotProduct` of two horizontal vectors, as `fx32`.
fn dot(a: [f32; 2], b: [f32; 2]) -> i32 {
    ((a[0] * b[0] + a[1] * b[1]) * 4096.0) as i32
}

#[cfg(test)]
mod tests;

/// The type-1 door task (`0x72` value 7 = 1, `ov_017::0219cd98` and `ov_017::0219e384`):
/// the confirm edge arms task 8, the next field step starts the map entry, the fade-out
/// runs 15 ticks, the map changes at black and the fade-in 20 ticks more.
#[cfg(test)]
mod door_tests {
    use super::*;
    use dq9_formats::map::Regions;

    fn fx(v: f32) -> i32 {
        (v * 4096.0) as i32
    }

    fn type_one_warp() -> Warp {
        let center = [fx(0.0), fx(0.0), fx(10.0)];
        let size = [fx(2.0), fx(2.0), fx(1.0)];
        let half = size.map(|v| v / 2);
        Warp {
            volume: WarpVolume {
                high: [0, 1, 2].map(|i| center[i] + half[i]),
                low: [0, 1, 2].map(|i| center[i] - half[i]),
                center,
                angle: 0,
                radius_sq: square(size[0] / 2) + square(size[2] / 2),
            },
            kind: 1,
            destination: 42,
            arrival: [fx(10.0), fx(1.0), fx(-3.0)],
            arrival_angle: fx(1.5) as i16,
            entry: -1,
        }
    }

    fn leader_inside() -> Leader {
        Leader {
            position: Vec3::new(0.0, 0.5, 10.0),
            yaw: yaw_of_angle(0.0),
            input: Vec3::ZERO,
        }
    }

    #[test]
    fn a_type_one_warp_arms_on_confirm_then_fades_and_changes_map() {
        let regions = Regions {
            warps: vec![type_one_warp()],
            zones: Vec::new(),
        };
        let mut field = Field::new(1100, &regions, None).unwrap();
        let mut state = State::default();
        // No confirm: the volume holds, but the dispatcher never runs task 8.
        assert!(
            field
                .step_with_confirm(&leader_inside(), false, &mut state)
                .is_empty()
        );
        assert!(field.armed.is_none());
        assert!(field.door_task().is_none());
        // The confirm edge arms the warp; the map has not changed yet.
        assert!(
            field
                .step_with_confirm(&leader_inside(), true, &mut state)
                .is_empty()
        );
        assert!(field.armed.is_some());
        // The next field step consumes Save_Warp+2 and starts the map entry.
        assert!(
            field
                .step_with_confirm(&leader_inside(), false, &mut state)
                .is_empty()
        );
        let task = field.door_task().expect("the door task runs");
        assert_eq!(task.phase(), DoorPhase::FadeOut);
        assert_eq!(task.ticks(), 0);
        // Fifteen 60 Hz ticks of fade-out, the change at black.
        for tick in 1..DOOR_FADE_OUT_TICKS {
            assert!(field.step_door().is_none(), "tick {tick}");
        }
        let change = match field.step_door() {
            Some(Event::MapChange(change)) => change,
            other => panic!("expected the map change, got {other:?}"),
        };
        assert_eq!(change.destination, 42);
        assert_eq!(change.cause, Cause::Warp { index: 0, kind: 1 });
        assert_eq!(field.door_task().unwrap().phase(), DoorPhase::FadeIn);
        // The pad is ignored while the task runs: stepping the field changes nothing.
        assert!(
            field
                .step_with_confirm(&leader_inside(), false, &mut state)
                .is_empty()
        );
        assert!(field.door_task().is_some());
        for tick in 1..DOOR_FADE_IN_TICKS {
            assert!(field.step_door().is_none(), "fade-in tick {tick}");
        }
        assert!(field.step_door().is_none());
        assert!(
            field.door_task().is_none(),
            "the task ends after the fade-in"
        );
    }

    #[test]
    fn a_type_zero_warp_is_unchanged() {
        let mut warp = type_one_warp();
        warp.kind = 0;
        let regions = Regions {
            warps: vec![warp],
            zones: Vec::new(),
        };
        let mut field = Field::new(1100, &regions, None).unwrap();
        let mut state = State::default();
        let events = field.step(&leader_inside(), &mut state);
        assert!(Field::changes_map(&events));
        assert!(field.door_task().is_none());
    }

    /// The 43 type-1 warps of the ROM (every `.bmbl` of every distinct map archive, as
    /// `dq9re doors --stats` counts them); 42 name a destination, one does not.
    #[test]
    fn the_type_one_warps_name_a_destination() {
        use dq9_formats::Table;
        use dq9_formats::map::{self, MapFiles};
        use dq9_formats::maplist::{self, MapList};
        use dq9_formats::table::Value;
        use nds_rom::{Narc, Rom, compress};
        use std::collections::BTreeSet;

        let Some(bytes) = testrom::load() else {
            return;
        };
        let rom = Rom::parse(bytes).unwrap();
        let table = Table::parse(rom.file_by_path(maplist::PATH).unwrap()).unwrap();
        let list = MapList::parse(&table).unwrap();
        let mut seen = BTreeSet::new();
        let mut doors = 0;
        let mut without = Vec::new();
        for record in &list.records {
            if record.id == 0 || record.code.is_empty() {
                continue;
            }
            let files = MapFiles::new(record.id, record.code, 1);
            if !seen.insert(files.ambl.clone()) {
                continue;
            }
            let Some(ambl) = map::rom_file(&rom, &files.ambl) else {
                continue;
            };
            let narc = Narc::parse(ambl).unwrap();
            for entry in narc
                .names
                .files
                .iter()
                .filter(|file| file.path.ends_with(".bmbl"))
            {
                let bmbl = compress::decompress(narc.file(entry.id).unwrap()).unwrap();
                let table = Table::parse(&bmbl).unwrap();
                for r in &table.records {
                    if r.kind != 0x72 {
                        continue;
                    }
                    let v = &r.values;
                    if v.len() < 16 || v[7].int() != 1 {
                        continue;
                    }
                    doors += 1;
                    let named = match &v[8] {
                        Value::Str(Some(code)) => !code.is_empty(),
                        Value::Int(id) => *id != 0,
                        _ => false,
                    };
                    if !named {
                        without.push(String::from_utf8_lossy(record.code).into_owned());
                    }
                }
            }
        }
        assert_eq!(doors, 43, "the ROM's type-1 warps");
        // All but one name a destination (`docs/re/map-archive.md`: 976 of 978 warps do,
        // and `D04M03`'s type-1 record is one of the two without).
        assert_eq!(
            without.len(),
            1,
            "type-1 warps without a destination: {without:?}"
        );
        assert_eq!(without[0], "D04M03");
    }
}
