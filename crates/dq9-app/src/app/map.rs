//! Map loading and changes: the field of a map, its cast, its placements and the requests the
//! field's triggers make.

use super::App;
use super::camera::arrival_camera;
use super::services::containers::Containers;
use super::status;
use crate::lighting;
use crate::load;
use dq9_core::camera::FieldCamera;
use dq9_core::cutscene::PlacementChange;
use dq9_core::field;
use dq9_core::field::Cause;
use dq9_core::field::Event;
use dq9_core::field::MapChange;
use dq9_core::party::SceneFormation;
use dq9_core::scenario::Step;
use dq9_core::state::GameState;
use dq9_core::trigger::Request;
use dq9_render::CameraMode;
use glam::Vec3;
use web_time::Instant;

/// Room whose map load re-applies the gate pair (trigger action `0xa9`): `func_020ae7d4`
/// compares the loaded map with the constant at `0x020ae88c`, `0xbd1b` = this id with its
/// bytes swapped, and returns on any other map.
const GATE_ROOM: u16 = 7101;

impl App {
    /// Loads map `key` at the current time of day; `frame` resets the camera onto it. `state`
    /// (a restored save) places the hero on its own map when there is no `spawn`.
    pub(super) fn load(
        &mut self,
        key: &str,
        frame: bool,
        spawn: Option<(Vec3, f32)>,
        state: Option<&GameState>,
    ) -> bool {
        self.load_map(key, frame, spawn, state, false)
    }

