//! The area tab: the plate with the area's name at the top right of the field's map screen
//! (`docs/re/minimap.md` § 3.2).
//!
//! It is three sprites of `obj_mm.pac`'s own cell bank, drawn by `0x0202428c` (`func_0202427c`)
//! after the mode-0 loader (`0x02021578`) measured the area's name. The name is the first
//! `mapname_<LG>.bin` record (kind `0x67`, `(map id, string)`) whose id is the current map's
//! (`0x0201f960`, handler table `0x020ef4e8`); the loader copies it to `+0xba2` and measures it
//! with `Font_MeasureString(.., 0)` (`0x020420f8`; font 0 is the small `s7`) into `+0xbe4`.
//! With `w` that width rounded up to eight, at most `0x90`:
//!
//! | sprite | cell | OAM start | position (x, y) | what |
//! |---|---|---|---|---|
//! | left cap | `0x18` | `0x40` | `(0xf0 − w, 0)` | one 8×16 part |
//! | body | `0x19` | `0x41` | `(0xf8 − w, 0)` | 18 parts of 8×16; the first `w / 8` are drawn (`+0x4d0` is the cell's part count) |
//! | right cap | `0x1a` | `0x53` | `(0xf8, 0)` | one 8×16 part |
//!
//! All name palette 8 of the pack's `NCLR`, so the plate is `w + 16` pixels wide and its right
//! edge is the screen's (`0xf8 + 8 = 256`). `0x0202310c` typesets the name into the body's 18
//! tiles in palette index `0xf` (white, over the tile's own pixels, the font strip's row 0 at
//! the pen's row) with the pen at `(x, 3)`: `x = (w − width) / 2` when the name fits `0x90`
//! pixels, else minus the marquee offset `+0xbe8` (`0x020275f4`: after 16 frames it advances a
//! pixel a frame, wraps to `−0x90` and stops at 0). No name (`+0xba2` empty) draws no plate;
//! maps whose id is in `[40001, 41505]` (`0x0201b588`) or is 10000 or 10100 draw none either.

use dq9_formats::Table;
use dq9_formats::minimap::Pac;
use dq9_formats::table::Value;
use nds_rom::nitro2d::{Cell, Ncer, Ncgr, Nclr};

use super::{Error, Image};

/// The pack holding the plate's cells, characters and palettes (`0x02021578`: the pack the
/// mode-0 loader queues from `data/ani/obj_mm.pac`).
pub const PACK: &str = "data/ani/obj_mm.pac";
/// The pack's members, in the pack's own order.
pub const CELLS: &str = "obj_mm.NCER";
pub const CHARS: &str = "obj_mm.NCGR";
pub const PALETTES: &str = "obj_mm.NCLR";
/// The cells of the three sprites (`0x0202428c`'s second argument: the metatile index).
pub const LEFT_CELL: usize = 0x18;
pub const BODY_CELL: usize = 0x19;
pub const RIGHT_CELL: usize = 0x1a;
/// The palette slot every part of the three cells names.
pub const PALETTE: u16 = 8;
/// The plate's height: every part is 8×16.
pub const HEIGHT: u32 = 16;
/// A cap's width.
pub const CAP: u32 = 8;
/// The body's widest drawn width: its 18 parts of 8 pixels (`0x0202428c` clamps to `0x90`).
pub const BODY_MAX: u32 = 0x90;
/// The right cap's left edge, which is also where the body ends (`0xf8`).
pub const RIGHT_X: u32 = 0xf8;
/// The pen's row inside the plate (`0x0202310c` passes 3).
pub const LABEL_Y: i32 = 3;

/// The archive holding the area names: one `mapname_<LG>.bin` record table per language
/// (`0x02021578` queues `mapname_<LG>.bin` of `data/map/mapname.gp2`).
pub const NAMES_ARCHIVE: &str = "data/map/mapname.gp2";
/// The record kind of an area name: `(map id, string)` (handler `0x0201f960`, table `0x020ef4e8`;
/// kinds `0x64`-`0x66` are a date, a revision and a count the loader ignores).
pub const NAME_KIND: u16 = 0x67;

/// Whether the original draws the tab on `map_id` at all: not for the ids 10000 and 10100
/// (`0x020243c4` and its successor) nor for `40001..=41505` (`0x0201b588`), which take the floor
/// marks of `0x02024010` instead.
pub const fn has_tab(map_id: u16) -> bool {
    !matches!(map_id, 10000 | 10100 | 40001..=41505)
}

/// The area name of `map_id`: the string of the first name record with that id
/// (`0x0201f960` keeps the first match). `None` when no record names the map, which draws no
/// tab.
pub fn area_name<'a>(names: &Table<'a>, map_id: u16) -> Option<&'a [u8]> {
    names
        .records
        .iter()
        .filter(|record| record.kind == NAME_KIND)
        .find(|record| {
            record
                .values
                .first()
                .is_some_and(|id| id.int() == u32::from(map_id))
        })
        .and_then(|record| match record.values.get(1)? {
            Value::Str(name) => *name,
            _ => None,
        })
}

/// The plate's three sprites, decoded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tab {
    left: Image,
    body: Image,
    right: Image,
}

