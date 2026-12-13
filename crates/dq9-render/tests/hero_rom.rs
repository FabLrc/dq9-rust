//! The hero's per-part colour `kind` on the cartridge (`docs/re/characters.md` § "Skin, eyes
//! and brows"): the nibble of word 0 of an item's stats entry that `func_020de2a4` reads for
//! `func_020730e0`. Skipped without a ROM; the save check also needs `DQ9_SAVE`.

use dq9_formats::Gpc2;
use dq9_formats::hero::{HeroLook, ItemColours, Sex, Skin};
use dq9_formats::save::Save;
use nds_rom::Rom;

fn colours(rom: &Rom) -> ItemColours {
    let mut kinds = ItemColours::default();
    for category in ["def", "b", "u", "l", "a", "h"] {
        let path = format!("data/prm/itemdt_{category}.gp2");
        let pack = Gpc2::parse(dq9_formats::map::rom_file(rom, &path).unwrap()).unwrap();
        let member = if category == "def" {
            "itemdt_def.nat".to_owned()
        } else {
            format!("itemdt_{category}_en.nat")
        };
        let member = pack.member(pack.find(&member).unwrap()).unwrap();
        kinds.add_member(&member).unwrap();
    }
    kinds
}

/// Every item with a stats entry has a kind nibble of 0, 1, 2 or 4: the three ramp sizes
/// `func_02099d34` knows (1, 2, 4 → two, four, eight shades) and "none". A wrong bit
/// position or a wrong sex column would spread the 4-bit field over 0..=15.
#[test]
fn every_kind_is_none_or_a_known_ramp() {
    let Some(bytes) = testrom::load() else { return };
    let rom = Rom::parse(bytes).unwrap();
    let kinds = colours(&rom);
    assert!(
        kinds.len() > 700,
        "{} items with a stats entry",
        kinds.len()
    );
    let mut seen = [0usize; 16];
    for id in 0..=u16::MAX {
        for sex in [Sex::Man, Sex::Woman] {
            if let Some(kind) = kinds.kind(id, sex) {
                seen[usize::from(kind)] += 1;
            }
        }
    }
    for (kind, count) in seen.iter().enumerate() {
        if ![0, 1, 2, 4].contains(&kind) {
            assert_eq!(*count, 0, "kind {kind} is not a ramp");
        }
    }
    assert!(seen[1] > 0 && seen[2] > 0 && seen[4] > 0, "{seen:?}");
}

/// The kinds the hero's parts read: the default records (1000, 8001, 994, 8010) all take the
/// four-shade ramp; the celestial costume and its arm item the two-shade one; the legs, shoes
/// and halo none; a hair item's ramp depends on the sex (9008: eight shades for a man, none
/// for a woman).
#[test]
fn the_heros_items_pick_their_ramps() {
    let Some(bytes) = testrom::load() else { return };
    let rom = Rom::parse(bytes).unwrap();
    let kinds = colours(&rom);
    for sex in [Sex::Man, Sex::Woman] {
        for default in [1000, 8001, 994, 8010] {
            assert_eq!(
                kinds.skin(default, sex),
                Some(Skin::Four),
                "{default} {sex:?}"
            );
        }
        assert_eq!(kinds.skin(13007, sex), Some(Skin::Two));
        assert_eq!(kinds.skin(14007, sex), Some(Skin::Two));
        assert_eq!(kinds.skin(13309, sex), Some(Skin::Four));
        for none in [16215, 17120, 12805, 9006] {
            assert_eq!(kinds.skin(none, sex), None, "{none} {sex:?}");
            assert!(kinds.kind(none, sex).is_some(), "{none} has a record");
        }
    }
    assert_eq!(kinds.skin(9008, Sex::Man), Some(Skin::Eight));
    assert_eq!(kinds.skin(9008, Sex::Woman), None);
    assert_eq!(
        kinds.kind(5, Sex::Man),
        None,
        "an id with no record is left alone"
    );
}

