# Grottoes and treasure maps

Implementation: `crates/dq9-formats/src/grotto.rs` (the `tdata_<lg>.pac` tables),
`crates/dq9-core/src/grotto.rs` (map metadata, boss drops, chest ranks and contents),
`crates/dq9-core/src/grotto/floor.rs` (the floor layout generator), tests in
`crates/dq9-core/tests/grotto.rs` (synthetic) and `crates/dq9-core/tests/grotto_rom.rs`
(real European ROM). Translation of the decompilation's `src/Grotto/Main/` (Unlicense):
`FloorMap.cpp`, `FloorMapGenerator.cpp`, `DetailedTreasureMapData.cpp`,
`TreasureMapMetadata.cpp` and `ActiveGrottoClass.cpp`. Addresses below are the European
ARM9 ones (`re/functions.txt`); the USA decompilation is shifted as recorded in `AGENTS.md`.

## Data: `data/tmap/tdata.gp2`

The five members `tdata_{en,fr,de,es,it}.pac` (an extension only, not a pack) hold the
localised tables. Every blob starts with a `u32` count of **17** little-endian `u32` offsets
from the start of the file (the header is `4 + 17×4 = 72 = 0x48` bytes), then the regions
in this order (`TreasureMapLanguageDataOffsets`, `GameResources.h`):

| # | region | layout |
|---:|---|---|
| 0 | `bossRangesByQuality` | count `u16`, rows `{minQ, maxQ, minBoss, maxBoss}` |
| 1 | `bossIDsAndWeights` | count `u16`, rows `{bossNumber u8, monsterID u16, weight u8}` |
| 2 | `environs` | count `u16`, rows `{environ u8, chance u8}` |
| 3 | `prefixRangesByMonsterRank` | count `u16`, rows `{minRank, maxRank, minPrefix, maxPrefix}` |
| 4 | `prefixNames` | count `u16`, rows `{index u8, unknown u16, len u16, name[len]}` |
| 5 | `floorRangesByQuality` | count `u16`, rows `{minQ, maxQ, minFloors, maxFloors}` |
| 6 | `unknown_18` | count `u16`, rows `{index, value, chance}` (12 rows on the ROM) |
| 7 | `startingMonsterRanksByQuality` | count `u16`, rows `{minQ, maxQ, minRank, maxRank}` |
| 8 | `mapLocations` | count `u16`, 150 rows `{unused u16, len u16, image[len], zoneID i32, x/y/z i32}` |
| 9 | `seeminglyChestRanksByMonsterRank` | count `u16`, rows `{monsterRank, minRank, maxRank}` |
| 10 | `localeRankRangesByFloorCount` | count `u16`, rows `{minFloors, maxFloors, minLocale, maxLocale}` |
| 11 | `localeNames` | count `u16`, rows `{index u8, 5 × (unknown u16, len u16, name[len])}` |
| 12 | `suffixRangesByBoss` | count `u16`, rows `{minBoss, maxBoss, minSuffix, maxSuffix}` |
| 13 | `suffixNames` | count `u16`, same name layout as 4 |
| 14 | `grottoBossDrops` | flat 12-byte rows `{bossIndex u8, monsterID u16, 3 × (item u16, rate u8)}` |
| 15 | `legacyBossDrops` | flat 92-byte rows `{monsterID u16, 10 lists × 3 × (item u16, rate u8)}` |
| 16 | `legacyBossData` | count `u16`, rows `{bossID u16 low byte, monsterID u16, alts[3] u16, unknown u16, len u16, bossName, unknown u16, len u16, mapName}` |

The EU tables have 9 boss ranges, 12 boss weights, 5 environments, 16 prefixes/suffixes,
9 floor ranges, 8 starting-rank ranges, 150 locations, 12 chest-rank rows, 8 locale ranks,
12 regular drop records, 13 legacy drop records and 13 legacy bosses. Names stay raw bytes:
the game's markup (for example `<1>` for an apostrophe) is data. All five language blobs
parse and agree on every numeric table; only names differ. `GrottoTables::parse` requires
each region to be consumed exactly and returns `Malformed` on any short count, offset,
length or trailing byte.

