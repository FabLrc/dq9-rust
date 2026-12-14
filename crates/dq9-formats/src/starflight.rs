//! Starflight Express conductor data: overlay 17's stop and scene table
//! (`ov_017::021a86d0` state 99, data around `0x021a91e8`).
//!
//! The table mixes 32-bit words read directly by the conductor task (stop maps, y, facing,
//! leaving/arriving scenes and the two special arrival scenes). The x and z of each stop's
//! own place are immediates in the same state's code (`0x021a8f..`): they are constants here
//! with the decompiled source cited. Layout and evidence: `docs/re/starflight.md`.

/// Overlay holding the Starflight Express conductor table.
pub const OVERLAY_ID: u32 = 17;

/// Address of the table in overlay 17 (`uRam021a91e8` .. `uRam021a9248`).
pub const TABLE_ADDRESS: u32 = 0x021a_91e8;
/// Number of 32-bit words from [`TABLE_ADDRESS`] through the two special scenes.
const TABLE_WORDS: usize = 0x60 / 4;

/// Number of stops (1..=5; 0 means none).
pub const STOP_COUNT: usize = 5;

/// A stop's own place: the warp the conductor builds when the chosen stop is the one the
/// train already stands at (`ov_017::021a86d0` state 99, `switch` on the target).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StopPlace {
    pub map: u16,
    /// `Save_Warp+0x10`: arrival x, y and z in `fx32`.
    pub position: [i32; 3],
    /// `Save_Warp+0x1c`: facing in `fx32` radians.
    pub facing: i16,
}

/// The Starflight Express conductor table, read from overlay 17.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConductorTable {
    /// Stop 1..=5 own places (index 0 = stop 1).
    pub places: [StopPlace; STOP_COUNT],
    /// Leaving scene from the Observatory (stop 1).
    pub leave_observatory: u16,
    /// Leaving scene from Alltrades Abbey (stop 2) bound for Gittingham (stop 4).
    pub leave_abbey_gittingham: u16,
    /// Leaving scene from Alltrades Abbey (stop 2) for any other stop.
    pub leave_abbey_other: u16,
    /// Leaving scene from Gittingham Palace (stop 4) bound for Alltrades Abbey (stop 2).
    pub leave_gittingham_abbey: u16,
    /// Leaving scene from Gittingham Palace (stop 4) for any other stop.
    pub leave_gittingham_other: u16,
    /// Leaving scene from the Realm of the Almighty (stop 3).
    pub leave_realm: u16,
    /// Leaving scene from the Realm beyond (stop 5).
    pub leave_realm_beyond: u16,
    /// Arriving scene by target stop (index 0 = stop 1).
    pub arrive: [u16; STOP_COUNT],
    /// Stella's special arrival scene at the Observatory (story 10.8.1, flags 4..=10).
    pub stella_observatory: u16,
    /// Sterling's special arrival scene at the Realm (story 17.1.1, flag 21).
    pub sterling_realm: u16,
}

/// Reads the conductor table from overlay 17's decompressed bytes with its `load_address`.
///
/// Returns `None` when the overlay is shorter than the table (the caller treats the overlay
/// as absent). The x and z fields of the stops are immediates of the decompiled state code:
/// stop 1 `(-13, ·, -13)`, stop 2 `(-43, ·, -34)`, stop 3 `(0, ·, 0)`, stop 4 `(4, ·, 65)`
/// and stop 5 `(0, ·, 1)`.
pub fn read(overlay: &[u8], load_address: u32) -> Option<ConductorTable> {
    let start = TABLE_ADDRESS.checked_sub(load_address)? as usize;
    if overlay.len() < start + TABLE_WORDS * 4 {
        return None;
    }
    let table = &overlay[start..start + TABLE_WORDS * 4];
    let word_at = |address: u32| -> u32 {
        let offset = (address - TABLE_ADDRESS) as usize;
        u32::from_le_bytes([
            table[offset],
            table[offset + 1],
            table[offset + 2],
            table[offset + 3],
        ])
    };
    let w = |address: u32| -> u16 { word_at(address) as u16 };
    let y = |address: u32| -> i32 { word_at(address) as i32 };
    let facing = |address: u32| -> i16 { w(address) as i16 };
    let places = [
        StopPlace {
            map: w(0x021a91e8),
            position: [-0xd000, y(0x021a91ec), -0xd000],
            facing: 0,
        },
        StopPlace {
            map: w(0x021a91f0),
            position: [-0x2b000, y(0x021a91f4), -0x22000],
            facing: 0,
        },
        StopPlace {
            map: w(0x021a91fc),
            position: [0, y(0x021a9204), 0],
            facing: facing(0x021a9200),
        },
        StopPlace {
            map: w(0x021a91f8),
            position: [0x4000, y(0x021a91f4), 0x41000],
            facing: 0,
        },
        StopPlace {
            map: w(0x021a9208),
            position: [0, y(0x021a920c), 0x1000],
            facing: facing(0x021a9200),
        },
    ];
    let arrive = [
        w(0x021a9234),
        w(0x021a922c),
        w(0x021a9238),
        w(0x021a9230),
        w(0x021a923c),
    ];
    Some(ConductorTable {
        places,
        leave_observatory: w(0x021a9220),
        leave_abbey_gittingham: w(0x021a9210),
        leave_abbey_other: w(0x021a9214),
        leave_gittingham_abbey: w(0x021a9218),
        leave_gittingham_other: w(0x021a921c),
        leave_realm: w(0x021a9224),
        leave_realm_beyond: w(0x021a9228),
        arrive,
        stella_observatory: w(0x021a9240),
        sterling_realm: w(0x021a9244),
    })
}