/// Where the plate and its label fall on the screen for one name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    /// The plate, caps included: `(x, 0, w + 16, 16)`.
    pub dst: [u32; 4],
    /// The body the label is typeset into and clipped to: `(0xf8 − w, 0, w, 16)`.
    pub body: [u32; 4],
    /// The label's pen position: `(body x + (w − width) / 2, 3)`; at the body's left when the
    /// name is wider than the body, where the original scrolls it (not modelled).
    pub label: (i32, i32),
    /// The name is wider than [`BODY_MAX`]: the original scrolls it through the body.
    pub scrolls: bool,
}

impl Tab {
    /// Decodes the three cells from the pack's members (`obj_mm.NCER`, `.NCGR`, `.NCLR`).
    ///
    /// # Errors
    /// [`Error::Format`] with the datum that is missing or not what the plate needs: a member,
    /// a cell, an affine or forbidden part, a tile or the palette slot.
    pub fn parse(pack: &[u8]) -> Result<Self, Error> {
        let fail = |what: String| Error::Format(format!("{PACK}: {what}"));
        let pack = Pac::parse(pack).map_err(|e| fail(e.to_string()))?;
        let member = |name: &str| {
            pack.find(name)
                .map(|m| m.data)
                .ok_or_else(|| fail(format!("no {name} member")))
        };
        let cells = Ncer::parse(member(CELLS)?).map_err(|e| fail(format!("{CELLS}: {e}")))?;
        let chars = Ncgr::parse(member(CHARS)?).map_err(|e| fail(format!("{CHARS}: {e}")))?;
        let palettes =
            Nclr::parse(member(PALETTES)?).map_err(|e| fail(format!("{PALETTES}: {e}")))?;
        let colours = palettes
            .palette(PALETTE)
            .ok_or_else(|| fail(format!("no palette slot {PALETTE}")))?;
        // Tile numbers count `32 << mapping` bytes; the plate's pack is mapping 0.
        if cells.tile_bytes().map_err(|e| fail(e.to_string()))? != 32 {
            return Err(fail(
                "character mapping is not one tile a number".to_owned(),
            ));
        }
        let cell = |index: usize, width: u32| {
            let cell = cells
                .cells
                .get(index)
                .ok_or_else(|| fail(format!("no cell {index:#x}")))?;
            draw(cell, width, &chars, colours).map_err(fail)
        };
        Ok(Self {
            left: cell(LEFT_CELL, CAP)?,
            body: cell(BODY_CELL, BODY_MAX)?,
            right: cell(RIGHT_CELL, CAP)?,
        })
    }

    /// The plate's body width for a name `label_width` pixels wide: the width rounded up to
    /// eight and clamped to [`BODY_MAX`] (`0x0202428c`).
    pub const fn body_width(label_width: u32) -> u32 {
        let rounded = (label_width + 7) & !7;
        if rounded > BODY_MAX {
            BODY_MAX
        } else {
            rounded
        }
    }

    /// The plate and label positions for a name `label_width` pixels wide, or `None` when the
    /// name is empty (the original draws no plate then).
    pub const fn place(label_width: u32) -> Option<Place> {
        if label_width == 0 {
            return None;
        }
        let w = Self::body_width(label_width);
        let scrolls = label_width > BODY_MAX;
        // `0x0202310c`: `((width + 7 & !7) − width) >> 1` while the name fits, else `−scroll`.
        let pen = if scrolls {
            0
        } else {
            (((label_width + 7) & !7) - label_width) >> 1
        };
        let body_x = RIGHT_X - w;
        Some(Place {
            dst: [body_x - CAP, 0, w + 2 * CAP, HEIGHT],
            body: [body_x, 0, w, HEIGHT],
            label: ((body_x + pen) as i32, LABEL_Y),
            scrolls,
        })
    }

    /// The plate without its label: left cap, the body's first `w / 8` parts, right cap, laid
    /// side by side. `None` for an empty name.
    pub fn image(&self, label_width: u32) -> Option<Image> {
        let place = Self::place(label_width)?;
        let w = place.body[2];
        let width = w + 2 * CAP;
        let mut rgba = vec![0u8; (width * HEIGHT * 4) as usize];
        let mut put = |piece: &Image, x: u32, columns: u32| {
            for y in 0..HEIGHT {
                for column in 0..columns {
                    let from = ((y * piece.width + column) * 4) as usize;
                    let to = ((y * width + x + column) * 4) as usize;
                    rgba[to..to + 4].copy_from_slice(&piece.rgba[from..from + 4]);
                }
            }
        };
        put(&self.left, 0, CAP);
        put(&self.body, CAP, w);
        put(&self.right, CAP + w, CAP);
        Some(Image {
            width,
            height: HEIGHT,
            rgba,
        })
    }
}

