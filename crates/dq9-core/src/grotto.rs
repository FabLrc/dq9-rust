//! Grotto treasure maps: the deterministic map metadata, boss drops and floor chests
//! (`docs/re/grotto.md`, the decompilation's `src/Grotto/Main/`).
//!
//! Everything here is explicit and deterministic: the caller hands over the parsed
//! [`GrottoTables`] (`tdata_<lg>.pac`), the map seed, the final quality and, for chest
//! contents, the `randTD.bin` table and the chest timer second. Floor layouts use the C
//! library generator seeded with `seed + floor`, exactly like the game; no I/O.
//!
//! port: 0x0208fff8, 0x02090028, 0x020a4628, 0x020a4748, 0x020a4834, 0x020a496c,
//! 0x020a4aa4, 0x020a4d18, 0x020a4e18, 0x020a4f50, 0x020a5088

pub mod floor;

pub use floor::{
    FloorMap, TILE_BOUNDARY_VOID, TILE_CHEST, TILE_CORRIDOR, TILE_FLOOR, TILE_JOIN,
    TILE_STAIRS_DOWN, TILE_STAIRS_UP, TILE_VOID, TilePoint, floor_dimensions, generate_floor,
};

use dq9_formats::facility::treasure::{RandomRow, RandomTreasure};
use dq9_formats::grotto::{
    BossDrop, ChestRankRange, EnvironEntry, FloorRange, GrottoTables, MonsterRankRange,
    PrefixRange, SuffixRange, UnknownEntry,
};

use crate::battle::CRand;
use crate::encounter::pick::rand_below;

/// Most chests one floor can hold: `RoutineK` draws `RandRange(1, 3)`.
pub const MAX_FLOOR_CHESTS: usize = 3;

/// One generated regular treasure map (`DetailedTreasureMapData::RegularMapData`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RegularMap {
    /// Map seed (`SeedOrMinTurns` of the metadata, 0 to 32767 on a dug map).
    pub seed: u16,
    /// Final quality (`QualityOrLegacyBossID`, 2 to 248 on a dug map).
    pub quality: u8,
    /// `unknown_4f_`: an index into `unknown_18`, 0 on the retail table.
    pub unknown_4f: u8,
    /// `environ_`: 1 caves, 2 ruins, 3 ice, 4 water, 5 fire.
    pub environ: u8,
    /// Number of floors, 2 to 16.
    pub floor_count: u8,
    /// Starting monster rank (`startingMonsterRank_`, 1 to 9 on the retail table).
    pub starting_monster_rank: u8,
    /// Boss number, 1 to 12.
    pub boss_id: u8,
    /// Boss monster number.
    pub boss_monster_id: u16,
    /// The twelve chest-rank draws the generator performs but the floors do not use.
    pub unused_chest_ranks: [u8; 12],
    /// Prefix index (`prefix_`, 1 to 16).
    pub prefix: u8,
    /// Suffix index (`suffix_`, 1 to 16).
    pub suffix: u8,
    /// Locale-rank index (`localeRank_`, 1 to 8).
    pub locale_rank: u8,
    /// Map level (`level_`, 1 to 99).
    pub level: u8,
    /// `unknown_66_`: always 1 when `unknown_18` defines the default.
    pub unknown_66: u8,
}

impl RegularMap {
    /// Generates the regular-map metadata for `seed` and final `quality`
    /// (`RegularMapData::Populate`, `0x020a3fe8`), including the C library generator state
    /// sequence of `GenerateUnknownData` through `GenerateLocaleRank` and the level draw.
    pub fn generate(tables: &GrottoTables, seed: u16, quality: u8) -> Self {
        let mut rng = CRand::new(u32::from(seed));
        let mut map = Self {
            seed,
            quality,
            unknown_4f: 0,
            environ: 0,
            floor_count: 0,
            starting_monster_rank: 0,
            boss_id: 0,
            boss_monster_id: 0,
            unused_chest_ranks: [0; 12],
            prefix: 0,
            suffix: 0,
            locale_rank: 0,
            level: 1,
            unknown_66: 1,
        };
        generate_unknown_data(&mut rng, tables.unknown(), &mut map);
        generate_environ(&mut rng, tables.environs(), &mut map);
        generate_floor_count(&mut rng, tables.floor_ranges(), &mut map);
        generate_monster_rank(&mut rng, tables.monster_rank_ranges(), &mut map);
        generate_boss(&mut rng, tables, &mut map);
        generate_unused_chest_ranks(&mut rng, tables.chest_rank_ranges(), &mut map);
        generate_prefix(&mut rng, tables.prefix_ranges(), &mut map);
        generate_suffix(&mut rng, tables.suffix_ranges(), &mut map);
        generate_locale_rank(&mut rng, tables.locale_ranges(), &mut map);

        let draw = (rng.rand() % 11) as i32;
        let sum = i32::from(map.floor_count)
            + i32::from(map.starting_monster_rank)
            + i32::from(map.boss_id);
        let unclamped = (sum - 4) * 3 + draw - 5;
        map.level = if unclamped < 1 {
            1
        } else if unclamped < 100 {
            unclamped as u8
        } else {
            99
        };
        map
    }

