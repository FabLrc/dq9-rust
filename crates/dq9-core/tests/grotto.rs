//! Synthetic tests of the grotto generator: floor layout, adjacency, chests and the metadata
//! draw sequence. The real-ROM invariants live in `grotto_rom.rs`.

use dq9_core::grotto::{
    FloorMap, RegularMap, TILE_CHEST, TILE_STAIRS_DOWN, TILE_STAIRS_UP, TILE_VOID, TilePoint,
    floor_chest_items, floor_chest_ranks, floor_dimensions, generate_floor,
};
use dq9_formats::facility::treasure::{Contents, RandomTreasure};
use dq9_formats::grotto::GrottoTables;

fn floor_hash(tiles: &[u8; 256]) -> u32 {
    let mut hash = 0u32;
    for &tile in tiles {
        hash = hash.wrapping_mul(31).wrapping_add(u32::from(tile));
    }
    hash
}

fn expected_adjacency(map: &FloorMap, x: usize, y: usize) -> u8 {
    let tile = |px: i32, py: i32| -> i32 {
        if px < 0 || py < 0 {
            -1
        } else if px >= 16 || py >= 16 {
            1
        } else {
            i32::from(map.tiles[py as usize * 16 + px as usize])
        }
    };
    let x = x as i32;
    let y = y as i32;
    let this_tile = tile(x, y);
    if this_tile == 1 || this_tile == 3 {
        return 0xff;
    }
    if this_tile != 0 && this_tile != 2 && (this_tile as u8).wrapping_sub(4) > 4 {
        return map.adjacency[y as usize * 16 + x as usize];
    }
    let void = |value: i32| value == 1 || value == 3;
    let nw = void(tile(x - 1, y - 1));
    let n = void(tile(x, y - 1));
    let ne = void(tile(x + 1, y - 1));
    let e = void(tile(x + 1, y));
    let se = void(tile(x + 1, y + 1));
    let s = void(tile(x, y + 1));
    let sw = void(tile(x - 1, y + 1));
    let w = void(tile(x - 1, y));
    let mut result = 0u8;
    if nw || n || w {
        result |= 0x80;
    }
    if n {
        result |= 0x40;
    }
    if ne || n || e {
        result |= 0x20;
    }
    if e {
        result |= 0x10;
    }
    if se || e || s {
        result |= 0x08;
    }
    if s {
        result |= 0x04;
    }
    if sw || s || w {
        result |= 0x02;
    }
    if w {
        result |= 0x01;
    }
    result
}

#[test]
fn dimensions_follow_the_seed_and_floor() {
    assert_eq!(floor_dimensions(0, 1), (11, 11));
    assert_eq!(floor_dimensions(0, 2), (12, 12));
    assert_eq!(floor_dimensions(0, 5), (13, 13));
    assert_eq!(floor_dimensions(0, 9), (14, 14));
    assert_eq!(floor_dimensions(0, 13), (16, 16));
    assert_eq!(floor_dimensions(0x0e5c, 1), (12, 12));
    assert_eq!(floor_dimensions(0, 0), (10, 10));
}