/// A cell's parts drawn into a `width`×16 image: each part's tiles run consecutively in the
/// one-dimensional character mapping, row by row (`Nitro2D_DrawMetatile`), colour 0 clear.
fn draw(cell: &Cell, width: u32, chars: &Ncgr<'_>, colours: &[[u8; 4]]) -> Result<Image, String> {
    let mut rgba = vec![0u8; (width * HEIGHT * 4) as usize];
    for (index, part) in cell.parts.iter().enumerate() {
        if part.affine.is_some() || part.flip_x || part.flip_y {
            return Err(format!("part {index} is affine or flipped"));
        }
        let (w, h) = part
            .shape
            .dimensions(part.size)
            .ok_or_else(|| format!("part {index} has the forbidden shape"))?;
        if part.palette != PALETTE as u8 {
            return Err(format!("part {index} names palette {}", part.palette));
        }
        let (w, h) = (u32::from(w), u32::from(h));
        for ty in 0..h / 8 {
            for tx in 0..w / 8 {
                let tile = usize::from(part.tile) + (ty * (w / 8) + tx) as usize;
                let data = chars
                    .tile(tile)
                    .ok_or_else(|| format!("part {index} names tile {tile} past the characters"))?;
                for py in 0..8u32 {
                    for px in 0..8u32 {
                        let byte = data[(py * 4 + px / 2) as usize];
                        let nibble = if px.is_multiple_of(2) {
                            byte & 0x0F
                        } else {
                            byte >> 4
                        };
                        if nibble == 0 {
                            continue;
                        }
                        let colour = colours
                            .get(usize::from(nibble))
                            .ok_or_else(|| format!("colour {nibble} past the palette"))?;
                        let x = i32::from(part.x) + (tx * 8 + px) as i32;
                        let y = i32::from(part.y) + (ty * 8 + py) as i32;
                        if x < 0 || y < 0 || x as u32 >= width || y as u32 >= HEIGHT {
                            return Err(format!("part {index} reaches outside the plate"));
                        }
                        let to = ((y as u32 * width + x as u32) * 4) as usize;
                        rgba[to..to + 4].copy_from_slice(colour);
                    }
                }
            }
        }
    }
    Ok(Image {
        width,
        height: HEIGHT,
        rgba,
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A plate of flat pieces: caps of colour 1, body of colour 2, right cap of colour 3.
    pub(crate) fn flat() -> Tab {
        let piece = |width: u32, colour: u8| Image {
            width,
            height: HEIGHT,
            rgba: [colour, 0, 0, 255].repeat((width * HEIGHT) as usize),
        };
        Tab {
            left: piece(CAP, 1),
            body: piece(BODY_MAX, 2),
            right: piece(CAP, 3),
        }
    }

    #[test]
    fn the_body_is_the_name_rounded_up_to_eight_and_clamped() {
        for (name, body) in [
            (1, 8),
            (8, 8),
            (9, 16),
            (40, 40),
            (41, 48),
            (144, 144),
            (145, 144),
            (400, 144),
        ] {
            assert_eq!(Tab::body_width(name), body, "name {name}");
        }
    }

    #[test]
    fn the_plate_keeps_the_screens_right_edge() {
        // The capture's "Stornway": a 40-pixel body, 56 pixels of plate from x = 200.
        let place = Tab::place(40).unwrap();
        assert_eq!(place.dst, [200, 0, 56, 16]);
        assert_eq!(place.body, [208, 0, 40, 16]);
        assert_eq!(place.label, (208, 3));
        assert!(!place.scrolls);
        assert_eq!(place.dst[0] + place.dst[2], 256);
    }

    #[test]
    fn the_name_is_centred_in_the_rounded_body() {
        // 37 pixels in a 40-pixel body: `(40 - 37) >> 1` = 1.
        assert_eq!(Tab::place(37).unwrap().label.0, 209);
        // 34 → body 40, `(40 - 34) >> 1` = 3.
        assert_eq!(Tab::place(34).unwrap().label.0, 211);
    }

    #[test]
    fn a_wide_name_fills_the_body_and_scrolls() {
        let place = Tab::place(200).unwrap();
        assert_eq!(place.body, [104, 0, 144, 16]);
        assert_eq!(place.dst, [96, 0, 160, 16]);
        assert_eq!(place.label, (104, 3));
        assert!(place.scrolls);
        // Exactly the body's width still fits.
        assert!(!Tab::place(144).unwrap().scrolls);
    }

    #[test]
    fn the_no_tab_ids_are_the_originals() {
        for id in [10000, 10100, 40001, 41105, 41505] {
            assert!(!has_tab(id), "{id}");
        }
        for id in [0, 109, 1100, 9999, 10001, 40000, 41506] {
            assert!(has_tab(id), "{id}");
        }
    }

    #[test]
    fn no_name_draws_no_plate() {
        assert_eq!(Tab::place(0), None);
        assert_eq!(flat().image(0), None);
    }

    #[test]
    fn the_image_is_cap_body_cap() {
        let image = flat().image(17).unwrap();
        // 17 → body 24: 8 + 24 + 8.
        assert_eq!((image.width, image.height), (40, 16));
        let red = |x: u32, y: u32| image.rgba[((y * image.width + x) * 4) as usize];
        assert_eq!([red(0, 0), red(7, 15)], [1, 1]);
        assert_eq!([red(8, 0), red(31, 15)], [2, 2]);
        assert_eq!([red(32, 0), red(39, 15)], [3, 3]);
    }
}
