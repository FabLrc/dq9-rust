//! The Battle Records and Defeated Monster List screens' data: the save's records counters
//! and bestiary entries plus the ROM tables of overlay 8 (`str_jr`) and overlay 14
//! (`mon_list`, `mons_info2`, `enchab`, `str_sml`, `mon_trv1/2`).
//!
//! Values and evidence are in `docs/re/records.md`; the screens' entries and limits in
//! `docs/app/field-menu.md`.

use anyhow::Context as _;
use anyhow::Result;
use dq9_formats::battle::text::{ItemNames, MessageTable};
use dq9_formats::records::str_sml;
use dq9_formats::records::{BestiaryList, HabitatTable, MonsterInfoTable};
use nds_rom::Rom;
use std::collections::BTreeMap;

/// One bestiary slot's ROM data (bestiary numbers 1 to 307).
#[derive(Debug, Clone)]
pub(super) struct Entry {
    pub number: u16,
    pub monster_number: u16,
    pub name: Vec<u8>,
    pub family: u8,
}

/// The ROM tables the Records / Bestiary screens read, owned once the menu loads them.
#[derive(Debug, Clone, Default)]
pub(super) struct Data {
    pub entries: Vec<Entry>,
    pub families: BTreeMap<u16, Vec<u8>>,
    pub info: BTreeMap<u16, Info>,
    pub habitats: BTreeMap<u16, Vec<Habitat>>,
    pub descriptions: [BTreeMap<u16, Vec<u8>>; 2],
    pub labels: BTreeMap<u16, Vec<u8>>,
    pub item_names: BTreeMap<u16, Vec<u8>>,
}

#[derive(Debug, Clone, Default)]
pub(super) struct Info {
    pub experience: u32,
    pub gold: u16,
    pub drops: [u16; 2],
}

#[derive(Debug, Clone, Default)]
pub(super) struct Habitat {
    pub place: Option<Vec<u8>>,
}

fn member(rom: &[u8], archive: &str, member: &str) -> Result<Vec<u8>> {
    super::tables::archive_member(rom, archive, member)
}

fn copy_table(table: &MessageTable<'_>) -> BTreeMap<u16, Vec<u8>> {
    table
        .numbers()
        .filter_map(|number| table.message(number).map(|text| (number, text.to_vec())))
        .collect()
}

impl Data {
    pub(super) fn load(rom: &[u8]) -> Result<Self> {
        let parsed = Rom::parse(rom).context("parsing the ROM")?;
        let list_bytes = member(rom, "data/prm/mon_list.gp2", "mon_list_en.nat")?;
        let list = BestiaryList::parse(&list_bytes).context("parsing mon_list_en.nat")?;
        let entries: Vec<Entry> = list
            .bestiary_entries()
            .into_iter()
            .enumerate()
            .filter_map(|(index, record)| {
                let record = record?;
                Some(Entry {
                    number: index as u16 + 1,
                    monster_number: record.number,
                    name: record.name.to_vec(),
                    family: record.family,
                })
            })
            .collect();
        if entries.is_empty() {
            anyhow::bail!("mon_list_en.nat has no bestiary entries");
        }
        let info_bytes = parsed
            .file_by_path("data/prm/mons_info2.nat")
            .context("mons_info2.nat")?;
        let info_table = MonsterInfoTable::parse(info_bytes).context("parsing mons_info2.nat")?;
        let info = info_table
            .records()
            .iter()
            .map(|record| {
                (
                    record.number,
                    Info {
                        experience: record.experience,
                        gold: record.gold,
                        drops: record.drops,
                    },
                )
            })
            .collect();
        let habitat_bytes = member(rom, "data/prm/enchab.gp2", "enchab_en.nat")?;
        let habitat_table = HabitatTable::parse(&habitat_bytes).context("parsing enchab_en.nat")?;
        let habitats = habitat_table
            .entries()
            .iter()
            .map(|(number, rows)| {
                let rows = rows
                    .iter()
                    .map(|row| Habitat {
                        place: row.place.map(|place| place.to_vec()),
                    })
                    .collect();
                (*number, rows)
            })
            .collect();
        let str_sml_bytes = member(rom, "data/bin/menu/str_sml.gp2", "str_sml_en.nat")?;
        let families =
            copy_table(&MessageTable::parse(&str_sml_bytes).context("parsing str_sml_en.nat")?);
        let mut descriptions: [BTreeMap<u16, Vec<u8>>; 2] = Default::default();
        for (index, name) in ["mon_trv1", "mon_trv2"].into_iter().enumerate() {
            let archive = format!("data/prm/{name}.gp2");
            let file = format!("{name}_en.nat");
            let bytes = member(rom, &archive, &file)?;
            let table = MessageTable::parse(&bytes).with_context(|| format!("parsing {file}"))?;
            descriptions[index] = copy_table(&table);
        }
        let str_jr_bytes = member(rom, "data/bin/menu/str_jr.gp2", "str_jr_en.nat")?;
        let labels =
            copy_table(&MessageTable::parse(&str_jr_bytes).context("parsing str_jr_en.nat")?);
        let item_bytes = member(rom, "data/prm/itemname.gp2", "itemname_en.nat")?;
        let items = ItemNames::parse(&item_bytes).context("parsing itemname_en.nat")?;
        let item_names = items
            .items()
            .iter()
            .map(|record| (record.id, record.name.to_vec()))
            .collect();
        Ok(Self {
            entries,
            families,
            info,
            habitats,
            descriptions,
            labels,
            item_names,
        })
    }

