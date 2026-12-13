//! The field's map screen data on the user's ROM (skipped without it): every layout the archive
//! holds resolves its picture, and every map of the map list either gets its map screen or a
//! named reason for the placeholder.

use dq9_formats::Gpc2;
use dq9_formats::Table;
use dq9_formats::font::{Font, FontId};
use dq9_formats::maplist::{self, MapList};
use dq9_render::map_screen::tab::{self, Tab};
use dq9_render::map_screen::{self, Error};
use nds_rom::Rom;

fn read<'a>(rom: &Rom<'a>, path: &str) -> &'a [u8] {
    rom.file_by_path(path)
        .unwrap_or_else(|e| panic!("{path}: {e}"))
}

#[test]
fn every_layout_names_a_picture_the_archive_holds() {
    let Some(bytes) = testrom::load() else { return };
    let rom = Rom::parse(bytes).unwrap();
    let archive = Gpc2::parse(read(&rom, map_screen::ARCHIVE)).unwrap();
    let (ncer, ncgr, nclr) = (
        read(&rom, map_screen::SPRITE_CELLS),
        read(&rom, map_screen::SPRITE_CHARS),
        read(&rom, map_screen::SPRITE_PALETTE),
    );
    let layout_bytes = read(&rom, map_screen::ARCHIVE);
    let mut layouts = 0;
    let mut backdrops = 0;
    let mut fields = 0;
    for entry in archive.entries.iter().filter(|e| e.name.ends_with(".bmmp")) {
        let code = entry.name.trim_end_matches(".bmmp");
        let pack = read(&rom, map_screen::tab::PACK);
        let content = map_screen::content(layout_bytes, ncer, ncgr, nclr, pack, code)
            .unwrap_or_else(|e| panic!("{code}: {e}"));
        assert!(
            content.picture.width > 0 && content.picture.height > 0,
            "{code}"
        );
        assert_eq!(content.strip, (64, 16), "{code}");
        assert_eq!(content.sprites.size(), (256, 24), "{code}");
        assert!(content.scale > 0.0, "{code}");
        // The backdrop the layout names is in the same archive: `minimapbg2`-`4`, 8×8 cells
        // (the one-cell `minimapbg4`, 8×8 pixels); the fields name none.
        match &content.backdrop {
            Some(backdrop) => {
                assert!(backdrop.width > 0 && backdrop.height > 0, "{code}");
                assert_eq!(
                    backdrop.rgba.len(),
                    (backdrop.width * backdrop.height * 4) as usize
                );
                backdrops += 1;
            }
            None => fields += 1,
        }
        // The four strips and the dots have drawn pixels in their sheet cells.
        for slot in 0..4 {
            let src = map_screen::strip_src(&content, slot);
            assert!(has_pixels(&content.sprites, src), "{code}: strip {slot}");
            let src = map_screen::dot_src(&content, slot);
            assert!(has_pixels(&content.sprites, src), "{code}: dot {slot}");
        }
        layouts += 1;
    }
    println!("{layouts} layouts resolve their picture, backdrop and sprite sheet");
    assert_eq!(layouts, 283);
    assert_eq!(backdrops, 221);
    assert_eq!(fields, 62);
}

#[test]
fn every_map_resolves_or_names_why() {
    let Some(bytes) = testrom::load() else { return };
    let rom = Rom::parse(bytes).unwrap();
    let archive = read(&rom, map_screen::ARCHIVE);
    let (ncer, ncgr, nclr) = (
        read(&rom, map_screen::SPRITE_CELLS),
        read(&rom, map_screen::SPRITE_CHARS),
        read(&rom, map_screen::SPRITE_PALETTE),
    );
    let table = Table::parse(read(&rom, maplist::PATH)).unwrap();
    let list = MapList::parse(&table).unwrap();
    let (mut drawn, mut missing) = (0, Vec::new());
    for record in &list.records {
        let Ok(code) = core::str::from_utf8(record.code) else {
            continue;
        };
        match map_screen::content(
            archive,
            ncer,
            ncgr,
            nclr,
            read(&rom, map_screen::tab::PACK),
            code,
        ) {
            Ok(content) => {
                assert!(content.strip == (64, 16), "{code}");
                drawn += 1;
            }
            Err(e) => missing.push((code.to_owned(), e)),
        }
    }
    println!(
        "{} maps: {drawn} draw a map screen, {} fall back",
        list.records.len(),
        missing.len()
    );
    for (code, error) in &missing {
        println!("  {code}: {error}");
    }
    // A map without a layout is the only named reason: a layout that exists always resolves.
    for (code, error) in &missing {
        assert!(
            matches!(error, Error::NoLayout(_)),
            "{code}: {error} (a layout that exists must resolve)"
        );
    }
    // Dungeons and interiors without an area plan have no `.bmmp`; every map that has one
    // resolves (the other test covers all 283 layouts).
    assert!(drawn > 400, "only {drawn} maps resolve");
}

