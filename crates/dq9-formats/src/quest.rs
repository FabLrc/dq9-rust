//! Quest and accolade tables (`data/scenario/quest*.bin`, `data/scenario/questmsg.gp2`,
//! `data/bin/ttlname*.gp2`). Layouts, addresses and what stays opaque in `docs/re/quests.md`.
//!
//! port: 0x020954c0, 0x020951e8, 0x02094ff4, 0x02096534
//!
//! The four quest files are Level-5 record tables ([`Table`]) whose record kinds are the
//! keys of the handler tables the loader passes to `Tbl_SetHandlers`:
//!
//! | File | Kind | Handler | Meaning |
//! |---|---|---|---|
//! | `questmsg_<lg>.bin` | `0x67` | data | id, title, 12 description slots |
//! | `questidtbl.bin` | `0x68` | `0x020954b0` | order slot → quest id (204-byte array) |
//! | `questorder3.bin` | `0x66` | `0x02094fe4` | offer record: prerequisites and flags |
//! | `questcancel.bin` | `0x67` | `0x020951d8` | start items/values removed on a cancel |
//! | `ttlname_<lg>.bin` | `0x67` | data | accolade id, male title, female title |
//!
//! Every reader returns [`Error::Malformed`] on a malformed table; a table that names an
//! out-of-range quest or accolade is rejected by its bound checks.

use crate::table::{Table, Value};
use nds_rom::{Error, Result};

/// Quests the save carries a nibble for (`Quest_State` allows `0..=0xcb`).
pub const QUEST_COUNT: usize = 0xcc;
/// Accolade bits the save's `Accolades` block holds (`0x3c` bytes, 480 bits).
pub const ACCOLADE_BITS: usize = 0x3c * 8;
/// Order slots the id table fills (`memset(…, 0xff, 0xcc)` in `func_02095518`).
pub const ORDER_SLOTS: usize = QUEST_COUNT;
/// Values the cancel handler keeps: 14 halfwords, then 6 reward-like items (`0x020951d8`).
const CANCEL_VALUES: usize = 0xe;
const CANCEL_ITEMS: usize = 6;
/// A cancel/offer item word packs `1000` in its high half (`iVar6 >> 0x10 == 1000`).
const ITEM_TAG: u32 = 1000 << 16;

fn string<'a>(value: &Value<'a>) -> Option<&'a [u8]> {
    match value {
        Value::Str(text) => *text,
        _ => None,
    }
}

fn int(value: &Value<'_>) -> Option<u32> {
    matches!(value, Value::Int(_)).then(|| value.int())
}

/// One quest of `questmsg_<lg>.bin`, record kind `0x67`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestDef<'a> {
    /// Quest id (first field, 0 to 203).
    pub id: u16,
    /// The record's text slots after the id, in field order: the title then the description
    /// pages the quest list shows (short, full, active and completion variants). An absent
    /// slot is `None`; the game copies the slots verbatim into its list records.
    pub texts: Vec<Option<&'a [u8]>>,
}

impl<'a> QuestDef<'a> {
    /// Slot 0: the title ("One Good Turn").
    pub fn title(&self) -> Option<&'a [u8]> {
        self.texts.first().copied().flatten()
    }

    /// The first non-empty description slot: what the list shows under the title.
    pub fn description(&self) -> Option<&'a [u8]> {
        self.texts.iter().skip(1).find_map(|text| *text)
    }

    /// The completion text: the last non-empty slot of the record (field 12 of 13 in the
    /// retail table), the line the game shows once the quest is in state 3.
    pub fn completion(&self) -> Option<&'a [u8]> {
        self.texts.iter().skip(1).rev().find_map(|text| *text)
    }
}

/// The quest table: `data/scenario/questmsg.gp2` member `questmsg_<lg>.bin`.
///
/// The header records `0x64` (timestamp) and `0x65` (version) are ignored; record `0x66`
/// holds the declared count and is checked against the `0x67` quests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestTable<'a> {
    pub quests: Vec<QuestDef<'a>>,
}

