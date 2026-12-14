//! `Field_CheckType9Zones` (`ov_017::021975e4`): the traversal zones that start the party's
//! scene formation, and the `.bmbl` reader that pairs them with their action ids.

use dq9_core::field::{Field, Type9Zone, type9_zones, zone_contains};
use dq9_formats::Table;
use dq9_formats::map::{self, MapFiles, Regions, Zone, ZoneVolume, parse_regions};
use dq9_formats::maplist::{self, MapList};
use glam::Vec3;
use nds_rom::{Narc, Rom, compress};

/// A type-9 zone at `center` facing `facing` (`fx32` radians), a 1×1 unit cylinder.
fn zone(id: u16, link: u16, against: bool, center: [f32; 3], facing: i32) -> Type9Zone {
    Type9Zone {
        zone: Zone {
            kind: 9,
            volume: ZoneVolume {
                center: center.map(|v| (v * 4096.0) as i32),
                // Depth 0: a cylinder of half-width 0.5 unit.
                size: [4096, 4096, 0],
                angle: 0,
                facing: facing as i16,
                radius_sq: 2048 * 2048,
            },
            class: 0,
            number: 0,
            flags: 0,
            sound: 0,
            warp: None,
        },
        id,
        link,
        against,
    }
}

fn field(zones: Vec<Type9Zone>) -> Field {
    let mut field = Field::new(1100, &Regions::default(), None).unwrap();
    field.set_type9_zones(zones);
    field
}

#[test]
fn a_linked_type9_zone_starts_the_walk_after_three_walking_frames() {
    // `ov_017::021975e4`: a walking leader inside a type-9 zone whose `+0x2e` link names a
    // zone of the same list (`func_0201e6e4` matches `+0x2c`) faces along the zone's axis
    // (bit 0 of `+0x31` flips it), and the counter `+0x42ee` passes 2 (`> 1` on the third
    // frame): the formation block is built (mode 1, step 0).
    let at = [0.0, 0.06, 0.0];
    let mut field = field(vec![
        zone(1, 2, false, at, 0),
        zone(2, 1, true, [3.0, 0.06, 0.0], 0),
    ]);
    // Facing +z (angle 0) and walking: the first two frames only count.
    assert!(!field.check_type9(Vec3::from(at), 0, true));
    assert!(!field.check_type9(Vec3::from(at), 0, true));
    assert!(
        field.check_type9(Vec3::from(at), 0, true),
        "the third walking frame starts the walk"
    );
    assert!(
        !field.check_type9(Vec3::from(at), 0, true),
        "the counter reset"
    );

    // Standing (`+0xbe` = 0) resets the counter, whatever the facing.
    assert!(!field.check_type9(Vec3::from(at), 0, false));
    assert!(!field.check_type9(Vec3::from(at), 0, false));
    assert!(!field.check_type9(Vec3::from(at), 0, false));

    // Outside the volume: nothing counts.
    let outside = Vec3::new(2.0, 0.06, 0.0);
    assert!(!field.check_type9(outside, 0, true));
    assert!(!field.check_type9(outside, 0, true));

    // Facing away from the axis (π): the sign test fails on this zone.
    let back = 0x3244; // π, `FIX_2PI` 0x6488
    assert!(!field.check_type9(Vec3::from(at), back, true));
    assert!(!field.check_type9(Vec3::from(at), back, true));
    assert!(!field.check_type9(Vec3::from(at), back, true));

    // The linked zone is `against` (bit 0 set): facing away from its axis counts, facing
    // along it does not.
    let other = Vec3::new(3.0, 0.06, 0.0);
    assert!(!field.check_type9(other, 0, true));
    assert!(!field.check_type9(other, 0, true));
    assert!(!field.check_type9(other, 0, true));
    assert!(!field.check_type9(other, back, true));
    assert!(!field.check_type9(other, back, true));
    assert!(field.check_type9(other, back, true));
}

#[test]
fn a_type9_zone_without_its_link_never_starts_the_walk() {
    // The lookup by `+0x2e` finds no zone of the list: `Field_CheckType9Zones` returns
    // before touching the formation.
    let at = Vec3::new(0.0, 0.06, 0.0);
    let mut field = field(vec![zone(1, 7, false, [0.0, 0.06, 0.0], 0)]);
    for _ in 0..5 {
        assert!(!field.check_type9(at, 0, true));
    }
    // The default field has no type-9 zone at all: the caller is a no-op.
    let mut empty = Field::new(1100, &Regions::default(), None).unwrap();
    for _ in 0..5 {
        assert!(!empty.check_type9(at, 0, true));
    }
}

/// The reader keeps the action ids: `D07M01` has two integer stair zones (id 1 → 2 and
/// 2 → 1, the second `against`), and a town door's type-9 markers have ids that nothing
/// links (`M01`).
#[test]
fn the_bmbl_reader_pairs_the_type9_zones_with_their_action_ids() {
    let Some(bytes) = testrom::load() else { return };
    let rom = Rom::parse(bytes).unwrap();
    let list =
        MapList::parse(&Table::parse(rom.file_by_path(maplist::PATH).unwrap()).unwrap()).unwrap();
    let read = |code: &[u8]| {
        let record = list.records.iter().find(|r| r.code == code).unwrap();
        let files = MapFiles::new(record.id, record.code, 1);
        let ambl = map::rom_file(&rom, &files.ambl).unwrap();
        let narc = Narc::parse(ambl).unwrap();
        let entry = narc
            .names
            .files
            .iter()
            .rev()
            .find(|f| f.path.to_ascii_lowercase().ends_with(".bmbl"))
            .unwrap();
        let bytes = compress::decompress(narc.file(entry.id).unwrap()).unwrap();
        let table = Table::parse(&bytes).unwrap();
        let regions: Regions = parse_regions(&table, &list.records).unwrap();
        type9_zones(&table, &regions)
    };

    let stairs = read(b"D07M01");
    let ids: Vec<u16> = stairs.iter().map(|z| z.id).collect();
    let links: Vec<u16> = stairs.iter().map(|z| z.link).collect();
    assert_eq!(ids, [1, 2], "two linked stair zones");
    assert_eq!(links, [2, 1], "each names the other");
    assert_eq!(stairs.iter().filter(|z| z.against).count(), 1);
    // Both links resolve, so the check can fire inside either (position at zone 0's center).
    assert!(stairs.iter().all(|z| ids.contains(&z.link)));
    let mut field = Field::new(0, &Regions::default(), None).unwrap();
    field.set_type9_zones(stairs.clone());
    let at = Vec3::new(
        stairs[0].zone.volume.center[0] as f32 / 4096.0,
        stairs[0].zone.volume.center[1] as f32 / 4096.0,
        stairs[0].zone.volume.center[2] as f32 / 4096.0,
    );
    assert!(zone_contains(&stairs[0].zone, at));
    let facing = i32::from(stairs[0].zone.volume.facing);
    assert!(!field.check_type9(at, facing, true));
    assert!(!field.check_type9(at, facing, true));
    assert!(field.check_type9(at, facing, true));

    // A town without a traversal: `M01`'s zones are all doorways (kind 2), so the reader
    // returns nothing and `check_type9` stays a no-op.
    assert!(read(b"M01").is_empty());
}