    /// Replaces `<val_N>` and the typographic apostrophe/comma tags of a ROM message.
    fn message(&self, id: u16, values: &[u32]) -> Vec<u8> {
        let Some(raw) = self.labels.get(&id) else {
            return Vec::new();
        };
        let mut text = raw.clone();
        for (index, value) in values.iter().enumerate() {
            let tag = format!("<val_{}>", index + 1);
            super::replace_tag(&mut text, tag.as_bytes(), value.to_string().as_bytes());
        }
        super::replace_tag(&mut text, b"<1>", b"'");
        super::replace_tag(&mut text, b"<,>", b",");
        text
    }

    /// The family label of a monster's family byte (`str_sml` 0..13, else 13 "??? Family").
    pub(super) fn family_label(&self, family: u8) -> Vec<u8> {
        let id = if usize::from(family) < str_sml::FAMILIES.count() {
            u16::from(family)
        } else {
            *str_sml::FAMILIES.end()
        };
        self.families
            .get(&id)
            .cloned()
            .unwrap_or_else(|| b"???".to_vec())
    }

    /// Bestiary names of unknown entries: `str_sml` 21 ("?????????").
    pub(super) fn unknown_label(&self) -> Vec<u8> {
        self.families
            .get(&str_sml::UNKNOWN)
            .cloned()
            .unwrap_or_else(|| b"?????????".to_vec())
    }

    pub(super) fn entry(&self, number: u16) -> Option<&Entry> {
        if number == 0 || number as usize > self.entries.len() {
            return None;
        }
        self.entries.get(number as usize - 1)
    }

    pub(super) fn info(&self, monster_number: u16) -> Option<&Info> {
        self.info.get(&monster_number)
    }

    pub(super) fn habitats(&self, number: u16) -> &[Habitat] {
        self.habitats.get(&number).map_or(&[], Vec::as_slice)
    }

    pub(super) fn description(&self, number: u16, page: bool) -> Option<&[u8]> {
        self.descriptions[usize::from(page)]
            .get(&number)
            .map(Vec::as_slice)
    }

    pub(super) fn item_name(&self, id: u16) -> Vec<u8> {
        self.item_names
            .get(&id)
            .cloned()
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| format!("#{id}").into_bytes())
    }
}

impl super::Services {
    /// The Records screen's rows: the original labels from `str_jr` filled with the save's
    /// counters, then the Defeated Monster List opener. Each row is `(label, enabled)`.
    pub(super) fn records_rows(&self) -> Vec<(Vec<u8>, bool)> {
        let records = &self.records;
        let mut rows = Vec::new();
        let (h, m, _s) = records.play_time;
        rows.push((format!("Play Time: {h:02}:{m:02}").into_bytes(), true));
        if records.multiplayer_time.0 != 0 || records.multiplayer_time.1 != 0 {
            let (h, m, _) = records.multiplayer_time;
            rows.push((
                format!("Multiplayer Time: {h:02}:{m:02}").into_bytes(),
                true,
            ));
        }
        let mut push_label = |id: u16, value: u32, fallback: &str| {
            let label = self
                .record_data
                .as_ref()
                .map(|data| data.message(id, &[value]))
                .filter(|label| !label.is_empty())
                .unwrap_or_else(|| format!("{fallback}:{value}").into_bytes());
            rows.push((label, true));
        };
        push_label(120, records.battle_victories, "Battle Victories");
        push_label(121, records.alchemy_performed, "Times Alchemy Performed");
        push_label(122, u32::from(records.accolades_earned), "Accolades Earnt");
        push_label(123, u32::from(records.quests_completed), "Quests Completed");
        push_label(
            124,
            u32::from(records.grottoes_completed),
            "Grottoes Completed",
        );
        push_label(125, u32::from(records.guests_canvassed), "Guests Canvassed");
        let completion = records.completion();
        let mut push_completion = |id: u16, percent: u8, fallback: &str| {
            let label = self
                .record_data
                .as_ref()
                .map(|data| data.message(id, &[]))
                .filter(|label| !label.is_empty())
                .unwrap_or_else(|| format!("{fallback}:").into_bytes());
            let mut row = label;
            row.extend_from_slice(format!(" {percent}%").as_bytes());
            rows.push((row, true));
        };
        push_completion(
            130,
            completion.monster_list,
            "Defeated Monster List Completion",
        );
        push_completion(131, completion.wardrobe, "Wardrobe Completion");
        push_completion(132, completion.item_list, "Item List Completion");
        push_completion(133, completion.alchenomicon, "Alchenomicon Completion");
        // The rows the original's Battle Records menu leads to (the bestiary screen here).
        rows.push((b"Defeated Monster List".to_vec(), true));
        rows
    }