impl<'a> QuestTable<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self> {
        let table = Table::parse(data)?;
        let mut declared = None;
        let mut records = 0usize;
        let mut quests = Vec::new();
        for record in &table.records {
            match record.kind {
                0x66 => {
                    declared = record.values.first().and_then(int);
                }
                0x67 => {
                    records += 1;
                    let id = record
                        .values
                        .first()
                        .and_then(int)
                        .ok_or(Error::Malformed("quest record without an id"))?;
                    // The retail table pads its 185 quests with 18 records whose id is
                    // `0xff` (no quest); they carry no title and fill no order slot.
                    if id == 0xff {
                        continue;
                    }
                    let id = u16::try_from(id)
                        .ok()
                        .filter(|&id| usize::from(id) < QUEST_COUNT)
                        .ok_or(Error::Malformed("quest id out of range"))?;
                    quests.push(QuestDef {
                        id,
                        texts: record.values[1..].iter().map(string).collect(),
                    });
                }
                _ => {}
            }
        }
        if let Some(declared) = declared
            && declared as usize != records
        {
            return Err(Error::Malformed("quest count does not match the records"));
        }
        if quests.is_empty() {
            return Err(Error::Malformed("no quest records"));
        }
        Ok(Self { quests })
    }

    pub fn quest(&self, id: u16) -> Option<&QuestDef<'a>> {
        self.quests.iter().find(|quest| quest.id == id)
    }
}

/// The display order: `data/scenario/questidtbl.bin`, record kind `0x68` `[quest id, slot]`.
///
/// `func_020954b0` writes `array[slot] = quest id` for slots below `0xcc`; the retail table
/// also has records whose slot is `0xff`, which the handler drops (`docs/re/quests.md`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestOrder {
    /// 204 slots; an absent slot is `None` (the loader leaves `0xff`).
    pub slots: Vec<Option<u16>>,
}

impl QuestOrder {
    pub fn parse(data: &[u8]) -> Result<Self> {
        let table = Table::parse(data)?;
        let mut slots = vec![None; ORDER_SLOTS];
        for record in &table.records {
            if record.kind != 0x68 {
                continue;
            }
            let quest = record.values.first().and_then(int).unwrap_or(0);
            let slot = record.values.get(1).and_then(int).unwrap_or(u32::MAX);
            let Ok(slot) = usize::try_from(slot) else {
                continue;
            };
            if slot >= ORDER_SLOTS {
                continue;
            }
            let quest = u16::try_from(quest)
                .ok()
                .filter(|&quest| usize::from(quest) < QUEST_COUNT)
                .ok_or(Error::Malformed("quest id out of range"))?;
            slots[slot] = Some(quest);
        }
        if slots.iter().all(Option::is_none) {
            return Err(Error::Malformed("no quest order records"));
        }
        Ok(Self { slots })
    }

    /// The quests the list shows, in slot order (`func_020965ac` on each slot).
    pub fn listed(&self) -> impl Iterator<Item = (usize, u16)> + '_ {
        self.slots
            .iter()
            .enumerate()
            .filter_map(|(slot, quest)| quest.map(|quest| (slot, quest)))
    }
}

/// One offered quest: `data/scenario/questorder3.bin`, record kind `0x66`.
///
/// `func_02094fe4` builds the 16-byte offer record the dialogue conditions and the quest
/// list read. The field mapping below is the handler's, in field order:
///
/// | Field | Destination | Meaning |
/// |---|---|---|
/// | 0 | word 1 bits 0-8 | quest id |
/// | 1 | word 0 | **[unknown]** u16 copied verbatim |
/// | 2 | word 2 bits 0-7 | room/NPC byte **[hypothesis]** |
/// | 3 | word 2 bits 8-13 | chapter requirement (0 = none) |
/// | 4 | word 2 bits 14-18 | step requirement |
/// | 5 | word 1 bit 9 | flag the screen's guest rule tests |
/// | 6 | not stored | prerequisite quest id, `-1` = none; the offer needs it completed (state 3) or absent |
/// | 7 | bit 11 | flag |
/// | 8 | bit 10 | flag (splits the list screen's two lists) |
/// | 9 | bit 12 | flag |
/// | 10 | bit 13 | flag |
/// | 11.. | trigger words | compiled by `Trig_CompileWords`, not interpreted here |
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestOffer {
    pub quest: u16,
    pub word: u16,
    pub room: u8,
    pub chapter: u8,
    pub step: u8,
    pub flags: u16,
    pub prerequisite: Option<u16>,
    /// The record's condition words (`Trig_CompileWords`' input, fields 11 onward), as the
    /// integer words the compiler consumes.
    pub script: Vec<u32>,
}

impl QuestOffer {
    /// The offer is visible when its prerequisite is absent or completed (state 3), as
    /// `0x02094fe4` tests with `Quest_State`.
    pub fn offered(&self, prerequisite_state: impl FnOnce(u16) -> u8) -> bool {
        self.prerequisite
            .is_none_or(|quest| prerequisite_state(quest) == 3)
    }

    /// Chapter and step the offer requires (`Track_GetProgress` comparison in
    /// `0x02095b30`); `(0, 0)` means none.
    pub fn progress(&self) -> (u8, u8) {
        (self.chapter, self.step)
    }
}

/// Every offer of `data/scenario/questorder3.bin`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestOffers {
    pub offers: Vec<QuestOffer>,
}