#[test]
fn floor_generator_is_deterministic_and_matches_the_reference() {
    // Reference: Grotto-Searcher `?id=02..., seed 0`, floors B1F to B4F.
    let floor1 = generate_floor(0, 1, 11, 11).unwrap();
    assert_eq!(floor1.stairs_up, TilePoint { x: 2, y: 2 });
    assert_eq!(floor1.stairs_down, TilePoint { x: 6, y: 7 });
    assert_eq!(floor1.chest_count, 0);
    assert_eq!(floor_hash(&floor1.tiles), 3_238_234_327);
    assert_eq!(floor1.tile(2, 2), TILE_STAIRS_UP);
    assert_eq!(floor1.tile(6, 7), TILE_STAIRS_DOWN);
    assert_eq!(floor1, generate_floor(0, 1, 11, 11).unwrap());

    let floor3 = generate_floor(0, 3, 13, 13).unwrap();
    assert_eq!(floor3.stairs_up, TilePoint { x: 4, y: 8 });
    assert_eq!(floor3.stairs_down, TilePoint { x: 9, y: 5 });
    assert_eq!(
        floor3.chests,
        vec![TilePoint { x: 10, y: 7 }, TilePoint { x: 1, y: 3 }]
    );
    assert_eq!(floor3.chest_count, 2);
    assert_eq!(floor3.tile(10, 7), TILE_CHEST);
    assert_eq!(floor_hash(&floor3.tiles), 3_698_219_526);

    let floor4 = generate_floor(0, 4, 14, 14).unwrap();
    assert_eq!(
        floor4.chests,
        vec![
            TilePoint { x: 3, y: 5 },
            TilePoint { x: 2, y: 10 },
            TilePoint { x: 10, y: 5 },
        ]
    );
    assert_eq!(floor4.chest_count, 3);
    assert_eq!(floor_hash(&floor4.tiles), 2_963_850_724);

    // Reference: the known Silver Marsh of Bane seed (`0x7854`, floor B11F).
    let floor11 = generate_floor(0x7854, 11, 16, 16).unwrap();
    assert_eq!(floor_hash(&floor11.tiles), 1_264_209_506);
    assert_eq!(floor11.stairs_up, TilePoint { x: 13, y: 2 });
    assert_eq!(floor11.stairs_down, TilePoint { x: 7, y: 3 });
    assert_eq!(floor11.chests, vec![TilePoint { x: 3, y: 1 }]);
}

#[test]
fn floor_limits_and_adjacency() {
    assert!(generate_floor(0, 1, 7, 11).is_none());
    assert!(generate_floor(0, 1, 11, 17).is_none());
    assert!(generate_floor(0, 1, 8, 8).is_some());
    assert!(generate_floor(0, 1, 16, 16).is_some());

    for (seed, floor) in [(0u16, 1u8), (0, 3), (0x0e5c, 7), (0x7854, 11), (0x5bc7, 2)] {
        let (width, height) = floor_dimensions(seed, floor);
        let map = generate_floor(seed, floor, width, height).unwrap();
        assert_eq!(map.width, width);
        assert_eq!(map.height, height);
        for y in 0..16 {
            for x in 0..16 {
                assert_eq!(
                    map.adjacency[(y << 4) + x],
                    expected_adjacency(&map, x, y),
                    "seed {seed:#06x} floor {floor} at ({x},{y})"
                );
            }
        }
        for x in 0..width {
            assert_eq!(map.adjacency_at(x, 0), 0xff);
            assert_eq!(map.adjacency_at(x, height - 1), 0xff);
        }
        for y in 0..height {
            assert_eq!(map.adjacency_at(0, y), 0xff);
            assert_eq!(map.adjacency_at(width - 1, y), 0xff);
        }
        assert_eq!(map.tile(0, 0), TILE_VOID);
        assert_eq!(map.tile(width - 1, height - 1), TILE_VOID);
        assert_ne!(map.stairs_up, map.stairs_down);
        assert!(map.chest_count <= 3);
        assert_eq!(map.chests.len(), usize::from(map.chest_count));
    }
}

#[test]
fn chest_ranks_follow_the_reference() {
    assert!(floor_chest_ranks(0, 1, 1, 0).is_empty());
    assert_eq!(floor_chest_ranks(0, 3, 1, 2), vec![2, 1]);
    assert_eq!(floor_chest_ranks(0, 4, 1, 3), vec![1, 1, 2]);
    // Seed 0x0E5C, quality 181: B1F monster rank 7; B3F has two chests of ranks 6 and 7.
    assert_eq!(floor_chest_ranks(0x0e5c, 3, 7, 2), vec![6, 7]);
}

fn table(records: &[(u16, u32)]) -> Vec<u8> {
    let mut body = Vec::new();
    for &(kind, value) in records {
        body.extend(kind.to_le_bytes());
        body.push(1);
        body.push(0x01);
        body.extend(value.to_le_bytes());
    }
    let pool = (0x10 + body.len()).next_multiple_of(16);
    let mut out = (records.len() as u32).to_le_bytes().to_vec();
    out.extend((pool as u32).to_le_bytes());
    out.extend(0u32.to_le_bytes());
    out.extend(0u32.to_le_bytes());
    out.extend(&body);
    out.resize(pool, 0xff);
    out
}