    /// Bestiary list rows: every slot 1 to 307 in number order; an entry never defeated reads
    /// `?????????` (`ov_008::02188408` / `ov_014::02188330`).
    pub(super) fn bestiary_rows(&self) -> Vec<(Vec<u8>, bool)> {
        let Some(data) = &self.record_data else {
            return Vec::new();
        };
        let unknown = data.unknown_label();
        data.entries
            .iter()
            .map(|entry| {
                let record = self.bestiary.entry(entry.number);
                let known = record.is_some_and(|record| record.known());
                let label = if known {
                    entry.name.clone()
                } else {
                    unknown.clone()
                };
                (label, known)
            })
            .collect()
    }

    /// The selected bestiary row's detail: number, name, family, `mons_info2` experience,
    /// gold and drops, the defeated count and the drops obtained, the habitat places and the
    /// `mon_trv` description page.
    pub(super) fn bestiary_detail_rows(&self) -> Vec<(Vec<u8>, bool)> {
        let Some(data) = &self.record_data else {
            return Vec::new();
        };
        let number = self.selected_bestiary;
        let Some(entry) = data.entry(number) else {
            return Vec::new();
        };
        let Some(record) = self.bestiary.entry(number) else {
            return Vec::new();
        };
        let info = data.info(entry.monster_number);
        let mut rows = vec![
            (
                format!("No. {number:03}  {}", String::from_utf8_lossy(&entry.name)).into_bytes(),
                true,
            ),
            (
                format!(
                    "Family: {}",
                    String::from_utf8_lossy(&data.family_label(entry.family))
                )
                .into_bytes(),
                true,
            ),
            (
                format!("Experience: {}", info.map_or(0, |info| info.experience)).into_bytes(),
                true,
            ),
            (
                format!("Gold: {}", info.map_or(0, |info| info.gold)).into_bytes(),
                true,
            ),
            (format!("Defeated: {}", record.defeated).into_bytes(), true),
        ];
        let drops = info.map_or([0u16; 2], |info| info.drops);
        let mut drop_row = b"Drops: ".to_vec();
        for (index, item) in drops.iter().enumerate() {
            if index > 0 {
                drop_row.extend_from_slice(b", ");
            }
            drop_row.extend_from_slice(&data.item_name(*item));
            drop_row.extend_from_slice(format!(" x{}", record.dropped[index]).as_bytes());
        }
        rows.push((drop_row, true));
        let habitats = data.habitats(number);
        let mut habitat_row = b"Habitat: ".to_vec();
        if habitats.is_empty() {
            habitat_row.extend_from_slice(b"(none)");
        } else {
            for (index, habitat) in habitats.iter().enumerate() {
                if index > 0 {
                    habitat_row.extend_from_slice(b", ");
                }
                match &habitat.place {
                    Some(place) => habitat_row.extend_from_slice(place),
                    None => habitat_row.extend_from_slice(&data.unknown_label()),
                }
            }
        }
        rows.push((habitat_row, true));
        rows
    }

    /// The detail screen's footer: the `mon_trv` description of the current page, with its
    /// markup tags flattened; empty when the ROM has no text.
    pub(super) fn bestiary_description(&self) -> Vec<u8> {
        let Some(data) = &self.record_data else {
            return Vec::new();
        };
        let page = self.bestiary_page
            && self
                .bestiary
                .entry(self.selected_bestiary)
                .is_some_and(|record| record.flag);
        let Some(mut text) = data
            .description(self.selected_bestiary, page)
            .map(<[u8]>::to_vec)
        else {
            return Vec::new();
        };
        super::replace_tag(&mut text, b"<1>", b"'");
        super::replace_tag(&mut text, b"<,>", b",");
        text
    }

    /// Whether the detail screen can flip to `mon_trv2`: the entry's bit 10 flag gates it
    /// (`ov_014::02184dcc`) and the second description must exist.
    pub(super) fn bestiary_has_second_page(&self) -> bool {
        self.record_data
            .as_ref()
            .is_some_and(|data| data.description(self.selected_bestiary, true).is_some())
            && self
                .bestiary
                .entry(self.selected_bestiary)
                .is_some_and(|record| record.flag)
    }

    /// The renderer's row index of the Defeated Monster List opener on the Records screen.
    pub(super) fn records_bestiary_row(&self) -> usize {
        self.records_rows().len().saturating_sub(1)
    }
}
