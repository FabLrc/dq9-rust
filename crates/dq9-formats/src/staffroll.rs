//! `data/evspt_lv5/staffroll.bin`: the staff roll's tagged table, the credits of the ending.
//!
//! The file is the generic tagged-data container (`table.rs`) run as a script:
//! `ov_028::021d98e0` walks its records and hands each to the handler its tag names
//! (`Tbl_SetHandlers`). Three handlers make the roll's object:
//!
//! - `0x66` speed (`021d9898`, `Script::Parameter::ToFloat`): pixels a 60 Hz frame;
//! - `0x64` room (`021d97b0`): how many lines the roll has room for;
//! - `0x65` line (`021d97d8`): group, flags, gap and text, stored while there is room
//!   (`021d999c`).
//!
//! The display is [`docs/app/credits.md`](../../../docs/app/credits.md): flags bits 0–3 the
//! font size (12 is the message font, anything else the small one), bits 4–5 the alignment
//! (0 left, 1 centred, 2 ending at x 120, 3 starting at x 136) and bits 7–10 the colour.
//! A line of the group before its own is drawn at once at the same height; any other group
//! starts `gap` pixels under the previous group's top (`next`, exposed as [`Line::top`]).
//!
//! port: ov_028::021d97b0, ov_028::021d97d8, ov_028::021d9898, ov_028::021d98e0

use crate::table::Table;
use nds_rom::{Error, Result};

/// Path of the roll in the ROM (`data/evspt_lv5/staffroll.bin`, 17,104 bytes on the EU
/// release).
pub const PATH: &str = "data/evspt_lv5/staffroll.bin";

/// Bytes the roll scrolls past its last line before it stands (`021d942c`: `next + 16`).
pub const TAIL: i32 = 16;

/// One line of the roll, as tag `0x65` stores it.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    /// Group: a line of the same group as the one before is drawn at once, at the same
    /// height (the two columns of a page).
    pub group: u32,
    /// Display flags: size (bits 0–3), alignment (bits 4–5), colour (bits 7–10).
    pub flags: u32,
    /// Pixels between the top of this line's group and the previous group's.
    pub gap: i32,
    /// The line's text (the container's string pool), with the game's glyph markup.
    pub text: Vec<u8>,
    /// Top of this line's group, in pixels from the start of the roll (`next`).
    pub top: i32,
}

impl Line {
    /// Font size in pixels: 12 selects the message font, anything else the small one
    /// (`021d9208`).
    pub fn size(&self) -> u8 {
        (self.flags & 0xF) as u8
    }

    /// Alignment: 0 at x 0, 1 centred on the 256-pixel screen, 2 ending at x 120, 3 starting
    /// at x 136.
    pub fn align(&self) -> u8 {
        ((self.flags >> 4) & 3) as u8
    }

    /// Colour index of the roll's palette (5 for headings, 15 for names on the EU file).
    pub fn color(&self) -> u8 {
        ((self.flags >> 7) & 0xF) as u8
    }
}

/// The roll's script: the speed, the room and its lines in file order.
#[derive(Debug, Clone, PartialEq)]
pub struct StaffRoll {
    /// Pixels per 60 Hz frame (`0x66`); 1.0 until a record sets it (`021d98b8`).
    pub speed: f32,
    /// Lines the roll has room for (`0x64`): later `0x65` records are dropped
    /// (`021d999c`).
    pub room: u16,
    pub lines: Vec<Line>,
}

impl StaffRoll {
    /// The scroll at which the roll stands: the last line's top plus [`TAIL`]
    /// (`021d942c`).
    pub fn end(&self) -> i32 {
        self.lines.last().map_or(0, |line| line.top + TAIL)
    }

    /// Number of groups of consecutive lines: `021d9208` places a line of its predecessor's
    /// group at once, at the same height.
    pub fn groups(&self) -> usize {
        let mut groups = 0;
        let mut previous = None;
        for line in &self.lines {
            if previous != Some(line.group) {
                groups += 1;
                previous = Some(line.group);
            }
        }
        groups
    }