/// A save's hero: every item its parts read has a record, and the arm item at `+374` is an
/// arm-skin item (14xxx) of `itemdt_def`.
#[test]
fn a_saved_heros_part_items_have_records() {
    let Some(bytes) = testrom::load() else { return };
    let Some(save) = std::env::var_os("DQ9_SAVE").map(|p| std::fs::read(p).unwrap()) else {
        eprintln!("skipped: no DQ9_SAVE");
        return;
    };
    let rom = Rom::parse(bytes).unwrap();
    let kinds = colours(&rom);
    let save = Save::parse(&save).unwrap();
    let slot = save.slot(save.current_slot().unwrap()).unwrap();
    let standby = usize::from(slot.standby_count());
    let look = HeroLook::from_character(&slot.character(standby).unwrap());
    let items = look.part_items();
    for (part, item) in [
        ("body", items.body),
        ("legs", items.legs),
        ("arms", items.arms),
        ("feet", items.feet),
        ("hair", items.hair),
    ] {
        assert!(
            kinds.kind(item, look.sex).is_some(),
            "{part} item {item} has a record"
        );
    }
    if look.gloves.is_none() {
        assert!(
            look.arms_item.is_some_and(|a| (14000..15000).contains(&a)),
            "bare arms use an arm-skin item, got {:?}",
            look.arms_item
        );
    }
}

/// Helmets 12902, 12909 and 12915 are kind 4 for both sexes: the headgear is part 7 of
/// `func_020730e0` (called by the field loader at `ov_017::021b4020` for parts 6 and 7) and
/// its model's first palette is a full 32-byte one, which takes the eight-shade ramp at slot 2.
#[test]
fn the_helmets_pick_the_eight_shade_ramp() {
    let Some(bytes) = testrom::load() else { return };
    let rom = Rom::parse(bytes).unwrap();
    let kinds = colours(&rom);
    let pc = Gpc2::parse(dq9_formats::map::rom_file(&rom, "data/pack_lv5/chara_pc.gp2").unwrap())
        .unwrap();
    for id in [12902u16, 12909, 12915] {
        for sex in [Sex::Man, Sex::Woman] {
            assert_eq!(kinds.skin(id, sex), Some(Skin::Eight), "{id} {sex:?}");
        }
        let name = format!("p_m{:03}.nsbmd", id % 1000);
        let part = pc.member(pc.find(&name).unwrap()).unwrap();
        let g3d = nds_rom::g3d::G3dFile::parse(&part).unwrap();
        let first = g3d
            .tex
            .as_ref()
            .unwrap()
            .palettes
            .iter()
            .find(|p| p.offset == 0)
            .unwrap();
        assert!(first.data.len() >= 32, "{name} first palette");
    }
}

/// A bare-armed woman in armour 13390 draws `p_a390` (the armour record's model for her sex),
/// where her arm item 14390's model is 391: the number comes from `records[0]`
/// (`func_02072ea4`, `param_3 == 5`).
#[test]
fn bare_arms_follow_the_armour_records_model_on_the_cartridge() {
    use dq9_formats::hero::{ItemModels, Outfit};

    let Some(bytes) = testrom::load() else { return };
    let rom = Rom::parse(bytes).unwrap();
    let member = |category: &str, name: &str| {
        let path = format!("data/prm/itemdt_{category}.gp2");
        let pack = Gpc2::parse(dq9_formats::map::rom_file(&rom, &path).unwrap()).unwrap();
        pack.member(pack.find(name).unwrap()).unwrap().into_owned()
    };
    let def = member("def", "itemdt_def.nat");
    let armour = member("b", "itemdt_b_en.nat");
    let models = ItemModels::parse(&def).unwrap();
    let armours = ItemModels::parse(&armour).unwrap();
    assert_eq!(armours.model(13390, Sex::Woman), Some(('b', 390)));
    assert_eq!(models.model(14390, Sex::Woman), Some(('a', 391)));
    let pc = Gpc2::parse(dq9_formats::map::rom_file(&rom, "data/pack_lv5/chara_pc.gp2").unwrap())
        .unwrap();
    let has = |n: &str| pc.find(n).is_some();
    let mut look = HeroLook::for_sex(Sex::Woman);
    look.armour = Some(13390);
    look.arms_item = Some(14390);
    let outfit = Outfit::resolve_with(&look, &models, Some(&armours), has);
    assert_eq!(outfit.arms_texture.as_deref(), Some("p_a390"));
}
