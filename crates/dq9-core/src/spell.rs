//! Field spells: the learned-spell bit array and Zoom (`docs/re/spells.md`).
//!
//! The 9 bytes at a character record's `+0x111` (the live member's `+0x910`) are one bit per
//! place of `data/prm/spelltable.bin`; `func_02083b60` sets a bit and `func_02083bc0` tests it
//! (EU `0x02083b70` / `0x02083bd0`). Zoom is place 60, action `0xca` (202) in that table. A
//! place is offered once its game-wide flag `0x200 + place` is set: a map of overlay 17's
//! landing table (`data_ov017_021d6638`) sets its flag on load (`ov_017::0219e290`), and the
//! list `func_020a8304`/`func_020a8458` gives the known places in ascending number order.

use std::collections::BTreeSet;

use dq9_formats::zoom::{PLACE_COUNT, Place, ZoomTable};
use glam::Vec3;

use crate::field::{Cause, MapChange};

/// Place 60 of `spelltable.bin`: Zoom, action `0xca` (202).
pub const ZOOM_PLACE: u16 = 60;
/// Action of Zoom (`actdt_a`, action `0xca`; MP cost 0).
pub const ZOOM_ACTION: u16 = 202;
/// Offset of the 9 learned-spell bytes in a save character record (`+0x111`).
pub const SPELL_BITS_OFFSET: usize = 0x111;
/// Bytes of the learned-spell bit array.
pub const SPELL_BITS_LEN: usize = 9;
/// Base of the game-wide destination flags (`Flags_Set`, flag `0x200 + place`).
pub const DESTINATION_FLAG_BASE: i32 = 0x200;
/// Flag `0x113a` (`SESSION_HOST_FLAG`): while set the current map's Zoom kind is 0.
pub const ZOOM_FAIL_FLAG: i32 = crate::state::SESSION_HOST_FLAG as i32;

/// Whether `record` knows spell `place` (`func_02083bc0` on `record[+0x111]`). A place
/// outside the 9-byte array is not known.
pub fn learned(record: &[u8], place: u16) -> bool {
    let place = usize::from(place);
    if place / 8 >= SPELL_BITS_LEN {
        return false;
    }
    record
        .get(SPELL_BITS_OFFSET + place / 8)
        .is_some_and(|byte| byte & (1 << (place % 8)) != 0)
}

/// Sets the bit of spell `place` (`func_02083b60` on `record[+0x111]`); returns whether it
/// was newly set. A place outside the 9-byte array (or past the record) is ignored.
pub fn learn(record: &mut [u8], place: u16) -> bool {
    let place = usize::from(place);
    if place / 8 >= SPELL_BITS_LEN {
        return false;
    }
    let Some(byte) = record.get_mut(SPELL_BITS_OFFSET + place / 8) else {
        return false;
    };
    let mask = 1u8 << (place % 8);
    let was = *byte & mask != 0;
    *byte |= mask;
    !was
}

/// The game-wide flag that offers destination `place`: `0x200 + place`.
pub fn destination_flag(place: u16) -> i32 {
    DESTINATION_FLAG_BASE + i32::from(place)
}

/// Whether destination `place`'s flag is set in `flags`.
pub fn destination_known(flags: &BTreeSet<i32>, place: u16) -> bool {
    flags.contains(&destination_flag(place))
}

/// The place number a map learns: index `n` of overlay 17's landing table (`ov_017::0219e290`
/// loops the 18 halfwords and sets `0x200 + n`; the last match wins, as in the original).
pub fn landing_place(landings: &[u16; PLACE_COUNT], map: u16) -> Option<u16> {
    landings
        .iter()
        .rposition(|&id| id == map)
        .map(|index| index as u16)
}

/// The current map's Zoom kind: map list slot 17 (`0` unusable, `1` under a roof, `2` travels)
/// masked to two bits, or `0` while flag `0x113a` (`SESSION_HOST_FLAG`) is set
/// (`ov_002::02165b44`).
pub fn zoom_kind(map_space: u8, fail_flag: bool) -> u8 {
    if fail_flag { 0 } else { map_space & 3 }
}

/// What a destination list offers: the table's known places in ascending number order
/// (`func_020a8304` / `func_020a8458`).
pub fn known_destinations(table: &ZoomTable, known: impl Fn(u16) -> bool) -> Vec<&Place> {
    let mut places: Vec<&Place> = table
        .places
        .iter()
        .filter(|place| known(place.number))
        .collect();
    places.sort_by_key(|place| place.number);
    places
}