fn row(rank: u32, contents: u32, value: u32, weight: u32) -> u32 {
    rank << 26 | contents << 23 | value << 7 | weight
}

#[test]
fn chest_items_are_deterministic_and_skip_empty_ranks() {
    let grotto = RandomTreasure::parse(&table(&[
        (0x6a, 3),
        (0x69, row(1, 2, 22000, 60)),
        (0x69, row(1, 1, 100, 40)),
        (0x69, row(2, 2, 30000, 100)),
    ]))
    .unwrap();

    let first = floor_chest_items(0, 3, 0, &[1, 2], &grotto);
    assert_eq!(first.len(), 2);
    assert_eq!(first, floor_chest_items(0, 3, 0, &[1, 2], &grotto));
    assert!(first.iter().all(Option::is_some));
    assert!(matches!(first[1].unwrap().contents, Contents::Item));
    assert_eq!(first[1].unwrap().value, 30000);

    // Rank 3 has no rows: `LootDistribution::Sample` returns before drawing, so the rank-1
    // chest behind it gets the same roll as if it were first.
    let alone = floor_chest_items(0, 3, 0, &[1], &grotto);
    let behind_empty = floor_chest_items(0, 3, 0, &[3, 1], &grotto);
    assert_eq!(behind_empty[0], None);
    assert_eq!(behind_empty[1], alone[0]);

    // Every timer base gives the same seed and result.
    assert_eq!(
        floor_chest_items(0, 3, 60, &[1, 2], &grotto),
        floor_chest_items(60, 3, 0, &[1, 2], &grotto)
    );
}

fn assemble(regions: [&[u8]; 17]) -> Vec<u8> {
    let header = 4 + 4 * 17;
    let mut out = 17u32.to_le_bytes().to_vec();
    let mut body = Vec::new();
    for region in regions {
        out.extend(((header + body.len()) as u32).to_le_bytes());
        body.extend_from_slice(region);
    }
    out.extend(body);
    out
}

fn u16b(v: u16) -> [u8; 2] {
    v.to_le_bytes()
}

