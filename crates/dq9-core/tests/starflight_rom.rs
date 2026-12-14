//! The Starflight Express on the real ROM: trigger actions 215/216, the `str_ark` words,
//! overlay 17's stop/scene table, and a continuous round trip to the first stop and back.
//! Skips without a ROM.

use dq9_core::field;
use dq9_core::script::load;
use dq9_core::starflight::{
    self, Choice, Gates, Mode, Refusal, Stop, current_stop, set_stop, station_call, stop_action,
};
use dq9_formats::Gpc2;
use dq9_formats::Table;
use dq9_formats::battle::text::MessageTable;
use dq9_formats::map::{self, Context, Map, ZONE_DOORWAY};
use dq9_formats::maplist::{self, MapList};
use dq9_formats::trigger as format_trigger;
use nds_rom::Rom;

fn conductor_table(rom: &Rom<'_>) -> dq9_formats::starflight::ConductorTable {
    let overlays = rom.overlays().unwrap();
    let overlay = overlays
        .iter()
        .find(|overlay| overlay.id == dq9_formats::starflight::OVERLAY_ID)
        .expect("overlay 17");
    let bytes = rom.overlay_data(overlay).unwrap();
    dq9_formats::starflight::read(&bytes, overlay.ram_addr).expect("the conductor table")
}

fn regions(rom: &Rom<'_>, id: u16) -> map::Regions {
    let table = Table::parse(rom.file_by_path(maplist::PATH).unwrap()).unwrap();
    let list = MapList::parse(&table).unwrap();
    let record = list.find(id).unwrap();
    let ctx = Context {
        time_of_day: 0,
        grotto_environ: 1,
    };
    Map::assemble(record, &table, &list, |p| map::rom_file(rom, p), &ctx)
        .unwrap()
        .regions
}

/// The destination list matches the ROM: the table's stop maps/places, the leaving and
/// arriving scene ids, the two special scenes, the `str_ark` names and all action 215/216
/// records of `triggerS14.bin`.
#[test]
fn the_destination_list_and_trigger_chain_match_the_rom() {
    let Some(bytes) = testrom::load() else { return };
    let rom = Rom::parse(bytes).unwrap();
    let table = conductor_table(&rom);
    assert_eq!(
        table.places.map(|p| p.map),
        [4504, 20007, 4301, 20034, 4400]
    );
    assert_eq!(table.places[0].position, [-0xd000, 0x4333, -0xd000]);
    assert_eq!(table.places[2].facing, 0x3244);
    assert_eq!(table.leave_observatory, 29506);
    assert_eq!(table.leave_abbey_gittingham, 29500);
    assert_eq!(table.leave_abbey_other, 29515);
    assert_eq!(table.leave_gittingham_abbey, 29503);
    assert_eq!(table.leave_gittingham_other, 29516);
    assert_eq!(table.leave_realm, 29509);
    assert_eq!(table.leave_realm_beyond, 29512);
    assert_eq!(table.arrive, [29507, 29501, 29510, 29504, 29513]);
    assert_eq!(
        (table.stella_observatory, table.sterling_realm),
        (28800, 29210)
    );

    // The words: stop names 1..5 and Cancel 6.
    let archive = Gpc2::parse(rom.file_by_path("data/bin/menu/str_ark.gp2").unwrap()).unwrap();
    let entry = archive.find("str_ark_en.nat").unwrap();
    let member = archive.member(entry).unwrap();
    let words = MessageTable::parse(&member).unwrap();
    let name = |n: u16| words.message(n).unwrap();
    assert_eq!(name(1), b"The Observatory");
    assert_eq!(name(2), b"Alltrades Abbey");
    assert_eq!(name(3), b"The Realm of the Almighty");
    assert_eq!(name(4), b"Gittingham Palace");
    assert_eq!(name(5), b"The Realm of the Almighty");
    assert_eq!(name(6), b"Cancel");
    assert_eq!(name(100).first(), Some(&b'/'));
    assert_eq!(name(200).first(), Some(&b'/'));

    // Every action 215/216 record of S14 parses to its expected call.
    let trigger_bytes = rom
        .file_by_path("data/scenario/triggerS14.bin")
        .unwrap()
        .to_vec();
    let trigger_table = Table::parse(&trigger_bytes).unwrap();
    let triggers = format_trigger::parse(&trigger_table).unwrap();
    let calls: Vec<_> = triggers
        .iter()
        .flat_map(|t| t.actions.iter())
        .filter_map(station_call)
        .collect();
    assert_eq!(calls.len(), 10, "ten action 215 records in S14");
    assert!(calls.iter().any(|c| c.mode == Mode::Stella
        && c.stops == [Stop::Observatory, Stop::AlltradesAbbey]));
    assert!(calls.iter().any(|c| c.mode == Mode::Sterling
        && c.stops
            == [
                Stop::Observatory,
                Stop::AlltradesAbbey,
                Stop::RealmOfAlmighty,
                Stop::GittinghamPalace
            ]));
    assert!(calls.iter().any(|c| c.mode == Mode::Sterling
        && c.stops
            == [
                Stop::Observatory,
                Stop::AlltradesAbbey,
                Stop::RealmBeyond,
                Stop::GittinghamPalace
            ]));
    let stops: Vec<_> = triggers
        .iter()
        .flat_map(|t| t.actions.iter())
        .filter_map(stop_action)
        .collect();
    assert_eq!(stops.iter().filter(|&&s| s == 2).count(), 2);
    assert_eq!(stops.len(), 4, "four non-zero action 216 records in S14");
    let all_stops = triggers
        .iter()
        .flat_map(|t| t.actions.iter())
        .filter(|op| op.code == starflight::SET_STOP_ACTION)
        .count();
    assert_eq!(all_stops, 6, "six action 216 records in S14");
}

