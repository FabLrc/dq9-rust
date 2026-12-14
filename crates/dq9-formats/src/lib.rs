//! Dragon Quest IX data formats (Level-5 engine).
//!
//! Like `nds-rom`, everything works on borrowed bytes with no I/O and returns
//! [`nds_rom::Error`] on malformed input. Format notes live in `docs/re/`.

pub mod alchemy;
pub mod battle;
pub mod bgm;
pub mod cast;
pub mod chr;
pub mod dialogue;
pub mod facility;
pub mod font;
pub mod gpc2;
pub mod grotto;
pub mod hero;
pub mod item;
pub mod level;
pub mod level5;
pub mod lighting;
pub mod map;
pub mod maplist;
pub mod melonds;
pub mod message;
pub mod minimap;
pub mod quest;
pub mod records;
pub mod save;
pub mod sdat;
pub mod spr;
pub mod staffroll;
pub mod starflight;
pub mod stb;
pub mod table;
pub mod trigger;
pub mod zoom;

#[cfg(test)]
pub(crate) mod test_util;

pub use font::{Font, FontId};
pub use gpc2::Gpc2;
pub use nds_rom::{Error, Result};
pub use table::{Record, Table, Value};