    /// The floor's monster rank (`GetFloorMonsterRank`, `0x0208fff8`): the starting rank
    /// plus one per four floors, `floor` 1-based.
    pub fn floor_monster_rank(&self, floor: u8) -> u8 {
        floor_monster_rank(self.starting_monster_rank, floor)
    }

    /// The floor map's dimensions from the seed and 1-based floor number.
    pub fn floor_dimensions(&self, floor: u8) -> (u8, u8) {
        floor_dimensions(self.seed, floor)
    }

    /// Generates the floor layout for its seed, 1-based floor number and computed dimensions.
    pub fn generate_floor(&self, floor: u8) -> Option<FloorMap> {
        let (width, height) = self.floor_dimensions(floor);
        generate_floor(self.seed, floor, width, height)
    }

    /// The chest ranks of one floor (`RandomizeChestRank`, `0x02090028`), in chest order.
    ///
    /// The game creates the chest models first, consuming two `rand()` draws per chest
    /// (`ChooseTileFeaturePosition` and `ChooseTileFeatureOrientation`), then draws each
    /// chest's rank with the same generator seeded with `seed + floor`.
    pub fn floor_chest_ranks(&self, floor: u8, chest_count: u8) -> Vec<u8> {
        floor_chest_ranks(self.seed, floor, self.starting_monster_rank, chest_count)
    }

    /// The chest contents for `ranks` and the chest timer second.
    pub fn floor_chest_items(
        &self,
        floor: u8,
        timer: i32,
        ranks: &[u8],
        table: &RandomTreasure,
    ) -> Vec<Option<RandomRow>> {
        floor_chest_items(self.seed, floor, timer, ranks, table)
    }

    /// The regular-boss drop list (`LoadTreasures`, `0x020a5b2c`): item ids and drop rates
    /// from `grottoBossDrops`, zero when the monster has no record.
    pub fn boss_drops(&self, tables: &GrottoTables) -> Treasures {
        match tables.grotto_boss_drops_for(self.boss_monster_id) {
            Some(entry) => Treasures { drops: entry.drops },
            None => Treasures::default(),
        }
    }
}

/// Three boss drops: the item id and percentage of each slot, zero when absent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Treasures {
    pub drops: [BossDrop; 3],
}

impl Treasures {
    /// A legacy boss's drop list (`LoadTreasures`, `0x020a5b2c`): `drop_list_index` is the
    /// 1-based list of the stats record (1 to 10), as loaded from the boss's archive.
    pub fn legacy(tables: &GrottoTables, monster_id: u16, drop_list_index: u8) -> Self {
        let Some(index) = usize::from(drop_list_index).checked_sub(1) else {
            return Self::default();
        };
        let Some(entry) = tables.legacy_boss_drops_for(monster_id) else {
            return Self::default();
        };
        match entry.lists.get(index) {
            Some(drops) => Self { drops: *drops },
            None => Self::default(),
        }
    }
}

/// One generated legacy-boss map (`DetailedTreasureMapData::LegacyBossMapData`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LegacyMap {
    /// Boss number, 1 to 13.
    pub boss_id: u8,
    /// v1 monster id, 0 when no `legacyBossData` record matches.
    pub boss_monster_id: u16,
    /// The three alternate-form monster ids.
    pub alternate_version_ids: [u16; 3],
    /// Boss level, 1 to 99.
    pub level: u8,
    /// Minimum turns to clear (`minTurns_`), 0 until cleared.
    pub min_turns: u16,
    pub boss_name: Vec<u8>,
    pub map_name: Vec<u8>,
}

