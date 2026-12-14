//! The treasure-map language data: `data/tmap/tdata.gp2`, member `tdata_<lg>.pac`
//! (`docs/re/grotto.md`).
//!
//! The blob is a 17-offset header followed by the tables the grotto generator reads:
//! range rows by quality, boss weights, environment/name tables, the map locations and the
//! boss drop tables. The reader lives in `src/Grotto/Main/DetailedTreasureMapData.cpp` of the
//! decompilation (`TreasureMapLanguageDataOffsets` in `GameResources.h`). Names stay raw
//! bytes: the game stores its own markup (`<1>` for an apostrophe in English, for example).
//!
//! All offsets are read from the header, every region must be consumed exactly and no input
//! panics.

use nds_rom::{Error, Result};

/// Number of table offsets in the header (`TreasureMapLanguageDataOffsets`).
pub const OFFSET_COUNT: usize = 17;

/// One boss range row: quality interval to a 1-based boss-number interval.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BossRange {
    pub min_quality: u8,
    pub max_quality: u8,
    pub min_boss: u8,
    pub max_boss: u8,
}

/// One boss weight row (`bossIDsAndWeights`): the boss number, its monster id and weight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BossWeight {
    pub boss_number: u8,
    pub monster_id: u16,
    pub weight: u8,
}

/// One environment row: environment id (1 caves, 2 ruins, 3 ice, 4 water, 5 fire) and
/// percentage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EnvironEntry {
    pub environ: u8,
    pub chance: u8,
}

/// One prefix-range row, by starting monster rank.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PrefixRange {
    pub min_rank: u8,
    pub max_rank: u8,
    pub min_prefix: u8,
    pub max_prefix: u8,
}

/// One prefix or suffix name record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedEntry {
    pub index: u8,
    pub unknown: u16,
    pub name: Vec<u8>,
}

/// One floor-count range row, by quality.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FloorRange {
    pub min_quality: u8,
    pub max_quality: u8,
    pub min_floors: u8,
    pub max_floors: u8,
}

/// One row of the `unknown_18` table (`GenerateUnknownData`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnknownEntry {
    pub index: u8,
    pub value: u8,
    pub chance: u8,
}

/// One starting-monster-rank range row, by quality.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MonsterRankRange {
    pub min_quality: u8,
    pub max_quality: u8,
    pub min_rank: u8,
    pub max_rank: u8,
}

/// One entry of the map-location table (`mapLocations`, location 1 to 150).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapLocation {
    pub unused: u16,
    pub image_name: Vec<u8>,
    pub zone_id: i32,
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

/// One chest-rank range row, by monster rank (1 to 12).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChestRankRange {
    pub monster_rank: u8,
    pub min_rank: u8,
    pub max_rank: u8,
}

/// One locale-rank range row, by floor count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocaleRange {
    pub min_floors: u8,
    pub max_floors: u8,
    pub min_locale: u8,
    pub max_locale: u8,
}

/// One locale name record: one name per environment (1 to 5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocaleEntry {
    pub index: u8,
    pub names: [Vec<u8>; 5],
}

/// One suffix-range row, by boss number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SuffixRange {
    pub min_boss: u8,
    pub max_boss: u8,
    pub min_suffix: u8,
    pub max_suffix: u8,
}

/// One item drop of a grotto boss or legacy boss drop list: item id and percentage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BossDrop {
    pub item: u16,
    pub rate: u8,
}

/// One 12-byte regular-boss drop record (`grottoBossDrops`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GrottoBossDrops {
    pub boss_index: u8,
    pub monster_id: u16,
    pub drops: [BossDrop; 3],
}

/// One 92-byte legacy-boss drop record (`legacyBossDrops`): a monster id and ten
/// three-entry drop lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LegacyBossDrops {
    pub monster_id: u16,
    pub lists: [[BossDrop; 3]; 10],
}

/// One legacy-boss name record (`legacyBossData`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LegacyBossEntry {
    /// Boss number (1 to 13; the first halfword's low byte in the file).
    pub boss_id: u8,
    /// v1 monster id (for example 500 for Dragonlord).
    pub monster_id: u16,
    /// The three alternate-form monster ids (v1, 2A, 3A).
    pub alternates: [u16; 3],
    pub boss_name: Vec<u8>,
    pub map_name: Vec<u8>,
}