/// Where a Zoom cast lands.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ZoomArrival {
    /// The place chosen (`0x200 + place` flag).
    pub place: u16,
    /// The landing map (table value 4).
    pub map: u16,
    /// The arrival point in world units (values 6-8, `fx32 / 4096`).
    pub position: Vec3,
    /// The arrival facing as the game's object angle in radians (value 5, `fx32 / 4096`).
    pub angle: f32,
    /// MP spent (`action + 0x08`; 0 for Zoom).
    pub mp_spent: u8,
}

impl ZoomArrival {
    /// The map change the application carries out through its existing map change path.
    pub fn map_change(&self) -> MapChange {
        MapChange {
            destination: self.map,
            position: Some(self.position),
            angle: Some(self.angle),
            entry: None,
            cause: Cause::Zoom { place: self.place },
        }
    }
}

/// Why a Zoom cast did not move the party.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZoomRefusal {
    /// The caster is fallen: back to the menu (`ov_002::02165b44`).
    Fallen,
    /// The caster has less MP than the action costs (`str_tm` 9007).
    NotEnoughMp,
    /// The place has no flag (or is not in the table): refused.
    UnknownDestination(u16),
    /// The current map's Zoom kind is 0 (or flag `0x113a` is set): the spell fails, nothing
    /// is spent (`str_tm` 9016).
    SpellFails,
    /// Zoom kind 1: the party bangs its head on the ceiling, nothing is spent (`strstd` 57).
    Ceiling,
}

/// The outcome of casting Zoom at a chosen place.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ZoomCast {
    Arrival(ZoomArrival),
    Refused(ZoomRefusal),
}