/// The original's mode-0 window on the doc's two layouts (`docs/re/minimap.md` § 4.2): the
/// leader's picture pixel starts on the screen's (128, 96) and the picture only follows past the
/// dead zone, so the dot moves alone by up to 30 pixels horizontally.
#[test]
fn the_scroll_anchors_the_leader_on_two_layouts() {
    let Some(bytes) = testrom::load() else { return };
    let rom = Rom::parse(bytes).unwrap();
    let archive = read(&rom, map_screen::ARCHIVE);
    let (ncer, ncgr, nclr) = (
        read(&rom, map_screen::SPRITE_CELLS),
        read(&rom, map_screen::SPRITE_CHARS),
        read(&rom, map_screen::SPRITE_PALETTE),
    );
    for (code, leader, pixel) in [
        ("M01", (-7.16, 16.31), (121.0, 148.0)),
        ("S01M01", (-18.52, 41.69), (43.0, 187.0)),
    ] {
        let content = map_screen::content(
            archive,
            ncer,
            ncgr,
            nclr,
            read(&rom, map_screen::tab::PACK),
            code,
        )
        .unwrap_or_else(|e| panic!("{code}: {e}"));
        let at = map_screen::project(leader, content.scale, content.corner);
        assert_eq!(at, pixel, "{code}");
        // At map load the scroll is the leader's own pixel: the picture's top-left is the
        // anchor minus it and the leader's dot is on the anchor.
        let scroll = at;
        let world = |pixel: (f32, f32)| {
            (
                (pixel.0 + content.corner.0 * 8.0) / content.scale,
                (pixel.1 + content.corner.1 * 8.0) / content.scale,
            )
        };
        let frame = map_screen::Frame::new(&content, &[leader], Some(scroll));
        assert_eq!(frame.picture_offset, map_screen::picture_offset(at));
        assert_eq!(frame.sprites[1].dst, [124.0, 92.0, 8.0, 8.0], "{code}");
        // A 20-pixel move is inside the 30-pixel dead zone: the picture holds, the dot moves.
        let moved = (at.0 + 20.0, at.1);
        assert_eq!(map_screen::follow(scroll, moved), scroll, "{code}");
        let frame = map_screen::Frame::new(&content, &[world(moved)], Some(scroll));
        assert_eq!(frame.sprites[1].dst, [144.0, 92.0, 8.0, 8.0], "{code}");
        // A 40-pixel move carries the picture by the 10 pixels past the dead zone.
        let moved = (at.0 + 40.0, at.1);
        assert_eq!(
            map_screen::follow(scroll, moved),
            (at.0 + 10.0, at.1),
            "{code}"
        );
        // The layout's backdrop tiles the 256×192 screen: 64×64 cells, four columns, three rows.
        let backdrop = content.backdrop.as_ref().expect(code);
        assert_eq!(backdrop.size(), (64, 64), "{code}");
        let tiles = map_screen::backdrop_tiles(backdrop.size(), [0.0, 0.0, 256.0, 192.0]);
        assert_eq!(tiles.len(), 12, "{code}");
    }
}

/// Whether a sheet rectangle holds a pixel with alpha.
fn has_pixels(sheet: &map_screen::Image, [x, y, w, h]: [u32; 4]) -> bool {
    (y..y + h).any(|py| {
        (x..x + w).any(|px| {
            let offset = ((py * sheet.width + px) * 4 + 3) as usize;
            sheet.rgba.get(offset).is_some_and(|&a| a != 0)
        })
    })
}

fn load(rom: &Rom<'_>, code: &str) -> map_screen::Content {
    map_screen::content(
        read(rom, map_screen::ARCHIVE),
        read(rom, map_screen::SPRITE_CELLS),
        read(rom, map_screen::SPRITE_CHARS),
        read(rom, map_screen::SPRITE_PALETTE),
        read(rom, map_screen::tab::PACK),
        code,
    )
    .unwrap_or_else(|e| panic!("{code}: {e}"))
}