/// The parsed `tdata_<lg>.pac` tables.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrottoTables {
    boss_ranges: Vec<BossRange>,
    boss_weights: Vec<BossWeight>,
    environs: Vec<EnvironEntry>,
    prefix_ranges: Vec<PrefixRange>,
    prefix_names: Vec<NamedEntry>,
    floor_ranges: Vec<FloorRange>,
    unknown: Vec<UnknownEntry>,
    monster_rank_ranges: Vec<MonsterRankRange>,
    map_locations: Vec<MapLocation>,
    chest_rank_ranges: Vec<ChestRankRange>,
    locale_ranges: Vec<LocaleRange>,
    locale_names: Vec<LocaleEntry>,
    suffix_ranges: Vec<SuffixRange>,
    suffix_names: Vec<NamedEntry>,
    grotto_boss_drops: Vec<GrottoBossDrops>,
    legacy_boss_drops: Vec<LegacyBossDrops>,
    legacy_bosses: Vec<LegacyBossEntry>,
}

impl GrottoTables {
    /// Parses one `tdata_<lg>.pac` blob.
    ///
    /// # Errors
    /// [`Error::Malformed`] when the header, an offset, a count, a string length or a
    /// region's exact length does not fit.
    pub fn parse(data: &[u8]) -> Result<Self> {
        let header = 4 + 4 * OFFSET_COUNT;
        if data.len() < header {
            return Err(Error::Malformed("grotto table header truncated"));
        }
        let count = read_u32(data, 0)? as usize;
        if count != OFFSET_COUNT {
            return Err(Error::Malformed("grotto table offset count is not 17"));
        }
        let mut offsets = [0usize; OFFSET_COUNT];
        for (index, slot) in offsets.iter_mut().enumerate() {
            let value = read_u32(data, 4 + 4 * index)? as usize;
            if value < header || value > data.len() {
                return Err(Error::Malformed("grotto table offset out of range"));
            }
            *slot = value;
        }
        for pair in offsets.windows(2) {
            if pair[1] < pair[0] {
                return Err(Error::Malformed("grotto table offsets not sorted"));
            }
        }
        let region = |index: usize| -> &[u8] {
            let start = offsets[index];
            let end = offsets.get(index + 1).copied().unwrap_or(data.len());
            &data[start..end]
        };

        let boss_ranges = parse_boss_ranges(region(0))?;
        let boss_weights = parse_boss_weights(region(1))?;
        let environs = parse_environs(region(2))?;
        let prefix_ranges = parse_prefix_ranges(region(3))?;
        let prefix_names = parse_named_entries(region(4))?;
        let floor_ranges = parse_floor_ranges(region(5))?;
        let unknown = parse_unknown(region(6))?;
        let monster_rank_ranges = parse_monster_rank_ranges(region(7))?;
        let map_locations = parse_map_locations(region(8))?;
        let chest_rank_ranges = parse_chest_rank_ranges(region(9))?;
        let locale_ranges = parse_locale_ranges(region(10))?;
        let locale_names = parse_locale_entries(region(11))?;
        let suffix_ranges = parse_suffix_ranges(region(12))?;
        let suffix_names = parse_named_entries(region(13))?;
        let grotto_boss_drops = parse_grotto_boss_drops(region(14))?;
        let legacy_boss_drops = parse_legacy_boss_drops(region(15))?;
        let legacy_bosses = parse_legacy_bosses(region(16))?;

        Ok(Self {
            boss_ranges,
            boss_weights,
            environs,
            prefix_ranges,
            prefix_names,
            floor_ranges,
            unknown,
            monster_rank_ranges,
            map_locations,
            chest_rank_ranges,
            locale_ranges,
            locale_names,
            suffix_ranges,
            suffix_names,
            grotto_boss_drops,
            legacy_boss_drops,
            legacy_bosses,
        })
    }

    pub fn boss_ranges(&self) -> &[BossRange] {
        &self.boss_ranges
    }