impl LegacyMap {
    /// Looks up a legacy boss (`LegacyBossMapData::Populate`, `0x020a426c`). The boss stats
    /// and level-up moves live in the boss's archive and are not loaded here; the caller
    /// gets the level and minimum turns it passed in, and zero monster/name fields when the
    /// boss number is absent.
    pub fn generate(tables: &GrottoTables, boss_id: u8, level: u8, min_turns: u16) -> Self {
        let mut map = Self {
            boss_id,
            ..Self::default()
        };
        if let Some(entry) = tables.legacy_boss(boss_id) {
            map.boss_monster_id = entry.monster_id;
            map.alternate_version_ids = entry.alternates;
            map.level = level;
            map.min_turns = min_turns;
            map.boss_name = entry.boss_name.clone();
            map.map_name = entry.map_name.clone();
        }
        map
    }
}

/// `GetFloorMonsterRank` (`0x0208fff8`): the starting rank plus `(floor - 1) / 4`.
pub fn floor_monster_rank(starting_monster_rank: u8, floor: u8) -> u8 {
    let floor = floor.max(1);
    starting_monster_rank.saturating_add((floor - 1) / 4)
}

/// `ActiveGrottoClass::RandomizeChestRank` (`0x02090028`): the chest rank for a floor's
/// monster rank (`1` to `12`), one `rand_below` draw.
pub fn randomize_chest_rank(rng: &mut CRand, monster_rank: u8) -> u8 {
    let range = |rng: &mut CRand, min: i32, max: i32| -> u8 {
        let span = max - min + 1;
        (min + rand_below(rng, span)) as u8
    };
    match monster_rank {
        1 => range(rng, 1, 2),
        2 => range(rng, 1, 2),
        3 => range(rng, 1, 3),
        4 => range(rng, 1, 4),
        5 => range(rng, 2, 5),
        6 => range(rng, 2, 6),
        7 => range(rng, 3, 7),
        8 => range(rng, 3, 8),
        9 => range(rng, 4, 9),
        10 => range(rng, 5, 9),
        11 => range(rng, 1, 10),
        12 => range(rng, 4, 10),
        _ => 0,
    }
}

/// The chest ranks of a floor, in the order the floor's chests were placed.
///
/// `seed`, `floor` (1-based) and `starting_monster_rank` are the map's; `chest_count` is
/// `FloorMap::chest_count`. The two model draws per chest happen before the rank draws.
pub fn floor_chest_ranks(
    seed: u16,
    floor: u8,
    starting_monster_rank: u8,
    chest_count: u8,
) -> Vec<u8> {
    if chest_count == 0 {
        return Vec::new();
    }
    let mut rng = CRand::new(u32::from(seed) + u32::from(floor));
    for _ in 0..chest_count {
        rng.rand();
        rng.rand();
    }
    let rank = floor_monster_rank(starting_monster_rank, floor);
    (0..chest_count)
        .map(|_| randomize_chest_rank(&mut rng, rank))
        .collect()
}

/// The contents of a floor's chests, in chest order, for the chest timer `timer` (whole
/// seconds from `func_020105a8`, added to the seed and floor in `srand`).
///
/// The draw is `rand_below(100)` against the rank's rows of `randTD.bin` in file order, at
/// most 32 rows (`LootDistribution::Sample`); a rank with no rows draws nothing. `None` is
/// nothing (past the rank's cumulative weights).
pub fn floor_chest_items(
    seed: u16,
    floor: u8,
    timer: i32,
    ranks: &[u8],
    table: &RandomTreasure,
) -> Vec<Option<RandomRow>> {
    let seed_value = timer
        .wrapping_add(i32::from(seed))
        .wrapping_add(i32::from(floor)) as u32;
    let mut rng = CRand::new(seed_value);
    let mut items = Vec::with_capacity(ranks.len());
    for &rank in ranks {
        let mut rows = table.rank(rank).take(32).peekable();
        if rows.peek().is_none() {
            items.push(None);
            continue;
        }
        let roll = rand_below(&mut rng, 100) as u16;
        let mut total = 0u16;
        let mut outcome = None;
        for row in rows {
            total += u16::from(row.weight);
            if roll < total {
                outcome = Some(*row);
                break;
            }
        }
        items.push(outcome);
    }
    items
}

fn rand_at_range_modular(rng: &mut CRand, min: u32, max: u32) -> u32 {
    let draw = rng.rand();
    let span = max.wrapping_sub(min).wrapping_add(1);
    if span == 0 {
        return min;
    }
    min.wrapping_add(draw % span)
}