/// The mode-0 loader's kind rule (`0x02021578`) on the whole map list, and the layouts it sends
/// to modes 3 and 1 (`docs/re/minimap.md` § 4.3): every kind-0 plan is 256×224 with its corner at
/// tile row −14, which is what makes the pan's rest position the centred picture; the only
/// kind-7 plan (`O00`) is 256×192, the screen's size.
#[test]
fn the_kind_layouts_fit_their_draw_modes() {
    let Some(bytes) = testrom::load() else { return };
    let rom = Rom::parse(bytes).unwrap();
    let table = Table::parse(read(&rom, maplist::PATH)).unwrap();
    let list = MapList::parse(&table).unwrap();
    let (mut pans, mut fixed, mut scrolls) = (0, Vec::new(), 0);
    for record in &list.records {
        let Ok(code) = core::str::from_utf8(record.code) else {
            continue;
        };
        let Ok(content) = map_screen::content(
            read(&rom, map_screen::ARCHIVE),
            read(&rom, map_screen::SPRITE_CELLS),
            read(&rom, map_screen::SPRITE_CHARS),
            read(&rom, map_screen::SPRITE_PALETTE),
            read(&rom, map_screen::tab::PACK),
            code,
        ) else {
            continue;
        };
        match map_screen::Mode::of_kind(record.byte_c & 0xf) {
            map_screen::Mode::Pan => {
                assert_eq!(content.picture.size(), (256, 224), "{code}");
                assert_eq!(content.corner, (-16.0, -14.0), "{code}");
                assert!([1.0, 0.666].contains(&content.scale), "{code}");
                // At the rest the pan is 0 and the picture's top is 8 × −14 + 96 = −16.
                let view = map_screen::View::new(map_screen::Mode::Pan, &content, (0.0, 0.0));
                assert_eq!(view.pan(), 0, "{code}");
                assert_eq!(
                    view.frame(&content, &[]).picture_offset,
                    (0.0, -16.0),
                    "{code}"
                );
                pans += 1;
            }
            map_screen::Mode::Fixed => fixed.push((code.to_owned(), content.picture.size())),
            map_screen::Mode::Scroll => scrolls += 1,
        }
    }
    println!(
        "{pans} maps pan, {} are fixed, {scrolls} scroll",
        fixed.len()
    );
    assert_eq!(fixed, [("O00".to_owned(), (256, 192))]);
    assert_eq!(pans, 56);
    assert!(scrolls > 300, "{scrolls}");
}

/// Mode 3 on the field plans: the picture rests centred while the leader is within 55 pixels
/// north and 30 south of the centre line, then follows it; the leader's dot sits on row 126 when
/// the pan tracks (`0x0202556c`, `docs/re/minimap.md` § 4.3).
#[test]
fn the_pan_follows_the_leader_on_the_field_plans() {
    let Some(bytes) = testrom::load() else { return };
    let rom = Rom::parse(bytes).unwrap();
    for code in ["F01", "F15"] {
        let content = load(&rom, code);
        let scale = map_screen::scale_fx(content.scale);
        // World z for a given pixel row, as the game's positions reach the pixel.
        let world = |pixel: f32| pixel / content.scale + 0.01;
        let mut view = map_screen::View::new(map_screen::Mode::Pan, &content, (0.0, world(10.0)));
        for z in [10.0, -40.0, 29.0] {
            view.step(&content, (0.0, world(z)));
            assert_eq!(view.pan(), 0, "{code} z {z}");
            let frame = view.frame(&content, &[(0.0, world(z))]);
            assert_eq!(frame.picture_offset, (0.0, -16.0), "{code}");
        }
        // South of the zone the pan follows and the dot holds the 126th row.
        let (mut view, z) = (
            map_screen::View::new(map_screen::Mode::Pan, &content, (0.0, world(100.0))),
            world(100.0),
        );
        for _ in 0..2 {
            view.step(&content, (0.0, z));
        }
        let pan = map_screen::object_pixel(view.pan(), scale);
        let leader = map_screen::object_pixel(map_screen::fx(z), scale);
        assert!((leader - pan - 30).abs() <= 1, "{code}: {leader} {pan}");
        let frame = view.frame(&content, &[(0.0, z)]);
        assert_eq!(
            frame.picture_offset,
            (0.0, (-112 + 96 - pan) as f32),
            "{code}"
        );
        assert_eq!(
            frame.sprites[1].dst[1] + 4.0,
            (leader - pan + 96) as f32,
            "{code}"
        );
        // North of the zone the leader sits 55 rows above the anchor, row 41.
        let mut view = map_screen::View::new(map_screen::Mode::Pan, &content, (0.0, world(-90.0)));
        for _ in 0..3 {
            view.step(&content, (0.0, world(-90.0)));
        }
        let pan = map_screen::object_pixel(view.pan(), scale);
        let leader = map_screen::object_pixel(map_screen::fx(world(-90.0)), scale);
        assert!((leader - pan + 55).abs() <= 1, "{code}: {leader} {pan}");
    }
}

/// Mode 1 on `O00`: the plan fills the screen from its top-left whatever the leader does, and the
/// dots stay on their picture pixels (`0x02024e88`).
#[test]
fn mode_1_keeps_the_plan_on_the_screen() {
    let Some(bytes) = testrom::load() else { return };
    let rom = Rom::parse(bytes).unwrap();
    let content = load(&rom, "O00");
    let mut view = map_screen::View::new(map_screen::Mode::Fixed, &content, (0.0, 0.0));
    for leader in [(0.0, 0.0), (50.0, -30.0), (-80.0, 70.0)] {
        view.step(&content, leader);
        let frame = view.frame(&content, &[leader]);
        assert_eq!(frame.picture_offset, (0.0, 0.0));
        // One texel per pixel and the scale-1 plan: the dot's centre is the position less the
        // corner (−16, −12) tiles, truncated.
        let centre = (leader.0 as i32 + 128, leader.1 as i32 + 96);
        assert_eq!(
            frame.sprites[1].dst,
            [(centre.0 - 4) as f32, (centre.1 - 4) as f32, 8.0, 8.0]
        );
    }
}