    pub fn boss_weights(&self) -> &[BossWeight] {
        &self.boss_weights
    }

    pub fn environs(&self) -> &[EnvironEntry] {
        &self.environs
    }

    pub fn prefix_ranges(&self) -> &[PrefixRange] {
        &self.prefix_ranges
    }

    pub fn prefix_names(&self) -> &[NamedEntry] {
        &self.prefix_names
    }

    pub fn floor_ranges(&self) -> &[FloorRange] {
        &self.floor_ranges
    }

    pub fn unknown(&self) -> &[UnknownEntry] {
        &self.unknown
    }

    pub fn monster_rank_ranges(&self) -> &[MonsterRankRange] {
        &self.monster_rank_ranges
    }

    pub fn map_locations(&self) -> &[MapLocation] {
        &self.map_locations
    }

    /// Location entry numbered `location` (1-based, as the save stores it).
    pub fn map_location(&self, location: u8) -> Option<&MapLocation> {
        self.map_locations
            .get(usize::from(location).checked_sub(1)?)
    }

    pub fn chest_rank_ranges(&self) -> &[ChestRankRange] {
        &self.chest_rank_ranges
    }

    pub fn locale_ranges(&self) -> &[LocaleRange] {
        &self.locale_ranges
    }

    pub fn locale_names(&self) -> &[LocaleEntry] {
        &self.locale_names
    }

    pub fn suffix_ranges(&self) -> &[SuffixRange] {
        &self.suffix_ranges
    }

    pub fn suffix_names(&self) -> &[NamedEntry] {
        &self.suffix_names
    }

    pub fn grotto_boss_drops(&self) -> &[GrottoBossDrops] {
        &self.grotto_boss_drops
    }

    /// The first regular-boss drop record whose monster id matches.
    pub fn grotto_boss_drops_for(&self, monster_id: u16) -> Option<&GrottoBossDrops> {
        self.grotto_boss_drops
            .iter()
            .find(|entry| entry.monster_id == monster_id)
    }

    pub fn legacy_boss_drops(&self) -> &[LegacyBossDrops] {
        &self.legacy_boss_drops
    }

    /// The first legacy-boss drop record whose monster id matches.
    pub fn legacy_boss_drops_for(&self, monster_id: u16) -> Option<&LegacyBossDrops> {
        self.legacy_boss_drops
            .iter()
            .find(|entry| entry.monster_id == monster_id)
    }

    pub fn legacy_bosses(&self) -> &[LegacyBossEntry] {
        &self.legacy_bosses
    }

    /// The first legacy-boss record whose boss number matches.
    pub fn legacy_boss(&self, boss_id: u8) -> Option<&LegacyBossEntry> {
        self.legacy_bosses
            .iter()
            .find(|entry| entry.boss_id == boss_id)
    }
}

fn read_u32(data: &[u8], offset: usize) -> Result<u32> {
    let bytes = data
        .get(offset..offset + 4)
        .ok_or(Error::Malformed("grotto table word truncated"))?;
    Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

struct Cursor<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn remaining(&self) -> usize {
        self.data.len() - self.pos
    }

    fn take(&mut self, len: usize) -> Result<&'a [u8]> {
        let end = self
            .pos
            .checked_add(len)
            .filter(|&end| end <= self.data.len())
            .ok_or(Error::Malformed("grotto table entry truncated"))?;
        let bytes = &self.data[self.pos..end];
        self.pos = end;
        Ok(bytes)
    }

    fn u8(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }

    fn u16(&mut self) -> Result<u16> {
        let bytes = self.take(2)?;
        Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
    }

    fn i32(&mut self) -> Result<i32> {
        let bytes = self.take(4)?;
        Ok(i32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    fn finish(self) -> Result<()> {
        if self.pos == self.data.len() {
            Ok(())
        } else {
            Err(Error::Malformed("grotto table region has trailing bytes"))
        }
    }
}

fn read_count<'a>(region: &'a [u8], min_entry: usize) -> Result<(Cursor<'a>, usize)> {
    let mut cursor = Cursor::new(region);
    let count = usize::from(cursor.u16()?);
    if count
        .checked_mul(min_entry)
        .is_none_or(|needed| needed > cursor.remaining())
    {
        return Err(Error::Malformed("grotto table count exceeds its region"));
    }
    Ok((cursor, count))
}