## Regular map metadata (inputs: seed, final quality)

`RegularMap::generate(tables, seed, quality)` follows
`DetailedTreasureMapData::RegularMapData::Populate` (`0x020a3fe8`) with the C library
generator `srand(seed)` (`CRand`). The draw sequence is exact; every comparison uses `rand()`
(`CRand::rand`, bits 16–30) unless noted:

| step | function | draws |
|---|---|---:|
| 1 | `GenerateUnknownData` (`0x020a4628`) | one `rand()%100` per `unknown_18` row until `< chance`; defaults `unknown_66 = 1`, `unknown_4f = 0` |
| 2 | `GenerateEnviron` (`0x020a4748`) | one `rand()%100`, then walking the cumulative chances (8-bit percentile, summed in 32-bit) |
| 3 | `GenerateFloorCount` (`0x020a4834`) | row by quality; `RandATRangeModular(min,max) = min + rand() % (max−min+1)` (draws even when equal) |
| 4 | `GenerateMonsterRank` (`0x020a496c`) | same range draw on `startingMonsterRanksByQuality` |
| 5 | `GenerateBoss` (`0x020a4aa4`) | row by quality, total weight of `minBoss..=maxBoss`, one `rand()%total`, first cumulative weight; `boss_id` is the loop index and `boss_monster_id` the row's id |
| 6 | `GenerateUnusedChestRanks` (`0x020a4d18`) | only when the table has 12 rows: 12 range draws |
| 7 | `GeneratePrefix` (`0x020a4e18`) | first row containing `startingMonsterRank`, one range draw |
| 8 | `GenerateSuffix` (`0x020a4f50`) | first row containing `boss_id`, one range draw |
| 9 | `GenerateLocaleRank` (`0x020a5088`) | first row containing `floor_count`, one range draw |
| 10 | level | one `rand()%11`; `level = (floorCount + startingMonsterRank + bossID − 4)×3 + (rand()%11) − 5`, clamped 1..99 |

`RegularMap::boss_drops` mirrors `DetailedTreasureMapData::LoadTreasures` (`0x020a5b2c`):
the first `grottoBossDrops` row whose `monsterID` equals `boss_monster_id` gives the three
item ids and rates; a missing row gives zeros. `LoadTreasures` also consumes one `rand()`
when it finds the row, which changes no output here (`Populate` has ended and floor
generation reseeds), so it is not observable.

`GenerateNameBuffers` (`0x020a51c0`) and `GeneratePopupName` (`0x020a54e0`) compose the
localised strings; the tables' names are parsed but the string builder (language part order
from `func_0200fb08`, `Lv.` prefix, markup concatenation) is **not modelled** here.

## Floor layout (inputs: seed, 1-based floor, dimensions)

`floor_dimensions(seed, floor)` (`CalculateAndStoreFloorWidth` `0x0208fee0`,
`CalculateAndStoreFloorHeight` `0x0208ff6c`, `GetMapDimensionFromRange` `0x02090410`):
floors 1–4 use 10–14, 5–8 use 12–15, 9–12 use 14–16, 13–16 use 16; the side is
`min + (seed + floor) % (max − min + 1)` with **no** RNG draw. Width and height are equal.
`generate_floor(seed, floor, width, height)` returns `None` outside 8..=16 and otherwise
translates `CalculateFloorMap` (`0x0208fe78`), `FloorMapGenerator::Calculate`
(`0x02090454`) and `ComputeAdjacencyData` (`0x020926c8`):

1. `srand(seed + floor)`; tile buffer all 1 (`1` void), adjacency all `0xff`; partition
   rectangle 0 is `(1, 1, width−2, height−2)`.