/// A map's area names in English: `mapname_en.bin` of `data/map/mapname.gp2`.
fn area_names(rom: &Rom<'_>) -> Vec<u8> {
    let archive = Gpc2::parse(read(rom, tab::NAMES_ARCHIVE)).unwrap();
    let entry = archive.find("mapname_en.bin").expect("mapname_en.bin");
    archive.member(entry).unwrap().into_owned()
}

fn font<'a>(rom: &Rom<'a>, id: FontId) -> Font<'a> {
    let name = id.name();
    Font::parse(
        read(rom, &format!("data/pack_lv5/fi_{name}.bin")),
        read(rom, &format!("data/pack_lv5/fd_{name}.bin")),
        id,
    )
    .unwrap()
}

/// The area tab decoded from `obj_mm.pac` (`docs/re/minimap.md` § 3.2): cells `0x18`-`0x1a`,
/// palette 8, the capture's 56-pixel plate for a 40-pixel body — a leather plate with a light
/// double edge on rows 1 and 14 and four clear corner pixels.
#[test]
fn the_area_tab_decodes_from_the_pack() {
    let Some(bytes) = testrom::load() else { return };
    let rom = Rom::parse(bytes).unwrap();
    let tab = Tab::parse(read(&rom, tab::PACK)).unwrap();
    let image = tab.image(40).unwrap();
    assert_eq!((image.width, image.height), (56, 16));
    let pixel = |x: u32, y: u32| {
        let at = ((y * image.width + x) * 4) as usize;
        [
            image.rgba[at],
            image.rgba[at + 1],
            image.rgba[at + 2],
            image.rgba[at + 3],
        ]
    };
    // Colour 0 is clear: exactly the four outer corners of the caps; every other pixel is paper.
    let clear: Vec<(u32, u32)> = (0..16)
        .flat_map(|y| (0..56).map(move |x| (x, y)))
        .filter(|&(x, y)| pixel(x, y)[3] == 0)
        .collect();
    assert_eq!(clear, [(0, 0), (55, 0), (0, 15), (55, 15)]);
    // The light edge is palette 8's colour 6 (BGR555 `0x1a5a`) along rows 1 and 14 of the body.
    let edge = nds_rom::nitro2d::colour_rgba(0x1a5a);
    for x in 8..48 {
        assert_eq!(pixel(x, 1), edge, "x {x} row 1");
        assert_eq!(pixel(x, 14), edge, "x {x} row 14");
    }
    // The fill is colour 3 (`0x150c`) at the body's third pixel of row 0.
    assert_eq!(pixel(10, 0), nds_rom::nitro2d::colour_rgba(0x150c));
    // The DS panel shows a 5-bit channel `c` as `(2c << 2) | (2c >> 4)`: the capture's
    // measured edge (211, 146, 48) and fill (97, 65, 40) are these two colours.
    let ds = |colour: u16| {
        [0, 5, 10].map(|shift| {
            let c = u32::from((colour >> shift) & 31) * 2;
            ((c << 2) | (c >> 4)) as u8
        })
    };
    assert_eq!(ds(0x1a5a), [211, 146, 48]);
    assert_eq!(ds(0x150c), [97, 65, 40]);
}

/// The capture's tab (`build/evidence/j4-bottom-screen-re/field-church.png`, Stornway's church,
/// map id 109) is 56 pixels wide from x = 200: its name is the `mapname` record of the map id,
/// and its width in one of the two fonts makes a 40-pixel body.
#[test]
fn the_area_name_sizes_the_tab_like_the_capture() {
    let Some(bytes) = testrom::load() else { return };
    let rom = Rom::parse(bytes).unwrap();
    let names = area_names(&rom);
    let names = Table::parse(&names).unwrap();
    let name = tab::area_name(&names, 109).expect("map 109 has a name");
    assert_eq!(name, b"Stornway");
    // `Font_MeasureString(.., 0)` is the small font (`s7`): 38 pixels, a 40-pixel body, the
    // capture's plate from x = 200 with the name's pen one pixel into the body. The message
    // font would make it 47 pixels and a plate from 192.
    let small = font(&rom, FontId::Small).measure(name) as u32;
    let place = Tab::place(small).unwrap();
    assert_eq!(
        (small, place.dst, place.label),
        (38, [200, 0, 56, 16], (209, 3))
    );
    let message = font(&rom, FontId::Message).measure(name) as u32;
    assert_eq!(Tab::place(message).unwrap().dst[0], 192);
}

