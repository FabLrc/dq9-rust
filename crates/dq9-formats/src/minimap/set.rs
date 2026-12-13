//! The map screen's sprite set: `data/ani/obj_mm.pac`, the pack the mode-0 loader
//! (`0x02021578`) hands to `OBJSpriteSet::LoadFromPAC` (`0x02020afc`).
//!
//! The screen draws its party marks out of this set's 28-cell metatile pool (step 2 resets
//! `0x1c` records at `+0xe8`), not out of the loose `data/ani/obj_minimap` files: the ARM9
//! holds no `obj_minimap` string. The party dot is the pool's cell 5, drawn by `0x020236ec`'s
//! record (`0x02024518` passes it to `0x0202757c`): one 8×8 part, tile 320, with the OAM start
//! `0x58 + party slot` and the palette bank `4 + party slot` (see [`SpriteSet::dot`]).
//!
//! The palette bank is the character's colour at run time: the pack's own banks 4-7 hold blue,
//! blue, blue and black at the dot's fill index, while the game's four dots are pink, green,
//! blue and cyan (`docs/re/minimap.md` § 5). The reader exposes the banks as stored; which
//! colour the original puts in them is [unknown].

use nds_rom::nitro2d::{Cell, Ncer, Ncgr, Nclr};
use nds_rom::{Error, Result};

use super::Pac;

/// The pack path the mode-0 loader queues (`0x02021578` step 0, `0x020ef5a5`).
pub const SPRITE_PACK: &str = "data/ani/obj_mm.pac";
/// Member names of the pack's three Nitro 2D files.
pub const CELLS_MEMBER: &str = "obj_mm.NCER";
pub const CHARS_MEMBER: &str = "obj_mm.NCGR";
pub const PALETTE_MEMBER: &str = "obj_mm.NCLR";

/// The pool cell of the party dot (`0x020236ec`: `mov r0,#0x5; strb r0,[record,#0xc]`), one
/// 8×8 part.
pub const DOT_CELL: usize = 5;
/// The palette bank of the first party slot: the record's palette is `4 + slot`
/// (`ldrsh r2,[object,#4]; add r2,#4`), and the draw applies it to the OAM palette bits when it
/// is below `0xf`.
pub const DOT_PALETTE: u8 = 4;
/// The OAM start of the first party slot: the record's 5th argument is `0x58 + slot`
/// (`0x02039874` reads `Object3D+0x1c9`, which `ov_017::02190884` sets to the slot).
pub const DOT_OAM: u8 = 0x58;

/// The map screen's sprite set, decoded from the pack's three members.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpriteSet<'a> {
    pub cells: Ncer,
    pub chars: Ncgr<'a>,
    pub palette: Nclr,
}

/// Where and in what colour the dot of one party slot is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dot {
    /// The part: one 8×8 character at [`Part::tile`].
    pub tile: u16,
    /// The palette bank the draw overrides the part's slot with.
    pub palette: u8,
    /// The OAM start the record gives the draw.
    pub oam: u8,
}

impl<'a> SpriteSet<'a> {
    /// Parses the pack and its three members.
    ///
    /// # Errors
    /// The pack does not parse, or a member is missing or not a Nitro 2D file (a parser
    /// error, never a panic).
    pub fn parse(pack: &'a [u8]) -> Result<Self> {
        let pac = Pac::parse(pack)?;
        let member = |name: &str| {
            pac.find(name)
                .map(|m| m.data)
                .ok_or_else(|| Error::NotFound(format!("{SPRITE_PACK}: {name}")))
        };
        Ok(Self {
            cells: Ncer::parse(member(CELLS_MEMBER)?)?,
            chars: Ncgr::parse(member(CHARS_MEMBER)?)?,
            palette: Nclr::parse(member(PALETTE_MEMBER)?)?,
        })
    }

    /// The cell the dot is drawn from: the pool's [`DOT_CELL`], one 8×8 part.
    pub fn dot_cell(&self) -> Option<&Cell> {
        if self.cells.cells.len() <= DOT_CELL {
            return None;
        }
        let cell = &self.cells.cells[DOT_CELL];
        match cell.parts.as_slice() {
            [part] if part.shape.dimensions(part.size)? == (8, 8) => Some(cell),
            _ => None,
        }
    }

    /// The dot of party `slot` (0 = the leader): its part, the palette bank `4 + slot` and the
    /// OAM start `0x58 + slot`. `None` when the cell is absent or `slot` has no bank (a party
    /// is four members, so slots 0-3 always do).
    pub fn dot(&self, slot: usize) -> Option<Dot> {
        let part = self.dot_cell()?.parts.first()?;
        let palette = DOT_PALETTE.checked_add(u8::try_from(slot).ok()?)?;
        let oam = DOT_OAM.checked_add(u8::try_from(slot).ok()?)?;
        Some(Dot {
            tile: part.tile,
            palette,
            oam,
        })
    }

    /// The colours of the dot's palette bank `4 + slot`, as the pack stores them: the bank the
    /// original fills with the character's colour (`docs/re/minimap.md` § 5).
    pub fn dot_colours(&self, slot: usize) -> Option<&[[u8; 4]]> {
        self.palette.palette(u16::from(self.dot(slot)?.palette))
    }

    /// The dot part's 8×8 indices, row by row (index 0 is clear, 2 the rim, 3 the fill).
    pub fn dot_indices(&self) -> Option<[u8; 64]> {
        let tile = self.dot_cell()?.parts.first()?.tile;
        let data = self.chars.tile(usize::from(tile))?;
        let mut out = [0u8; 64];
        for (y, row) in out.as_chunks_mut::<8>().0.iter_mut().enumerate() {
            for (x, pixel) in row.iter_mut().enumerate() {
                let byte = *data.get(y * 4 + x / 2)?;
                *pixel = if x.is_multiple_of(2) {
                    byte & 0x0F
                } else {
                    byte >> 4
                };
            }
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dot_rules_are_the_code_s() {
        // `0x020236ec`: cell 5, palette `(i8)object+4 + 4`, OAM `0x58 + slot`.
        assert_eq!(DOT_CELL, 5);
        assert_eq!(DOT_PALETTE, 4);
        assert_eq!(DOT_OAM, 0x58);
        // The draw's palette override stops at `0xf`, so a four-member party stays inside it.
        for slot in 0..4 {
            assert!(DOT_PALETTE + (slot as u8) < 0xF);
            assert_eq!(DOT_OAM + slot as u8, 0x58 + slot as u8);
        }
    }
}