fn parse_boss_ranges(region: &[u8]) -> Result<Vec<BossRange>> {
    let (mut cursor, count) = read_count(region, 4)?;
    let mut rows = Vec::with_capacity(count);
    for _ in 0..count {
        rows.push(BossRange {
            min_quality: cursor.u8()?,
            max_quality: cursor.u8()?,
            min_boss: cursor.u8()?,
            max_boss: cursor.u8()?,
        });
    }
    cursor.finish()?;
    Ok(rows)
}

fn parse_boss_weights(region: &[u8]) -> Result<Vec<BossWeight>> {
    let (mut cursor, count) = read_count(region, 4)?;
    let mut rows = Vec::with_capacity(count);
    for _ in 0..count {
        rows.push(BossWeight {
            boss_number: cursor.u8()?,
            monster_id: cursor.u16()?,
            weight: cursor.u8()?,
        });
    }
    cursor.finish()?;
    Ok(rows)
}

fn parse_environs(region: &[u8]) -> Result<Vec<EnvironEntry>> {
    let (mut cursor, count) = read_count(region, 2)?;
    let mut rows = Vec::with_capacity(count);
    for _ in 0..count {
        rows.push(EnvironEntry {
            environ: cursor.u8()?,
            chance: cursor.u8()?,
        });
    }
    cursor.finish()?;
    Ok(rows)
}

fn parse_prefix_ranges(region: &[u8]) -> Result<Vec<PrefixRange>> {
    let (mut cursor, count) = read_count(region, 4)?;
    let mut rows = Vec::with_capacity(count);
    for _ in 0..count {
        rows.push(PrefixRange {
            min_rank: cursor.u8()?,
            max_rank: cursor.u8()?,
            min_prefix: cursor.u8()?,
            max_prefix: cursor.u8()?,
        });
    }
    cursor.finish()?;
    Ok(rows)
}

fn parse_named_entries(region: &[u8]) -> Result<Vec<NamedEntry>> {
    let (mut cursor, count) = read_count(region, 5)?;
    let mut rows = Vec::with_capacity(count);
    for _ in 0..count {
        let index = cursor.u8()?;
        let unknown = cursor.u16()?;
        let len = usize::from(cursor.u16()?);
        let name = cursor.take(len)?.to_vec();
        rows.push(NamedEntry {
            index,
            unknown,
            name,
        });
    }
    cursor.finish()?;
    Ok(rows)
}

fn parse_floor_ranges(region: &[u8]) -> Result<Vec<FloorRange>> {
    let (mut cursor, count) = read_count(region, 4)?;
    let mut rows = Vec::with_capacity(count);
    for _ in 0..count {
        rows.push(FloorRange {
            min_quality: cursor.u8()?,
            max_quality: cursor.u8()?,
            min_floors: cursor.u8()?,
            max_floors: cursor.u8()?,
        });
    }
    cursor.finish()?;
    Ok(rows)
}

fn parse_unknown(region: &[u8]) -> Result<Vec<UnknownEntry>> {
    let (mut cursor, count) = read_count(region, 3)?;
    let mut rows = Vec::with_capacity(count);
    for _ in 0..count {
        rows.push(UnknownEntry {
            index: cursor.u8()?,
            value: cursor.u8()?,
            chance: cursor.u8()?,
        });
    }
    cursor.finish()?;
    Ok(rows)
}

fn parse_monster_rank_ranges(region: &[u8]) -> Result<Vec<MonsterRankRange>> {
    let (mut cursor, count) = read_count(region, 4)?;
    let mut rows = Vec::with_capacity(count);
    for _ in 0..count {
        rows.push(MonsterRankRange {
            min_quality: cursor.u8()?,
            max_quality: cursor.u8()?,
            min_rank: cursor.u8()?,
            max_rank: cursor.u8()?,
        });
    }
    cursor.finish()?;
    Ok(rows)
}