    /// Parses the file. Records of a tag the roll does not handle are skipped, as the game's
    /// opcode lookup has no handler for them.
    pub fn parse(data: &[u8]) -> Result<Self> {
        let table = Table::parse(data)?;
        let mut speed = 1.0f32;
        let mut room = 0u16;
        let mut lines: Vec<Line> = Vec::new();
        let mut next = 0i32;
        let mut group = None;
        for record in &table.records {
            match record.kind {
                0x64 => {
                    let value = record
                        .values
                        .first()
                        .ok_or(Error::Malformed("staff roll room without a value"))?;
                    room = value.int() as u16;
                }
                0x66 => {
                    let value = record
                        .values
                        .first()
                        .ok_or(Error::Malformed("staff roll speed without a value"))?;
                    speed = value.float();
                }
                0x65 => {
                    if lines.len() >= usize::from(room) {
                        continue;
                    }
                    let values = record
                        .values
                        .get(..4)
                        .ok_or(Error::Malformed("staff roll line with four values"))?;
                    let text = values[3]
                        .str()
                        .ok_or(Error::Malformed("staff roll line without text"))?;
                    let line_group = values[0].int();
                    let gap = values[2].int() as i32;
                    if group != Some(line_group) {
                        next = next.saturating_add(gap);
                        group = Some(line_group);
                    }
                    lines.push(Line {
                        group: line_group,
                        flags: values[1].int(),
                        gap,
                        text: text.to_vec(),
                        top: next,
                    });
                }
                _ => {}
            }
        }
        Ok(Self { speed, room, lines })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Record header for `types` (2-bit types, LSB first) and its values, as `table.rs` lays
    /// them out.
    fn record(kind: u16, types: &[u8], values: &[u32]) -> Vec<u8> {
        let mut out = kind.to_le_bytes().to_vec();
        out.push(types.len() as u8);
        for chunk in types.chunks(4) {
            out.push(
                chunk
                    .iter()
                    .enumerate()
                    .fold(0, |acc, (i, t)| acc | t << (2 * i)),
            );
        }
        out.resize(out.len().next_multiple_of(4), 0xFF);
        values.iter().for_each(|v| out.extend(v.to_le_bytes()));
        out
    }

    fn table(records: &[Vec<u8>], pool: &[u8]) -> Vec<u8> {
        let body: Vec<u8> = records.concat();
        let pool_offset = (0x10 + body.len()).next_multiple_of(16);
        let mut out = Vec::new();
        for word in [records.len(), pool_offset, pool.len(), 3] {
            out.extend((word as u32).to_le_bytes());
        }
        out.extend(body);
        out.resize(pool_offset, 0xFF);
        out.extend(pool);
        out.resize(out.len().next_multiple_of(16), 0);
        out
    }

    fn flags(size: u32, align: u32, color: u32) -> u32 {
        size | align << 4 | color << 7
    }

    fn roll() -> Vec<u8> {
        // Pool: "A\0B\0C\0D\0".
        let (a, b, c, d) = (0u32, 2, 4, 6);
        table(
            &[
                record(0x66, &[2], &[0.5f32.to_bits()]),
                record(0x64, &[1], &[3]),
                record(0x65, &[1, 1, 1, 0], &[1, flags(12, 1, 15), 20, a]),
                // Same group: at once, at the same height, its gap ignored.
                record(0x65, &[1, 1, 1, 0], &[1, flags(12, 2, 15), 99, b]),
                record(0x65, &[1, 1, 1, 0], &[2, flags(10, 3, 5), 30, c]),
                // No room left (3): dropped.
                record(0x65, &[1, 1, 1, 0], &[3, flags(12, 1, 15), 40, d]),
            ],
            b"A\0B\0C\0D\0",
        )
    }

    #[test]
    fn the_roll_reads_its_speed_room_and_lines() {
        let roll = StaffRoll::parse(&roll()).unwrap();
        assert_eq!(roll.speed, 0.5);
        assert_eq!(roll.room, 3);
        assert_eq!(roll.lines.len(), 3, "the fourth line has no room");
        let texts: Vec<&[u8]> = roll.lines.iter().map(|line| line.text.as_slice()).collect();
        assert_eq!(texts, [b"A".as_slice(), b"B", b"C"]);
        assert_eq!(
            roll.lines.iter().map(|line| line.top).collect::<Vec<_>>(),
            [20, 20, 50],
            "a group of its own takes its gap; a repeated group keeps the height"
        );
        assert_eq!(roll.lines[0].size(), 12);
        assert_eq!(roll.lines[0].align(), 1);
        assert_eq!(roll.lines[0].color(), 15);
        assert_eq!(roll.lines[1].align(), 2);
        assert_eq!(roll.lines[2].size(), 10);
        assert_eq!(roll.lines[2].align(), 3);
        assert_eq!(roll.lines[2].color(), 5);
        assert_eq!(roll.end(), 50 + TAIL);
        assert_eq!(roll.groups(), 2, "groups 1, 1, 2");
    }

    #[test]
    fn an_unknown_tag_is_ignored() {
        let data = table(&[record(0x70, &[1], &[7])], b"");
        let roll = StaffRoll::parse(&data).unwrap();
        assert_eq!(
            roll.speed, 1.0,
            "without a 0x66 record the object keeps 1.0"
        );
        assert_eq!(roll.room, 0);
        assert!(roll.lines.is_empty());
        assert_eq!(roll.end(), 0);
    }

    #[test]
    fn a_line_without_text_is_refused() {
        let data = table(
            &[
                record(0x64, &[1], &[1]),
                record(0x65, &[1, 1, 1, 0], &[1, 0, 20, u32::MAX]),
            ],
            b"",
        );
        assert!(StaffRoll::parse(&data).is_err());
    }
}