2. `RoutineF` (`0x0209061c`) recursively cuts (`RoutineE` `0x0209077c` vertical,
   `RoutineA` `0x02090884` horizontal, rejecting dimension `< 7`, cutting at
   `left/top + 3 + RandRange(0, size − 7)`, writing tile `3`, up to 15 partitions;
   `RoutineF` draws `RandRange(0,1)` for the cut orientation when neither flag is set and
   for the recursion order after a cut). `RandRange` (`0x02092624`) returns `min` with no
   draw when `min == max`, otherwise `min + rand() % (max−min+1)`; a zero span (the
   width/height-3 branch of `RoutineC`'s `max−1` choice) consumes the draw and returns
   `min`, matching Grotto-Searcher.
3. `RoutineC` (`0x0209097c`) picks a room in each partition (two `RandRange(0,1)` choices,
   one third-range draw each for left/top and right/bottom), writes tile `0` and calls
   `RoutineD` (`0x0209230c`), which places the eight join points (tile `8`) with one draw
   per join coordinate (two for narrow rooms).
4. `ReshapeRoom` (`0x02090b9c`) expands or erodes each room edge tile by tile: one
   `RandRange(0,1)` per edge tile, then `RandRange(0, margin)` or
   `RandRange(0, half_size)`; the first room (or a 1/16 roll once) gets map-wide margins.
   The right-edge erosion probes `GetTile(bounds.top + 1, ry)` as the decompilation notes —
   the original's own bug, kept.
5. `RoutineG` (`0x02091458`) connects facing rooms across every boundary with four S/Z
   shapes, each with `RandRange(0,7) == 0` deciding an extension; `RoutineH`
   (`0x0209163c`) writes tile `2` corridors and, when extending, scans to the first
   non-void tile (skipping tiles 1 and 3).
6. The map border (row/column 0 and `width−1`/`height−1`) becomes tile `1`.
7. `RoutineJ` (`0x02091bd0`) draws the up stairs, rejecting positions with adjacent void
   pairs or the 12 adjacency shapes (`0xEA, 0xAB, 0xAE, 0xBA, 0xA3, 0x8E, 0x3A, 0xE8,
   0xB8, 0xE2, 0x8B, 0x2E`), then the down stairs in another room unless the same tile is
   chosen (25 same-room retries). The up stair has a 100-attempt budget per outer loop;
   the down stair's corner test restarts the outer loop. Tile `4` is up, tile `5` down.
8. From floor 3 (`floor > 2`), `RoutineK` (`0x02092174`) draws `RandRange(1,3)` chests:
   each chooses a random room and tile, rejects tile 6 and tiles 4/5, writes tile `6`
   and records the coordinates in order. The decompiled routine's 100-attempt gate reads
   registers its caller left (floor in `r4`, 1 in `r6`, 0 in `r7`); after the
   `REDUCE_TILEVALUE` it rejects while the floor is 3 (and 1, never passed), so B3F
   advances the generator 300 draws before placing chests. Floors 1–2 set `chest_count=0`.
9. `ComputeAdjacencyData` (`0x020926c8`) fills the 16×16 adjacency buffer from
   `ComputeSingleAdjacencyDataPoint` (`0x0209278c`): tile 1/3 gives `0xff`, tile 0/2 and
   4–8 give bits for the four sides and four corners (side bits 6/4/2/0, corner bits
   7/5/3/1 set by the corner or either adjacent side), then the border of `width×height`
   is forced to `0xff`. Values outside the floor stay `0xff`.

The output `FloorMap` holds the 256 tile bytes (`(y << 4) + x`), the 256 adjacency bytes,
`stairs_up`, `stairs_down`, chest coordinates in order and `chest_count`. The stair
orientation matrices/world coordinates are not exposed: the decompiled `RoutineJ` reads
tile flags left over from the last check when its 100 attempts skip the check, and the
values do not affect the layout.

## Floor chests (ranks and contents)

`GetFloorMonsterRank` (`0x0208fff8`): `starting_monster_rank + (floor − 1) / 4` with
`floor < 1` clamped to 1.

`RandomizeChestRank` (`0x02090028`) switches on that monster rank and draws
`min + rand_below(max − min + 1)` (`func_020323c4`, `0x020323d4`, using `RandBelow`
`0x02032380`: `(int)(span × (rand()−1) / 32767)` in doubles): ranks 1–12 map to
`(1,2), (1,2), (1,3), (1,4), (2,5), (2,6), (3,7), (3,8), (4,9), (5,9), (1,10), (4,10)`.

The floor loader (`func_0201afd0`, `0x0201afe0`) reseeds `srand(seed + floor)`, creates
the chest models first — two `rand()` draws per chest for `ChooseTileFeaturePosition`
(`0x0201ea64`) and `ChooseTileFeatureOrientation` (`0x0201eae0`) — then calls
`RandomizeChestRank` once per chest. `floor_chest_ranks` reproduces those `2N` draws then
the `N` rank draws, in chest order.

Afterwards the loader computes `func_020105a8` (the elapsed whole seconds since
`GameState+0x3e8`, `mainTimestamp_`, the chest timer) and reseeds
`srand(timer + seed + floor)`. For each chest in order, `LootDistribution::Sample`
draws `rand_below(100)` against that rank's rows of `randTD.bin` in file order (at most 32
rows); a rank with no rows returns nothing **without drawing**, and a roll past the
cumulative weights gives nothing. `floor_chest_items` takes the timer as an explicit
`i32` and returns each chest's `RandomRow` (contents kind and value) or `None`.