fn parse_map_locations(region: &[u8]) -> Result<Vec<MapLocation>> {
    let (mut cursor, count) = read_count(region, 20)?;
    let mut rows = Vec::with_capacity(count);
    for _ in 0..count {
        let unused = cursor.u16()?;
        let len = usize::from(cursor.u16()?);
        let image_name = cursor.take(len)?.to_vec();
        let zone_id = cursor.i32()?;
        let x = cursor.i32()?;
        let y = cursor.i32()?;
        let z = cursor.i32()?;
        rows.push(MapLocation {
            unused,
            image_name,
            zone_id,
            x,
            y,
            z,
        });
    }
    cursor.finish()?;
    Ok(rows)
}

fn parse_chest_rank_ranges(region: &[u8]) -> Result<Vec<ChestRankRange>> {
    let (mut cursor, count) = read_count(region, 3)?;
    let mut rows = Vec::with_capacity(count);
    for _ in 0..count {
        rows.push(ChestRankRange {
            monster_rank: cursor.u8()?,
            min_rank: cursor.u8()?,
            max_rank: cursor.u8()?,
        });
    }
    cursor.finish()?;
    Ok(rows)
}

fn parse_locale_ranges(region: &[u8]) -> Result<Vec<LocaleRange>> {
    let (mut cursor, count) = read_count(region, 4)?;
    let mut rows = Vec::with_capacity(count);
    for _ in 0..count {
        rows.push(LocaleRange {
            min_floors: cursor.u8()?,
            max_floors: cursor.u8()?,
            min_locale: cursor.u8()?,
            max_locale: cursor.u8()?,
        });
    }
    cursor.finish()?;
    Ok(rows)
}

fn parse_locale_entries(region: &[u8]) -> Result<Vec<LocaleEntry>> {
    let (mut cursor, count) = read_count(region, 21)?;
    let mut rows = Vec::with_capacity(count);
    for _ in 0..count {
        let index = cursor.u8()?;
        let mut names: [Vec<u8>; 5] = std::array::from_fn(|_| Vec::new());
        for slot in &mut names {
            let _unknown = cursor.u16()?;
            let len = usize::from(cursor.u16()?);
            *slot = cursor.take(len)?.to_vec();
        }
        rows.push(LocaleEntry { index, names });
    }
    cursor.finish()?;
    Ok(rows)
}

fn parse_suffix_ranges(region: &[u8]) -> Result<Vec<SuffixRange>> {
    let (mut cursor, count) = read_count(region, 4)?;
    let mut rows = Vec::with_capacity(count);
    for _ in 0..count {
        rows.push(SuffixRange {
            min_boss: cursor.u8()?,
            max_boss: cursor.u8()?,
            min_suffix: cursor.u8()?,
            max_suffix: cursor.u8()?,
        });
    }
    cursor.finish()?;
    Ok(rows)
}

fn parse_grotto_boss_drops(region: &[u8]) -> Result<Vec<GrottoBossDrops>> {
    if !region.len().is_multiple_of(12) {
        return Err(Error::Malformed(
            "grotto boss drop region is not a multiple of 12 bytes",
        ));
    }
    let mut cursor = Cursor::new(region);
    let mut rows = Vec::with_capacity(region.len() / 12);
    while cursor.remaining() > 0 {
        let boss_index = cursor.u8()?;
        let monster_id = cursor.u16()?;
        let mut drops = [BossDrop::default(); 3];
        for drop in &mut drops {
            drop.item = cursor.u16()?;
            drop.rate = cursor.u8()?;
        }
        rows.push(GrottoBossDrops {
            boss_index,
            monster_id,
            drops,
        });
    }
    cursor.finish()?;
    Ok(rows)
}