/// Continuous flow: at story 6.1 on the train (map 6401, stop 2 from 5.2's trigger), the
/// station trigger 215 opens Stella's list (Observatory, Alltrades Abbey); choosing the first
/// stop selects scenes 29515/29507 and map 4504 at the stop's place, the station doorway of
/// 4504 returns to the train (6401 at 0.57, 0.1, 2.25), and choosing Alltrades Abbey returns
/// to the starting stop's map 20007 via scenes 29506/29501. A stop not in the list is refused
/// and changes nothing.
#[test]
fn a_round_trip_reaches_the_first_stop_and_returns() {
    let Some(bytes) = testrom::load() else { return };
    let rom = Rom::parse(bytes).unwrap();
    let table = conductor_table(&rom);
    let trigger_bytes = rom
        .file_by_path("data/scenario/triggerS14.bin")
        .unwrap()
        .to_vec();
    let trigger_table = Table::parse(&trigger_bytes).unwrap();
    let triggers = format_trigger::parse(&trigger_table).unwrap();

    let story = dq9_formats::cast::Story {
        chapter: 6,
        step: 1,
        substep: 1,
        daytime: true,
        ..Default::default()
    };
    let mut state = field::initial_state(&story);

    // 5.2's event 11 sets the stop the train is at with action 216(2).
    let set_two = triggers
        .iter()
        .flat_map(|t| t.actions.iter())
        .find(|op| stop_action(op) == Some(2))
        .expect("action 216(2) in S14");
    assert!(starflight::apply_stop_action(set_two, &mut state));
    assert_eq!(current_stop(&state), Some(Stop::AlltradesAbbey));

    // Talking to Stella (NPC 2) at room 6401 matches the 6.1..10.8 action 215 record.
    let call = starflight::talk_call(&triggers, 6401, &mut state, 2, 0)
        .expect("conditions modelled")
        .expect("Stella's conductor trigger");
    assert_eq!(call.mode, Mode::Stella);
    assert_eq!(call.stops, [Stop::Observatory, Stop::AlltradesAbbey]);

    let Choice::Ride(first) = starflight::choose(
        &table,
        &call,
        current_stop(&state),
        Stop::Observatory,
        (6, 1, 1),
        Gates::read(|flag| state.flags.contains(&flag)),
    )
    .expect("first stop offered") else {
        panic!("a ride to the first stop");
    };
    assert_eq!(first.leaving, Some(29515));
    assert_eq!(first.arrival_scene, 29507);
    assert_eq!(first.arrival.map, 4504);
    assert_eq!(first.arrival.position, [-0xd000, 0x4333, -0xd000]);
    assert_eq!(first.arrival.facing, 0);
    // The scenes exist in the ROM and belong to the maps their records list.
    assert!(load::load(&rom, 29515, "en").is_ok());
    assert!(load::load(&rom, 29507, "en").is_ok());
    assert_eq!(load::place(&rom, 29515).unwrap().map, 20207);
    assert_eq!(load::place(&rom, 29507).unwrap().map, 4504);

    // Reaching the first stop: map 4504 and the stop set to the Observatory.
    let mut map_id = first.arrival.map;
    set_stop(&mut state, Some(Stop::Observatory));
    assert_eq!(current_stop(&state), Some(Stop::Observatory));

    // Returning: the station doorway of 4504 leads back to S14M01 (6401).
    let stop_map = regions(&rom, map_id);
    let door = stop_map
        .zones_of(ZONE_DOORWAY)
        .filter_map(|zone| zone.warp.as_ref())
        .find(|warp| warp.destination == 6401)
        .expect("the Observatory's station doorway to S14M01");
    let arrival = door.arrival.map(|v| v as f32 / 4096.0);
    for (got, want) in arrival.iter().zip([0.57, 0.1, 2.25]) {
        assert!((got - want).abs() < 0.01, "{arrival:?}");
    }
    map_id = door.destination;
    assert_eq!(map_id, 6401);

    // From the train again, choose the starting stop (Alltrades Abbey) to come back.
    let call = starflight::talk_call(&triggers, 6401, &mut state, 2, 0)
        .unwrap()
        .unwrap();
    let Choice::Ride(back) = starflight::choose(
        &table,
        &call,
        current_stop(&state),
        Stop::AlltradesAbbey,
        (6, 1, 1),
        Gates::read(|flag| state.flags.contains(&flag)),
    )
    .unwrap() else {
        panic!("a ride home");
    };
    assert_eq!(back.leaving, Some(29506));
    assert_eq!(back.arrival_scene, 29501);
    assert_eq!(back.arrival.map, 20007);
    assert_eq!(back.arrival.position, [-0x2b000, 0x14cc, -0x22000]);
    assert!(load::load(&rom, 29506, "en").is_ok());
    assert!(load::load(&rom, 29501, "en").is_ok());
    assert_eq!(load::place(&rom, 29506).unwrap().map, 4504);
    assert_eq!(load::place(&rom, 29501).unwrap().map, 20207);
    map_id = back.arrival.map;
    set_stop(&mut state, Some(back.target));
    assert_eq!(map_id, 20007);
    assert_eq!(current_stop(&state), Some(Stop::AlltradesAbbey));

    // A closed destination (not in the conductor's list) is refused and leaves everything
    // as it was.
    let flags = state.flags.clone();
    let stop = current_stop(&state);
    assert_eq!(
        starflight::choose(
            &table,
            &call,
            stop,
            Stop::RealmOfAlmighty,
            (6, 1, 1),
            Gates::read(|flag| state.flags.contains(&flag)),
        ),
        Err(Refusal::NotOffered(Stop::RealmOfAlmighty))
    );
    assert_eq!(current_stop(&state), stop);
    assert_eq!(state.flags, flags);
}