/// `Content::with_area_tab` on Stornway's church: the capture's plate (56 wide from x = 200)
/// with the name's white pixels inside the body only, none on the ids the original gives no tab.
#[test]
fn the_named_tab_is_the_plate_with_the_name_in_it() {
    let Some(bytes) = testrom::load() else { return };
    let rom = Rom::parse(bytes).unwrap();
    let names = area_names(&rom);
    let names = Table::parse(&names).unwrap();
    let small = font(&rom, FontId::Small);
    let plate = Tab::parse(read(&rom, tab::PACK)).unwrap();
    let content = load(&rom, "C01M09").with_area_tab(&plate, &names, &small, 109);
    let sprite = content.tab.expect("Stornway has a tab");
    assert_eq!(sprite.place.dst, [200, 0, 56, 16]);
    let [sx, sy, w, h] = sprite.src;
    let white = |x: u32, y: u32| {
        let at = (((sy + y) * content.sprites.width + sx + x) * 4) as usize;
        content.sprites.rgba[at..at + 4] == [255; 4]
    };
    let inked: Vec<(u32, u32)> = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .filter(|&(x, y)| white(x, y))
        .collect();
    assert!(!inked.is_empty());
    // The name's pen is (209, 3) on the screen: inside the plate's body (x 8..48), rows 3 and down.
    assert!(
        inked
            .iter()
            .all(|&(x, y)| (9..48).contains(&x) && (3..13).contains(&y))
    );
    // Without a name pass the plate is the same pixels minus the name's.
    let bare = load(&rom, "C01M09").with_tab(&plate, 38);
    let diff = |a: &map_screen::Content, b: &map_screen::Content| {
        a.sprites
            .rgba
            .chunks(4)
            .zip(b.sprites.rgba.chunks(4))
            .filter(|(a, b)| a != b)
            .count()
    };
    assert_eq!(diff(&content, &bare), inked.len());
    // No tab for the world map's id, and none for an id without a name record.
    assert!(
        load(&rom, "O00")
            .with_area_tab(&plate, &names, &small, 10000)
            .tab
            .is_none()
    );
    assert!(
        load(&rom, "C01M09")
            .with_area_tab(&plate, &names, &small, 65000)
            .tab
            .is_none()
    );
}

/// The tab's name over the whole map list (`docs/re/minimap.md` § 3.2): every map that draws a
/// map screen and is not in the original's no-tab id ranges has a name record, and no name is
/// wider than the plate's 144-pixel body, so the marquee never runs on this ROM's English text.
#[test]
fn every_drawn_map_has_an_area_name() {
    let Some(bytes) = testrom::load() else { return };
    let rom = Rom::parse(bytes).unwrap();
    let names = area_names(&rom);
    let names = Table::parse(&names).unwrap();
    let small = font(&rom, FontId::Small);
    let archive = read(&rom, map_screen::ARCHIVE);
    let (ncer, ncgr, nclr) = (
        read(&rom, map_screen::SPRITE_CELLS),
        read(&rom, map_screen::SPRITE_CHARS),
        read(&rom, map_screen::SPRITE_PALETTE),
    );
    let table = Table::parse(read(&rom, maplist::PATH)).unwrap();
    let list = MapList::parse(&table).unwrap();
    let (mut drawn, mut named, mut widest) = (0, 0, 0);
    let (mut unnamed, mut excluded) = (Vec::new(), Vec::new());
    for record in &list.records {
        let Ok(code) = core::str::from_utf8(record.code) else {
            continue;
        };
        if map_screen::content(
            archive,
            ncer,
            ncgr,
            nclr,
            read(&rom, map_screen::tab::PACK),
            code,
        )
        .is_err()
        {
            continue;
        }
        drawn += 1;
        if matches!(record.id, 10000 | 10100 | 40001..=41505) {
            excluded.push((code.to_owned(), record.id));
            continue;
        }
        match tab::area_name(&names, record.id) {
            Some(name) => {
                named += 1;
                widest = widest.max(small.measure(name));
            }
            None => unnamed.push((code.to_owned(), record.id)),
        }
    }
    println!("{drawn} drawn, {named} named, widest {widest} px; no tab: {excluded:?}");
    assert!(unnamed.is_empty(), "no name record: {unnamed:?}");
    assert_eq!((drawn, named), (418, 412));
    assert_eq!(excluded.len(), 6);
    assert!(
        widest <= tab::BODY_MAX as i32,
        "{widest} px does not fit the body"
    );
}

