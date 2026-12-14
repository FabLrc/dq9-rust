//! Grotto invariants on the real European ROM: the five `tdata_<lg>.pac` tables parse and
//! agree on every number, the pinned maps match Grotto-Searcher, and the boss drops and chest
//! contents of seed 0 match its `?id=02...` page. Skipped without a ROM.

use dq9_core::grotto::{
    LegacyMap, RegularMap, Treasures, floor_chest_ranks, floor_dimensions, generate_floor,
};
use dq9_formats::Gpc2;
use dq9_formats::facility::treasure::{Contents, RandomTable, RandomTreasure};
use dq9_formats::grotto::GrottoTables;
use nds_rom::{Narc, Rom};

fn member<'a>(rom: &Rom<'a>, path: &str, name: &str) -> std::borrow::Cow<'a, [u8]> {
    let gp2 = Gpc2::parse(rom.file_by_path(path).unwrap())
        .unwrap_or_else(|error| panic!("{path}: {error}"));
    let entry = gp2.find(name).unwrap_or_else(|| panic!("{name} in {path}"));
    gp2.member(entry)
        .unwrap_or_else(|error| panic!("{name} of {path}: {error}"))
}

fn grotto_table(rom: &Rom<'_>, lang: &str) -> GrottoTables {
    GrottoTables::parse(&member(
        rom,
        "data/tmap/tdata.gp2",
        &format!("tdata_{lang}.pac"),
    ))
    .unwrap_or_else(|error| panic!("tdata_{lang}: {error}"))
}

fn grotto_random_table(rom: &Rom<'_>) -> RandomTreasure {
    let narc = Narc::parse(rom.file_by_path("data/scenario/treasure.nsarc").unwrap()).unwrap();
    let index = (0..narc.len() as u16)
        .find(|&i| narc.name(i) == Some(RandomTable::Grotto.member()))
        .unwrap();
    RandomTreasure::parse(narc.file(index).unwrap()).unwrap()
}

fn floor_hash(tiles: &[u8; 256]) -> u32 {
    let mut hash = 0u32;
    for &tile in tiles {
        hash = hash.wrapping_mul(31).wrapping_add(u32::from(tile));
    }
    hash
}

#[test]
fn all_language_tables_parse_and_agree_on_numbers() {
    let Some(bytes) = testrom::load() else {
        return;
    };
    let rom = Rom::parse(bytes).unwrap();
    let languages = ["en", "fr", "de", "es", "it"];
    let tables: Vec<GrottoTables> = languages
        .iter()
        .map(|lang| grotto_table(&rom, lang))
        .collect();
    let en = &tables[0];
    assert_eq!(en.boss_ranges().len(), 9);
    assert_eq!(en.boss_weights().len(), 12);
    assert_eq!(en.environs().len(), 5);
    assert_eq!(en.prefix_ranges().len(), 5);
    assert_eq!(en.prefix_names().len(), 16);
    assert_eq!(en.floor_ranges().len(), 9);
    assert_eq!(en.unknown().len(), 12);
    assert_eq!(en.monster_rank_ranges().len(), 8);
    assert_eq!(en.map_locations().len(), 150);
    assert_eq!(en.chest_rank_ranges().len(), 12);
    assert_eq!(en.locale_ranges().len(), 8);
    assert_eq!(en.locale_names().len(), 8);
    assert_eq!(en.suffix_ranges().len(), 4);
    assert_eq!(en.suffix_names().len(), 16);
    assert_eq!(en.grotto_boss_drops().len(), 12);
    assert_eq!(en.legacy_boss_drops().len(), 13);
    assert_eq!(en.legacy_bosses().len(), 13);

    for other in &tables[1..] {
        assert_eq!(en.boss_ranges(), other.boss_ranges());
        assert_eq!(en.boss_weights(), other.boss_weights());
        assert_eq!(en.environs(), other.environs());
        assert_eq!(en.prefix_ranges(), other.prefix_ranges());
        assert_eq!(en.floor_ranges(), other.floor_ranges());
        assert_eq!(en.unknown(), other.unknown());
        assert_eq!(en.monster_rank_ranges(), other.monster_rank_ranges());
        assert_eq!(en.chest_rank_ranges(), other.chest_rank_ranges());
        assert_eq!(en.locale_ranges(), other.locale_ranges());
        assert_eq!(en.suffix_ranges(), other.suffix_ranges());
        assert_eq!(en.grotto_boss_drops(), other.grotto_boss_drops());
        assert_eq!(en.legacy_boss_drops(), other.legacy_boss_drops());
        assert_eq!(en.prefix_names().len(), other.prefix_names().len());
        assert_eq!(en.suffix_names().len(), other.suffix_names().len());
        assert_eq!(en.locale_names().len(), other.locale_names().len());
        assert_eq!(en.map_locations().len(), other.map_locations().len());
        assert_eq!(en.legacy_bosses().len(), other.legacy_bosses().len());
    }

    assert_eq!(en.map_location(1).unwrap().image_name, b"mapt_001");
    assert_eq!(en.map_location(1).unwrap().zone_id, 20_001);
    assert_eq!(en.map_location(150).unwrap().image_name, b"mapt_150");
    assert_eq!(en.map_location(150).unwrap().zone_id, 20_053);
    assert!(en.map_location(0).is_none());
    assert!(en.map_location(151).is_none());
    assert_eq!(en.grotto_boss_drops_for(216).unwrap().drops[0].item, 1000);
    assert!(en.grotto_boss_drops_for(999).is_none());
}

