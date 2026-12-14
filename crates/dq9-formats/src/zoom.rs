//! Zoom destinations: `data/map/loola.gp2/loola_<lang>.bin` and the landing table in overlay
//! 17 (`data_ov017_021d6638`). Layout and evidence in `docs/re/spells.md`; wiki *Travel*.
//!
//! `loola_<lang>.bin` is a tagged data table read by `func_020a818c` (EU `0x020a819c`) with
//! the handlers of `data_020f1b6c`: `0x64`/`0x65` do nothing, `0x66 n` makes room for `n`
//! places, `0x67` adds one place with 13 fields (`func_020a7f88`, EU `0x020a7f98`). The place
//! order `func_020a8304`/`func_020a8458` (EU `0x020a8314`/`0x020a8468`) picks is ascending
//! place number among the places whose game-wide flag `0x200 + n` is set.
//!
//! port: 0x020a7f98, 0x020a8314, 0x020a8468

use crate::battle::text::Language;
use crate::table::{Table, Value, fx32};
use nds_rom::{Error, Result};

/// Archive holding the place table (`data_020a8218` at `0x020a818c`).
pub const ARCHIVE: &str = "data/map/loola.gp2";
/// Number of places in the European table (`0x66` record and 18 `0x67` records).
pub const PLACE_COUNT: usize = 18;
/// Overlay holding the 18 map ids whose load learns a destination.
pub const OVERLAY_ID: u32 = 17;
/// Address of the 18 halfword map-id table in overlay 17 (`data_ov017_021d6638`).
pub const LANDING_TABLE_ADDRESS: u32 = 0x021d_6638;

/// The member holding the place names for `language`.
pub fn member(language: Language) -> String {
    format!("loola_{}.bin", language.suffix())
}

/// One Zoom destination (`0x67` record): its number, name, landing map and position.
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    /// Value 0: its number; flag `0x200 + number` offers it.
    pub number: u16,
    /// Value 1: 1 to 6; what consumes it is not established (`docs/re/spells.md`).
    pub class: u8,
    /// Value 2: its name, as the list window shows it.
    pub name: Vec<u8>,
    /// Value 3: the town's revival map (a church, mostly); used by the wipe-out, not Zoom.
    pub revival_map: u16,
    /// Value 4: the map Zoom lands on.
    pub map: u16,
    /// Value 5 × 4096: the facing there, `fx32` radians (0 on all EU entries).
    pub facing: i16,
    /// Values 6-8 × 4096: the arrival x, y and z, `fx32` world units.
    pub position: [i32; 3],
    /// Value 9: the map the ship moves to when the party has one (flag `0x2b`).
    pub ship_map: u16,
    /// Value 10: the mooring the ship is tied up at there; its meaning is not established.
    pub mooring: u16,
    /// Values 11-12 × 4096: the ship's x and z, `fx32` world units.
    pub ship_position: [i32; 2],
}

impl Place {
    /// The name as text (the table stores ASCII or `<tag>` markup).
    pub fn name_str(&self) -> String {
        String::from_utf8_lossy(&self.name).into_owned()
    }

    /// The arrival point in world units (`fx32 / 4096`), as [`crate::map`] uses positions.
    pub fn position_f32(&self) -> [f32; 3] {
        self.position.map(|v| v as f32 / 4096.0)
    }

    /// The arrival facing as the game's object angle in radians (`fx32 / 4096`).
    pub fn angle(&self) -> f32 {
        f32::from(self.facing) / 4096.0
    }
}

/// The place table (`loola_<lang>.bin`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ZoomTable {
    pub places: Vec<Place>,
}