    /// [`App::load`]; `transition` is set when the hero arrives through a door or a warp,
    /// which runs the arrival triggers. Returns whether the map loaded.
    pub(super) fn load_map(
        &mut self,
        key: &str,
        frame: bool,
        spawn: Option<(Vec3, f32)>,
        state: Option<&GameState>,
        transition: bool,
    ) -> bool {
        let story = self.current_story(key);
        let Some(rom) = &self.rom else { return false };
        // The party's other members: one model per member, in party order behind the leader
        // (`ov_017::0218f064`).
        let companions: Vec<dq9_formats::hero::HeroLook> = self
            .party
            .members
            .iter()
            .skip(1)
            .map(|member| member.look.clone())
            .collect();
        // A map load tears the talk and menu tasks down; a facility screen does not survive it.
        self.services.close();
        self.talk.abort_service();
        let started = Instant::now();
        let mut loaded = match load::load_party(
            rom,
            key,
            self.time,
            &story,
            spawn,
            state,
            &self.look,
            &companions,
        ) {
            Ok(l) => l,
            Err(e) => {
                status(&format!("{e:#}"));
                return false;
            }
        };
        // The map's Zoom kind (map list slot 17) and overlay 17's landing table. Parsed
        // here while `rom` is at hand; the 18 ids are cached on the first map load.
        let (zoom_space, zoom_landings) = {
            let parsed = nds_rom::Rom::parse(rom).ok();
            let space = parsed
                .as_ref()
                .and_then(|parsed| map_space_of(parsed, loaded.entry.id))
                .unwrap_or(0);
            let landings = if self.zoom_landings.is_none() {
                parsed.as_ref().and_then(zoom_landings_of)
            } else {
                None
            };
            (space, landings)
        };
        self.map_space = zoom_space;
        if let Some(landings) = zoom_landings {
            self.zoom_landings = Some(landings);
        }
        let hero_start = loaded.hero.position();
        let summary = loaded.summary();
        self.environment = lighting::environment(loaded.lighting.as_ref(), self.day);
        self.lighting_info = loaded.lighting.clone();
        let previous = self.current.as_ref().map(|(entry, _)| entry.id);
        self.collision = loaded.collision;
        // The collision was rebuilt: even on the same map, every open door must be applied
        // again. A real map change also forgets the doors and their triggers.
        self.doors.door_angles.clear();
        if previous != Some(loaded.entry.id) {
            self.events.clear_doors();
            self.doors.doors_opened.clear();
        }
        // A same-map reload keeps the doors open (`events.doors()` survived), so the freshly
        // built collision must be turned to their current angles before anything (the pilot's
        // walkable grid, the first hero step) queries it. Otherwise the doors read as closed
        // until the next `step_doors`, and a grid built in that window never reopens.
        let doors: Vec<(i32, i32, i32)> = self
            .events
            .doors()
            .iter()
            .map(|door| (door.block, door.placement, door.angle_fx()))
            .collect();
        for (block, placement, angle) in doors {
            self.collision
                .set_door_angle(block as u32, placement as u16, angle);
            self.doors.door_angles.insert((block, placement), angle);
        }
        self.field = Some(loaded.field);
        // The map load builds its cast (`ov_017::0219e384` → `ov_017::021a2fa0`): a cast task
        // queued on the map that is left has nothing more to do.
        self.cast_reload = false;
        self.talk
            .enter_map(loaded.npcs, &mut self.state.talk_counts);
        self.hero = Some(loaded.hero);
        self.hero_instance = Some(loaded.hero_instance);
        // Every member starts on the point the party arrives at (`ov_017::0218f064` places
        // each character at `Save_Warp+0x10`); the queues fill from the leader's steps.
        let companions = loaded.runtime.companion_count();
        self.party
            .field
            .place(loaded.hero.position_fx(), loaded.hero.angle(), companions);
        let start = loaded.hero.position();
        let angle = field::angle_of_yaw(loaded.hero.yaw());
        for index in 0..companions {
            loaded.runtime.set_companion_world(index, start, angle);
        }
        let s = &loaded.runtime.scene;
        let milliseconds = started.elapsed().as_secs_f64() * 1000.0;
        // The scene line gets the load time, then the warnings; same bytes as `summary`.
        match summary.split_once('\n') {
            Some((line, warnings)) => {
                status(&format!("{line}, {milliseconds:.0} ms\n{warnings}"));
            }
            None => status(&format!("{summary}, {milliseconds:.0} ms")),
        }
        if frame || self.view.framed.is_none() {
            if self.view.camera.mode == CameraMode::Orbit {
                // The map load task sets the camera, not the hero's heading
                // (`ov_017::0219e384`; `docs/re/field-camera.md`).
                (self.view.camera, self.view.camera_home) =
                    arrival_camera(rom, hero_start, loaded.entry.byte_c, loaded.entry.id);
            } else {
                if let Some(bounds) = s.bounds() {
                    self.view.camera.frame(bounds);
                }
                self.view.camera.target = hero_start;
                if loaded.placed {
                    self.view.camera.yaw = loaded.hero.yaw();
                }
                self.view.camera_home = self.view.camera.yaw;
            }
            self.view.framed = s.bounds();
        } else {
            self.view.camera.follow_hero(hero_start);
        }
        // `ov_017::0219e234`: the map record's kind and flags may forbid the L/R turn.
        self.view.field_camera = FieldCamera::new(loaded.entry.byte_c);
        self.events.map_loaded(&self.view.camera);
        // `Cast_LoadMap` ends with `0x0203e2d4`: a snapshot kept on this map gives its NPCs
        // back, one kept elsewhere is dropped.
        for npc in self
            .events
            .cast_loaded(&mut loaded.runtime, loaded.entry.id)
        {
            self.talk.remove_npc(npc);
        }
        let flags = |flag: u16| self.state.flags.contains(&i32::from(flag));
        self.audio.set_map(rom, loaded.entry.id, self.time, &flags);
        self.journal.record(
            self.tick,
            Step::Map {
                id: loaded.entry.id,
                code: loaded.entry.code.clone(),
            },
        );
        // `0201ba78` (map visited): the original sets `2710 + map / 100` when the map loads,
        // before its triggers run.
        if let Some(flag) = dq9_core::state::map_visit_flag(loaded.entry.id) {
            self.state.flags.insert(i32::from(flag));
        }
        // `ov_017::0219e290` (called from the map load `ov_017::0219d250` at `0x0219d7b0`):
        // a map of overlay 17's 18-halfword table (`data_ov017_021d6638`) sets the flag
        // `0x200 + n` of its destination, which `func_020a8458` offers in the Zoom list.
        if let Some(place) = self
            .zoom_landings
            .as_ref()
            .and_then(|landings| dq9_core::spell::landing_place(landings, loaded.entry.id))
        {
            self.state
                .flags
                .insert(dq9_core::spell::destination_flag(place));
        }
        // The map's containers (`treasure.nsarc`): its `<map>.bin` and the three tables.
        self.containers = match &self.rom {
            Some(bytes) => match Containers::load(bytes, &loaded.entry.code) {
                Ok(containers) => {
                    if !containers.records().is_empty() {
                        status(&containers.summary());
                    }
                    containers
                }
                Err(e) => {
                    status(&format!("containers: {e:#}"));
                    Containers::default()
                }
            },
            None => Containers::default(),
        };
        self.current = Some((loaded.entry, loaded.label));
        // The encounter transition's swirl (`docs/re/battle-transition.md`): the field scene
        // carries it, hidden, so `redraw` can place it over the field. Only the field needs it
        // (a battle stage and a preview are loaded without one: `load::load` knows nothing of
        // the transition).
        let swirl = nds_rom::Rom::parse(rom)
            .ok()
            .and_then(|parsed| dq9_formats::map::rom_file(&parsed, dq9_render::swirl::CHR_PATH));
        self.encounter.swirl = match swirl {
            Some(chr) => match dq9_render::swirl::Swirl::add(&mut loaded.runtime, chr) {
                Ok(swirl) => swirl,
                Err(e) => {
                    status(&format!("swirl: {e:#}"));
                    None
                }
            },
            None => None,
        };
        if let Err(e) = loaded.runtime.face_camera(&self.view.camera) {
            status(&format!("facing cast: {e}"));
            return true;
        }
        self.runtime = Some(loaded.runtime);
        self.enter_roaming();
        self.upload();
        self.update_title();
        if let Some(field) = &mut self.field {
            let room = self.current.as_ref().map_or(0, |(entry, _)| entry.id);
            let mut events = field.enter(&mut self.state, transition);
            // `func_020ae53c`, the map's gimmick initialiser: the gate pair (trigger action
            // 0xa9) follows global flag 0x347 on every load, so a room re-entered after a
            // lost battle gets the open pair back. The application applies it because the
            // gate objects are its scene's placements, and only on the room the gimmick
            // belongs to: `func_020ae7d4` starts by comparing the loaded map with the
            // constant at `0x020ae88c`, `0xbd1b` — the room id **7101** with its bytes
            // swapped — and returns otherwise, so M01's and F01's own placements 13 and 15
            // are left alone.
            if room == GATE_ROOM {
                let gate = dq9_core::field::gate_pair(
                    self.state.flags.contains(&dq9_core::field::GATE_FLAG),
                );
                events.splice(0..0, gate.into_iter().map(Event::Request));
            }
            self.apply_events(events);
        }
        self.sync_services_zoom();
        self.sync_services_starflight();
        true
    }