## Legacy bosses and other metadata

`legacyBossData` is parsed into `LegacyBossEntry` (boss id 1–13, v1 monster id, three
alternate ids, raw names). `LegacyMap::generate(tables, boss_id, level, min_turns)` follows
`LegacyBossMapData::Populate` (`0x020a426c`): a matching boss id sets the monster id,
alternates, level, minimum turns and names; an absent id leaves the monster/name fields
zero (the original returns before storing level/min turns). `Treasures::legacy` looks up
the first `legacyBossDrops` row for the monster id and the 1-based drop-list index
(1–10) taken from the boss stats archive.

Not modelled here: `LegacyBossStats` and level-up moves (`LoadLegacyBossStats`,
`0x020a57f4`, reads the boss's NARC archive), `MaybeGetCurrentAlternateID`'s stats-driven
alternate choice, `UpdateFollowingCompletion`, `GenerateNewMapQuality`
(`0x020a5cc8`), `GenerateMapLocation` (`0x020a5e20`) and
`TreasureMapMetadata::InitialiseAs*` (`0x020a5e8c`/`0x020a5f0c`): the caller passes an
explicit seed, final quality and (for detailed data) location. The save's `TreasureMaps`
block stays opaque in `save.rs`; nothing here reads or rewrites it.

## Validation

The reference was [Grotto-Searcher](https://github.com/DQIX/Grotto-Searcher) (the published
tool, local copy under `build/gs/`, never committed): its `GrottoDetail` recomputes the
same metadata, floor tiles, stairs, chest positions/ranks and (via `getFloorItemNames`)
chest contents from rank + seed + timer. The local harness compared every floor of 967
maps across all 12 quality tiers (including `B50E5C`, `B53CA2`, `797854` and the softlock
seeds `5bc7`/`df70`), 9,706 floor cases in total, including menu/treasure items and
non-zero timers: **0 mismatches**. All 32,768 seeds of rank `02` were also compared
field-by-field against the Grotto-Searcher static API record (prefix, environment, suffix,
level, final locale, starting monster rank, floor count, boss): **0 mismatches**.

- `build/evidence/j7-grottoes/searcher-compare-9706.txt` (sha256 `5e419279d758`):
  `checked 9706 cases, mismatches 0, item mismatches 0`.
- `build/evidence/j7-grottoes/searcher-api-rank02.txt` (sha256 `5aef970970c5`):
  `rank_02: checked 32768 seeds, mismatches 0`.
- `build/evidence/j7-grottoes/searcher-known-maps.txt` (sha256 `62c62777a4b5`): the
  reference's metadata, floor hashes, stairs, chests and timer-0 items for seeds 0,
  `0x0E5C` and `0x7854`.
- `build/evidence/j7-grottoes/tests.txt` (sha256 `cc4de382c538`): the synthetic and
  real-ROM test runs (3 formats tests, 6 synthetic core tests, 4 real-ROM tests).

The real-ROM tests pin seed 0's metadata, boss drops, four floor hashes, stairs, chest
positions/ranks and chest contents for timers 0 and 1, the two known maps' metadata and
floor hashes, all five language tables parsing and agreeing numerically, and the legacy
tables. [`scripts/verify.ps1`](../../scripts/verify.ps1) runs them; they skip without a ROM.
