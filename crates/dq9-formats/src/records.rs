//! Bestiary and records tables (`data/prm/mon_list.gp2`, `data/prm/mons_info2.nat`,
//! `data/prm/enchab.gp2`, `data/menu/mon_trv*.gp2`). Layouts, addresses and open questions in
//! `docs/re/records.md`.
//!
//! The three ROM tables are read side by side by overlay 14 (`ov_014::02185c90`): the list
//! gives a monster's name, family and two sort keys; `mons_info2` gives its experience, gold,
//! drops and animation names; `enchab` gives the places it lives in. Every parser borrows the
//! decompressed member and returns [`nds_rom::Error`] on malformed input.

use crate::battle::FixedRecords;
use nds_rom::bytes::{slice, u16_at, u32_at};
use nds_rom::{Error, Result};

/// Bestiary numbers the save reserves: keys 1 to 307 (`mon_list` record `+0x1a`), stored at
/// `index = key - 1` in the save's `Monsters` block.
pub const BESTIARY_ENTRY_COUNT: usize = 307;
/// Slots in the save's `Monsters` block (`0x4d0 / 4`).
pub const MONSTER_SLOT_COUNT: usize = 308;
/// Maximum number of family labels in `str_sml` before the monsters (0 to 13).
pub const FAMILY_COUNT: usize = 14;
/// `str_sml` message numbers used by the bestiary screen (`ov_014::02185c90`).
pub mod str_sml {
    /// The 14 family labels: 0 "Slime Family" to 12 "Aquatic Family", 13 "??? Family".
    pub const FAMILIES: core::ops::RangeInclusive<u16> = 0..=13;
    /// "???" (the absence of a bestiary record's text).
    pub const NONE: u16 = 14;
    /// "Etc." (a third habitat row).
    pub const ETC: u16 = 16;
    /// The 10 `?` placeholders for a habitat row not yet visited (`02185c90`).
    pub const UNKNOWN: u16 = 21;
}

/// One `mon_list_<lang>.nat` record (32 bytes), with the fields the bestiary screen reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BestiaryListRecord<'a> {
    /// `+0x0C`: the monster's number in the battle tables (`mon_btldata`, `mons_info2`'s key).
    pub number: u16,
    /// `+0x04`: the monster's code (`z000a`).
    pub code: &'a [u8],
    /// `+0x08`: its name (`slime`).
    pub name: &'a [u8],
    /// `+0x0E`: the name sort key (`func_020976e0` orders the list by it, "By Name").
    pub name_order: u16,
    /// `+0x12`: the family used by `str_sml`'s family label and the family filter.
    pub family: u8,
    /// `+0x1A` (signed): the bestiary number 1 to 307; 0 or negative on records without a
    /// bestiary page, and duplicated by alternative records (`func_02097798` marks the later
    /// ones invalid).
    pub bestiary_number: i16,
}

/// `mon_list_<lang>.nat`: 345 records (one language).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BestiaryList<'a> {
    pub records: Vec<BestiaryListRecord<'a>>,
}

impl<'a> BestiaryList<'a> {
    /// Parses `mon_list_<lang>.nat`.
    ///
    /// # Errors
    /// [`nds_rom::Error`] on a malformed head word, record or string offset.
    pub fn parse(data: &'a [u8]) -> Result<Self> {
        let table = FixedRecords::parse(data, 0x20)?;
        let mut records = Vec::with_capacity(table.count);
        for i in 0..table.count {
            let r = table.record(i)?;
            records.push(BestiaryListRecord {
                number: u16_at(r, 0x0c)?,
                code: table.string(u32_at(r, 0x04)?)?,
                name: table.string(u32_at(r, 0x08)?)?,
                name_order: u16_at(r, 0x0e)?,
                family: r[0x12],
                bestiary_number: u16_at(r, 0x1a)? as i16,
            });
        }
        Ok(Self { records })
    }