impl QuestOffers {
    pub fn parse(data: &[u8]) -> Result<Self> {
        let table = Table::parse(data)?;
        let mut offers = Vec::new();
        for record in &table.records {
            // The loader registers 0x64/0x65 as no-op header handlers and 0x66 as the offer.
            if record.kind != 0x66 || record.values.len() < 6 {
                continue;
            }
            let field = |index: usize| record.values.get(index).and_then(int).unwrap_or(0);
            let quest = u16::try_from(field(0))
                .ok()
                .filter(|&quest| usize::from(quest) < QUEST_COUNT)
                .ok_or(Error::Malformed("offer quest id out of range"))?;
            let prerequisite = match record.values.get(6).map(Value::int) {
                None | Some(u32::MAX) => None,
                Some(value) => Some(
                    u16::try_from(value)
                        .ok()
                        .filter(|&quest| usize::from(quest) < QUEST_COUNT)
                        .ok_or(Error::Malformed("offer prerequisite out of range"))?,
                ),
            };
            let flags = ((field(5) & 1) as u16) << 9
                | ((field(7) & 1) as u16) << 11
                | ((field(8) & 1) as u16) << 10
                | ((field(9) & 1) as u16) << 12
                | ((field(10) & 1) as u16) << 13;
            offers.push(QuestOffer {
                quest,
                word: field(1) as u16,
                room: (field(2) & 0xff) as u8,
                chapter: (field(3) & 0x3f) as u8,
                step: (field(4) & 0x1f) as u8,
                flags,
                prerequisite,
                script: record
                    .values
                    .get(11..)
                    .unwrap_or_default()
                    .iter()
                    .map(Value::int)
                    .collect(),
            });
        }
        if offers.is_empty() {
            return Err(Error::Malformed("no quest offer records"));
        }
        Ok(Self { offers })
    }

    pub fn offer(&self, quest: u16) -> Option<&QuestOffer> {
        self.offers.iter().find(|offer| offer.quest == quest)
    }
}

/// One quest's cancel rules: `data/scenario/questcancel.bin`, record kind `0x67`.
///
/// `func_020951d8` keeps two flag bits, up to 14 halfwords, then up to 6 item words whose
/// high half is `1000` (the item id is the low half). `func_02095d30` clears the flags and
/// takes the items when a quest in state 2 is cancelled, so these are the items a quest
/// hands the party while it is accepted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestCancel {
    pub quest: u16,
    /// The two flag bits (`word 1` bits 9 and 10).
    pub flags: u16,
    /// Up to 14 plain halfwords (flags and counters to clear) **[meaning per quest unknown]**.
    pub values: Vec<u16>,
    /// The item ids `Party_TakeItem` removes on a cancel.
    pub items: Vec<u16>,
}

/// The cancel table: record `index` is the quest, in id order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestCancels {
    pub quests: Vec<QuestCancel>,
}

impl QuestCancels {
    pub fn parse(data: &[u8]) -> Result<Self> {
        let table = Table::parse(data)?;
        let mut quests = Vec::new();
        for record in &table.records {
            if record.kind != 0x67 || record.values.len() < 3 {
                continue;
            }
            let field = |index: usize| record.values.get(index).and_then(int).unwrap_or(0);
            let quest = u16::try_from(field(0))
                .ok()
                .filter(|&quest| usize::from(quest) < QUEST_COUNT)
                .ok_or(Error::Malformed("cancel quest id out of range"))?;
            let flags = ((field(1) & 1) as u16) << 9 | ((field(2) & 1) as u16) << 10;
            let mut values = Vec::new();
            let mut items = Vec::new();
            for value in &record.values[3..] {
                let value = value.int();
                if value & 0xffff0000 == ITEM_TAG {
                    if items.len() < CANCEL_ITEMS {
                        items.push(value as u16);
                    }
                } else if values.len() < CANCEL_VALUES {
                    values.push(value as u16);
                }
            }
            quests.push(QuestCancel {
                quest,
                flags,
                values,
                items,
            });
        }
        if quests.is_empty() {
            return Err(Error::Malformed("no quest cancel records"));
        }
        Ok(Self { quests })
    }

    pub fn quest(&self, quest: u16) -> Option<&QuestCancel> {
        self.quests.iter().find(|cancel| cancel.quest == quest)
    }
}

/// One accolade: `data/bin/ttlname.gp2` member `ttlname_<lg>.bin`, record kind `0x67`
/// `[id, male title, female title]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Accolade<'a> {
    /// Badge id, 2 to 454 in the retail table (bits 0 to 479 of the save's block).
    pub id: u16,
    pub male: Option<&'a [u8]>,
    pub female: Option<&'a [u8]>,
}