    /// Refreshes the menu's Zoom world and the Starflight stop/story world from the current
    /// state and map, then carries out a Zoom cast's or Starflight travel's pending map
    /// change through [`App::change_map`]. Returns whether the map changed.
    pub(super) fn step_service_changes(&mut self) -> bool {
        self.sync_services_zoom();
        self.sync_services_starflight();
        if let Some(change) = self.services.take_zoom_change() {
            return self.change_map(&change);
        }
        if let Some(pending) = self.services.take_starflight_travel() {
            dq9_core::starflight::set_stop(&mut self.state, Some(pending.stop));
            status(&format!(
                "starflight travel: stop {} map {} at {:?} facing {} (scenes {:?}/{:?})",
                pending.stop.code(),
                pending.arrival.map,
                pending.arrival.position_f32(),
                pending.arrival.angle(),
                pending.leaving,
                pending.arrival_scene
            ));
            let change = MapChange {
                destination: pending.arrival.map,
                position: Some(Vec3::from_array(pending.arrival.position_f32())),
                angle: Some(pending.arrival.angle()),
                entry: None,
                cause: Cause::Trigger,
            };
            return self.change_map(&change);
        }
        false
    }

    /// The Starflight stop (global `+0x27b4`), the story point and the flags the special
    /// arrival scenes read, as the conductor screen sees them.
    pub(super) fn sync_services_starflight(&mut self) {
        let track = &self.state.tracks[self.state.track];
        let world = super::services::starflight::World {
            current: dq9_core::starflight::current_stop(&self.state),
            story: (track.chapter, track.step, track.substep),
            gates: dq9_core::starflight::Gates::read(|flag| self.state.flags.contains(&flag)),
        };
        self.services.set_starflight_world(world);
    }

