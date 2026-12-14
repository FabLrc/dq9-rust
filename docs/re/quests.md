# Quests and accolades

Implementation: `crates/dq9-formats/src/quest.rs` (the five tables), `crates/dq9-core/src/quest.rs`
(states, the accepted-quest log and the transitions) and `crates/dq9-app/src/app/services/quest_list.rs`
(the field menu's Quest List). Tooling used: `cargo dq9re gp2`/`table` on the European ROM, the
decompilation corpus (`build/decomp/arm9.c`, `ov_004.c`), and the demo save
(`build/sav/demo.sav`) for the block layout. This note is the evidence behind the typed fields;
the save's own block table is [`save.md`](save.md).

## Tables

| File | Member | Records | Reader | Original |
|---|---|---|---|---|
| `data/scenario/questmsg.gp2` | `questmsg_<lg>.bin` | 203 | `QuestTable` | overlay 4 loads it (string at overlay file offset `0x1cec5`) |
| `data/scenario/questidtbl.bin` | — | 205 (2 headers + 203) | `QuestOrder` | `func_02096524` (`0x02096534`) with handler `func_020954b0` (`0x020954c0`), kind `0x68` |
| `data/scenario/questorder3.bin` | — | 203 | `QuestOffers` | `func_020956b8`/`func_02095ee0`, handlers `0x02094ff4` (kind `0x66`) and `0x02095374` |
| `data/scenario/questcancel.bin` | — | 203 | `QuestCancels` | handler `0x020951e8`, kind `0x67` |
| `data/bin/ttlname.gp2` | `ttlname_<lg>.bin` | 447 (3 headers + 444) | `AccoladeTable` | overlay 8 loads `data/bin/ttlname%d.gp2` (file offset `0x71c5`) |

The four quest files are Level-5 record tables ([`table.md`](table.md)). The handler tables sit
next to the file descriptors in ARM9: `0x020f13d8`, `0x020f13fc`, `0x020f141c` and `0x020f1444`
map record kinds to
`0x02094d88`/`0x02094d90` (no-op headers), `0x02094ff4`, `0x020951e8`, `0x02095374` and
`0x020954c0`. The file names are the strings at `0x020f1474` (`questorder3.bin`), `0x020f1492`
(`questcancel.bin`) and `0x020f14b0` (`questidtbl.bin`); the loader functions load those
addresses, so the mapping is direct, not a guess.

### `questmsg_<lg>.bin` — titles and texts

Records: kind `0x64` one timestamp string, `0x65` one version string, `0x66` the declared count
(203), kind `0x67` the quest. A quest record is `[id, title, 12 strings]`; an absent string is a
`0xffffffff` offset. The retail English table has **185 real quests, ids 0 to 184**, plus 18
records whose id is `0xff` (placeholders, no title, no order slot). `QuestDef` keeps the 13
text slots; `title` is slot 0, `description` the first non-empty slot after it, `completion` the
last non-empty slot (field 12 in the retail records, e.g. quest 1's tangleweb reward line).

### `questidtbl.bin` — display order

Kind `0x68` holds `[quest id, slot]`; `func_020954b0` writes `array[slot] = quest id` for
`slot < 0xcc` and ignores larger slots. The retail table has 203 such records: 185 fill slots 0
to 184 (`slot 0 → quest 0`, `1 → 1`, `2 → 3`, `3 → 4`, …), and 18 carry slot `0xff` (the
repeatable/extra quests, dropped by the handler). The order is what `func_020965ac` returns for
the list's row index; it is **not** the id order.

### `questorder3.bin` — offers, prerequisites and progress

Kind `0x66`, fields in the handler's order (`0x02094ff4`):

| Field | Stored at | Meaning |
|---:|---|---|
| 0 | word 1 bits 0-8 | quest id |
| 1 | word 0 | **[unknown]** halfword copied verbatim |
| 2 | word 2 bits 0-7 | **[hypothesis: room/NPC id]** |
| 3 | word 2 bits 8-13 | chapter requirement (0 = none) |
| 4 | word 2 bits 14-18 | step requirement |
| 5 | word 1 bit 9 | flag |
| 6 | — | prerequisite quest id, `-1` = none |
| 7 | word 1 bit 11 | flag |
| 8 | word 1 bit 10 | flag (the list screen's second list) |
| 9 | word 1 bit 12 | flag |
| 10 | word 1 bit 13 | flag |
| 11.. | `Trig_CompileWords` | the offer's trigger words (not interpreted in the port) |

The prerequisite is tested with `Quest_State(prereq) == 3` (`0x02094ff4`'s
`if (iVar8 < 0 || Quest_State(…) == 3)`), and `func_02095b30` compares the offer's chapter/step
with `Track_GetProgress` as `chapter*100 + step`; `quest::offerable` reproduces both. Quest 1's
record is `[1, 1100, 106, 2, 7, 1, -1, …]`, quest 20's prerequisite is quest 14. One retail
record (quest 46) has only six fields: its prerequisite, flags and script are absent and read as
none/zero.

### `questcancel.bin` — the start items

Kind `0x67`, `[id, flag 1, flag 2, values…]`; `0x020951e8` keeps two bits, up to 14 plain
halfwords, then up to six item words whose **high half is 1000** and low half the item id.
`func_02095d30` (the cancel path) clears the flags with `Flags_SetExt` and takes each item with
`Party_TakeItem`; the items are therefore the ones a quest hands the party while it is accepted
**[hypothesis: the accept path itself adds none, the event scripts do]**. Quest 2's record carries
the item word `0x03E8_569F` (item 22175) and quest 35 five items in a row.

## States and the accepted log

The save keeps one **quartet per quest** in the event block at `+0x2cc` (204 nibbles): bits 0-1
= state, bits 2-3 = flags (`docs/re/dialogue.md` § "Quest"; `Quest_State` `0x0206e130` accepts
`0..=0xcb`). States: 0 not available, 1 available, 2 accepted, 3 completed. `Quest_SetState`
(`0x0206e174`) writes only the low two bits and keeps the flags; `func_0206e218` sets bit 2 and
state 1 (the offer path); `Quest_Complete` (`0x0206e110`) is `SetState(…, 3)`.

The **accepted log** is `g_QuestLog` (`0x02109418`, returned by `QuestLog_Get` `0x02094d7c`):

| Offset | Content |
|---:|---|
| `+0x00` | `u8` count, at most 8 (`QuestLog_Accept` refuses the ninth) |
| `+0x04` | 8 × 16-byte entries, sorted by quest id |
| `+0x84` | 26-byte bit array of completed quests (`func_0209609c`/`func_02096100`; condition 0x25/0x26) |
| `+0x178` | 0x330 bytes: one `u32` per quest (the save's `QuestTimers` block) **[meaning unknown]** |
| `+0x4a8` | 26-byte bit array of accepted quests (`QuestLog_Accept` sets it) |

An entry's word 0 has the quest id in bits 0-8, `0x800` set by `QuestLog_Accept`, and bits 9, 10
and 12-15 copied from the offer's word (the bits conditions 0x33/0x46/0x5c test); halfwords
`+4` to `+0xe` are the values condition `0x4e` compares (`<val_n>` progress). `QuestLog_Remove`
(`0x0209646c`, named by DQ9Recompiled) closes the gap; completion (`func_02095cfc`) = state 3 +
remove, cancel (`func_02095d30`) = state 1 + remove + flags/items.

## The save blocks

`Save_Serialize` copies four blocks of the quest manager (`save.md`, § "Serialization");
the typed readers are in `dq9_formats::save`:

| Block | Slot offset | Size | Read as |
|---|---:|---:|---|
| `QuestLog` | 12404 | 160 | `Slot::quest_log()`: count, eight `QuestLogEntry` (word + six halfwords) |
| `QuestTimers` | 12564 | 816 | opaque (`Block::block`), 204 `u32` **[meaning unknown]** |
| `Accolades` | 15964 | 236 | `Slot::accolade(id)`: 60-byte/480-bit array; the remaining 176 bytes are the play-time/records block at `GameState+0x7540` (`func_020ac3c8` sets bits through the 60-byte array, `func_020ac4f8` advances the counters) |

`QuestLog`'s last 28 bytes (`+0x84..0xa0`) are read by no function in the corpus and stay opaque.
The demo save has count 0 (its active log is empty) and the accolade array at zero; the trailing
bytes of both blocks are non-zero, which is why the writer keeps them byte for byte.
`GameState::write_into` writes the state nibbles (`set_quest`, the whole quartet) but not the log
or the accolade bits: a save round trip keeps both blocks unchanged (test
`a_save_round_trip_keeps_the_quest_and_accolade_bytes`).

## Accolades

`data/bin/ttlname.gp2` member `ttlname_<lang>.bin` is a record table: kind `0x66` declares
`0x1bc` = 444, kind `0x67` is `[id, male title, female title]`. The retail ids are **2 to 454**
with gaps, all below 480 (the save's 60-byte array). The setter `func_020ac3c8` maps a list of
ids into that array (`id / 32`, bit `id % 32`), and `func_020ac460`/`func_020ac494` copy the
array to and from `GameState+0x7504`. What awards each accolade is a script, not a table in the
ROM files read here: the screen's script is `data/menu/medal.stb` (`SB2`, the accolades' own
event bank) and its conditions are in the event scripts; **the condition/reward side stays
[unknown]** (the port reads the table and the save bits, no screen).

`state`, `offer`, `accept`, `complete` and `cancel` in `dq9_core::quest` reproduce
`Quest_State`, `func_0206e218`, `QuestLog_Accept`, `Quest_Complete`+`QuestLog_Remove` and
`func_02095d30` on the modelled nibbles and log; the trigger actions 0x7d/0x7f/0x81 already run
the same transitions during play (`trigger.md`).

## The screen

`ov_004::02166198` builds the field menu's Quest List (Misc. entry **6**, label 4007 of
`str_tm`): it iterates the order slots `1..count`, maps each slot to a quest id with the
`+0xac` array, finds the quest's flags in the `+0xa8` array, counts the accepted/active rows
(state 0/1 plus the completed/flag tests) and formats the row as `%03d` plus the quest's
record. `data/bin/menu/str_que.gp2` (`str_que_<lg>.nat`, 17 messages) holds the date labels
(`Date Accepted:` 0, `Date Completed:` 2, the month names 5-16) and the refusal 4; the log's
date halfwords have no established layout, so the port shows the state and the selected quest's
description/completion text instead (`docs/app/field-menu.md`).

## Open

- The item/gold **grants** on completion are in the event scripts (`data/event/evl_quest.bin`,
  action 0x77), not in these tables; the port models the completion text and the state/count
  but does not run the grants.
- The `questorder3` field 1 and the room byte (field 2) are kept raw; the bits 9-13 meanings are
  only known through the dialogue conditions that read them.
- `QuestTimers` (204 `u32`) and the log's six values per quest have no established layout.
- The accolade conditions/rewards (`medal.stb` and the event scripts) are not read.
- The log is not written back by `GameState::write_into` (the port's save keeps it untouched).