#[test]
fn seed_zero_matches_the_searcher() {
    let Some(bytes) = testrom::load() else {
        return;
    };
    let rom = Rom::parse(bytes).unwrap();
    let tables = grotto_table(&rom, "en");
    let grotto = grotto_random_table(&rom);

    let map = RegularMap::generate(&tables, 0, 2);
    assert_eq!(
        (
            map.prefix,
            map.environ,
            map.suffix,
            map.locale_rank,
            map.starting_monster_rank,
            map.floor_count,
            map.boss_id,
            map.level,
        ),
        (5, 2, 4, 2, 1, 4, 1, 3)
    );
    assert_eq!(map.boss_monster_id, 216);
    assert_eq!(map.unknown_66, 1);
    assert_eq!(map.unknown_4f, 0);
    assert_eq!(map.unused_chest_ranks, [1, 2, 3, 2, 2, 3, 3, 8, 6, 6, 7, 4]);

    let drops = map.boss_drops(&tables);
    assert_eq!(
        drops.drops.map(|drop| (drop.item, drop.rate)),
        [(1000, 100), (20310, 10), (15282, 2)]
    );

    for floor in 1..=4u8 {
        assert_eq!(map.floor_dimensions(floor), floor_dimensions(0, floor));
        let (width, height) = map.floor_dimensions(floor);
        assert_eq!(
            map.generate_floor(floor),
            generate_floor(0, floor, width, height)
        );
        assert_eq!(map.floor_monster_rank(floor), 1);
    }
    let floor1 = map.generate_floor(1).unwrap();
    let floor3 = map.generate_floor(3).unwrap();
    let floor4 = map.generate_floor(4).unwrap();
    assert_eq!(floor_hash(&floor1.tiles), 3_238_234_327);
    assert_eq!(floor_hash(&floor3.tiles), 3_698_219_526);
    assert_eq!(floor_hash(&floor4.tiles), 2_963_850_724);
    assert_eq!((floor1.stairs_up.x, floor1.stairs_up.y), (2, 2));
    assert_eq!((floor1.stairs_down.x, floor1.stairs_down.y), (6, 7));
    assert_eq!(floor3.chest_count, 2);
    assert_eq!(map.floor_chest_ranks(3, floor3.chest_count), vec![2, 1]);
    assert_eq!(map.floor_chest_ranks(4, floor4.chest_count), vec![1, 1, 2]);

    let items3 = map.floor_chest_items(3, 0, &[2, 1], &grotto);
    assert_eq!(
        items3
            .iter()
            .map(|row| row.map(|row| (row.contents, row.value)))
            .collect::<Vec<_>>(),
        vec![Some((Contents::Item, 22005)), Some((Contents::Item, 22015)),]
    );
    let items3_timer = map.floor_chest_items(3, 1, &[2, 1], &grotto);
    assert_eq!(
        items3_timer
            .iter()
            .map(|row| row.map(|row| row.value))
            .collect::<Vec<_>>(),
        vec![Some(22096), Some(22019)]
    );
    let items4 = map.floor_chest_items(4, 0, &[1, 1, 2], &grotto);
    assert_eq!(
        items4
            .iter()
            .map(|row| row.map(|row| row.value))
            .collect::<Vec<_>>(),
        vec![Some(22000), Some(22019), Some(22092)]
    );

    // The other floors are deterministic and within the reference's dimensions.
    assert_eq!(floor3, generate_floor(0, 3, 13, 13).unwrap());
}