/// Writes one capture per mode as PNGs when `DQ9_EVIDENCE_DIR` is set: the frame composed on the
/// CPU from the same rectangles the renderer draws.
#[test]
fn captures_of_the_modes() {
    let Some(dir) = std::env::var_os("DQ9_EVIDENCE_DIR") else {
        return;
    };
    let Some(bytes) = testrom::load() else { return };
    let rom = Rom::parse(bytes).unwrap();
    let dir = std::path::PathBuf::from(dir);
    std::fs::create_dir_all(&dir).unwrap();
    let steps = |view: &mut map_screen::View, content: &map_screen::Content, z: f32, n: usize| {
        for _ in 0..n {
            view.step(content, (0.0, z));
        }
    };
    // Mode 3: the plan at rest, then the leader south and north of the zone.
    let content = load(&rom, "F01");
    for (name, z) in [
        ("F01-rest", 10.0),
        ("F01-south", 100.0),
        ("F01-north", -90.0),
    ] {
        let mut view = map_screen::View::new(map_screen::Mode::Pan, &content, (0.0, z));
        steps(&mut view, &content, z, 3);
        let frame = view.frame(&content, &[(0.0, z)]);
        write_png(
            &dir.join(format!("mode3-{name}.png")),
            &compose(&content, &frame),
        );
    }
    // Mode 1: the kind-7 plan.
    let content = load(&rom, "O00");
    let view = map_screen::View::new(map_screen::Mode::Fixed, &content, (0.0, 0.0));
    let frame = view.frame(&content, &[(0.0, 0.0), (30.0, 20.0)]);
    write_png(&dir.join("mode1-O00.png"), &compose(&content, &frame));
    // Mode 0 for comparison: the village with the leader at its road mark.
    let content = load(&rom, "M01");
    let leader = (-7.16, 16.31);
    let view = map_screen::View::new(map_screen::Mode::Scroll, &content, leader);
    let frame = view.frame(&content, &[leader]);
    write_png(&dir.join("mode0-M01.png"), &compose(&content, &frame));
}

/// Writes the area tab's captures when `DQ9_EVIDENCE_DIR` is set: Stornway's church (map 109,
/// `C01M09`) with its plate and the name `Content::with_area_tab` stamps, and the plate alone, to compare with the original's capture pixel for pixel.
#[test]
fn capture_of_the_area_tab() {
    let Some(dir) = std::env::var_os("DQ9_EVIDENCE_DIR") else {
        return;
    };
    let Some(bytes) = testrom::load() else { return };
    let rom = Rom::parse(bytes).unwrap();
    let dir = std::path::PathBuf::from(dir);
    std::fs::create_dir_all(&dir).unwrap();
    let names = area_names(&rom);
    let names = Table::parse(&names).unwrap();
    let small = font(&rom, FontId::Small);
    let plate = Tab::parse(read(&rom, tab::PACK)).unwrap();
    let content = load(&rom, "C01M09").with_area_tab(&plate, &names, &small, 109);
    let place = content.tab.unwrap().place;
    let leader = (0.0, 0.0);
    let view = map_screen::View::new(map_screen::Mode::Scroll, &content, leader);
    let screen = compose(&content, &view.frame(&content, &[leader]));
    write_png(&dir.join("tab-C01M09.png"), &screen);
    // The plate alone, cut from the composed screen.
    let [x, y, w, h] = place.dst;
    let mut cut = map_screen::Image {
        width: w,
        height: h,
        rgba: Vec::new(),
    };
    for row in y..y + h {
        let from = ((row * screen.width + x) * 4) as usize;
        cut.rgba
            .extend_from_slice(&screen.rgba[from..from + (w * 4) as usize]);
    }
    write_png(&dir.join("tab-plate-Stornway.png"), &cut);
}

/// The frame's quads blitted into a 256×192 RGBA image, bottom layer first.
fn compose(content: &map_screen::Content, frame: &map_screen::Frame) -> map_screen::Image {
    let (w, h) = map_screen::SCREEN;
    let mut out = map_screen::Image {
        width: w,
        height: h,
        rgba: [0, 0, 0, 255].repeat((w * h) as usize),
    };
    let put =
        |out: &mut map_screen::Image, source: &map_screen::Image, from: [i32; 2], to: [i32; 4]| {
            for y in 0..to[3] {
                for x in 0..to[2] {
                    let (sx, sy) = (from[0] + x, from[1] + y);
                    let (dx, dy) = (to[0] + x, to[1] + y);
                    if sx < 0 || sy < 0 || sx >= source.width as i32 || sy >= source.height as i32 {
                        continue;
                    }
                    if dx < 0 || dy < 0 || dx >= w as i32 || dy >= h as i32 {
                        continue;
                    }
                    let s = ((sy as u32 * source.width + sx as u32) * 4) as usize;
                    if source.rgba[s + 3] == 0 {
                        continue;
                    }
                    let d = ((dy as u32 * w + dx as u32) * 4) as usize;
                    out.rgba[d..d + 4].copy_from_slice(&source.rgba[s..s + 4]);
                }
            }
        };
    if let Some(backdrop) = &content.backdrop {
        for (dst, uv) in map_screen::backdrop_tiles(backdrop.size(), [0.0, 0.0, w as f32, h as f32])
        {
            let _ = uv;
            put(&mut out, backdrop, [0, 0], dst.map(|v| v as i32));
        }
    }
    let dst = map_screen::picture_dst(frame.picture, frame.picture_offset);
    put(
        &mut out,
        &content.picture,
        [0, 0],
        [dst[0] as i32, dst[1] as i32, dst[2] as i32, dst[3] as i32],
    );
    for sprite in &frame.sprites {
        let [sx, sy, ..] = sprite.src;
        put(
            &mut out,
            &content.sprites,
            [sx as i32, sy as i32],
            sprite.dst.map(|v| v as i32),
        );
    }
    out
}