    /// The first record of every bestiary number 1 to 307 (`func_02097798`: a duplicate or a
    /// key below 1 is invalid and skipped), indexed by `number - 1`.
    pub fn bestiary_entries(&self) -> Vec<Option<&BestiaryListRecord<'a>>> {
        let mut entries = vec![None; BESTIARY_ENTRY_COUNT];
        for record in &self.records {
            if record.bestiary_number < 1 || record.bestiary_number as usize > BESTIARY_ENTRY_COUNT
            {
                continue;
            }
            let index = record.bestiary_number as usize - 1;
            if entries[index].is_none() {
                entries[index] = Some(record);
            }
        }
        entries
    }

    /// The record naming `number` (any duplicate), or `None`.
    pub fn find_number(&self, number: u16) -> Option<&BestiaryListRecord<'a>> {
        self.records.iter().find(|r| r.number == number)
    }
}

/// One `mons_info2.nat` record (48 bytes), keyed by the monster's number.
#[derive(Debug, Clone, PartialEq)]
pub struct MonsterInfo<'a> {
    /// The monster's number (`+0x04`, the key; sorted).
    pub number: u16,
    /// `+0x00`: experience awarded.
    pub experience: u32,
    /// `+0x06`: gold awarded.
    pub gold: u16,
    /// `+0x08`, `+0x0A`: the ordinary and rare drop item ids (the same pair as
    /// `mon_btldata.nat`'s `+0x04`).
    pub drops: [u16; 2],
    /// `+0x10..+0x2B`: seven floats the 3D viewer of overlay 14 uses for the model's position
    /// and scale (`ov_014::02184c08`); not interpreted further.
    pub model_floats: [f32; 7],
    /// `+0x0C` names in the string array at `+0x2C` (`stand`, `run`, …).
    pub animations: Vec<&'a [u8]>,
}

/// `mons_info2.nat`: 438 records of 48 bytes, a `u32` array of string offsets, then the
/// string block (252 bytes in English).
#[derive(Debug, Clone, PartialEq)]
pub struct MonsterInfoTable<'a> {
    records: Vec<MonsterInfo<'a>>,
}