    /// Before a conversation: a map trigger event 0 whose matching record is a pure action
    /// 215 opens the Starflight conductors' list instead (the trigger's action starts the
    /// service task directly; `crates/dq9-core/src/trigger/action.rs` does not dispatch
    /// 215, so the application reads the trigger chain from the ROM here).
    pub(super) fn try_open_starflight(&mut self) -> bool {
        let Some(target) = self
            .hero
            .as_ref()
            .and_then(|hero| self.talk.nearest(hero.position(), hero.yaw()))
        else {
            return false;
        };
        let call = {
            let (Some(rom), Some((entry, _))) = (&self.rom, &self.current) else {
                return false;
            };
            let Some(path) = dq9_core::field::trigger_path(&entry.code) else {
                return false;
            };
            let Ok(image) = nds_rom::Rom::parse(rom) else {
                return false;
            };
            let Ok(bytes) = image.file_by_path(&path) else {
                return false;
            };
            let Ok(table) = dq9_formats::Table::parse(bytes) else {
                return false;
            };
            let Ok(triggers) = dq9_formats::trigger::parse(&table) else {
                return false;
            };
            match dq9_core::starflight::talk_call(
                &triggers,
                i32::from(entry.id),
                &mut self.state,
                target.npc,
                target.context,
            ) {
                Ok(Some(call)) => call,
                Ok(None) => return false,
                Err(_) => return false,
            }
        };
        self.sync_services_starflight();
        let Some(rom) = self.rom.as_deref() else {
            return false;
        };
        match self.services.open_starflight(rom, call) {
            Ok(()) => {
                status(&format!(
                    "starflight: conductors' list for NPC {} (zone {})",
                    target.npc, target.context
                ));
                true
            }
            Err(e) => {
                status(&format!("starflight: {e:#}"));
                false
            }
        }
    }

    /// The destinations whose flags `0x200 + n` are set, and the current map's Zoom kind
    /// (`0` while flag `0x113a` is set), as the field menu's Zoom screen reads them.
    pub(super) fn sync_services_zoom(&mut self) {
        let mut known = 0u32;
        for place in 0..dq9_formats::zoom::PLACE_COUNT as u16 {
            if self
                .state
                .flags
                .contains(&dq9_core::spell::destination_flag(place))
            {
                known |= 1u32 << place;
            }
        }
        let fail_flag = self
            .state
            .flags
            .contains(&i32::from(dq9_core::state::SESSION_HOST_FLAG));
        let kind = dq9_core::spell::zoom_kind(self.map_space, fail_flag);
        self.services.set_zoom_world(known, kind);
    }

    pub(super) fn change_map(&mut self, change: &MapChange) -> bool {
        /// Map changes a single step may chain before the loop is cut.
        const MAX_CHAIN: u8 = 4;
        if self.chain >= MAX_CHAIN {
            status(&format!("map change chain cut: {change:?}"));
            return false;
        }
        let from = self.current.as_ref().map(|(e, _)| e.id);
        self.journal.record(
            self.tick,
            Step::MapChange {
                from,
                to: change.destination,
                cause: format!("{:?}", change.cause),
            },
        );
        status(&format!(
            "map change {from:?} -> {} at {:?} facing {:?}: {:?}",
            change.destination, change.position, change.angle, change.cause
        ));
        let spawn = change
            .position
            .map(|p| (p, change.angle.map_or(0.0, field::yaw_of_angle)));
        self.chain += 1;
        let loaded = self.load_map(&change.destination.to_string(), true, spawn, None, true);
        self.chain -= 1;
        // Actions 0x85/0x8a encode the arrival event (`Save_Warp+0x20`, read by
        // `ov_017::0219e384` → `ov_017::0219fc88`, which puts it in the event task's list):
        // it starts once the destination map and its own entry triggers are in place. A
        // doorway or the `0x72` spawn entry is not an event, and the buffer holds no event
        // number 0 (the ROM has no `ev00000`).
        if loaded
            && change.cause == Cause::Trigger
            && let Some(entry) = change.entry
            && let Ok(entry) = u16::try_from(entry)
            && entry != 0
        {
            self.events.queue(entry);
        }
        loaded
    }