/// A minimal PNG (stored deflate blocks) of an RGBA image.
fn write_png(path: &std::path::Path, image: &map_screen::Image) {
    fn crc(bytes: &[u8]) -> u32 {
        let mut c = 0xFFFF_FFFFu32;
        for &b in bytes {
            c ^= u32::from(b);
            for _ in 0..8 {
                c = (c >> 1) ^ (0xEDB8_8320 & (c & 1).wrapping_neg());
            }
        }
        !c
    }
    fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
        out.extend((data.len() as u32).to_be_bytes());
        let mut body = kind.to_vec();
        body.extend(data);
        out.extend(&body);
        out.extend(crc(&body).to_be_bytes());
    }
    let mut raw = Vec::new();
    for row in image.rgba.chunks((image.width * 4) as usize) {
        raw.push(0);
        raw.extend(row);
    }
    let mut z = vec![0x78, 0x01];
    let blocks: Vec<&[u8]> = raw.chunks(65535).collect();
    for (i, block) in blocks.iter().enumerate() {
        z.push(u8::from(i + 1 == blocks.len()));
        z.extend((block.len() as u16).to_le_bytes());
        z.extend((!(block.len() as u16)).to_le_bytes());
        z.extend(*block);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in &raw {
        a = (a + u32::from(byte)) % 65521;
        b = (b + a) % 65521;
    }
    z.extend(((b << 16) | a).to_be_bytes());
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut head = Vec::new();
    head.extend(image.width.to_be_bytes());
    head.extend(image.height.to_be_bytes());
    head.extend([8, 6, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &head);
    chunk(&mut out, b"IDAT", &z);
    chunk(&mut out, b"IEND", &[]);
    std::fs::write(path, out).unwrap();
}

/// The 8×8 block at `src`, as RGBA pixels.
fn block(sheet: &map_screen::Image, [x, y, w, h]: [u32; 4]) -> Vec<[u8; 4]> {
    let mut out = Vec::with_capacity((w * h) as usize);
    for py in y..y + h {
        for px in x..x + w {
            let at = ((py * sheet.width + px) * 4) as usize;
            let mut pixel = [0; 4];
            pixel.copy_from_slice(&sheet.rgba[at..at + 4]);
            out.push(pixel);
        }
    }
    out
}

/// The party dot's rule, read from the mode-0 sprite set (`0x02021578`): `obj_mm.pac`'s cell 5
/// is one 8×8 part at tile 320, and `0x020236ec` draws it for party slot `i` with the OAM start
/// `0x58 + i` and the palette bank `4 + i` (`0x02024518` → `0x0202757c`). The pack's banks are
/// the file's own colours (blue, blue, blue, black at the fill index), not the game's four
/// (pink, green, blue, cyan, `field-church.png`): the renderer draws that art in the loose
/// `obj_minimap` dot cell's colours as the stand-in, and this test pins both.
#[test]
fn the_party_dot_is_cell_5_with_palette_4_plus_slot() {
    let Some(bytes) = testrom::load() else { return };
    let rom = Rom::parse(bytes).unwrap();
    let set = dq9_formats::minimap::SpriteSet::parse(read(&rom, "data/ani/obj_mm.pac")).unwrap();
    // The screen's metatile pool is one record per cell of this 28-cell set.
    assert_eq!(set.cells.cells.len(), 28);
    let cell = set.dot_cell().expect("cell 5 is the dot");
    assert_eq!(cell.parts.len(), 1);
    let part = cell.parts[0];
    assert_eq!((part.tile, part.palette), (320, 4));
    assert_eq!(part.shape.dimensions(part.size), Some((8, 8)));
    // The four slots: tile 320, OAM start 0x58..0x5b, palette bank 4..7.
    for slot in 0..4 {
        let dot = set.dot(slot).unwrap();
        assert_eq!(dot.tile, 320, "slot {slot}");
        assert_eq!(dot.oam, 0x58 + slot as u8, "slot {slot}");
        assert_eq!(dot.palette, 4 + slot as u8, "slot {slot}");
    }
    // Its art: a 6-pixel circle, 12 rim pixels (index 2) and 12 fill pixels (index 3).
    let indices = set.dot_indices().unwrap();
    assert_eq!(indices.iter().filter(|&&i| i == 2).count(), 12);
    assert_eq!(indices.iter().filter(|&&i| i == 3).count(), 12);
    assert_eq!(&indices[8..16], &[0, 0, 0, 2, 2, 0, 0, 0]);
    assert_eq!(&indices[24..32], &[0, 2, 3, 3, 3, 3, 2, 0]);
    // The pack's banks are the file's, not the game's colours (`docs/re/minimap.md` § 5.1).
    let fills: Vec<[u8; 4]> = (0..4).map(|s| set.dot_colours(s).unwrap()[3]).collect();
    assert_eq!(
        fills,
        [
            [115, 189, 231, 255],
            [115, 189, 231, 255],
            [115, 189, 231, 255],
            [0, 0, 0, 255]
        ]
    );
    // The stand-in the renderer draws is the same circle, one colour per slot.
    let content = load(&rom, "M01");
    let mask: Vec<bool> = indices.iter().map(|&i| i != 0).collect();
    for slot in 0..4 {
        let drawn = block(&content.sprites, map_screen::dot_src(&content, slot));
        assert_eq!(
            drawn.iter().map(|p| p[3] != 0).collect::<Vec<_>>(),
            mask,
            "slot {slot}"
        );
    }
    let first = block(&content.sprites, map_screen::dot_src(&content, 0));
    for slot in 1..4 {
        assert_ne!(
            block(&content.sprites, map_screen::dot_src(&content, slot)),
            first,
            "slot {slot}"
        );
    }
    // The colours are the stand-in file's, not the pack's stored banks: slot 1's fill pixel
    // (art index 3, row 3 column 3) is the loose cell's green, while its bank 5 keeps the blue
    // it shares with 4 and 6 (`docs/re/minimap.md` § 5.1).
    for slot in 1..4 {
        let drawn = block(&content.sprites, map_screen::dot_src(&content, slot));
        let fill = drawn[3 * 8 + 3];
        assert_ne!(fill, set.dot_colours(slot).unwrap()[3], "slot {slot}");
    }
}

/// Writes the dot capture and the cell/palette dump when `DQ9_EVIDENCE_DIR` is set: the M01 map
/// screen with a four-member party composed on the CPU from the renderer's own rectangles, and
/// `obj_mm.pac`'s cell 5 with the palette banks the code names.
#[test]
fn capture_of_the_party_dots() {
    let Some(dir) = std::env::var_os("DQ9_EVIDENCE_DIR") else {
        return;
    };
    let Some(bytes) = testrom::load() else { return };
    let rom = Rom::parse(bytes).unwrap();
    let dir = std::path::PathBuf::from(dir);
    std::fs::create_dir_all(&dir).unwrap();
    let content = load(&rom, "M01");
    let party = [(0.0, 0.0), (2.0, 0.0), (0.0, 2.0), (2.0, 2.0)];
    let view = map_screen::View::new(map_screen::Mode::Scroll, &content, party[0]);
    let frame = view.frame(&content, &party);
    write_png(&dir.join("map-dots.png"), &compose(&content, &frame));
    // The cell and the banks the record names, as the pack stores them.
    let set = dq9_formats::minimap::SpriteSet::parse(read(&rom, "data/ani/obj_mm.pac")).unwrap();
    let part = set.dot_cell().unwrap().parts[0];
    let indices = set.dot_indices().unwrap();
    let mut text = format!(
        "data/ani/obj_mm.pac: {} cells, {} tiles\ncell {} (the dot): one {}x{} part, tile {}, \
         file palette slot {}\n\nart (indices, row by row; 2 = rim, 3 = fill):\n",
        set.cells.cells.len(),
        set.chars.tile_count(),
        dq9_formats::minimap::set::DOT_CELL,
        part.shape.dimensions(part.size).unwrap().0,
        part.shape.dimensions(part.size).unwrap().1,
        part.tile,
        part.palette
    );
    for row in indices.chunks(8) {
        text.push_str(&row.iter().map(|i| char::from(b'0' + i)).collect::<String>());
        text.push('\n');
    }
    text.push_str("\nslot: cell, OAM start, palette bank, bank[3] as stored\n");
    for slot in 0..4 {
        let dot = set.dot(slot).unwrap();
        let colours = set.dot_colours(slot).unwrap();
        text.push_str(&format!(
            "{slot}: tile {}, OAM {:#04x}, palette {}, bank[3] {:?}\n",
            dot.tile, dot.oam, dot.palette, colours[3]
        ));
    }
    std::fs::write(dir.join("dot-cells.txt"), text).unwrap();
}
