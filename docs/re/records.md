# Bestiary and records

The **Battle Records** screen (`ov_008`, the save's 176-byte records block) and the **Defeated
Monster List** (`ov_014`, the save's `Monsters` block and the ROM's `mon_list`/`mons_info2`/
`enchab`/`str_sml`/`mon_trv` tables). Readers are in `dq9_formats::records` and
`dq9_formats::save`, the typed state and caps in `dq9_core::records`, the screen data in
`crates/dq9-app/src/app/services/records.rs` (see [`docs/app/field-menu.md`](../app/field-menu.md)).

## Sources and verification

Sources: the game code on the European ARM9/overlays (Ghidra), the save layout in
[`save.md`](save.md), and checks over the European ROM and the demo save (`DQ9_SAVE`):
`mon_list_en.nat` has 345 records of 32 bytes; `mons_info2.nat` has 438 records of 48 bytes, 2826
`u32` animation offsets and 252 bytes of animation names; `enchab_en.nat` has 307 entries; the
demo save's `Monsters` block has 308 entries, its `Monsters`/`Alchemy` blocks round-trip
unchanged, and its play time is `98:32:44`.

## Save counters (`GameState+0x7540`, 176 bytes)

`Save_Serialize` copies the block to `slot+0x…`; its typed fields are read by
`RecordsView` (`dq9_formats::save`) and the save writers preserve the rest:

| Offset | Bits | Field | Increment helper | Cap |
|---:|---|---|---|---:|
| `+0x00` | — | play time `(h:u16, m:u8, s:u8)` | frame clock | — |
| `+0x04` | — | second timer `(h, m, s)` (`func_020104cc`, overlay 8 reads it as the second time) | — | — |
| `+0x08` | 0–23 | battle victories | `0x020a0340` (`ov_023::021eefd0`) | 99,999 |
| `+0x08` | 24–31 | quests completed | `0x020a0374` (`func_02096000`) | 250 |
| `+0x0c` | 14–27 | grottoes completed | `0x020a0398` (`ov_023::021eefd0`) | 9,999 |
| `+0x10` | 0–8 | accolades earned | `0x020a03d4` (`ov_023::021ed724`) | 500 |
| `+0x10` | 9–22 | guests canvassed | `0x020a0408` (`ov_003::0216c00c`) | 9,999 |
| `+0x10` | 23–31 | alchenomicon entries found | `0x020a0444` (`func_020ac104`) | 500 |
| `+0x14` | 0–8 | distinct monsters defeated | `0x020a0470` (`func_020abe84`) | 500 |
| `+0x14` | 9–17 | item list entries | `0x020a04a4` (`func_0207cc18`) | 500 |
| `+0x14` | 18–28 | wardrobe entries | `0x020a04d8` (`func_0207cc18`/`func_0206e424`) | 1,500 |
| `Alchemy+0x00` | — | times alchemy performed | `ov_006::02153cbc` | — |

`Alchemy` (`slot+15016`, 948 bytes, `GameState+0x7ac0`) contributes only its first word. The
other words of the records block (`+0x18..+0x68`) and its second 72-byte block (`+0x68..+0xb0`:
timers, compact counters, the first-completion snapshot and the rank word) stay opaque bytes in
the save writers; no reader for them is implemented.

Completion percentages (`func_020a0870`, `0x020a08b4`, `0x020a08e8`, `0x020a091c`) divide by
307, 232, 944 and 448; a non-zero count that rounds to 0 reports 1, and the result is capped at
100 (`percent` in `dq9_core::records`).

## Save bestiary (`Monsters`, `slot+13784`, 1232 bytes, `GameState+0x75f0`)

308 `u32` words, one per slot. Slot `n-1` is bestiary number `n` (1 to 307); slot 307 is
unused by the list. Word fields (`MonsterEntry`):

| Bits | Field | Cap | Update |
|---|---|---|---|
| 0–9 | defeats (`defeated`) | 999 (`ov_023::021edf54`, `uRam021eea90`) | `func_020abe84` adds the battle count, clamps |
| 10 | flag (`flag`) | — | set when the battle result byte is non-zero; gates the second description page (`ov_014::02184dcc`) |
| 11–17 | ordinary drop count | 99 (`ov_024::021df924`) | `func_020abe84` / `ov_024::021df924` |
| 18–24 | rare drop count | 99 (`ov_023::021f2e6c`) | same |
| 25–31 | preserved | — | unchanged by the save writers |

An entry is **known** when `defeated != 0` (the original's gate `(word & 0x3ff) != 0`); the
list shows `?????????` (`str_sml` 21) for unknown entries. Defeating a new species increments
`monsters_defeated` through `func_020a0460`.

## ROM tables

- **`data/prm/mon_list.gp2/mon_list_en.nat`** (`BestiaryList`, 345 × 32 bytes): `+0x04` code
  string, `+0x08` name string, `+0x0c` battle monster number (`mons_info2` key), `+0x0e` name
  sort key (`func_020976e0`), `+0x12` family byte (`str_sml`), `+0x1a` signed bestiary number
  1–307. `func_02097798` keeps the first record of each bestiary number and skips keys < 1 or
  duplicates; the port keeps the first 307 in `bestiary_entries()`.
- **`data/prm/mons_info2.nat`** (`MonsterInfoTable`, 438 × 48 bytes): 8-byte header (count,
  offset count, string bytes), then `+0x00` experience `u32`, `+0x04` key `u16`, `+0x06` gold
  `u16`, `+0x08`/`+0x0a` ordinary/rare drop item ids, `+0x0c` animation count, `+0x10..+0x2b`
  seven model floats (`ov_014::02184c08`), `+0x2c` first animation index. The animation array
  holds string offsets into the trailing pool; records with count 0 use the `0xffffffff`
  sentinel and read no names.
- **`data/prm/enchab.gp2/enchab_en.nat`** (`HabitatTable`): header `p0` entries, `p1` rows,
  `p2` map ids, `p3` strings, then flags (`0x301` in English); entries `{key, count << 12 |
  row}`, rows `{place string index, maps_len << 12 | map byte offset}`, `u16` map ids,
  `0xffffffff` for a place without a name. Keys are bestiary numbers.
- **`data/bin/menu/str_sml.gp2/str_sml_en.nat`** (`MessageTable`): 0–13 family labels
  (`str_sml::FAMILIES`), 14 `"???"`, 16 `"Etc."`, 21 `"?????????"`.
- **`data/bin/menu/str_jr.gp2/str_jr_en.nat`** (`MessageTable`): 120–125 the six counter labels
  with `<val_N>` placeholders, 130–133 the four completion labels, 140– the `%`/words.
- **`data/prm/mon_trv1.gp2/mon_trv1_en.nat`** and **`mon_trv2`** (`MessageTable`): the two
  description pages keyed by bestiary number; `<1>`/`<,>` markup tags are flattened to
  apostrophe/comma by the screen.
- **`data/prm/itemname.gp2/itemname_en.nat`** (`ItemNames`): drop item names.

## Screens

Overlay 8 (`ov_008::0218712c`, `ov_008::02188408`) draws the counters through `str_jr` 120–125
and 130–133; the second timer row is shown only when non-zero by the port (the demo save has
zero). Overlay 14 (`ov_014::02185c90`, `ov_014::02184dcc`, `ov_014::02188330` etc.) draws the
307-row list and the selected entry's detail: number/name, family, experience, gold, defeated
count, drops with obtained counts, habitat places, and the description page. Confirming a
second page requires flag bit 10 and a `mon_trv2` entry. The port's detail row labels
(`No.`, `Family:`, `Experience:`, `Gold:`, `Defeated:`, `Drops:`, `Habitat:`) and its footer
page prompt are its own words; the ROM supplies the values and names.

## Open questions

- Meaning of the second timer (`+0x04`) and whether the two overlay 8 rows are play time and
  multiplayer time — `[unknown]`, only the top label's row is rendered here.
- The other Battle Records sub-screens (besides the Defeated Monster List), their entry codes
  and what the rank word/second block hold — `[unknown]`, kept opaque.
- The visited-place bits of `enchab` and the sorting/filter menus of overlay 14 — not modelled;
  the port lists habitat rows in file order without a filter.
- The model floats of `mons_info2` (`+0x10..+0x2b`): read, not interpreted.