    /// One field update of the party's companions (`0x020391ac`, `dq9_core::party::PartyField`):
    /// each one follows the member before it on the same 30 Hz update as the hero, then its
    /// model instance takes its pose and motion. A party of one has nothing to do.
    pub(super) fn step_field_party(&mut self) {
        // `Field_CheckType9Zones` (`ov_017::021975e4`): a walking leader inside a linked
        // type-9 zone starts the traversal walk with mode 1 and step 0. The check runs for
        // the leader even with no companion (`PartyField::advance_formation` ends it).
        if let (Some(hero), Some(field)) = (&self.hero, &mut self.field) {
            let (position, angle, walking) = (hero.position(), hero.angle(), hero.is_walking());
            if field.check_type9(position, angle, walking) {
                self.party
                    .field
                    .set_formation(SceneFormation { mode: 1, step: 0 });
            }
        }
        if self.party.field.is_empty() {
            return;
        }
        let Some((leader, walking, angle)) = self
            .hero
            .as_ref()
            .map(|hero| (hero.position_fx(), hero.is_walking(), hero.angle()))
        else {
            return;
        };
        // `func_02046b08(GameResources+0x36fc)`: the field-task list holds a node while the
        // field queue runs a task, so the type-1 warp's door task (`ov_017::0219cd98`, task 8)
        // is the port's one node. `0x020391ac` catches an empty queue up only while the list
        // is empty; the non-empty list is the list's only modelled effect.
        let field_tasks = self
            .field
            .as_ref()
            .is_some_and(|field| field.door_task().is_some());
        self.party.field.set_field_tasks(field_tasks);
        // `func_02038598` advances the leader's formation (`+0x26c`) before `0x020391ac` reads
        // it. The port has no traversal walk: a formation set at step 0 or 2 goes straight to the
        // snap (4), then 5 clears the block. While the leader stays
        // in the zone the counter can start it again after the three frames (`ov_017::021975e4`
        // resets it); the original's walk carries the leader out.
        self.party.field.advance_formation();
        let Some(runtime) = self.runtime.as_mut() else {
            return;
        };
        const TICKS: i32 = 2;
        // Bit 0 of each member's live status word (`+0x130`): the down flags the rule reads,
        // never `hp == 0` (a healed member can stay down, a loaded one can be down at full HP).
        let down: Vec<bool> = self
            .party
            .members
            .iter()
            .map(|m| m.status.is_down())
            .collect();
        self.party.field.step(
            &self.collision,
            leader,
            walking,
            angle,
            u8::from(walking),
            &down,
            TICKS,
        );
        for (index, follower) in self.party.field.followers().iter().enumerate() {
            let position = follower.hero().position();
            let angle = field::angle_of_yaw(follower.hero().yaw());
            runtime.set_companion_world(index, position, angle);
            let speed = follower.moved() as f32 / 4096.0 / (TICKS as f32 * super::STEP);
            runtime.set_companion_gait(index, dq9_render::Gait::from_speed(speed));
            // `SetInheritedAlpha`: the formation fades a companion while it walks to the
            // leader (31 normally, 0 at the end of the fade).
            runtime.set_companion_alpha(index, follower.alpha());
        }
    }

    pub(super) fn cycle_map(&mut self, delta: isize) {
        if self.battle_is_active() {
            return;
        }
        if self.maps.is_empty() {
            return;
        }
        let at = self
            .current
            .as_ref()
            .and_then(|(e, _)| self.maps.iter().position(|m| m == e))
            .unwrap_or(0);
        let next = (at as isize + delta).rem_euclid(self.maps.len() as isize) as usize;
        let id = self.maps[next].id.to_string();
        self.load(&id, true, None, None);
    }

    /// `ov_017::021a2fa0`, the cast rebuild of task 0x30 (trigger action 0x8d,
    /// `ov_017::021c16cc`, run by the task queue `ov_017::021a3544`) and of the end of an
    /// event that kept the cast aside (`EventTask_Update`, `ov_017::021bc77c`): the cast is
    /// torn down (`ov_017::021a316c`) and loaded again with `Cast_LoadMap`
    /// (`ov_017::021a2c14`) for the current story point, on the same map, then the snapshot
    /// an event start took on this map gives back its NPCs' poses and removals
    /// (`0x0203e2d4`). The hero, the map's placements, doors, collision and triggers stay.
    /// The fade task 0x30 wraps around it (out over 15 frames, back in over 15) is not
    /// modelled: the cast changes at once.
    pub(super) fn reload_cast(&mut self) {
        let Some((entry, _)) = &self.current else {
            return;
        };
        let story = load::story_from_state(&self.options.story, &self.state, Some(entry.id));
        let (Some(rom), Some(runtime)) = (self.rom.as_deref(), self.runtime.as_mut()) else {
            return;
        };
        let npcs = match load::reload_cast(rom, runtime, entry.id, &entry.code, &story) {
            Ok(npcs) => npcs,
            Err(e) => {
                status(&format!("{e:#}"));
                return;
            }
        };
        status(&format!(
            "cast of {} rebuilt at {}.{}.{}: {} NPCs",
            entry.id,
            story.chapter,
            story.step,
            story.substep,
            npcs.len()
        ));
        self.talk.reload_npcs(npcs);
        for npc in self.events.cast_rebuilt(runtime, entry.id) {
            self.talk.remove_npc(npc);
        }
        if let Err(e) = runtime.face_camera(&self.view.camera) {
            status(&format!("facing cast: {e}"));
        }
        self.upload();
    }