impl Accolade<'_> {
    /// The title the profile shows for a member of the given sex (1 = female, as the save's
    /// character byte `+0x372` reads).
    pub fn title(&self, female: bool) -> Option<&[u8]> {
        if female { self.female } else { self.male }
    }
}

/// The accolade table; its ids are the bits `func_020ac3c8` sets in the save's 60-byte block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccoladeTable<'a> {
    pub accolades: Vec<Accolade<'a>>,
}

impl<'a> AccoladeTable<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self> {
        let table = Table::parse(data)?;
        let mut declared = None;
        let mut accolades = Vec::new();
        for record in &table.records {
            match record.kind {
                0x66 => declared = record.values.first().and_then(int),
                0x67 => {
                    let id = record
                        .values
                        .first()
                        .and_then(int)
                        .ok_or(Error::Malformed("accolade record without an id"))?;
                    let id = u16::try_from(id)
                        .ok()
                        .filter(|&id| usize::from(id) < ACCOLADE_BITS)
                        .ok_or(Error::Malformed("accolade id out of range"))?;
                    accolades.push(Accolade {
                        id,
                        male: record.values.get(1).and_then(string),
                        female: record.values.get(2).and_then(string),
                    });
                }
                _ => {}
            }
        }
        if let Some(declared) = declared
            && declared as usize != accolades.len()
        {
            return Err(Error::Malformed(
                "accolade count does not match the records",
            ));
        }
        if accolades.is_empty() {
            return Err(Error::Malformed("no accolade records"));
        }
        Ok(Self { accolades })
    }

    pub fn accolade(&self, id: u16) -> Option<&Accolade<'a>> {
        self.accolades.iter().find(|accolade| accolade.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A table of integer-only records: header, one record per entry, then the empty string
    /// pool.
    fn int_table(records: &[(u16, &[u32])]) -> Vec<u8> {
        let mut out = vec![0u8; 0x10];
        out[0..4].copy_from_slice(&(records.len() as u32).to_le_bytes());
        for &(kind, fields) in records {
            let type_bytes = fields.len().div_ceil(4);
            out.extend_from_slice(&kind.to_le_bytes());
            out.push(fields.len() as u8);
            let mut types = vec![0u8; type_bytes];
            for field in 0..fields.len() {
                types[field / 4] |= 0b01 << (2 * (field % 4));
            }
            out.extend_from_slice(&types);
            out.resize(
                out.len() + (3 + type_bytes).next_multiple_of(4) - (3 + type_bytes),
                0xff,
            );
            for field in fields {
                out.extend_from_slice(&field.to_le_bytes());
            }
        }
        let end = out.len() as u32;
        out[4..8].copy_from_slice(&end.to_le_bytes());
        out[8..12].copy_from_slice(&0u32.to_le_bytes());
        out[12..16].copy_from_slice(&0u32.to_le_bytes());
        out
    }

    #[test]
    fn quest_order_drops_slots_the_handler_ignores() {
        let data = int_table(&[(0x68, &[7, 3]), (0x68, &[9, 0xff])]);
        let order = QuestOrder::parse(&data).expect("the synthetic order");
        assert_eq!(order.slots[3], Some(7));
        assert_eq!(order.listed().collect::<Vec<_>>(), vec![(3, 7)]);
    }

    #[test]
    fn an_offer_reads_its_prerequisite_and_progress() {
        let fields = [5, 0x1200, 0x65, 4, 2, 1, u32::MAX, 1, 0, 1, 0];
        let data = int_table(&[(0x66, &fields)]);
        let offers = QuestOffers::parse(&data).expect("the synthetic offer");
        let offer = offers.offer(5).expect("quest 5");
        assert_eq!(offer.progress(), (4, 2));
        assert_eq!(offer.flags, (1 << 9) | (1 << 11) | (1 << 12));
        assert_eq!(offer.prerequisite, None);
        assert!(offer.offered(|_| 0));
        let mut fields = fields;
        fields[6] = 9;
        let data = int_table(&[(0x66, &fields)]);
        let offers = QuestOffers::parse(&data).expect("the synthetic offer");
        let offer = offers.offer(5).expect("quest 5");
        assert_eq!(offer.prerequisite, Some(9));
        assert!(!offer.offered(|_| 2));
        assert!(offer.offered(|_| 3));
    }

    #[test]
    fn a_cancel_keeps_its_items_and_plain_values_apart() {
        let data = int_table(&[(0x67, &[4, 1, 1, 0x0012_3456, ITEM_TAG | 7199])]);
        let cancels = QuestCancels::parse(&data).expect("the synthetic cancel");
        let cancel = cancels.quest(4).expect("quest 4");
        assert_eq!(cancel.values, [0x3456]);
        assert_eq!(cancel.items, [7199]);
    }
}