impl ZoomTable {
    /// Parses a `loola_<lang>.bin` member.
    ///
    /// # Errors
    /// [`nds_rom::Error`] when the record table is malformed, a place lacks one of its 13
    /// fields or a field holds the wrong type, or the `0x66` count disagrees with the places.
    pub fn parse(data: &[u8]) -> Result<Self> {
        let table = Table::parse(data)?;
        let mut expected = None;
        let mut places = Vec::new();
        for record in &table.records {
            match record.kind {
                // 0x64 and 0x65 open the file (the date and version records).
                0x64 | 0x65 => {}
                0x66 => {
                    let count = record
                        .values
                        .first()
                        .ok_or(Error::Malformed("zoom count record without value"))?
                        .int();
                    expected = Some(
                        usize::try_from(count)
                            .map_err(|_| Error::Malformed("zoom count does not fit"))?,
                    );
                }
                0x67 => {
                    let v = &record.values;
                    if v.len() != 13 {
                        return Err(Error::Malformed("zoom place record needs 13 values"));
                    }
                    let name = match v[2] {
                        Value::Str(Some(name)) => name.to_vec(),
                        _ => return Err(Error::Malformed("zoom place without a name")),
                    };
                    let int = |i: usize| -> Result<u32> {
                        match v[i] {
                            Value::Str(_) => Err(Error::Malformed("zoom place field is a string")),
                            ref value => Ok(value.int()),
                        }
                    };
                    let float = |i: usize| -> Result<f32> {
                        match v[i] {
                            Value::Str(_) => Err(Error::Malformed("zoom place field is a string")),
                            ref value => Ok(value.float()),
                        }
                    };
                    let u16_at = |i: usize| -> Result<u16> {
                        u16::try_from(int(i)?)
                            .map_err(|_| Error::Malformed("zoom place value past 0xffff"))
                    };
                    places.push(Place {
                        number: u16_at(0)?,
                        class: u8::try_from(int(1)?)
                            .map_err(|_| Error::Malformed("zoom place class past 0xff"))?,
                        name,
                        revival_map: u16_at(3)?,
                        map: u16_at(4)?,
                        facing: fx32(float(5)?) as i16,
                        position: [fx32(float(6)?), fx32(float(7)?), fx32(float(8)?)],
                        ship_map: u16_at(9)?,
                        mooring: u16_at(10)?,
                        ship_position: [fx32(float(11)?), fx32(float(12)?)],
                    });
                }
                _ => {}
            }
        }
        if let Some(expected) = expected
            && expected != places.len()
        {
            return Err(Error::Malformed(
                "zoom place count disagrees with the records",
            ));
        }
        Ok(Self { places })
    }

    /// The place numbered `number`.
    pub fn find(&self, number: u16) -> Option<&Place> {
        self.places.iter().find(|place| place.number == number)
    }
}