impl<'a> MonsterInfoTable<'a> {
    /// Parses `mons_info2.nat`.
    ///
    /// # Errors
    /// [`nds_rom::Error`] on a truncated header, record array or string block, or a string
    /// offset outside the pool.
    pub fn parse(data: &'a [u8]) -> Result<Self> {
        let count = usize::from(u16_at(data, 0)?);
        let extra_count = usize::from(u16_at(data, 2)?);
        let strings_len = u32_at(data, 4)? as usize;
        let records_end = 8usize
            .checked_add(
                count
                    .checked_mul(0x30)
                    .ok_or(Error::Malformed("mons_info2 too large"))?,
            )
            .ok_or(Error::Malformed("mons_info2 too large"))?;
        let extra_end = records_end
            .checked_add(
                extra_count
                    .checked_mul(4)
                    .ok_or(Error::Malformed("mons_info2 extra array too large"))?,
            )
            .ok_or(Error::Malformed("mons_info2 extra array too large"))?;
        let strings = slice(data, extra_end, strings_len)?;
        if extra_end + strings_len != data.len() {
            return Err(Error::Malformed(
                "mons_info2 string block does not end the file",
            ));
        }
        let string_at = |offset: u32| -> Result<&'a [u8]> {
            let start = offset as usize;
            if start >= strings.len() {
                return Err(Error::Malformed("mons_info2 string offset past the pool"));
            }
            if start > 0 && strings[start - 1] != 0 {
                return Err(Error::Malformed(
                    "mons_info2 string offset not at a string start",
                ));
            }
            let len = strings[start..]
                .iter()
                .position(|&b| b == 0)
                .ok_or(Error::Malformed("mons_info2 unterminated string"))?;
            Ok(&strings[start..start + len])
        };
        let extra = slice(data, records_end, extra_count * 4)?;
        let mut records = Vec::with_capacity(count);
        for i in 0..count {
            let r = slice(data, 8 + i * 0x30, 0x30)?;
            let animation_count = usize::from(r[0x0c]);
            // Records without animations carry 0 entries and the 0xFFFFFFFF sentinel.
            let animations = if animation_count == 0 {
                Vec::new()
            } else {
                let animation_index = u32_at(r, 0x2c)?;
                let animation_index = usize::try_from(animation_index)
                    .map_err(|_| Error::Malformed("mons_info2 animation index invalid"))?;
                let end = animation_index
                    .checked_add(animation_count)
                    .ok_or(Error::Malformed("mons_info2 animation index overflow"))?;
                if end > extra_count {
                    return Err(Error::Malformed(
                        "mons_info2 animation names past the extra array",
                    ));
                }
                (animation_index..end)
                    .map(|index| string_at(u32_at(extra, index * 4)?))
                    .collect::<Result<Vec<_>>>()?
            };
            records.push(MonsterInfo {
                number: u16_at(r, 4)?,
                experience: u32_at(r, 0)?,
                gold: u16_at(r, 6)?,
                drops: [u16_at(r, 8)?, u16_at(r, 10)?],
                model_floats: core::array::from_fn(|f| {
                    f32::from_bits(u32::from_le_bytes([
                        r[0x10 + f * 4],
                        r[0x10 + f * 4 + 1],
                        r[0x10 + f * 4 + 2],
                        r[0x10 + f * 4 + 3],
                    ]))
                }),
                animations,
            });
        }
        Ok(Self { records })
    }

    pub fn records(&self) -> &[MonsterInfo<'a>] {
        &self.records
    }

    /// The info record of monster `number`.
    pub fn find(&self, number: u16) -> Option<&MonsterInfo<'a>> {
        self.records.iter().find(|r| r.number == number)
    }
}

/// One habitat row of one monster: a place name and the map ids in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Habitat<'a> {
    /// The place's name in `enchab_<lang>.nat`'s string block (`Angel Falls` …), or `None`
    /// when the row's string offset is `0xffffffff`.
    pub place: Option<&'a [u8]>,
    /// The map ids the row covers (`p2`'s halfwords, e.g. 20001).
    pub maps: Vec<u16>,
}

/// The habitat table (`enchab_<lang>.nat`): 307 entries keyed by bestiary number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HabitatTable<'a> {
    entries: Vec<(u16, Vec<Habitat<'a>>)>,
}