/// `data/bin/menu/str_ark.gp2`: the conductors' words.
pub const ARCHIVE: &str = "data/bin/menu/str_ark.gp2";
/// Stop name message numbers are the stop codes 1..=5; this is "Cancel".
pub const CANCEL: u16 = 6;
/// First line of Stella's lines; [`crate::starflight_line`]? Sterling's are +100.
pub const INTRO_LINE: u16 = 100;
pub const SAME_STOP_LINE: u16 = 101;
pub const SAME_STOP_YES_LINE: u16 = 102;
pub const SAME_STOP_NO_LINE: u16 = 103;

/// The message member for an English file suffix (`en`).
pub fn member(language: &str) -> String {
    format!("str_ark_{language}.nat")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word_at(table: &mut [u32], address: u32, value: u16) {
        let index = ((address - TABLE_ADDRESS) / 4) as usize;
        table[index] = u32::from(value);
    }

    #[test]
    fn the_table_decodes_the_maps_places_and_scenes() {
        let mut words = [0u32; TABLE_WORDS];
        for (address, value) in [
            (0x021a91e8, 4504),
            (0x021a91f0, 20007),
            (0x021a91f8, 20034),
            (0x021a91fc, 4301),
            (0x021a9208, 4400),
            (0x021a9210, 29500),
            (0x021a9214, 29515),
            (0x021a9218, 29503),
            (0x021a921c, 29516),
            (0x021a9220, 29506),
            (0x021a9224, 29509),
            (0x021a9228, 29512),
            (0x021a922c, 29501),
            (0x021a9230, 29504),
            (0x021a9234, 29507),
            (0x021a9238, 29510),
            (0x021a923c, 29513),
            (0x021a9240, 28800),
            (0x021a9244, 29210),
        ] {
            word_at(&mut words, address, value);
        }
        words[((0x021a91ec - TABLE_ADDRESS) / 4) as usize] = 0x4333;
        words[((0x021a91f4 - TABLE_ADDRESS) / 4) as usize] = 0x14cc;
        words[((0x021a9200 - TABLE_ADDRESS) / 4) as usize] = 0x3244;
        words[((0x021a9204 - TABLE_ADDRESS) / 4) as usize] = 0xffff_9334;
        words[((0x021a920c - TABLE_ADDRESS) / 4) as usize] = 0xffff_a334;
        let mut bytes = Vec::new();
        for word in words {
            bytes.extend_from_slice(&word.to_le_bytes());
        }
        let table = read(&bytes, TABLE_ADDRESS).expect("table");
        assert_eq!(table.places[0].map, 4504);
        assert_eq!(table.places[0].position, [-0xd000, 0x4333, -0xd000]);
        assert_eq!(table.places[1].map, 20007);
        assert_eq!(table.places[2].map, 4301);
        assert_eq!(table.places[2].facing, 0x3244);
        assert_eq!(table.places[3].map, 20034);
        assert_eq!(table.places[4].map, 4400);
        assert_eq!(table.leave_abbey_other, 29515);
        assert_eq!(table.arrive[0], 29507);
        assert_eq!(table.arrive[1], 29501);
        assert_eq!(table.arrive[2], 29510);
        assert_eq!(table.arrive[3], 29504);
        assert_eq!(table.arrive[4], 29513);
        assert_eq!(
            (table.stella_observatory, table.sterling_realm),
            (28800, 29210)
        );
    }

    #[test]
    fn a_short_overlay_reads_as_none() {
        assert!(read(&[0u8; 4], TABLE_ADDRESS).is_none());
        assert!(read(&[0u8; 4], 0).is_none());
    }
}