/// Casts Zoom at destination `place`: the rules of `ov_002::02165b44` on the destination
/// table. `kind` is [`zoom_kind`] of the current map, `known` answers the place's flag
/// `0x200 + place`, and `mp_cost` is the action's cost (`0` for Zoom).
pub fn cast_zoom(
    table: &ZoomTable,
    place: u16,
    known: impl Fn(u16) -> bool,
    kind: u8,
    caster_fallen: bool,
    available_mp: u16,
    mp_cost: u8,
) -> ZoomCast {
    if caster_fallen {
        return ZoomCast::Refused(ZoomRefusal::Fallen);
    }
    if available_mp < u16::from(mp_cost) {
        return ZoomCast::Refused(ZoomRefusal::NotEnoughMp);
    }
    let Some(destination) = table.find(place).filter(|_| known(place)) else {
        return ZoomCast::Refused(ZoomRefusal::UnknownDestination(place));
    };
    match kind {
        2 => ZoomCast::Arrival(ZoomArrival {
            place,
            map: destination.map,
            position: Vec3::from_array(destination.position_f32()),
            angle: destination.angle(),
            mp_spent: mp_cost,
        }),
        1 => ZoomCast::Refused(ZoomRefusal::Ceiling),
        _ => ZoomCast::Refused(ZoomRefusal::SpellFails),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fx(v: f32) -> i32 {
        (4096.0 * v) as i32
    }

    fn place(number: u16, name: &[u8], map: u16, position: [f32; 3]) -> Place {
        Place {
            number,
            class: 1,
            name: name.to_vec(),
            revival_map: 1106,
            map,
            facing: 0,
            position: position.map(fx),
            ship_map: 20002,
            mooring: 2,
            ship_position: [0, 0],
        }
    }

    fn table() -> ZoomTable {
        ZoomTable {
            places: vec![
                place(4, b"Alltrades Abbey", 20007, [-16.99, 1.28, -35.55]),
                place(0, b"Angel Falls", 20001, [-67.27, 0.17, -10.49]),
            ],
        }
    }

    #[test]
    fn known_destinations_are_the_flagged_places_in_number_order() {
        let table = table();
        let known = known_destinations(&table, |place| place == 0 || place == 4);
        let numbers: Vec<u16> = known.iter().map(|place| place.number).collect();
        assert_eq!(numbers, [0, 4]);
        assert_eq!(known[0].name, b"Angel Falls");
        assert!(known_destinations(&table, |_| false).is_empty());
    }

    #[test]
    fn a_cast_arrives_at_the_tables_map_and_position() {
        let table = table();
        let cast = cast_zoom(&table, 0, |place| place == 0, 2, false, 0, 0);
        let ZoomCast::Arrival(arrival) = cast else {
            panic!("expected an arrival, got {cast:?}");
        };
        assert_eq!(arrival.place, 0);
        assert_eq!(arrival.map, 20001);
        assert_eq!(
            arrival.position,
            Vec3::new(
                fx(-67.27) as f32 / 4096.0,
                fx(0.17) as f32 / 4096.0,
                fx(-10.49) as f32 / 4096.0
            )
        );
        assert_eq!(arrival.angle, 0.0);
        assert_eq!(arrival.mp_spent, 0);
        let change = arrival.map_change();
        assert_eq!(change.destination, 20001);
        assert_eq!(change.position, Some(arrival.position));
        assert_eq!(change.angle, Some(0.0));
        assert_eq!(change.cause, Cause::Zoom { place: 0 });
        assert_eq!(change.entry, None);
    }

    #[test]
    fn unknown_and_invalid_casts_are_refused() {
        let table = table();
        assert_eq!(
            cast_zoom(&table, 4, |place| place == 0, 2, false, 0, 0),
            ZoomCast::Refused(ZoomRefusal::UnknownDestination(4)),
            "the flag of place 4 is clear"
        );
        assert_eq!(
            cast_zoom(&table, 9, |_| true, 2, false, 0, 0),
            ZoomCast::Refused(ZoomRefusal::UnknownDestination(9)),
            "place 9 is not in the table"
        );
        assert_eq!(
            cast_zoom(&table, 0, |_| true, 2, true, 0, 0),
            ZoomCast::Refused(ZoomRefusal::Fallen)
        );
        assert_eq!(
            cast_zoom(&table, 0, |_| true, 2, false, 1, 2),
            ZoomCast::Refused(ZoomRefusal::NotEnoughMp)
        );
    }

    #[test]
    fn the_map_kind_decides_travel_ceiling_or_failure() {
        let table = table();
        assert_eq!(
            cast_zoom(&table, 0, |_| true, 1, false, 0, 0),
            ZoomCast::Refused(ZoomRefusal::Ceiling)
        );
        assert_eq!(
            cast_zoom(&table, 0, |_| true, 0, false, 0, 0),
            ZoomCast::Refused(ZoomRefusal::SpellFails)
        );
        assert_eq!(
            cast_zoom(&table, 0, |_| true, 3, false, 0, 0),
            ZoomCast::Refused(ZoomRefusal::SpellFails)
        );
        // Flag 0x113a forces kind 0 whatever the map list says.
        assert_eq!(zoom_kind(2, false), 2);
        assert_eq!(zoom_kind(1, false), 1);
        assert_eq!(zoom_kind(2, true), 0);
        assert_eq!(zoom_kind(1, true), 0);
    }

    #[test]
    fn a_place_costs_the_actions_mp_from_the_caster() {
        let table = table();
        let ZoomCast::Arrival(arrival) = cast_zoom(&table, 4, |_| true, 2, false, 9, 3) else {
            panic!("expected an arrival");
        };
        assert_eq!(arrival.mp_spent, 3);
    }

    #[test]
    fn the_learned_spell_bits_are_the_nine_bytes_at_0x111() {
        let mut record = vec![0u8; 0x120];
        assert!(!learned(&record, ZOOM_PLACE));
        assert!(learn(&mut record, ZOOM_PLACE));
        assert!(!learn(&mut record, ZOOM_PLACE), "already set");
        assert!(learned(&record, ZOOM_PLACE));
        assert_eq!(record[0x111 + 7], 1 << 4);
        assert!(record[..0x111].iter().all(|&b| b == 0), "before the array");
        assert_eq!(record[0x111 + 8], 0, "no other spell byte");
        assert!(
            record[0x111 + 9..].iter().all(|&b| b == 0),
            "past the nine bytes"
        );
        assert!(!learned(&record, 0));
        assert!(!learn(&mut record, 72), "past the nine bytes");
        assert_eq!(record[0x111 + 9], 0, "no byte past the array");
    }

    #[test]
    fn landing_maps_map_to_places_and_destination_flags() {
        let mut landings = [0u16; PLACE_COUNT];
        landings[0] = 1100;
        landings[4] = 20007;
        landings[17] = 400;
        assert_eq!(landing_place(&landings, 1100), Some(0));
        assert_eq!(landing_place(&landings, 20007), Some(4));
        assert_eq!(landing_place(&landings, 400), Some(17));
        assert_eq!(landing_place(&landings, 9999), None);
        assert_eq!(destination_flag(0), 0x200);
        assert_eq!(destination_flag(17), 0x211);
        let flags = BTreeSet::from([0x200, 0x211]);
        assert!(destination_known(&flags, 0));
        assert!(destination_known(&flags, 17));
        assert!(!destination_known(&flags, 1));
    }
}