#[test]
fn known_maps_match_the_searcher() {
    let Some(bytes) = testrom::load() else {
        return;
    };
    let rom = Rom::parse(bytes).unwrap();
    let tables = grotto_table(&rom, "en");

    // `?id=B50E5C`, Ruby Path of Doom Lv.87.
    let ruby = RegularMap::generate(&tables, 0x0e5c, 181);
    assert_eq!(
        (
            ruby.prefix,
            ruby.environ,
            ruby.suffix,
            ruby.locale_rank,
            ruby.starting_monster_rank,
            ruby.floor_count,
            ruby.boss_id,
            ruby.level,
        ),
        (13, 1, 13, 4, 7, 15, 11, 87)
    );
    assert_eq!(ruby.boss_monster_id, 326);
    assert_eq!(ruby.floor_dimensions(1), (12, 12));
    assert_eq!(ruby.floor_chest_ranks(3, 2), vec![6, 7]);
    let floor3 = ruby.generate_floor(3).unwrap();
    assert_eq!(floor3.chest_count, 2);
    assert_eq!(
        floor3.chests,
        vec![
            dq9_core::grotto::TilePoint { x: 3, y: 4 },
            dq9_core::grotto::TilePoint { x: 9, y: 11 },
        ]
    );
    assert_eq!(
        ruby.floor_chest_ranks(3, 2),
        floor_chest_ranks(0x0e5c, 3, 7, 2)
    );

    // `?id=797854`, Silver Marsh of Bane Lv.58.
    let marsh = RegularMap::generate(&tables, 0x7854, 121);
    assert_eq!(
        (
            marsh.prefix,
            marsh.environ,
            marsh.suffix,
            marsh.locale_rank,
            marsh.starting_monster_rank,
            marsh.floor_count,
            marsh.boss_id,
            marsh.level,
        ),
        (10, 4, 8, 2, 6, 11, 5, 58)
    );
    assert_eq!(marsh.boss_monster_id, 332);
    assert_eq!(marsh.floor_dimensions(11), (16, 16));
    assert_eq!(
        floor_hash(&marsh.generate_floor(11).unwrap().tiles),
        1_264_209_506
    );
}

#[test]
fn legacy_tables_and_maps() {
    let Some(bytes) = testrom::load() else {
        return;
    };
    let rom = Rom::parse(bytes).unwrap();
    let tables = grotto_table(&rom, "en");

    let dragonlord = tables.legacy_boss(1).unwrap();
    assert_eq!(dragonlord.monster_id, 500);
    assert_eq!(dragonlord.alternates, [500, 600, 601]);
    assert_eq!(dragonlord.boss_name, b"Dragonlord");
    assert_eq!(dragonlord.map_name, b"Dragonlord<1>s Map");
    assert_eq!(tables.legacy_boss(13).unwrap().monster_id, 513);

    let map = LegacyMap::generate(&tables, 1, 99, 12);
    assert_eq!(map.boss_id, 1);
    assert_eq!(map.boss_monster_id, 500);
    assert_eq!(map.alternate_version_ids, [500, 600, 601]);
    assert_eq!((map.level, map.min_turns), (99, 12));
    assert_eq!(map.boss_name, b"Dragonlord");
    assert_eq!(map.map_name, b"Dragonlord<1>s Map");

    let absent = LegacyMap::generate(&tables, 99, 50, 7);
    assert_eq!(absent.boss_id, 99);
    assert_eq!(absent.boss_monster_id, 0);
    assert_eq!((absent.level, absent.min_turns), (0, 0));

    let drops = Treasures::legacy(&tables, 500, 1);
    assert_eq!(drops.drops[0].rate, 100);
    assert_eq!(Treasures::legacy(&tables, 500, 0), Treasures::default());
    assert_eq!(Treasures::legacy(&tables, 500, 11), Treasures::default());
    assert_eq!(Treasures::legacy(&tables, 999, 1), Treasures::default());
}
