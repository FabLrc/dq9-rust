# Spells and Zoom

Implementation: `crates/dq9-formats/src/zoom.rs` (the `loola` place table and overlay 17's
landing table), `crates/dq9-core/src/spell.rs` (learned spell bits, destination flags and the
Zoom cast rules), and `crates/dq9-app/src/app/services/zoom.rs` (the field menu screen and
map change).

Sources: the DQIX wiki *Travel* and *Battle-Text* pages; the European ROM files (`YDQP`);
USA addresses from the [dqix-decomp](https://github.com/DQIX/dqix-decomp) (overlays 2 and 17
have the same addresses on EU and USA; ARM9 addresses below are given EU-first with the USA
symbol name, `+0x10` where the AGENTS.md rule applies).

## The learned-spell bit array (`+0x111`)

A character record carries nine bytes at `+0x111` (the live member object's `+0x910`), one
bit per place of `data/prm/spelltable.bin`: bit `place % 8` of byte `place / 8`. The live
functions are `func_02083b60` (EU `0x02083b70`) to set a bit, `func_02083bc0` (EU
`0x02083bd0`) to test one, `func_02083be8` to test whether any is set and `func_02083c18`
(EU `0x02083c28`) to clear all nine. `PartyMember_LoadRecord` (`func_02082d7c`) copies the
nine bytes from the record to the member object (`docs/re/party.md`; `MEMBER_COPIES` in
`crates/dq9-formats/src/melonds/copies.rs`), and the save writer copies the record back.

- **Zoom is place 60**, whose spell-table `0x66` record is action `0xca` (202; `spelltable.bin`,
  65 spell entries). Action 202 in `actdt_a` has MP cost 0, reach 7 (`used outside battle`),
  kind 82, opening message 46, range 0 (`dq9re action 202`).
- **How the Hero learns Zoom:** trigger action **166 : 60** (`0x66`'s place 60) sets bit 60
  of the Hero's spell array (`func_02083b60` on `Chara_Get(0)`; case `0x42` of
  `func_02061c04`, EU `0x02061c14`, i.e. code `0x64 + 0x42 = 0xa6`). **EU only:** the Observatory's trigger
  record at 5.1 carries `166 : 60`; no `spelltable.bin` learning row names place 60 (the 108
  `0x67` records are the vocation/level spells only).
- **Port:** `spell::learned(record, place)` / `spell::learn(record, place)` operate on the
  9 bytes at `SPELL_BITS_OFFSET = 0x111`; the app reads the Hero's record bit for place 60
  to offer Zoom on the Spells screen. **Open:** trigger action `0xa6` is not handled by
  `dq9-core::trigger` (`crates/dq9-core/src/trigger/action.rs`, outside this batch's scope),
  so no event currently sets the bit; a save carrying it, or a direct `spell::learn`, offers
  Zoom.

## The destination table (`data/map/loola.gp2/loola_<lang>.bin`)

The five language members are [tagged data tables](table.md) (`Table::parse`), run by
`func_020a818c` (EU `0x020a819c`) with the handlers at `data_020f1b6c`. The handlers are:

- `0x64` and `0x65`: no-ops (the date and version records);
- `0x66 n`: makes room for `n` places (`func_020a8218`); the European tables hold **18**;
- `0x67`: one place with **13 values** (`func_020a7f88`, EU `0x020a7f98`).

| value | record field (source) | meaning |
|---|---|---|
| 0 | `+0x00` | place number `n`; flag `0x200 + n` offers it, and the list is in this order |
| 1 | `+0x02` | 1 to 6; what consumes it is `[unknown]` |
| 2 | `+0x04` | its name (string) |
| 3 | `+0x18` | the town's revival map (a church, mostly; used by a wipe-out, not Zoom) |
| 4 | `+0x08` | **the map Zoom lands on** |
| 5 | `+0x0A` | the facing there, × 4096, truncated to `i16` (0 on all 18 EU places) |
| 6–8 | `+0x0C`, `+0x10`, `+0x14` | arrival x, y, z, × 4096 (`fx32`) |
| 9 | `+0x1A` | the map the ship is moved to when the party has one (flag `0x2b`) |
| 10 | `+0x1C` | the ship's mooring there (`+0x2784`); its numbering is `[unknown]` |
| 11, 12 | `+0x20`, `+0x24` | the ship's x and z, × 4096 (`fx32`) |

Values 5–8 and 11–12 use `Script::Parameter::ToFloat` in the game, so an entry may hold an
integer or a float for the same field (the EU table mixes them for the ship coordinates);
the reader converts both with `table::fx32` (`(4096.0 × v) as i32`, the `_ffix` result).
The 18 English places are numbered 0 to 17, Angel Falls (0) to Gittingham Palace (17); the
landing map of place 0 is 20001 (`F01`, Angel Falls Region), place 4 is 20007 (Newid Isle,
where Alltrades Abbey stands) and place 15 is 8612 (the Magmaroo's summit). The five language
members agree on every number, class, revival map, landing map, facing and position; only
the names differ.

Port reader: `dq9_formats::zoom::{ZoomTable, Place}`; `Place::position_f32` and
`Place::angle` turn the `fx32` fields back into world units and game object-angle radians.
`test zoom::tests::the_roms_place_tables_and_landing_table_match` checks all five tables.

## Which destinations are learned

Each destination is a game-wide flag **`0x200 + n`**. When a map is loaded (`func_ov017_0219d250`,
at `0x0219d7b0` in overlay 17), `func_ov017_0219e290` loops over **18 halfwords** at
`data_ov017_021d6638`. If the loaded map id matches entry `n`, it calls
`Flags_Set(quest manager + 0x8c, n + 0x200, 1)` (last match wins) and notifies the wireless
path (`func_0202ae18` / `func_0202c508`, not modelled).

The European table, read from overlay 17 (`dq9_formats::zoom::landings`):

```
1100, 1200, 100, 1300, 20007, 1500, 5800, 1800, 1700,
1900, 200, 2000, 2100, 2200, 2300, 8612, 5700, 400
```

These are the villages' and towns' exterior maps (with Newid Isle 20007 for Alltrades Abbey
and the Magmaroo's summit 8612); all 18 exist in `maplist9.bin`. The list's order is not the
flag order: `func_020a8304` (EU `0x020a8314`) repeatedly calls `func_020a8458` (EU
`0x020a8468`), which picks the unplaced place with the **lowest number** whose flag
`0x200 + number` is set. `spell::known_destinations` returns the same ascending order;
`test zoom::tests::the_roms_place_tables_and_landing_table_match` checks the bits, and
`spell::tests::landing_maps_map_to_places_and_destination_flags` the mapping.

Port wiring: `App::load_map` (`crates/dq9-app/src/app/map.rs`) reads overlay 17 once (cached
on `App`), caches map list slot 17 as the map's Zoom kind, and inserts the destination flag
before the map's triggers run. Map 1100 (`M01`) therefore learns Angel Falls (`0x200`) on
load; a map outside the table learns nothing.

## Casting Zoom (overlay 2)

**The spell dispatcher** is `ov_002::02157d40`, action `0xca`:

- The line is `str_tm` 9005 (`<Cap><DEF_ART_ACTOR> casts <str_2>.`); too little MP gives
  `str_tm` 9007 (`Not enough MP!`), but action 202 costs 0.
- It builds the destination list with `func_020a818c` and `func_020a8304`.
- **Empty list:** line 9005 then `str_tm` 9016 (`But the spell fails.`), sound 100, nothing
  spent.
- Otherwise the list window opens (`ov_002::0215f224`): title `str_tm` **1400** (`To where?`),
  **six names a page**, and `n/m` centred at `(120, 99)` when there is more than one page.

**A chosen place** is `ov_002::02165b44`:

1. If the caster is fallen (status bit 0 / 0 HP), back to the menu, nothing done.
2. The current map's **Zoom kind** is map list slot 17, kept at map record `+0x0E` bits
   0–1 (`MapRecord::space`), except that game-wide flag **`0x113a`** forces kind 0. European
   maps: kind 2 on 119 maps (fields and exteriors), kind 1 on 520 (indoors, dungeons,
   grottos), kind 0 on 232 (the sky, the Observatory exteriors, the Realm of the Almighty,
   event and test maps).
3. The outcome by kind:

| kind | what happens |
|---|---|
| **2** | Zoom spends the action's MP (`action + 0x08`; 0 for Zoom). The map request takes value 4 (map), values 6–8 (position, `fx32`) and value 5 (facing); with the ship (flag `0x2b`) it also takes values 9–12. Then the flight `ov_017::021acd30(field, 0, 0, 0)` starts. |
| **1** | Same line (`str_tm` 9005), **nothing spent**, flight with its fourth argument 1 (`ov_017::021acd30(_, 0, 0, 1)`): the party rises and drops back and `strstd` **57** (`… bangs … head on the ceiling!`) shows in the message window. |
| **0** | The wing says `str_tm` 31030 then 31001; **Zoom says 9005 then 9016**, nothing spent. |

4. The arrival itself is the table row: **map = value 4**, **position = values 6–8** (fx32
   world units), **facing = value 5** (fx32 radians, game object angle). The flight task
   hides the party, fades to black over 30 frames, changes map at count 140 (setting flag
   `0x113d`) and fades back in; the ceiling branch duplicates that flight, adds the height
   and shakes the camera (`docs/re/spells.md` sources: wiki *Travel*, `ov_017::021acdf4`).

**Flag `0x113a`** is set by trigger action 107 (`0x6b`; `func_02061c04` case 7) in a solo
host around story scenes; the port's `state::SESSION_HOST_FLAG` and `spell::zoom_kind`
implement the forcing.

**Port:** `dq9_core::spell::{zoom_kind, cast_zoom}` returns `ZoomCast::Arrival(ZoomArrival)`
or `ZoomCast::Refused(ZoomRefusal)` with `Fallen`, `NotEnoughMp`, `UnknownDestination(place)`,
`SpellFails` (kind 0 or flag `0x113a`) and `Ceiling` (kind 1). `ZoomArrival::map_change`
builds a `MapChange { destination, position, angle, entry: None, cause: Cause::Zoom { place } }`
which the application carries out through its existing map change path (`App::change_map`,
wired from `App::step_service_changes` in the fixed step). The app's destination list is the
places whose `0x200 + n` flags are set, snapshotted when the screen opens (as the original
builds its list before showing the window).

Tests:

- `dq9-core::spell::tests::a_cast_arrives_at_the_tables_map_and_position`,
  `unknown_and_invalid_casts_are_refused`,
  `the_map_kind_decides_travel_ceiling_or_failure`,
  `a_place_costs_the_actions_mp_from_the_caster`,
  `the_learned_spell_bits_are_the_nine_bytes_at_0x111`,
  `landing_maps_map_to_places_and_destination_flags`;
- `dq9-formats::zoom::tests::places_decode_with_their_mixed_value_types`,
  `a_place_needs_its_13_fields_a_name_and_the_count`,
  `the_roms_place_tables_and_landing_table_match` (real ROM);
- `dq9-app::app::services::tests::zoom_lists_the_learned_destinations_and_a_cast_arrives_at_the_table`,
  `zoom_refuses_the_failures_and_the_default_spells_list_is_unchanged`,
  `zoom_cast_changes_the_map_and_position_and_map_load_learns_the_destination`,
  `a_map_outside_the_landing_table_learns_nothing_and_the_field_path_is_unchanged`.

Evidence (`build/evidence/spell-zoom/`): `zoom-table.log` (`2b1f0ffb7232`, the five real-ROM
tables and overlay 17's landings), `zoom-app.log` (`a09dd45e82e9`, the Zoom menu/cast tests
and the 1100 → 20001 arrival log), `verify-require-rom.log` (`2bd7502665f4`, full verify) and
`parity.log` (`fcf9c43433ca`, 2 of 2 references).

## Limits and open points

- **Trigger action 166 (`0xa6`)**: the original sets bit 60 of the Hero's spells; the port's
  trigger dispatcher does not handle `0xa6` (`crates/dq9-core/src/trigger/action.rs`, out of
  this batch's ownership). The field menu offers Zoom when the bit is present in the
  character record; wiring the trigger is open.
- **Flight and ceiling animation**: the port changes map at once through `change_map`; the
  party's fly-off/fade-in, the ceiling bump height and camera shake, and the sound archive
  effects (`0xb2` entries 0/1) are not modelled.
- **Ship**: values 9–12 are read into `Place` but flag `0x2b`'s ship move is not modelled.
- **Menu layout**: the port uses its seven-row window for the destination list rather than
  the original's six names per page with `n/m`; the list's names and order are the ROM's.
- **`loola` values 1 and 10** remain `[unknown]`; the 9005 "casts Zoom." line is not drawn
  (the cast is only in the status output); a notice does not play sound 100.
