//! The Quest List screen's data: `data/scenario/questmsg.gp2`'s titles and description
//! slots, `questidtbl.bin`'s display order, `questorder3.bin`'s chapter/step requirement and
//! the live nibbles' states (`ov_004::02166198`, the original's list builder).
//!
//! The screen is the field menu's Misc. → Quest List (entry code 6). The original's list
//! shows the quest's number, title and state and a date line ("Date Completed: …", `str_que`
//! 0/2); the date halfwords of the log entries have no established layout, so the port shows
//! the state label and the description instead (`docs/app/field-menu.md`).

use anyhow::Context as _;
use anyhow::Result;
use dq9_core::quest::{QUEST_COUNT, QuestState};
use dq9_formats::quest::{QuestOffers, QuestOrder, QuestTable};
use nds_rom::Rom;
use std::collections::BTreeMap;

/// One listed quest, in the order table's slot order.
#[derive(Debug, Clone)]
struct Entry {
    /// Quest id (0 to 203).
    quest: u16,
    /// Display number: the order slot plus one (the table's `%03d`).
    number: usize,
    title: Vec<u8>,
    description: Vec<u8>,
    completion: Vec<u8>,
    chapter: u8,
    step: u8,
}

/// The screen's table, loaded once with the field menu.
#[derive(Debug, Clone, Default)]
pub(super) struct Data {
    entries: Vec<Entry>,
}

impl Data {
    /// Reads the three tables from the ROM and keeps owned copies of the texts (the menu
    /// outlives the loader's buffer).
    pub(super) fn load(rom: &[u8]) -> Result<Self> {
        let parsed = Rom::parse(rom)?;
        let message =
            super::tables::archive_member(rom, "data/scenario/questmsg.gp2", "questmsg_en.bin")
                .context("the quest message table")?;
        let table = QuestTable::parse(&message).context("parsing questmsg_en.bin")?;
        let order_bytes = parsed
            .file_by_path("data/scenario/questidtbl.bin")
            .context("the quest id table")?;
        let order = QuestOrder::parse(order_bytes).context("parsing questidtbl.bin")?;
        let offer_bytes = parsed
            .file_by_path("data/scenario/questorder3.bin")
            .context("the quest offer table")?;
        let offers = QuestOffers::parse(offer_bytes).context("parsing questorder3.bin")?;
        let mut entries = Vec::with_capacity(QUEST_COUNT);
        for (slot, quest) in order.listed() {
            // The order table names every listed quest; a missing message record is skipped
            // rather than shown as a blank row.
            let Some(def) = table.quest(quest) else {
                continue;
            };
            let offer = offers.offer(quest);
            entries.push(Entry {
                quest,
                number: slot + 1,
                title: def.title().unwrap_or_default().to_vec(),
                description: def.description().unwrap_or_default().to_vec(),
                completion: def.completion().unwrap_or_default().to_vec(),
                chapter: offer.map_or(0, |offer| offer.chapter),
                step: offer.map_or(0, |offer| offer.step),
            });
        }
        if entries.is_empty() {
            anyhow::bail!("the quest tables list no quest the message table names");
        }
        Ok(Self { entries })
    }

    /// The rows the list draws: `(label, enabled, footer)` for every quest whose nibble is
    /// not state 0, in the table's order. A completed quest's footer is its completion text.
    pub(super) fn rows(&self, states: &BTreeMap<i32, u8>) -> Vec<(Vec<u8>, bool, Vec<u8>)> {
        self.entries
            .iter()
            .filter_map(|entry| {
                let state = QuestState::from_nibble(
                    states.get(&i32::from(entry.quest)).copied().unwrap_or(0),
                );
                if state == QuestState::Unavailable {
                    return None;
                }
                let mut label = format!(
                    "{:03}  {}  [{}]",
                    entry.number,
                    String::from_utf8_lossy(&entry.title),
                    state.label()
                )
                .into_bytes();
                // The window draws bytes; the message file's typographic tags become ASCII.
                for (tag, value) in [(b"<1>".as_slice(), b"'".as_slice()), (b"<,>", b",")] {
                    let mut replaced = Vec::with_capacity(label.len());
                    let mut at = 0;
                    while at < label.len() {
                        if label[at..].starts_with(tag) {
                            replaced.extend_from_slice(value);
                            at += tag.len();
                        } else {
                            replaced.push(label[at]);
                            at += 1;
                        }
                    }
                    label = replaced;
                }
                let source = if state == QuestState::Completed {
                    &entry.completion
                } else {
                    &entry.description
                };
                let mut footer = source.clone();
                for (tag, value) in [(b"<1>".as_slice(), b"'".as_slice()), (b"<,>", b",")] {
                    super::replace_tag(&mut footer, tag, value);
                }
                if entry.chapter != 0 {
                    footer.extend_from_slice(
                        format!("  (chapter {}.{})", entry.chapter, entry.step).as_bytes(),
                    );
                }
                Some((label, true, footer))
            })
            .collect()
    }
}