impl<'a> HabitatTable<'a> {
    /// Parses `enchab_<lang>.nat` following `ov_014::02188d48` and `02189244`.
    ///
    /// Header (12 bytes): `p0` entries, `p1` rows, `p2` map ids, `p3` strings, then a
    /// 32-bit word (flags `0x301` in the European English file). The arrays are `p0` 4-byte
    /// entries `{key, count << 12 | row_index}`, `p1` 4-byte rows
    /// `{place_index, count << 12 | byte_offset}`, `p2` `u16` map ids, padding to 4 bytes,
    /// `p3` `u32` string offsets, then the string block.
    ///
    /// # Errors
    /// [`nds_rom::Error`] on a truncated array, an out-of-range index/offset or a malformed
    /// string offset.
    pub fn parse(data: &'a [u8]) -> Result<Self> {
        let p0 = usize::from(u16_at(data, 0)?);
        let p1 = usize::from(u16_at(data, 2)?);
        let p2 = usize::from(u16_at(data, 4)?);
        let p3 = usize::from(u16_at(data, 6)?);
        let entries_at = 12usize;
        let rows_at = entries_at + p0 * 4;
        let maps_at = rows_at + p1 * 4;
        let strings_at = (maps_at + p2 * 2 + 3) & !3usize;
        let pool_at = strings_at + p3 * 4;
        let entries = slice(data, entries_at, p0 * 4)?;
        let rows = slice(data, rows_at, p1 * 4)?;
        let maps = slice(data, maps_at, p2 * 2)?;
        let string_offsets = slice(data, strings_at, p3 * 4)?;
        let pool = data
            .get(pool_at..)
            .ok_or(Error::Malformed("enchab string block past the file"))?;
        let place = |index: usize| -> Result<Option<&'a [u8]>> {
            let offset = u32_at(string_offsets, index * 4)?;
            if offset == u32::MAX {
                return Ok(None);
            }
            let start = offset as usize;
            let text = pool
                .get(start..)
                .ok_or(Error::Malformed("enchab string offset past the pool"))?;
            if start > 0 && pool[start - 1] != 0 {
                return Err(Error::Malformed(
                    "enchab string offset not at a string start",
                ));
            }
            let len = text
                .iter()
                .position(|&b| b == 0)
                .ok_or(Error::Malformed("enchab unterminated string"))?;
            Ok(Some(&text[..len]))
        };
        let mut parsed = Vec::with_capacity(p0);
        for i in 0..p0 {
            let key = u16_at(entries, i * 4)?;
            let flags = u16_at(entries, i * 4 + 2)?;
            let count = usize::from(flags >> 12);
            let first_row = usize::from(flags & 0x0fff);
            let mut habitats = Vec::with_capacity(count);
            for j in 0..count {
                let row = slice(rows, (first_row + j) * 4, 4)?;
                let place_index = usize::from(u16_at(row, 0)?);
                let map_flags = u16_at(row, 2)?;
                let maps_len = usize::from(map_flags >> 12);
                let byte_offset = usize::from(map_flags & 0x0ffe);
                if byte_offset % 2 != 0 || byte_offset + maps_len * 2 > maps.len() {
                    return Err(Error::Malformed("enchab habitat map list out of range"));
                }
                let ids = (0..maps_len)
                    .map(|k| u16_at(maps, byte_offset + 2 * k))
                    .collect::<Result<Vec<_>>>()?;
                if place_index >= p3 {
                    return Err(Error::Malformed("enchab place index out of range"));
                }
                habitats.push(Habitat {
                    place: place(place_index)?,
                    maps: ids,
                });
            }
            parsed.push((key, habitats));
        }
        Ok(Self { entries: parsed })
    }

    /// The habitat rows of bestiary number `number` (1 to 307).
    pub fn habitats(&self, number: u16) -> Option<&[Habitat<'a>]> {
        self.entries
            .iter()
            .find(|(key, _)| *key == number)
            .map(|(_, habitats)| habitats.as_slice())
    }

    pub fn entries(&self) -> &[(u16, Vec<Habitat<'a>>)] {
        &self.entries
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nat(count: u32, record_size: usize, records: &[u8], strings: &[u8]) -> Vec<u8> {
        let mut data = ((strings.len() as u32) << 12 | count)
            .to_le_bytes()
            .to_vec();
        data.extend_from_slice(records);
        data.extend_from_slice(strings);
        assert_eq!(data.len(), 4 + count as usize * record_size + strings.len());
        data
    }

    #[test]
    fn bestiary_list_reads_the_family_and_both_keys() {
        let strings = b"z000a\0slime\0";
        let mut record = [0u8; 32];
        record[4..8].copy_from_slice(&0u32.to_le_bytes());
        record[8..12].copy_from_slice(&6u32.to_le_bytes());
        record[0x0c..0x0e].copy_from_slice(&1u16.to_le_bytes());
        record[0x0e..0x10].copy_from_slice(&364u16.to_le_bytes());
        record[0x12] = 4;
        record[0x1a..0x1c].copy_from_slice(&7i16.to_le_bytes());
        let data = nat(1, 32, &record, strings);
        let list = BestiaryList::parse(&data).unwrap();
        let r = &list.records[0];
        assert_eq!(
            (r.number, r.code, r.name),
            (1, &b"z000a"[..], &b"slime"[..])
        );
        assert_eq!((r.name_order, r.family, r.bestiary_number), (364, 4, 7));
        let entries = list.bestiary_entries();
        assert!(entries[6].is_some());
        assert!(entries[0].is_none());
    }

    #[test]
    fn monster_info_decodes_experience_gold_drops_and_animations() {
        let strings = b"stand\0run\0";
        let mut data = Vec::new();
        data.extend_from_slice(&1u16.to_le_bytes());
        data.extend_from_slice(&2u16.to_le_bytes());
        data.extend_from_slice(&(strings.len() as u32).to_le_bytes());
        let mut rec = [0u8; 0x30];
        rec[0..4].copy_from_slice(&99u32.to_le_bytes());
        rec[4..6].copy_from_slice(&3u16.to_le_bytes());
        rec[6..8].copy_from_slice(&7u16.to_le_bytes());
        rec[8..10].copy_from_slice(&22000u16.to_le_bytes());
        rec[10..12].copy_from_slice(&22045u16.to_le_bytes());
        rec[0x0c] = 2;
        rec[0x10..0x14].copy_from_slice(&1.5f32.to_le_bytes());
        rec[0x2c..0x30].copy_from_slice(&0u32.to_le_bytes());
        data.extend_from_slice(&rec);
        data.extend_from_slice(&0u32.to_le_bytes());
        data.extend_from_slice(&6u32.to_le_bytes());
        data.extend_from_slice(strings);
        let table = MonsterInfoTable::parse(&data).unwrap();
        let info = table.find(3).unwrap();
        assert_eq!(
            (info.experience, info.gold, info.drops),
            (99, 7, [22000, 22045])
        );
        assert_eq!(info.animations, vec![&b"stand"[..], &b"run"[..]]);
        assert_eq!(info.model_floats[0], 1.5);
    }

    #[test]
    fn habitat_table_reads_places_and_maps() {
        let mut data = Vec::new();
        // 1 entry, 2 rows, 3 maps, 2 strings.
        data.extend_from_slice(&1u16.to_le_bytes());
        data.extend_from_slice(&2u16.to_le_bytes());
        data.extend_from_slice(&3u16.to_le_bytes());
        data.extend_from_slice(&2u16.to_le_bytes());
        data.extend_from_slice(&0x301u32.to_le_bytes());
        data.extend_from_slice(&2u16.to_le_bytes());
        data.extend_from_slice(&(2u16 << 12).to_le_bytes());
        data.extend_from_slice(&0u16.to_le_bytes());
        data.extend_from_slice(&(2u16 << 12).to_le_bytes());
        data.extend_from_slice(&1u16.to_le_bytes());
        data.extend_from_slice(&(1u16 << 12 | 4u16).to_le_bytes());
        data.extend_from_slice(&20001u16.to_le_bytes());
        data.extend_from_slice(&20043u16.to_le_bytes());
        data.extend_from_slice(&20058u16.to_le_bytes());
        // p3 (u32 string offsets) starts aligned after the maps (30 -> 32).
        data.extend_from_slice(&0u16.to_le_bytes());
        data.extend_from_slice(&0u32.to_le_bytes());
        data.extend_from_slice(&12u32.to_le_bytes());
        data.extend_from_slice(b"Angel Falls\0Zere\0");
        let table = HabitatTable::parse(&data).unwrap();
        let habitats = table.habitats(2).unwrap();
        assert_eq!(habitats.len(), 2);
        assert_eq!(habitats[0].place, Some(&b"Angel Falls"[..]));
        assert_eq!(habitats[0].maps, vec![20001, 20043]);
        assert_eq!(habitats[1].place, Some(&b"Zere"[..]));
        assert_eq!(habitats[1].maps, vec![20058]);
        assert!(table.habitats(1).is_none());
    }
}