/// The special arrival scenes need their story point, mode and flags (10.8.1/4..=10 for
/// Stella at the Observatory; 17.1.1/21 for Sterling at the Realm), read on the real table.
#[test]
fn the_special_arrival_scenes_use_the_real_table() {
    let Some(bytes) = testrom::load() else { return };
    let rom = Rom::parse(bytes).unwrap();
    let table = conductor_table(&rom);
    let stella = starflight::StationCall {
        mode: Mode::Stella,
        stops: vec![Stop::Observatory, Stop::AlltradesAbbey],
    };
    let gates = Gates {
        stella_threads: true,
        sterling_realm: false,
    };
    let Choice::Ride(travel) = starflight::choose(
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
    assert!(load::load(&rom, 28800, "en").is_ok());
    let sterling = starflight::StationCall {
        mode: Mode::Sterling,
        stops: vec![Stop::RealmOfAlmighty],
    };
    let Choice::Ride(travel) = starflight::choose(
        &table,
        &sterling,
        Some(Stop::AlltradesAbbey),
        Stop::RealmOfAlmighty,
        (17, 1, 1),
        Gates {
            stella_threads: false,
            sterling_realm: true,
        },
    )
    .unwrap() else {
        panic!("ride");
    };
    assert_eq!(travel.arrival_scene, 29210);
    assert!(load::load(&rom, 29210, "en").is_ok());
}