    /// Action 0x7c: the NPC leaves the map. It stops being a talk target and its cast
    /// instance is hidden in the scene (the object's flag `0x8000`, `02013380`); the event
    /// player keeps it hidden through the following script updates.
    fn remove_npc(&mut self, npc: u16) {
        self.talk.remove_npc(npc);
        if let Some(scene) = self.runtime.as_mut() {
            self.events.remove_npc(scene, npc);
        }
    }

    /// Trigger actions 0x95/0x96 (`Trig_RunAction` cases 0x31/0x32): the placement `(block,
    /// id)` of the map is hidden or shown, for both the drawn instances and the collision.
    fn set_placement_hidden(&mut self, block: u16, placement: u16, hidden: bool) {
        let change = PlacementChange::Hidden {
            group: i32::from(block),
            id: i32::from(placement),
            hidden,
        };
        let Some(scene) = self.runtime.as_mut() else {
            self.collision
                .set_placement_hidden(u32::from(block), placement, hidden);
            return;
        };
        self.events
            .set_placement(scene, &mut self.collision, change);
    }

    /// Carries out what the field asks for: the first map change (loading its destination
    /// at the arrival pose), and logs the trigger requests that wait for J3. Returns whether
    /// the map changed.
    pub(super) fn apply_events(&mut self, events: Vec<Event>) -> bool {
        self.sync_day_phase();
        let mut changed = false;
        for event in events {
            match event {
                Event::MapChange(change) if !changed => {
                    changed = self.change_map(&change);
                }
                Event::MapChange(change) => {
                    status(&format!(
                        "map change ignored (already changing): {change:?}"
                    ));
                }
                Event::Request(Request::Event(id)) if !self.quiet_events => {
                    self.events.queue(id);
                }
                Event::Request(Request::Event(id)) => {
                    status(&format!("event {id} ignored while an event loads its map"));
                }
                Event::Request(Request::Battle(number)) => self.run_battle(number),
                Event::Request(Request::RemoveNpc(npc)) => self.remove_npc(npc),
                Event::Request(Request::ReloadCast) => self.cast_reload = true,
                Event::Request(Request::SetPlacementHidden {
                    block,
                    placement,
                    hidden,
                }) => self.set_placement_hidden(block, placement, hidden),
                Event::Request(Request::OpenDoor { block, placement }) => {
                    self.open_door(u32::from(block), placement)
                }
                Event::Request(Request::Talk { npc, context }) => self.talk_to(npc, context),
                Event::Request(request) => {
                    status(&format!(
                        "trigger request not supported before J3: {request:?}"
                    ));
                    self.journal
                        .record(self.tick, Step::Unhandled(format!("{request:?}")));
                }
                Event::Unsupported(code) => {
                    status(&format!("trigger condition {code:#x} is not modelled"));
                }
            }
        }
        changed
    }
}

/// `maplist9.bin` slot 17 (`MapRecord::space`) of map `id`.
fn map_space_of(rom: &nds_rom::Rom<'_>, id: u16) -> Option<u8> {
    let bytes = rom.file_by_path(dq9_formats::maplist::PATH).ok()?;
    let table = dq9_formats::Table::parse(bytes).ok()?;
    let list = dq9_formats::maplist::MapList::parse(&table).ok()?;
    Some(list.find(id)?.space())
}

/// Overlay 17's 18 destination map ids (`data_ov017_021d6638`).
fn zoom_landings_of(rom: &nds_rom::Rom<'_>) -> Option<[u16; dq9_formats::zoom::PLACE_COUNT]> {
    let overlays = rom.overlays().ok()?;
    let overlay = overlays
        .iter()
        .find(|overlay| overlay.id == dq9_formats::zoom::OVERLAY_ID)?;
    let bytes = rom.overlay_data(overlay).ok()?;
    dq9_formats::zoom::landings(&bytes, overlay.ram_addr)
}

#[cfg(all(test, windows))]
mod tests;