fn parse_legacy_boss_drops(region: &[u8]) -> Result<Vec<LegacyBossDrops>> {
    if !region.len().is_multiple_of(92) {
        return Err(Error::Malformed(
            "legacy boss drop region is not a multiple of 92 bytes",
        ));
    }
    let mut cursor = Cursor::new(region);
    let mut rows = Vec::with_capacity(region.len() / 92);
    while cursor.remaining() > 0 {
        let monster_id = cursor.u16()?;
        let mut lists = [[BossDrop::default(); 3]; 10];
        for list in &mut lists {
            for drop in list {
                drop.item = cursor.u16()?;
                drop.rate = cursor.u8()?;
            }
        }
        rows.push(LegacyBossDrops { monster_id, lists });
    }
    cursor.finish()?;
    Ok(rows)
}

fn parse_legacy_bosses(region: &[u8]) -> Result<Vec<LegacyBossEntry>> {
    let (mut cursor, count) = read_count(region, 18)?;
    let mut rows = Vec::with_capacity(count);
    for _ in 0..count {
        let raw_id = cursor.u16()?;
        let boss_id = raw_id as u8;
        let monster_id = cursor.u16()?;
        let alternates = [cursor.u16()?, cursor.u16()?, cursor.u16()?];
        let _unknown = cursor.u16()?;
        let len = usize::from(cursor.u16()?);
        let boss_name = cursor.take(len)?.to_vec();
        let _unknown_map = cursor.u16()?;
        let map_len = usize::from(cursor.u16()?);
        let map_name = cursor.take(map_len)?.to_vec();
        rows.push(LegacyBossEntry {
            boss_id,
            monster_id,
            alternates,
            boss_name,
            map_name,
        });
    }
    cursor.finish()?;
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u16b(v: u16) -> [u8; 2] {
        v.to_le_bytes()
    }

    fn u32b(v: u32) -> [u8; 4] {
        v.to_le_bytes()
    }

    /// Builds a complete 17-region blob from the raw regions and returns it.
    fn blob(regions: [&[u8]; OFFSET_COUNT]) -> Vec<u8> {
        let header = 4 + 4 * OFFSET_COUNT;
        let mut offsets = Vec::with_capacity(OFFSET_COUNT);
        let mut body = Vec::new();
        for region in regions {
            offsets.push((header + body.len()) as u32);
            body.extend_from_slice(region);
        }
        let mut out = u32b(OFFSET_COUNT as u32).to_vec();
        for offset in offsets {
            out.extend_from_slice(&u32b(offset));
        }
        out.extend_from_slice(&body);
        out
    }

    fn synthetic_regions() -> [Vec<u8>; OFFSET_COUNT] {
        let mut named = Vec::new();
        named.extend(u16b(1));
        named.push(7);
        named.extend(u16b(8));
        named.extend(u16b(3));
        named.extend_from_slice(b"Red");
        let mut locale = Vec::new();
        locale.extend(u16b(1));
        locale.push(4);
        for env in 0..5 {
            locale.extend(u16b(8));
            locale.extend(u16b(1));
            locale.push(b'a' + env);
        }
        let mut locations = Vec::new();
        locations.extend(u16b(1));
        locations.extend(u16b(9));
        locations.extend(u16b(3));
        locations.extend_from_slice(b"m01");
        locations.extend(u32b(42));
        locations.extend(u32b(1));
        locations.extend(u32b(2));
        locations.extend(u32b(3));
        let mut drops = Vec::new();
        drops.push(2);
        drops.extend(u16b(216));
        for (item, rate) in [(1000, 100), (20310, 10), (15282, 2)] {
            drops.extend(u16b(item));
            drops.push(rate);
        }
        let mut legacy = Vec::new();
        legacy.extend(u16b(500));
        for _ in 0..10 {
            for (item, rate) in [(1000, 100), (20310, 10), (15282, 2)] {
                legacy.extend(u16b(item));
                legacy.push(rate);
            }
        }
        let mut bosses = Vec::new();
        bosses.extend(u16b(1));
        bosses.extend(u16b(1));
        bosses.extend(u16b(500));
        for id in [500, 600, 601] {
            bosses.extend(u16b(id));
        }
        bosses.extend(u16b(8));
        bosses.extend(u16b(4));
        bosses.extend_from_slice(b"Boss");
        bosses.extend(u16b(8));
        bosses.extend(u16b(5));
        bosses.extend_from_slice(b"Map X");

        [
            {
                let mut v = Vec::new();
                v.extend(u16b(1));
                v.extend([2, 60, 1, 3]);
                v
            },
            {
                let mut v = Vec::new();
                v.extend(u16b(1));
                v.push(1);
                v.extend(u16b(216));
                v.push(100);
                v
            },
            {
                let mut v = Vec::new();
                v.extend(u16b(2));
                v.extend([1, 30, 2, 70]);
                v
            },
            {
                let mut v = Vec::new();
                v.extend(u16b(1));
                v.extend([1, 2, 1, 5]);
                v
            },
            named,
            {
                let mut v = Vec::new();
                v.extend(u16b(1));
                v.extend([2, 55, 2, 4]);
                v
            },
            {
                let mut v = Vec::new();
                v.extend(u16b(12));
                for index in 1..=12u8 {
                    v.extend([index, index % 4 + 1, 0]);
                }
                v
            },
            {
                let mut v = Vec::new();
                v.extend(u16b(1));
                v.extend([2, 55, 1, 3]);
                v
            },
            locations,
            {
                let mut v = Vec::new();
                v.extend(u16b(1));
                v.extend([1, 1, 2]);
                v
            },
            {
                let mut v = Vec::new();
                v.extend(u16b(1));
                v.extend([2, 3, 1, 2]);
                v
            },
            locale,
            {
                let mut v = Vec::new();
                v.extend(u16b(1));
                v.extend([1, 3, 1, 6]);
                v
            },
            {
                let mut v = Vec::new();
                v.extend(u16b(1));
                v.push(1);
                v.extend(u16b(8));
                v.extend(u16b(3));
                v.extend_from_slice(b"End");
                v
            },
            drops,
            legacy,
            bosses,
        ]
    }

    #[test]
    fn parses_a_complete_synthetic_blob() {
        let regions = synthetic_regions();
        let regions_refs: [&[u8]; OFFSET_COUNT] = std::array::from_fn(|i| regions[i].as_slice());
        let tables = GrottoTables::parse(&blob(regions_refs)).unwrap();
        assert_eq!(tables.boss_ranges().len(), 1);
        assert_eq!(tables.boss_ranges()[0].max_quality, 60);
        assert_eq!(tables.boss_weights()[0].monster_id, 216);
        assert_eq!(tables.environs().len(), 2);
        assert_eq!(tables.prefix_names()[0].name, b"Red");
        assert_eq!(tables.unknown().len(), 12);
        assert_eq!(tables.map_location(1).unwrap().image_name, b"m01");
        assert_eq!(tables.map_location(1).unwrap().zone_id, 42);
        assert!(tables.map_location(0).is_none());
        assert!(tables.map_location(2).is_none());
        assert_eq!(tables.locale_names()[0].names[4], b"e");
        assert_eq!(tables.suffix_names()[0].name, b"End");
        assert_eq!(tables.grotto_boss_drops_for(216).unwrap().drops[2].rate, 2);
        assert_eq!(
            tables.legacy_boss_drops_for(500).unwrap().lists[9][1].item,
            20310
        );
        assert_eq!(tables.legacy_boss(1).unwrap().monster_id, 500);
        assert_eq!(tables.legacy_boss(1).unwrap().map_name, b"Map X");
    }

    #[test]
    fn rejects_a_truncated_or_malformed_blob() {
        let regions = synthetic_regions();
        let regions_refs: [&[u8]; OFFSET_COUNT] = std::array::from_fn(|i| regions[i].as_slice());
        let good = blob(regions_refs);
        assert!(GrottoTables::parse(&good[..good.len() - 1]).is_err());
        assert!(GrottoTables::parse(&[]).is_err());

        let mut wrong_count = good.clone();
        wrong_count[..4].copy_from_slice(&u32b(16));
        assert!(GrottoTables::parse(&wrong_count).is_err());

        let mut bad_offset = good.clone();
        bad_offset[4..8].copy_from_slice(&u32b(10));
        assert!(GrottoTables::parse(&bad_offset).is_err());

        let mut trailing = good;
        trailing.push(0);
        assert!(GrottoTables::parse(&trailing).is_err());
    }
}