/// The 18 map ids of `data_ov017_021d6638`: loading map `landings[n]` sets flag
/// `0x200 + n` (`func_ov017_0219e290`). `overlay` is overlay 17's decompressed bytes with its
/// load address `load_address`.
pub fn landings(overlay: &[u8], load_address: u32) -> Option<[u16; PLACE_COUNT]> {
    let start = LANDING_TABLE_ADDRESS.checked_sub(load_address)? as usize;
    let bytes = overlay.get(start..start + 2 * PLACE_COUNT)?;
    let mut out = [0u16; PLACE_COUNT];
    for (index, slot) in out.iter_mut().enumerate() {
        *slot = u16::from_le_bytes([bytes[2 * index], bytes[2 * index + 1]]);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Gpc2;
    use crate::maplist::{self, MapList};
    use crate::table::Record;
    use crate::test_util::encode_table;
    use nds_rom::Rom;

    fn place(number: u32, name: &'static [u8], map: u32) -> Record<'static> {
        Record {
            kind: 0x67,
            values: vec![
                Value::Int(number),
                Value::Int(1),
                Value::Str(Some(name)),
                Value::Int(1106),
                Value::Int(map),
                Value::Int(0),
                Value::Float(-67.27),
                Value::Float(0.17),
                Value::Float(-10.49),
                Value::Int(20002),
                Value::Int(2),
                Value::Int((-57i32) as u32),
                Value::Float(-31.5),
            ],
        }
    }

    #[test]
    fn places_decode_with_their_mixed_value_types() {
        let data = encode_table(&[
            Record {
                kind: 0x65,
                values: vec![Value::Str(Some(b"2010/04/08 23:10:14"))],
            },
            Record {
                kind: 0x64,
                values: vec![Value::Str(Some(b"091008"))],
            },
            Record {
                kind: 0x66,
                values: vec![Value::Int(1)],
            },
            place(0, b"Angel Falls", 20001),
        ]);
        let table = ZoomTable::parse(&data).unwrap();
        assert_eq!(table.places.len(), 1);
        let p = table.find(0).unwrap();
        assert_eq!(p.name, b"Angel Falls");
        assert_eq!((p.class, p.revival_map, p.map), (1, 1106, 20001));
        assert_eq!(p.facing, 0);
        assert_eq!(
            p.position,
            [
                (4096.0 * -67.27) as i32,
                (4096.0 * 0.17) as i32,
                (4096.0 * -10.49) as i32
            ]
        );
        assert_eq!((p.ship_map, p.mooring), (20002, 2));
        assert_eq!(
            p.ship_position,
            [(4096.0 * -57.0) as i32, (4096.0 * -31.5) as i32],
            "a float and an integer ship coordinate"
        );
        assert_eq!(p.position_f32(), p.position.map(|v| v as f32 / 4096.0));
        assert_eq!(p.angle(), 0.0);
    }

    #[test]
    fn a_place_needs_its_13_fields_a_name_and_the_count() {
        let mut wrong = place(0, b"Angel Falls", 20001);
        wrong.values.pop();
        let data = encode_table(&[
            Record {
                kind: 0x66,
                values: vec![Value::Int(1)],
            },
            wrong,
        ]);
        assert!(ZoomTable::parse(&data).is_err());

        let mut unnamed = place(0, b"", 20001);
        unnamed.values[2] = Value::Str(None);
        let data = encode_table(&[
            Record {
                kind: 0x66,
                values: vec![Value::Int(1)],
            },
            unnamed,
        ]);
        assert!(ZoomTable::parse(&data).is_err());

        let data = encode_table(&[
            Record {
                kind: 0x66,
                values: vec![Value::Int(2)],
            },
            place(0, b"Angel Falls", 20001),
        ]);
        assert!(ZoomTable::parse(&data).is_err());
    }

    /// The European ROM's five place tables agree on the 18 places, and overlay 17's landing
    /// table is the 18 town map ids that learn them.
    #[test]
    fn the_roms_place_tables_and_landing_table_match() {
        let Some(bytes) = testrom::load() else { return };
        let rom = Rom::parse(bytes).unwrap();
        let archive = Gpc2::parse(rom.file_by_path(ARCHIVE).unwrap()).unwrap();
        let mut english: Option<ZoomTable> = None;
        for language in Language::ALL {
            let name = member(language);
            let entry = archive.find(&name).expect("a loola language");
            let data = archive.member(entry).unwrap();
            let table = ZoomTable::parse(&data).unwrap_or_else(|error| panic!("{name}: {error}"));
            assert_eq!(table.places.len(), PLACE_COUNT, "{name}");
            let numbers: Vec<u16> = table.places.iter().map(|p| p.number).collect();
            assert_eq!(numbers, (0..PLACE_COUNT as u16).collect::<Vec<_>>());
            let shape: Vec<(u16, u8, u16, u16, i16, [i32; 3])> = table
                .places
                .iter()
                .map(|p| {
                    (
                        p.number,
                        p.class,
                        p.revival_map,
                        p.map,
                        p.facing,
                        p.position,
                    )
                })
                .collect();
            if let Some(first) = &english {
                let first_shape: Vec<(u16, u8, u16, u16, i16, [i32; 3])> = first
                    .places
                    .iter()
                    .map(|p| {
                        (
                            p.number,
                            p.class,
                            p.revival_map,
                            p.map,
                            p.facing,
                            p.position,
                        )
                    })
                    .collect();
                assert_eq!(shape, first_shape, "{name} differs from English");
            } else {
                english = Some(table);
            }
        }
        let table = english.unwrap();
        assert_eq!(table.find(0).unwrap().name_str(), "Angel Falls");
        assert_eq!(table.find(17).unwrap().name_str(), "Gittingham Palace");
        assert_eq!(table.find(0).unwrap().map, 20001);
        assert_eq!(table.find(4).unwrap().map, 20007);
        assert_eq!(table.find(15).unwrap().map, 8612);
        assert_eq!(
            table.find(0).unwrap().position_f32(),
            [-67.27, 0.17, -10.49].map(|v| (4096.0 * v) as i32 as f32 / 4096.0)
        );

        let overlay = rom
            .overlays()
            .unwrap()
            .into_iter()
            .find(|overlay| overlay.id == OVERLAY_ID)
            .expect("overlay 17");
        let overlay_bytes = rom.overlay_data(&overlay).unwrap();
        let landings = landings(&overlay_bytes, overlay.ram_addr).expect("landing table");
        assert_eq!(
            landings,
            [
                1100, 1200, 100, 1300, 20007, 1500, 5800, 1800, 1700, 1900, 200, 2000, 2100, 2200,
                2300, 8612, 5700, 400
            ]
        );
        let list_table = Table::parse(rom.file_by_path(maplist::PATH).unwrap()).unwrap();
        let list = MapList::parse(&list_table).unwrap();
        for id in landings {
            assert!(list.find(id).is_some(), "landing map {id} in maplist9.bin");
        }
        println!(
            "loola: 5 languages x {} places; place 0 = {} -> map {} at {:?}; place 15 = {} -> map {}; overlay 17 landings = {:?}",
            table.places.len(),
            table.find(0).unwrap().name_str(),
            table.find(0).unwrap().map,
            table.find(0).unwrap().position_f32(),
            table.find(15).unwrap().name_str(),
            table.find(15).unwrap().map,
            landings
        );
    }
}