fn generate_unknown_data(rng: &mut CRand, rows: &[UnknownEntry], map: &mut RegularMap) {
    map.unknown_66 = 1;
    map.unknown_4f = 0;
    for row in rows {
        if (rng.rand() % 100) < u32::from(row.chance) {
            map.unknown_66 = row.value;
            map.unknown_4f = row.index;
            return;
        }
    }
}

fn generate_environ(rng: &mut CRand, rows: &[EnvironEntry], map: &mut RegularMap) {
    let rng_value = (rng.rand() % 100) as u16;
    let mut percentile: u16 = 0;
    for row in rows {
        let sum = percentile + u16::from(row.chance);
        if rng_value < sum {
            map.environ = row.environ;
            return;
        }
        percentile = sum & 0xff;
    }
}

fn generate_floor_count(rng: &mut CRand, rows: &[FloorRange], map: &mut RegularMap) {
    for row in rows {
        if row.min_quality <= map.quality && map.quality <= row.max_quality {
            map.floor_count =
                rand_at_range_modular(rng, u32::from(row.min_floors), u32::from(row.max_floors))
                    as u8;
            return;
        }
    }
}

fn generate_monster_rank(rng: &mut CRand, rows: &[MonsterRankRange], map: &mut RegularMap) {
    for row in rows {
        if row.min_quality <= map.quality && map.quality <= row.max_quality {
            map.starting_monster_rank =
                rand_at_range_modular(rng, u32::from(row.min_rank), u32::from(row.max_rank)) as u8;
            return;
        }
    }
}

fn generate_boss(rng: &mut CRand, tables: &GrottoTables, map: &mut RegularMap) {
    for row in tables.boss_ranges() {
        if row.min_quality > map.quality || map.quality > row.max_quality {
            continue;
        }
        let weights = tables.boss_weights();
        let mut total = 0u32;
        for boss in u32::from(row.min_boss)..=u32::from(row.max_boss) {
            let Some(index) = boss.checked_sub(1).map(|value| value as usize) else {
                continue;
            };
            if let Some(weight) = weights.get(index) {
                total += u32::from(weight.weight);
            }
        }
        if total == 0 {
            return;
        }
        let draw = rng.rand() % total;
        let mut accumulator = 0u32;
        for boss in u32::from(row.min_boss)..=u32::from(row.max_boss) {
            let Some(index) = boss.checked_sub(1).map(|value| value as usize) else {
                continue;
            };
            if let Some(weight) = weights.get(index) {
                let weight_value = u32::from(weight.weight);
                if draw < accumulator + weight_value {
                    map.boss_id = boss as u8;
                    map.boss_monster_id = weight.monster_id;
                    return;
                }
                accumulator += weight_value;
            }
        }
    }
}

fn generate_unused_chest_ranks(rng: &mut CRand, rows: &[ChestRankRange], map: &mut RegularMap) {
    if rows.len() != 12 {
        return;
    }
    for (index, row) in rows.iter().enumerate() {
        map.unused_chest_ranks[index] =
            rand_at_range_modular(rng, u32::from(row.min_rank), u32::from(row.max_rank)) as u8;
    }
}

fn generate_prefix(rng: &mut CRand, rows: &[PrefixRange], map: &mut RegularMap) {
    for row in rows {
        if row.min_rank <= map.starting_monster_rank && map.starting_monster_rank <= row.max_rank {
            map.prefix =
                rand_at_range_modular(rng, u32::from(row.min_prefix), u32::from(row.max_prefix))
                    as u8;
            return;
        }
    }
}

fn generate_suffix(rng: &mut CRand, rows: &[SuffixRange], map: &mut RegularMap) {
    for row in rows {
        if row.min_boss <= map.boss_id && map.boss_id <= row.max_boss {
            map.suffix =
                rand_at_range_modular(rng, u32::from(row.min_suffix), u32::from(row.max_suffix))
                    as u8;
            return;
        }
    }
}

fn generate_locale_rank(
    rng: &mut CRand,
    rows: &[dq9_formats::grotto::LocaleRange],
    map: &mut RegularMap,
) {
    for row in rows {
        if row.min_floors <= map.floor_count && map.floor_count <= row.max_floors {
            map.locale_rank =
                rand_at_range_modular(rng, u32::from(row.min_locale), u32::from(row.max_locale))
                    as u8;
            return;
        }
    }
}