fn synthetic_tables() -> GrottoTables {
    let mut boss_ranges = Vec::new();
    boss_ranges.extend(u16b(2));
    boss_ranges.extend([2, 100, 1, 2]);
    boss_ranges.extend([101, 248, 1, 2]);
    let mut boss_weights = Vec::new();
    boss_weights.extend(u16b(2));
    boss_weights.push(1);
    boss_weights.extend(u16b(100));
    boss_weights.push(60);
    boss_weights.push(2);
    boss_weights.extend(u16b(300));
    boss_weights.push(40);
    let mut environs = Vec::new();
    environs.extend(u16b(2));
    environs.extend([1, 50, 2, 50]);
    let mut prefix_ranges = Vec::new();
    prefix_ranges.extend(u16b(1));
    prefix_ranges.extend([1, 9, 1, 4]);
    let prefix_names = {
        let mut v = Vec::new();
        v.extend(u16b(1));
        v.push(1);
        v.extend(u16b(8));
        v.extend(u16b(1));
        v.push(b'P');
        v
    };
    let mut floor_ranges = Vec::new();
    floor_ranges.extend(u16b(2));
    floor_ranges.extend([2, 100, 2, 2]);
    floor_ranges.extend([101, 248, 4, 4]);
    let mut unknown = Vec::new();
    unknown.extend(u16b(2));
    unknown.extend([1, 5, 0, 2, 6, 0]);
    let mut monster_ranges = Vec::new();
    monster_ranges.extend(u16b(1));
    monster_ranges.extend([2, 248, 1, 3]);
    let mut locations = Vec::new();
    locations.extend(u16b(1));
    locations.extend(u16b(8));
    locations.extend(u16b(1));
    locations.push(b'm');
    locations.extend([1u8; 16]);
    let mut chest_ranks = Vec::new();
    chest_ranks.extend(u16b(12));
    for index in 1..=12u8 {
        chest_ranks.extend([index, 1, 2]);
    }
    let mut locale_ranges = Vec::new();
    locale_ranges.extend(u16b(1));
    locale_ranges.extend([2, 16, 1, 2]);
    let mut locale_names = Vec::new();
    locale_names.extend(u16b(1));
    locale_names.push(1);
    for name in [b"a", b"b", b"c", b"d", b"e"] {
        locale_names.extend(u16b(8));
        locale_names.extend(u16b(1));
        locale_names.push(name[0]);
    }
    let mut suffix_ranges = Vec::new();
    suffix_ranges.extend(u16b(1));
    suffix_ranges.extend([1, 2, 1, 3]);
    let suffix_names = {
        let mut v = Vec::new();
        v.extend(u16b(1));
        v.push(1);
        v.extend(u16b(8));
        v.extend(u16b(1));
        v.push(b'S');
        v
    };
    let mut drops = Vec::new();
    for (monster, first) in [(100u16, 10u16), (300, 40)] {
        drops.push(if monster == 100 { 1 } else { 2 });
        drops.extend(u16b(monster));
        for index in 0..3u16 {
            drops.extend(u16b(first + index));
            drops.push([100, 10, 1][index as usize]);
        }
    }
    let legacy_drops: &[u8] = &[];
    let mut legacy_bosses = Vec::new();
    legacy_bosses.extend(u16b(0));

    let regions: [&[u8]; 17] = [
        &boss_ranges,
        &boss_weights,
        &environs,
        &prefix_ranges,
        &prefix_names,
        &floor_ranges,
        &unknown,
        &monster_ranges,
        &locations,
        &chest_ranks,
        &locale_ranges,
        &locale_names,
        &suffix_ranges,
        &suffix_names,
        &drops,
        legacy_drops,
        &legacy_bosses,
    ];
    GrottoTables::parse(&assemble(regions)).unwrap()
}

#[test]
fn regular_map_metadata_is_deterministic_and_respects_ranges() {
    let tables = synthetic_tables();
    let map = RegularMap::generate(&tables, 7, 50);
    assert_eq!(map, RegularMap::generate(&tables, 7, 50));
    assert_eq!(map.seed, 7);
    assert_eq!(map.quality, 50);
    assert_eq!(map.floor_count, 2);
    assert_eq!(map.unknown_66, 1);
    assert_eq!(map.unknown_4f, 0);
    assert!((1..=3).contains(&map.starting_monster_rank));
    assert!((1..=2).contains(&map.environ));
    assert!((1..=4).contains(&map.prefix));
    assert!((1..=3).contains(&map.suffix));
    assert!((1..=2).contains(&map.locale_rank));
    assert!((1..=2).contains(&map.boss_id));
    assert!(matches!(map.boss_monster_id, 100 | 300));
    assert!((1..=99).contains(&map.level));
    assert!(
        map.unused_chest_ranks
            .iter()
            .all(|&rank| (1..=2).contains(&rank))
    );

    let drops = map.boss_drops(&tables);
    let first = if map.boss_monster_id == 100 { 10 } else { 40 };
    assert_eq!(drops.drops[0].item, first);
    assert_eq!(drops.drops[2].rate, 1);

    let high = RegularMap::generate(&tables, 7, 150);
    assert_eq!(high.floor_count, 4);
    assert!(matches!(high.boss_monster_id, 100 | 300));
    let high_first = if high.boss_monster_id == 100 { 10 } else { 40 };
    assert_eq!(high.boss_drops(&tables).drops[0].item, high_first);

    let floor_map = map.generate_floor(3).unwrap();
    let ranks = map.floor_chest_ranks(3, floor_map.chest_count);
    assert_eq!(
        ranks,
        floor_chest_ranks(7, 3, map.starting_monster_rank, floor_map.chest_count)
    );
    assert_eq!(map.floor_dimensions(3), floor_dimensions(7, 3));
    assert_eq!(map.floor_monster_rank(1), map.starting_monster_rank);
}
